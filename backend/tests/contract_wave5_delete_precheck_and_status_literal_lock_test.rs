//! 契约锁（wave5）：删除预检不得"检查没做就当通过" + 状态写入方常量不得回潮成字面量
//!
//! 三条根因→锁：
//! 1. `services/sku_mapping_service.rs::delete`：关联 `supplier_products` 行缺失时，
//!    原实现是 `if let Some(code) = ... { 预检 }` —— 快照取不到就整体跳过预检并放行硬删，
//!    属"检查没做就当通过"。现要求：显式 WARN 留痕 + 按 mapping 自身列
//!    (product_id, supplier_id) 联表继续查引用，只有查无引用依据才允许删。
//!    同时禁止回潮成两种一刀切（直接放行 / 无条件拒绝）。
//! 2. `services/quality_standard_service.rs::delete_standard`：原实现 `let referenced_count = 0;`
//!    + 死分支 + 注释声称"检查是否有引用"（注释在撒谎，实际永远不拦）。现要求真实计数查询，
//!    且引用列必须与迁移/写入方一致（`custom_orders.quality_standard_id` 无 FK；
//!    `quality_standards.previous_version_id` 版本链自引用）。删除还必须在同一事务内锁行，
//!    仅放行草稿，防止调用方绕过前端状态按钮直接删除已审批、已发布或已驳回标准。
//! 3. `handlers/dye_batch_handler.rs`：缸号状态写入/比较点不得再写字面量，必须引
//!    `models/status/quality_dyeing.rs::dye_batch_lifecycle_status` 权威常量（写入方即词表唯一来源）。
//!
//! 手法与 `tests/contract_wave5_reference_precheck_and_family_test.rs` 的源码扫描锁一致：
//! 结构性不变量用 include_str! 固化；质量标准删除门另用真实 PostgreSQL 行为用例验证，
//! 非草稿拒绝后记录必须仍存在，草稿且无引用时必须能成功删除。

mod test_common;

use bingxi_backend::models::quality_standard;
use bingxi_backend::models::status::master_data;
use bingxi_backend::models::status::quality_dyeing::quality_standard as qs_status;
use bingxi_backend::services::quality_standard_service::{
    CreateVersionHistoryRequest, QualityStandardService,
};
use bingxi_backend::utils::error::AppError;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QuerySelect, Set,
    TransactionTrait,
};
use std::sync::Arc;
use std::time::Duration;

// ---------------------------------------------------------------------------
// 1) SKU 映射删除预检
// ---------------------------------------------------------------------------

/// 取函数体：从签名处开始，到下一个同级条目（`\n    pub async fn ` / `\n    pub fn ` /
/// `\n    async fn ` / `\n    fn `）最早出现的位置之前为止
fn fn_body(src: &str, signature: &str) -> String {
    let anchor = src
        .find(signature)
        .unwrap_or_else(|| panic!("待锁函数不存在: {signature}"));
    let tail = &src[anchor..];
    let next = [
        "\n    pub async fn ",
        "\n    pub fn ",
        "\n    async fn ",
        "\n    fn ",
    ]
    .iter()
    .filter_map(|marker| tail.find(marker))
    .min()
    .unwrap_or(tail.len());
    tail[..next].to_string()
}

