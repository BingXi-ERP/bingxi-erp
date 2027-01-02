//! 坏账核销主链路集成测试（需真实 PostgreSQL，`#[ignore]`，不进常规 CI）。
//!
//! 运行：`TEST_DATABASE_URL=postgres://user:pass@host:5432/bingxi_test \
//!         cargo test --test bad_debt_writeoff_main_link_test -- --ignored`
//! 前置：库已跑完迁移（含 v15 建表与 ar_invoices 存在）。
//!
//! 语义断言（锁死修复）：审核通过（ar_invoice.approval_status 大写 APPROVED）的应收单
//! 可以发起并走完坏账核销二级审批至终态。修复前比较点用小写 "approved"，
//! create_writeoff 会恒判「未审核通过」→ 本测试在修复前应失败、修复后应通过。

mod test_common;

use std::sync::Arc;

use chrono::{TimeZone, Utc};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};

use bingxi_backend::models::ar_invoice::{self, ActiveModel as ArInvoiceActive};
use bingxi_backend::models::customer::ActiveModel as CustomerActive;
use bingxi_backend::models::status::common;
use bingxi_backend::models::user::ActiveModel as UserActive;

use bingxi_backend::models::bad_debt_dto::{
    ApproveWriteoffRequest, CreateWriteoffRequest, RejectWriteoffRequest,
};
use bingxi_backend::models::bad_debt_writeoff::Entity as WriteoffEntity;
use bingxi_backend::models::status::bad_debt_writeoff_status as writeoff_status;
use bingxi_backend::services::bad_debt_service::{BadDebtError, BadDebtService};
use test_common::setup_test_db;