/// SKU 映射删除：快照取不到时必须显式处置（WARN + 退化查引用），不得整体跳过预检
#[test]
fn sku_mapping_delete_must_handle_missing_snapshot_explicitly() {
    let src = include_str!("../src/services/sku_mapping_service.rs").replace('\r', "");
    let body = fn_body(&src, "pub async fn delete(");

    // ① 不允许"有值才查、无值静默放行"的 if-let 单分支形态（这就是被复审判定的旁路）
    assert!(
        !body.contains("if let Some(code)"),
        "delete 预检不得再使用 `if let Some(code) = ...` 单分支形态（快照缺失即整体跳过预检）；\
         实际函数体:\n{body}"
    );
    // ② 必须对"取不到快照"这一分支有显式处置
    assert!(
        body.contains("None =>") || body.contains("None => {"),
        "delete 必须显式处理快照缺失分支（None 分支），实际函数体:\n{body}"
    );
    assert!(
        body.contains("tracing::warn!") || body.contains("warn!("),
        "快照缺失分支必须 WARN 留痕，不得静默"
    );
    // ③ 缺失分支仍要真查引用（联表按 mapping 自身列），并且有拒绝出口
    assert!(
        body.contains("inner_join(purchase_order::Entity)"),
        "快照缺失分支必须按 mapping 自身列联表查 purchase_order_item 引用，实际函数体:\n{body}"
    );
    assert!(
        body.contains("Column::SupplierId.eq(mapping.supplier_id)"),
        "退化预检必须带上 mapping.supplier_id 维度（与映射三元组语义一致）"
    );
    assert!(
        body.contains("Column::ProductId.eq(mapping.product_id)"),
        "退化预检必须带上 mapping.product_id 维度"
    );
    // ④ 两条分支各自都要有"被引用即拒"的出口（不是无条件放行、也不是无条件拒绝）
    assert_eq!(
        body.matches("AppError::business_displayable(").count(),
        2,
        "SKU 映射删除的两条预检分支各应有一个 business_displayable 拒绝出口，实际函数体:\n{body}"
    );
    assert!(
        body.matches(".count(&*self.db)").count() >= 2
            || body.matches("count(&*self.db)").count() >= 2,
        "两条分支都必须真的发起计数查询，实际函数体:\n{body}"
    );
}

// ---------------------------------------------------------------------------
// 2) 质量标准删除预检（红线：注释与实现必须一致）
// ---------------------------------------------------------------------------

/// 质量标准删除必须做真实引用计数，且引用列与迁移/写入方同源
#[test]
fn quality_standard_delete_must_run_real_reference_count() {
    let src = include_str!("../src/services/quality_standard_service.rs").replace('\r', "");
    let body = fn_body(&src, "pub async fn delete_standard(");

    // ① 假预检的三种可识别形态一律禁绝
    assert!(
        !body.contains("let referenced_count = 0"),
        "delete_standard 不得再出现常量 0 的假预检，实际函数体:\n{body}"
    );
    assert!(
        !body.contains("if referenced_count > 0"),
        "delete_standard 不得保留永不成立的死分支"
    );
    assert!(
        body.contains("let txn = (*self.db).begin().await?;"),
        "delete_standard 必须在事务内完成锁行、状态门、引用预检和删除"
    );
    assert!(
        body.contains(".lock_exclusive()") && body.contains(".one(&txn)"),
        "delete_standard 必须在事务内锁定目标行后再读取状态，实际函数体:\n{body}"
    );
    assert!(
        body.contains("qs_status::DRAFT"),
        "delete_standard 必须用 quality_standard 权威词表校验草稿态"
    );
    assert_eq!(
        body.matches(".count(&txn)").count(),
        2,
        "两条引用预检都必须复用同一事务，实际函数体:\n{body}"
    );
    assert!(
        body.contains(".exec(&txn)") && body.contains("txn.commit().await?"),
        "删除与提交必须落在同一事务，实际函数体:\n{body}"
    );

    // ② 引用列必须覆盖 grep 出来的全部引用面（无 FK 的列尤其只能靠应用层预检）
    assert!(
        body.contains("custom_order::Column::QualityStandardId.eq(id)"),
        "必须查 custom_orders.quality_standard_id（migration/src/domain/sales_crm/mod.rs:498 ADD COLUMN 且无 FK）"
    );
    assert!(
        body.contains("quality_standard::Column::PreviousVersionId.eq(id)"),
        "必须查版本链自引用 previous_version_id（写入方 create_version_history）"
    );

    // ③ 拒绝族：被引用属业务规则，走 business_displayable（公开规则文案，不含表名/列名/约束名）
    assert!(
        body.contains("AppError::business_displayable("),
        "被引用时的拒绝必须走 business_displayable 族"
    );
    for forbidden in ["custom_orders", "quality_standards", "foreign key", "23503"] {
        assert!(
            !body.contains(&format!("\"{forbidden}")) && !body.contains(&format!("{forbidden} 表")),
            "出参文案不得含表名/约束名/SQL 细节，命中: {forbidden}"
        );
    }
}

#[test]
fn quality_standard_reference_writers_must_lock_the_standard_row() {
    let custom_order_src =
        include_str!("../src/services/custom_order_crud_service.rs").replace('\r', "");
    let customer_approve = fn_body(&custom_order_src, "pub async fn customer_approve(");
    assert!(
        customer_approve.contains("QualityStandardEntity::find_by_id(qs_id)")
            && customer_approve.contains(".lock_exclusive()")
            && customer_approve.contains(".one(&txn)"),
        "定制品单客户签字写 quality_standard_id 前必须锁定标准行，实际函数体:\n{customer_approve}"
    );

    let quality_src = include_str!("../src/services/quality_standard_service.rs").replace('\r', "");
    let create_version = fn_body(&quality_src, "pub async fn create_version_history(");
    assert!(
        create_version.contains("let txn = (*self.db).begin().await?;")
            && create_version.contains("quality_standard::Entity::find_by_id(req.standard_id)")
            && create_version.contains(".lock_exclusive()")
            && create_version.contains(".one(&txn)")
            && create_version.contains("active_standard.insert(&txn)")
            && create_version.contains("txn.commit().await?"),
        "版本链写入必须与删除共用标准行锁和事务，实际函数体:\n{create_version}"
    );
}

/// 注释不得再声称"检查是否有引用"而实现不查：注释与实现必须一致
#[test]
fn quality_standard_delete_doc_comment_matches_implementation() {
    let src = include_str!("../src/services/quality_standard_service.rs").replace('\r', "");
    // 撒谎注释原文（"跳过 ParentId 检查"）不得回潮
    assert!(
        !src.contains("跳过 ParentId 检查"),
        "delete_standard 的注释不得再出现与实现不符的\"跳过检查\"表述"
    );
    // 注释必须点明真实引用面（与实现里实际查询的两个列同名）
    let anchor = src
        .find("pub async fn delete_standard(")
        .expect("delete_standard 不得消失");
    let head: String = src[..anchor]
        .chars()
        .rev()
        .take(1200)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    for documented in ["custom_orders.quality_standard_id", "previous_version_id"] {
        assert!(
            head.contains(documented),
            "删除预检的文档注释必须写明引用面 {documented}（与实现一致），实际注释:\n{head}"
        );
    }
}