async fn seed_user(db: &sea_orm::DatabaseConnection, name: &str) -> i32 {
    let now = Utc::now();
    let u = UserActive {
        username: Set(name.to_string()),
        password_hash: Set("x".repeat(60)),
        real_name: Set(Some(name.to_string())),
        is_active: Set(true),
        is_totp_enabled: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
    u.id
}

async fn seed_customer(db: &sea_orm::DatabaseConnection, owner_id: i32) -> i32 {
    let now = Utc::now();
    let c = CustomerActive {
        customer_code: Set(format!("CUST-{owner_id}-{now:}")),
        customer_name: Set("坏账核销测试客户".to_string()),
        credit_limit: Set(Decimal::ZERO),
        payment_terms: Set(30),
        status: Set("active".to_string()),
        // 夹具不关心渠道：取唯一词表内值（customers.customer_type 值域由
        // constants::customer_type::ALLOWED 决定，DB 侧 CHECK 同名收口，越界值会被直接拒插）
        customer_type: Set(bingxi_backend::constants::customer_type::OTH.to_string()),
        owner_id: Set(owner_id),
        created_by: Set(Some(owner_id)),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
    c.id
}

/// 写入一张「已审批通过」的应收单（approval_status 走写入点词表：大写 APPROVED）。
async fn seed_approved_invoice(
    db: &sea_orm::DatabaseConnection,
    customer_id: i32,
    created_by: i32,
) -> (i32, Decimal) {
    let now = Utc::now();
    let inv = ArInvoiceActive {
        invoice_no: Set(format!("AR-{now:}-{customer_id}")),
        invoice_date: Set(now.date_naive()),
        due_date: Set(Utc
            .with_ymd_and_hms(2022, 1, 1, 0, 0, 0)
            .unwrap()
            .date_naive()),
        customer_id: Set(customer_id),
        invoice_amount: Set(Decimal::new(100000, 2)),
        received_amount: Set(Decimal::ZERO),
        unpaid_amount: Set(Decimal::new(100000, 2)),
        status: Set(common::STATUS_APPROVED.to_string()),
        approval_status: Set(common::STATUS_APPROVED.to_string()),
        created_by: Set(created_by),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
    (inv.id, inv.unpaid_amount)
}

#[tokio::test]
#[ignore] // 需真实已迁移 PostgreSQL，仅在有 TEST_DATABASE_URL 的活库环境显式运行
async fn approved_ar_invoice_can_be_written_off_end_to_end() {
    let db = setup_test_db().await;
    let svc = BadDebtService::new(Arc::new(db.clone()));

    let applicant = seed_user(&db, "bd_applicant").await;
    let finance = seed_user(&db, "bd_finance").await;
    let gm = seed_user(&db, "bd_gm").await;
    let customer = seed_customer(&db, applicant).await;
    let (invoice_id, unpaid) = seed_approved_invoice(&db, customer, applicant).await;

    // 1. 审核通过的应收单可发起核销（修复前此处恒失败）
    let wo = svc
        .create_writeoff(
            CreateWriteoffRequest {
                customer_id: customer as i64,
                ar_invoice_id: invoice_id,
                writeoff_amount: unpaid,
                reason: "确认无法收回".to_string(),
                remark: None,
            },
            applicant,
            "bd_applicant".to_string(),
        )
        .await
        .expect("审核通过的应收单应能核销，create_writeoff 不应报错");
    assert_eq!(wo.approval_status, writeoff_status::PENDING);

    // 2. 财务经理一级审批（审批人≠申请人，权限旗标不影响跨人审批路径）
    let wo = svc
        .finance_approve(
            wo.id,
            finance,
            false,
            ApproveWriteoffRequest { comment: None },
        )
        .await
        .expect("一级审批应通过");
    assert_eq!(wo.approval_status, writeoff_status::FINANCE_APPROVED);

    // 3. 总经理二级审批 → 终态
    let wo = svc
        .general_manager_approve(wo.id, gm, false, ApproveWriteoffRequest { comment: None })
        .await
        .expect("二级审批应通过");
    assert_eq!(wo.approval_status, writeoff_status::APPROVED);
    assert!(wo.completed_at.is_some());

    // 4. 回读确认落库终态
    let reloaded = ar_invoice::Entity::find_by_id(invoice_id)
        .one(&db)
        .await
        .unwrap()
        .expect("应收单应仍存在");
    assert_eq!(reloaded.approval_status, common::STATUS_APPROVED);
}

/// 新口径（与全站审批权限口径一致）：自审拦截按财务审批权限键判定，不再按申请人一刀切。
/// handler 侧以 `check_permission(role, "bad-debts", approve/reject)` 判定后传入旗标：
/// - 持权限的申请人（true）可审批/驳回本人提交的核销申请（创建与审批动作分离即可）；
/// - 无权限的申请人（false）自审/自驳仍被拒，且状态零推进。
#[tokio::test]
#[ignore] // 需真实已迁移 PostgreSQL，仅在有 TEST_DATABASE_URL 的活库环境显式运行
async fn self_approval_gated_by_bad_debt_approval_permission() {
    let db = setup_test_db().await;
    let svc = BadDebtService::new(Arc::new(db.clone()));

    let applicant = seed_user(&db, "bd_self_applicant").await;
    let customer = seed_customer(&db, applicant).await;
    let (invoice_id, unpaid) = seed_approved_invoice(&db, customer, applicant).await;

    let wo = svc
        .create_writeoff(
            CreateWriteoffRequest {
                customer_id: customer as i64,
                ar_invoice_id: invoice_id,
                writeoff_amount: unpaid,
                reason: "权限口径自审用例".to_string(),
                remark: None,
            },
            applicant,
            "bd_self_applicant".to_string(),
        )
        .await
        .expect("建单不应报错");

    // 1. 无权限的申请人自审：拒绝（SelfApprovalForbidden），状态零推进
    let err = svc
        .finance_approve(
            wo.id,
            applicant,
            false,
            ApproveWriteoffRequest { comment: None },
        )
        .await
        .expect_err("无审批权限的申请人自审必须被拒");
    assert!(
        matches!(err, BadDebtError::SelfApprovalForbidden),
        "拒绝原因必须是 SelfApprovalForbidden，实得 {err:?}"
    );
    let reloaded = WriteoffEntity::find_by_id(wo.id)
        .one(&db)
        .await
        .unwrap()
        .expect("核销申请应存在");
    assert_eq!(
        reloaded.approval_status,
        writeoff_status::PENDING,
        "无权限自审被拒后状态不得推进"
    );

    // 2. 持权限的申请人自审：放行，一级+二级同一持权人可走完（一刀切旧语义已废除）
    let wo = svc
        .finance_approve(
            wo.id,
            applicant,
            true,
            ApproveWriteoffRequest { comment: None },
        )
        .await
        .expect("持审批权限的申请人可自审一级");
    assert_eq!(wo.approval_status, writeoff_status::FINANCE_APPROVED);
    let wo = svc
        .general_manager_approve(
            wo.id,
            applicant,
            true,
            ApproveWriteoffRequest { comment: None },
        )
        .await
        .expect("持审批权限的申请人可自审二级");
    assert_eq!(wo.approval_status, writeoff_status::APPROVED);

    // 3. 无权限的申请人自驳：同样拒绝，状态零推进
    let (invoice_id2, unpaid2) = seed_approved_invoice(&db, customer, applicant).await;
    let wo2 = svc
        .create_writeoff(
            CreateWriteoffRequest {
                customer_id: customer as i64,
                ar_invoice_id: invoice_id2,
                writeoff_amount: unpaid2,
                reason: "权限口径自驳用例".to_string(),
                remark: None,
            },
            applicant,
            "bd_self_applicant".to_string(),
        )
        .await
        .expect("建单不应报错");
    let err = svc
        .reject(
            wo2.id,
            applicant,
            false,
            RejectWriteoffRequest {
                comment: "无权限自驳".to_string(),
            },
        )
        .await
        .expect_err("无驳回权限的申请人自驳必须被拒");
    assert!(
        matches!(err, BadDebtError::SelfApprovalForbidden),
        "自驳拒绝原因必须是 SelfApprovalForbidden，实得 {err:?}"
    );
    let reloaded2 = WriteoffEntity::find_by_id(wo2.id)
        .one(&db)
        .await
        .unwrap()
        .expect("核销申请应存在");
    assert_eq!(
        reloaded2.approval_status,
        writeoff_status::PENDING,
        "无权限自驳被拒后状态不得推进"
    );

    // 4. 持权限的申请人自驳：放行，翻转为 rejected
    let wo2 = svc
        .reject(
            wo2.id,
            applicant,
            true,
            RejectWriteoffRequest {
                comment: "持权限自驳".to_string(),
            },
        )
        .await
        .expect("持驳回权限的申请人可自驳");
    assert_eq!(wo2.approval_status, writeoff_status::REJECTED);
}