async fn insert_standard(
    db: &DatabaseConnection,
    standard_code: &str,
    status: &str,
) -> quality_standard::Model {
    let now = Utc::now();
    let active = quality_standard::ActiveModel {
        standard_code: Set(standard_code.to_string()),
        standard_name: Set(format!("Delete gate {status}")),
        standard_type: Set("general".to_string()),
        version: Set("1.0".to_string()),
        content: Set(String::new()),
        effective_date: Set(now.date_naive()),
        status: Set(status.to_string()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    };
    active
        .insert(db)
        .await
        .expect("质量标准测试数据必须写入真实 PostgreSQL")
}

/// 非草稿删除必须返回可外显业务错误，且原记录不得被硬删。
#[tokio::test]
async fn quality_standard_delete_rejects_non_draft_and_preserves_record() {
    let db = Arc::new(test_common::setup_test_db().await);
    let service = QualityStandardService::new(Arc::clone(&db));

    for status in [
        qs_status::APPROVED,
        master_data::ACTIVE,
        qs_status::REJECTED,
        master_data::ARCHIVED,
    ] {
        let standard = insert_standard(&db, &format!("QS-DELETE-{status}"), status).await;
        let err = service
            .delete_standard(standard.id, 1)
            .await
            .expect_err("非草稿质量标准不得通过服务层删除通道");

        assert_eq!(err.error_code(), "BUSINESS_ERROR", "实得 {err:?}");
        assert!(
            matches!(&err, AppError::BusinessErrorDisplayable(_)),
            "状态门拒绝必须可外显，实得 {err:?}"
        );
        let message = match err {
            AppError::BusinessErrorDisplayable(message) => message,
            other => panic!("状态门拒绝必须为 BusinessErrorDisplayable，实得 {other:?}"),
        };
        assert!(
            message.contains("草稿"),
            "拒绝文案必须说明仅草稿可删除，实际文案: {message}"
        );

        let persisted = quality_standard::Entity::find_by_id(standard.id)
            .one(db.as_ref())
            .await
            .expect("拒绝后必须能重新读取质量标准")
            .expect("非草稿质量标准被拒绝后仍必须存在");
        assert_eq!(
            persisted, standard,
            "状态 {status} 的删除拒绝必须整行零漂移"
        );
    }
}

/// 无引用的草稿仍保留真实删除通道，不能被状态门修复误伤。
#[tokio::test]
async fn quality_standard_delete_allows_unreferenced_draft() {
    let db = Arc::new(test_common::setup_test_db().await);
    let service = QualityStandardService::new(Arc::clone(&db));
    let standard = insert_standard(&db, "QS-DELETE-DRAFT", qs_status::DRAFT).await;

    service
        .delete_standard(standard.id, 1)
        .await
        .expect("无引用的草稿质量标准必须删除成功");

    let persisted = quality_standard::Entity::find_by_id(standard.id)
        .one(db.as_ref())
        .await
        .expect("删除后必须能重新查询质量标准");
    assert!(persisted.is_none(), "草稿删除成功后记录不得仍存在");
}

#[tokio::test]
async fn quality_standard_version_creation_uses_unique_version_code() {
    let db = Arc::new(test_common::setup_test_db().await);
    let service = QualityStandardService::new(Arc::clone(&db));
    let standard = insert_standard(&db, "QS-VERSION-CODE", qs_status::DRAFT).await;
    let request = CreateVersionHistoryRequest {
        standard_id: standard.id,
        version: "2.0".to_string(),
        change_reason: "version code regression".to_string(),
        change_content: "版本编码回归".to_string(),
    };

    let created = service
        .create_version_history(request, 1)
        .await
        .expect("版本创建必须成功且不得撞标准编码唯一约束");
    assert_eq!(created.standard_code, "QS-VERSION-CODE-V2.0");
    assert_eq!(created.previous_version_id, Some(standard.id));

    let duplicate = service
        .create_version_history(
            CreateVersionHistoryRequest {
                standard_id: standard.id,
                version: "2.0".to_string(),
                change_reason: "duplicate".to_string(),
                change_content: "重复版本".to_string(),
            },
            1,
        )
        .await
        .expect_err("重复版本编码必须被显式拒绝");
    assert!(matches!(duplicate, AppError::BusinessErrorDisplayable(_)));

    quality_standard::Entity::delete_by_id(created.id)
        .exec(&*db)
        .await
        .expect("必须能清理版本测试数据");
    service
        .delete_standard(standard.id, 1)
        .await
        .expect("清理版本后原草稿必须可删除");
}

#[tokio::test]
async fn quality_standard_delete_and_version_creation_serialize_without_dangling_reference() {
    let db = Arc::new(test_common::setup_test_db().await);
    let standard = insert_standard(&db, "QS-DELETE-LOCK-VERSION", qs_status::DRAFT).await;

    let txn = db.begin().await.expect("必须能开启标准行锁事务");
    let _locked = quality_standard::Entity::find_by_id(standard.id)
        .lock_exclusive()
        .one(&txn)
        .await
        .expect("必须能锁定质量标准")
        .expect("被锁质量标准必须存在");

    let writer_db = Arc::clone(&db);
    let standard_id = standard.id;
    let mut writer = tokio::spawn(async move {
        QualityStandardService::new(writer_db)
            .create_version_history(
                CreateVersionHistoryRequest {
                    standard_id,
                    version: "2.0".to_string(),
                    change_reason: "concurrency regression".to_string(),
                    change_content: "锁竞争回归".to_string(),
                },
                1,
            )
            .await
    });
    let deleter_db = Arc::clone(&db);
    let mut deleter = tokio::spawn(async move {
        QualityStandardService::new(deleter_db)
            .delete_standard(standard_id, 1)
            .await
    });

    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut writer)
            .await
            .is_err(),
        "标准行仍被锁定时，版本创建必须等待"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut deleter)
            .await
            .is_err(),
        "标准行仍被锁定时，删除必须等待"
    );
    txn.rollback().await.expect("必须能释放测试标准行锁");

    let version_result = writer.await.expect("版本创建任务不得 panic");
    let delete_result = deleter.await.expect("删除任务不得 panic");
    match (version_result, delete_result) {
        (Ok(created), Err(delete_error)) => {
            assert_eq!(created.previous_version_id, Some(standard.id));
            assert_eq!(created.standard_code, "QS-DELETE-LOCK-VERSION-V2.0");
            assert!(
                quality_standard::Entity::find_by_id(standard.id)
                    .one(&*db)
                    .await
                    .expect("版本先提交后必须能读回旧标准")
                    .is_some(),
                "版本先提交时删除必须因引用预检失败并保留旧标准"
            );
            assert!(
                matches!(&delete_error, AppError::BusinessErrorDisplayable(_)),
                "删除失败必须走可外显业务错误，实得 {delete_error:?}"
            );
            quality_standard::Entity::delete_by_id(created.id)
                .exec(&*db)
                .await
                .expect("必须能清理新版本测试数据");
            QualityStandardService::new(Arc::clone(&db))
                .delete_standard(standard.id, 1)
                .await
                .expect("清理版本链后原草稿必须可删除");
        }
        (Err(version_error), Ok(())) => {
            assert!(
                quality_standard::Entity::find_by_id(standard.id)
                    .one(&*db)
                    .await
                    .expect("删除先提交后必须能读回旧标准")
                    .is_none(),
                "删除先提交时旧标准必须已删除"
            );
            assert!(
                quality_standard::Entity::find()
                    .filter(quality_standard::Column::PreviousVersionId.eq(standard.id))
                    .one(&*db)
                    .await
                    .expect("必须能检查是否留下悬空版本")
                    .is_none(),
                "删除先提交时版本创建必须失败且不得留下悬空版本"
            );
            assert!(
                matches!(&version_error, AppError::NotFound(_)),
                "删除先提交时版本创建必须返回不存在，实得 {version_error:?}"
            );
        }
        (Ok(created), Ok(())) => panic!(
            "删除与版本创建不得同时成功并留下悬空版本，实得版本 id={}",
            created.id
        ),
        (Err(version_error), Err(delete_error)) => {
            panic!("删除与版本创建不得同时失败，version={version_error:?}, delete={delete_error:?}")
        }
    }
}

// ---------------------------------------------------------------------------
// 3) 染色缸号 handler 不得再写状态字面量
// ---------------------------------------------------------------------------

/// 缸号 16 态 lifecycle_status 的字面量在 handler 内必须清零（词表唯一来源＝写入方常量模块）
#[test]
fn dye_batch_handler_must_use_lifecycle_status_constants() {
    let src = include_str!("../src/handlers/dye_batch_handler.rs").replace('\r', "");
    let literals = [
        "\"pending_schedule\"",
        "\"scheduled\"",
        "\"preparing\"",
        "\"dyeing\"",
        "\"washing\"",
        "\"fixing\"",
        "\"dehydrating\"",
        "\"drying\"",
        "\"inspecting\"",
        "\"stored\"",
        "\"shipped\"",
        "\"cancelled\"",
        "\"terminated\"",
        "\"rework\"",
        "\"on_hold\"",
        "\"failed\"",
    ];
    for lit in literals {
        assert!(
            !src.contains(lit),
            "dye_batch_handler.rs 不得再出现缸号状态字面量 {lit}，\
             必须引 models/status/quality_dyeing.rs::dye_batch_lifecycle_status 常量"
        );
    }
    // 常量确实在被引用（防止有人改成别的私有常量或字符串拼接绕过上面的扫描）
    assert!(
        src.contains("dye_batch_lifecycle_status as batch_status")
            || src.contains("dye_batch_lifecycle_status::"),
        "dye_batch_handler.rs 必须直接引 dye_batch_lifecycle_status 权威常量"
    );
    for used in ["batch_status::PENDING_SCHEDULE", "batch_status::STORED"] {
        assert!(src.contains(used), "缸号写入/比较点应使用权威常量 {used}");
    }
}
