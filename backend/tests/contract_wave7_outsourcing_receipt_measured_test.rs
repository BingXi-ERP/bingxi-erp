//! 委外收回匹实测值补录（m0075）—— 真库契约锁（后端+DB 线，用户裁定"立项并完成"）
//!
//! 表结构唯一来源 = backend/migration（不自建 DDL）；夹具 = `test_common::setup_test_db()`
//! （缺 TEST_DATABASE_URL 直接 panic，禁 sqlite 回退）；FK 父行自种子。
//!
//! 钉死行为（与 已锁口径逐条对齐：标签字段全取匹行实测值、不回落主数据、缺值 fail-closed 点名）
//! ① 收回单创建带三列实测值 ⇒ 逐列落收回单行、confirm 后逐列落匹行（**不取 products 标称值**：
//!    种子里刻意把 products.width/gram_weight 设成与实测值不同的哨兵数，回落即红）；
//! ② 该匹可打出成品布入库标签，标签正文是实测值（打通"收回匹根本打不出标签"的断链）；
//! ③ 收回单不填三列 ⇒ 匹行三列保持 NULL（不塞 0、不兜底），标签继续 400 逐列点名这三列；
//! ④ 更新口三态：键缺席=保持、显式 null=清空回"未补录"、有值=覆盖；0/负数属伪造实测值 ⇒
//!    400 VALIDATION_ERROR 点名该列且库内零变化；
//! ⑤ 拆匹：子卷 width/gram_weight 继承母卷实测值（同一卷布横向剪开，物理同源，非兜底），
//!    weight 维持按 cut_weight 的既有语义；母卷为 NULL 时子卷同样 NULL（不猜值），标签点名
//!    幅宽/克重但**不**点名重量（逐列点名的精度锁）；
//! ⑥ 回读闭环：GET /inventory/pieces 的 PieceResponse 必须回传 weight/width/gram_weight/barcode，
//!    键名与后端输出同为 snake_case 同源，NULL 如实回 null（不得省略键、不得洗成 0）；
//!    收回单端点（出参 = outsourcing_receipt::Model 直接序列化）同样必须带三键——
//!    前端补录表单的回读依赖它，缺键会被 `??`/`||` 兜底掩盖成"已实测"；
//! ⑦ 活库结构锁 + 约束活性锁：三列存在且可空无默认、三条逐列正值 CHECK 在 pg_constraint 里，
//!    且真库直写 0 幅宽必须被数据库拒绝（约束不是注释）。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
    routing::{get, post, put},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::{
    barcode_scanner_handler, inventory_piece_handler, outsourcing_handler, piece_split_handler,
    print_handler, print_task_handler,
};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::status::{
    outsourcing_order_status, outsourcing_receipt_quality_status,
    purchase_inventory::inventory_piece as piece_status,
};
use bingxi_backend::models::{
    inventory_piece, outsourcing_order, outsourcing_receipt, print_target, print_task,
    print_template, product, quality_inspection_record, warehouse,
};
use bingxi_backend::services::piece_domain_service::PIECE_TYPE_DYED;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DbBackend, EntityTrait,
    PaginatorTrait, QueryFilter, Statement, Value,
};
use serde_json::{Value as Json, json};
use std::io::Read;
use std::str::FromStr;
use std::sync::Arc;
use tokio::time::{Duration, Instant, sleep};
use tower::ServiceExt;

// ---------------------------------------------------------------------------
// 常量（夹具坐标，全部为本用例自建行，不复用迁移种子）
// ---------------------------------------------------------------------------

const WH_ID: i32 = 1;
const PRODUCT_ID: i32 = 5;
const ORDER_ID: i32 = 9;
/// 委外订单缸号（染色外发 ⇒ 收回必须带缸号；匹行缸号取**收回单**的缸号）
const ORDER_DYE_LOT: &str = "OS220ORDERLOT";
/// 带实测值收回用的缸号
const LOT_MEASURED: &str = "OS220LOTHIT";
/// 未补录收回用的缸号
const LOT_UNMEASURED: &str = "OS220LOTMISS";
/// products 标称值哨兵（与实测值刻意不同）：一旦链路回落主数据，①/② 必红
const NOMINAL_WIDTH: &str = "150.00";
const NOMINAL_GRAM: &str = "300.00";

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn now() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

fn today() -> chrono::NaiveDate {
    chrono::Utc::now().date_naive()
}

// ---------------------------------------------------------------------------
// 脚手架
// ---------------------------------------------------------------------------

fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 221,
        username: "wave220_receipt_measured".to_string(),
        role_id: Some(2),
        department_id: Some(1),
        data_scope: Some("all".to_string()),
        dept_ids: None,
        dept_member_user_ids: None,
    }
}

async fn inject_auth(
    auth: axum::extract::State<AuthContext>,
    mut request: Request<Body>,
    next: axum::middleware::Next,
) -> Response {
    request.extensions_mut().insert(auth.0);
    next.run(request).await
}

/// 被测端点：收回单 CRUD/confirm、拆匹、匹列表与追溯、成品布入库标签
fn build_app(db: &Arc<sea_orm::DatabaseConnection>, auth: AuthContext) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/production/outsourcing-receipts",
            post(outsourcing_handler::create_outsourcing_receipt),
        )
        .route(
            "/erp/production/outsourcing-receipts/{id}",
            put(outsourcing_handler::update_outsourcing_receipt),
        )
        .route(
            "/erp/production/outsourcing-receipts/{id}/confirm",
            post(outsourcing_handler::confirm_outsourcing_receipt),
        )
        .route(
            "/erp/inventory/piece-split",
            post(piece_split_handler::split_fabric_piece),
        )
        .route(
            "/erp/inventory/pieces",
            get(inventory_piece_handler::list_pieces),
        )
        .route(
            "/erp/inventory/pieces/{id}/trace",
            get(inventory_piece_handler::get_piece_trace),
        )
        .route(
            "/erp/inventory/pieces/{id}/print",
            get(print_handler::inventory_piece_label_print_docx),
        )
        .route(
            "/erp/print-tasks",
            post(print_task_handler::create_print_task),
        )
        .route(
            "/erp/print-tasks/{id}",
            get(print_task_handler::get_print_task),
        )
        // 扫码出库 / 按匹号发货：两个写端点共用同一归属判据（#95）
        .route(
            "/erp/scanner/scan-to-ship",
            post(barcode_scanner_handler::scan_to_ship_post),
        )
        .route(
            "/erp/scanner/ship-by-piece",
            post(barcode_scanner_handler::ship_by_piece_no),
        )
        .with_state(state)
        .layer(axum::middleware::from_fn_with_state(auth, inject_auth))
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Json>,
) -> (StatusCode, Vec<u8>) {
    let builder = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(b) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    (status, bytes)
}

fn json_body(bytes: &[u8]) -> Json {
    serde_json::from_slice(bytes).unwrap_or_else(|e| {
        panic!(
            "期望 JSON 信封（err={e}），body={}…",
            String::from_utf8_lossy(bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    })
}

fn docx_document_xml(bytes: &[u8]) -> String {
    let cursor = std::io::Cursor::new(bytes.to_vec());
    let mut archive = zip::ZipArchive::new(cursor).expect("标签响应应是合法 docx(zip) 容器");
    let mut xml = String::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).expect("docx zip 条目可读");
        if file.name_raw() == b"word/document.xml" {
            file.read_to_string(&mut xml)
                .expect("document.xml 应为 UTF-8");
        }
    }
    assert!(!xml.is_empty(), "docx 必须含 word/document.xml 正文");
    xml
}

/// 只取 `<w:t>` 文本跑（text run）内容拼成纯文本。
/// 反兜底断言必须建立在**文本层**上：document.xml 的排版标记本身带大量数字属性
/// （spacing/width/size），按原始 XML 做 `!contains("150")` 会误报，正值断言也会失真。
fn docx_label_text(bytes: &[u8]) -> String {
    let xml = docx_document_xml(bytes);
    let mut text = String::new();
    let mut rest: &str = &xml;
    while let Some(open) = rest.find("<w:t") {
        let after = &rest[open..];
        // 只认真正的文本跑：<w:t> 或 <w:t xml:space="...">；<w:tc>/<w:tab/> 等一律跳过
        let is_text_run = after.starts_with("<w:t>") || after.starts_with("<w:t ");
        let Some(gt) = after.find('>') else { break };
        if !is_text_run {
            rest = &after[gt + 1..];
            continue;
        }
        let inner = &after[gt + 1..];
        let Some(close) = inner.find("</w:t>") else {
            break;
        };
        text.push_str(&inner[..close]);
        rest = &inner[close + "</w:t>".len()..];
    }
    assert!(!text.is_empty(), "标签正文应至少含一个 <w:t> 文本跑");
    text
}

/// 同一真实匹的标签正反向断言：放行必须产出含匹号/缸号的 DOCX，拒绝必须是无数据的统一 403。
async fn assert_piece_label_scope(
    app: &Router,
    piece: &inventory_piece::Model,
    can_read: bool,
    case: &str,
) -> StatusCode {
    let (status, bytes) = send(
        app,
        Method::GET,
        &format!("/erp/inventory/pieces/{}/print", piece.id),
        None,
    )
    .await;
    if can_read {
        assert_eq!(
            status,
            StatusCode::OK,
            "{case}: 合法匹标签被误拒绝: {}",
            String::from_utf8_lossy(&bytes)
        );
        let text = docx_label_text(&bytes);
        assert!(
            text.contains(&piece.piece_no),
            "{case}: 标签必须包含真实匹号"
        );
        assert!(
            text.contains(&piece.dye_lot_no),
            "{case}: 标签必须包含真实缸号"
        );
    } else {
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{case}: 不可见匹不得按 ID 打印"
        );
        let error = json_body(&bytes);
        assert_eq!(error["code"], json!("FORBIDDEN"));
        assert!(
            error.get("data").is_none(),
            "{case}: 越权信封不得携带标签数据"
        );
    }
    eprintln!("[piece-print-scope] case={case} status={status} assertions=passed");
    status
}

// ---------------------------------------------------------------------------
// 种子
// ---------------------------------------------------------------------------

async fn seed_base(db: &Arc<sea_orm::DatabaseConnection>) {
    warehouse::ActiveModel {
        id: Set(WH_ID),
        warehouse_code: Set("WH-OS220".to_string()),
        name: Set("成品布仓".to_string()),
        // 染色匹入成品仓（piece_domain_service::validate_warehouse_for_piece_type 的门）
        warehouse_type: Set(Some("finished".to_string())),
        is_default: Set(false),
        is_active: Set(true),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子成品仓插入失败");

    product::ActiveModel {
        id: Set(PRODUCT_ID),
        code: Set("FAB-OS220".to_string()),
        name: Set("红色成品布".to_string()),
        unit: Set("米".to_string()),
        status: Set("active".to_string()),
        is_deleted: Set(false),
        product_type: Set("fabric".to_string()),
        // 主数据标称值哨兵： 口径禁止标签/匹行回落这里
        width: Set(Some(dec(NOMINAL_WIDTH))),
        gram_weight: Set(Some(dec(NOMINAL_GRAM))),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子产品插入失败");

    outsourcing_order::ActiveModel {
        id: Set(ORDER_ID),
        order_no: Set("OS-OS220-009".to_string()),
        order_type: Set("dyeing".to_string()),
        supplier_id: Set(1),
        dye_lot_no: Set(Some(ORDER_DYE_LOT.to_string())),
        color_no: Set(Some("OS220ORDERC".to_string())),
        issue_date: Set(today()),
        issue_quantity: Set(dec("50.00")),
        issue_unit: Set("米".to_string()),
        return_quantity: Set(Decimal::ZERO),
        loss_quantity: Set(Decimal::ZERO),
        standard_loss_rate: Set(Some(dec("0.1200"))),
        material_cost: Set(dec("1000.00")),
        processing_fee: Set(dec("200.00")),
        freight_fee: Set(dec("50.00")),
        tax_amount: Set(Decimal::ZERO),
        abnormal_loss_amount: Set(Decimal::ZERO),
        total_cost: Set(Decimal::ZERO),
        unit_cost: Set(Decimal::ZERO),
        // 收回资格门（services/outsourcing_ops/order.rs:48）：仅 issued/processing 可收回
        status: Set(outsourcing_order_status::PROCESSING.to_string()),
        is_deleted: Set(false),
        created_at: Set(now().into()),
        updated_at: Set(now().into()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子委外订单插入失败");

    // 标签打印要求 inventory_piece_label 存在「启用+默认」模板行（渲染器以模板持久化列驱动，无模板行则 404）。
    print_template::ActiveModel {
        id: Default::default(),
        template_code: Set("TPL-OS220-PIECE-LABEL".to_string()),
        template_name: Set("成品布入库标签模板".to_string()),
        module: Set("inventory".to_string()),
        doc_type: Set("inventory_piece_label".to_string()),
        is_default: Set(true),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子打印模板插入失败");
}

async fn seeded_db() -> Arc<sea_orm::DatabaseConnection> {
    let db = Arc::new(test_common::setup_test_db().await);
    seed_base(&db).await;
    db
}

/// 收回单创建体。`measured = None` ⇒ 三个键**整体缺席**（未补录形态）；
/// `Some((w, wd, g))` ⇒ 以字符串写值（Decimal 精确，不经浮点）。
fn receipt_body(
    receipt_no: &str,
    dye_lot_no: &str,
    measured: Option<(Decimal, Decimal, Decimal)>,
) -> Json {
    let mut body = json!({
        "receipt_no": receipt_no,
        "outsourcing_order_id": ORDER_ID,
        "receipt_date": "2026-10-05",
        "product_id": PRODUCT_ID,
        "color_no": "OS220C",
        "dye_lot_no": dye_lot_no,
        "warehouse_id": WH_ID,
        "return_quantity": "45.0000",
        "quality_status": outsourcing_receipt_quality_status::QUALIFIED,
        "grade": "A",
    });
    if let Some((weight, width, gram_weight)) = measured {
        body["weight"] = json!(weight.to_string());
        body["width"] = json!(width.to_string());
        body["gram_weight"] = json!(gram_weight.to_string());
    }
    body
}

/// 创建收回单（走真实 POST 端点，DTO→service→DB 全链）并返回 data（含 id）
async fn create_receipt(
    app: &Router,
    receipt_no: &str,
    dye_lot_no: &str,
    measured: Option<(Decimal, Decimal, Decimal)>,
) -> Json {
    let (status, bytes) = send(
        app,
        Method::POST,
        "/erp/production/outsourcing-receipts",
        Some(receipt_body(receipt_no, dye_lot_no, measured)),
    )
    .await;
    let v = json_body(&bytes);
    assert_eq!(
        status,
        StatusCode::OK,
        "创建收回单应成功（实测值补录不得把既有链路改红），信封: {v}"
    );
    v["data"].clone()
}

/// 确认收回单（draft → confirmed，同事务产匹）
async fn confirm_receipt(app: &Router, id: i32) -> Json {
    let (status, bytes) = send(
        app,
        Method::POST,
        &format!("/erp/production/outsourcing-receipts/{id}/confirm"),
        None,
    )
    .await;
    let v = json_body(&bytes);
    assert_eq!(status, StatusCode::OK, "确认收回单应成功，信封: {v}");
    v["data"].clone()
}

async fn piece_of_lot(
    db: &Arc<sea_orm::DatabaseConnection>,
    dye_lot_no: &str,
) -> inventory_piece::Model {
    let rows = inventory_piece::Entity::find()
        .filter(inventory_piece::Column::DyeLotNo.eq(dye_lot_no))
        .all(db.as_ref())
        .await
        .unwrap();
    assert_eq!(
        rows.len(),
        1,
        "缸号 {dye_lot_no} 下应恰好一匹（确认收回产一条，多余行说明夹具或链路串写）"
    );
    rows.into_iter().next().unwrap()
}

async fn receipt_row(db: &Arc<sea_orm::DatabaseConnection>, id: i32) -> outsourcing_receipt::Model {
    outsourcing_receipt::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("收回单 {id} 应已落库"))
}

/// PUT 收回单并回传状态码+信封（草稿态才可更新，本用例全程不 confirm）
async fn update_receipt(app: &Router, id: i32, body: Json) -> (StatusCode, Json) {
    let (status, bytes) = send(
        app,
        Method::PUT,
        &format!("/erp/production/outsourcing-receipts/{id}"),
        Some(body),
    )
    .await;
    (status, json_body(&bytes))
}

/// 拆匹母卷种子（列逐一对 models/inventory_piece.rs 核对）
struct ParentSeed {
    id: i32,
    piece_no: &'static str,
    dye_lot_no: &'static str,
    width: Option<Decimal>,
    gram_weight: Option<Decimal>,
    weight: Option<Decimal>,
    created_by: Option<i32>,
}

async fn seed_parent(db: &Arc<sea_orm::DatabaseConnection>, s: ParentSeed) {
    inventory_piece::ActiveModel {
        id: Set(s.id),
        piece_no: Set(s.piece_no.to_string()),
        piece_type: Set(PIECE_TYPE_DYED.to_string()),
        status: Set(piece_status::AVAILABLE.to_string()),
        warehouse_id: Set(WH_ID),
        product_id: Set(PRODUCT_ID),
        batch_no: Set(s.dye_lot_no.to_string()),
        color_no: Set("OS220C".to_string()),
        dye_lot_no: Set(s.dye_lot_no.to_string()),
        length: Set(dec("50.00")),
        width: Set(s.width),
        gram_weight: Set(s.gram_weight),
        weight: Set(s.weight),
        quality_status: Set(Some("合格".to_string())),
        barcode: Set(Some(s.piece_no.to_string())),
        warehouse_in_at: Set(Some(now())),
        created_by: Set(s.created_by),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子布卷 {} 插入失败: {}", s.id, e));
}

/// POST 拆匹
async fn split(app: &Router, body: Json) -> (StatusCode, Json) {
    let (status, bytes) = send(app, Method::POST, "/erp/inventory/piece-split", Some(body)).await;
    (status, json_body(&bytes))
}

// ---------------------------------------------------------------------------
// ① + ② 收回实测值逐列直落匹行（不回落主数据），且该匹能打标签
// ---------------------------------------------------------------------------

#[tokio::test]
async fn receipt_confirm_without_actor_rolls_back_receipt_order_piece_voucher_and_inspection() {
    use bingxi_backend::models::outsourcing_voucher;
    use bingxi_backend::services::outsourcing_service::OutsourcingReceiptService;

    let db = seeded_db().await;
    let operator = make_auth();
    let app = build_app(&db, operator.clone());
    let created = create_receipt(
        &app,
        "OS220-RECEIPT-NO-ACTOR",
        "OS220LOTNOACTOR",
        Some((dec("30.0"), dec("185.0"), dec("200.0"))),
    )
    .await;
    let receipt_id = created["id"].as_i64().expect("收回单必须返回 id") as i32;
    let receipt_before = receipt_row(&db, receipt_id).await;
    assert_eq!(receipt_before.created_by, Some(operator.user_id));
    let order_before = outsourcing_order::Entity::find_by_id(ORDER_ID)
        .one(db.as_ref())
        .await
        .expect("读取委外订单初始快照失败")
        .expect("委外订单种子必须存在");
    let service = OutsourcingReceiptService::new(db.clone());
    let err = service
        .confirm(receipt_id, None)
        .await
        .expect_err("缺少确认身份必须拒绝，不得回退到创建人或 0 号用户");
    eprintln!(
        "[receipt-actor] missing_actor_error={} receipt_id={receipt_id}",
        err.error_code()
    );
    assert_eq!(err.error_code(), "INTERNAL_ERROR");
    assert!(
        err.to_string().contains("缺少认证身份"),
        "必须命中身份缺失分支，实得 {err}"
    );
    assert_eq!(
        receipt_row(&db, receipt_id).await,
        receipt_before,
        "失败确认必须回滚收回单全部字段"
    );
    let order_after = outsourcing_order::Entity::find_by_id(ORDER_ID)
        .one(db.as_ref())
        .await
        .expect("失败确认后回读委外订单失败")
        .expect("委外订单不得丢失");
    assert_eq!(
        order_after, order_before,
        "失败确认必须回滚订单状态、数量与成本"
    );
    assert_eq!(
        inventory_piece::Entity::find()
            .filter(inventory_piece::Column::DyeLotNo.eq("OS220LOTNOACTOR"))
            .count(db.as_ref())
            .await
            .expect("回读产匹数量失败"),
        0,
        "失败确认不得遗留产匹"
    );
    assert_eq!(
        outsourcing_voucher::Entity::find()
            .filter(outsourcing_voucher::Column::OutsourcingOrderId.eq(ORDER_ID))
            .count(db.as_ref())
            .await
            .expect("回读委外凭证数量失败"),
        0,
        "失败确认不得遗留入库或损耗凭证"
    );
    assert_eq!(
        quality_inspection_record::Entity::find()
            .filter(quality_inspection_record::Column::RelatedType.eq("outsourcing_receipt"))
            .filter(quality_inspection_record::Column::RelatedId.eq(receipt_id))
            .count(db.as_ref())
            .await
            .expect("回读自动质检数量失败"),
        0,
        "失败确认不得遗留自动质检记录"
    );
    confirm_receipt(&app, receipt_id).await;
    assert_eq!(
        piece_of_lot(&db, "OS220LOTNOACTOR").await.created_by,
        Some(operator.user_id)
    );
    eprintln!("[receipt-actor] authenticated_retry=passed receipt_id={receipt_id}");
}

/// 列表、按 ID 追溯与按 ID 打印必须使用相同的归属范围；身份在处理器契约层注入，完整认证/RBAC 由 E2E 验证。
#[tokio::test]
async fn receipt_piece_list_trace_and_print_share_owner_and_department_scope() {
    let db = seeded_db().await;
    let owner = make_auth();
    let other_user_id = owner.user_id + 1;
    let mut creator = owner.clone();
    creator.user_id = other_user_id;
    creator.username = "receipt_scope_creator".to_string();
    let creator_app = build_app(&db, creator);
    let app = build_app(&db, owner.clone());
    eprintln!(
        "[piece-scope] create_actor={other_user_id} confirm_actor={} expected_piece_owner={}",
        owner.user_id, owner.user_id
    );
    let created = create_receipt(
        &creator_app,
        "OSR-220-SCOPE",
        LOT_MEASURED,
        Some((dec("21.5"), dec("185.0"), dec("200.0"))),
    )
    .await;
    let receipt_id = created["id"].as_i64().expect("收回单必须返回 id") as i32;
    // 创建归属必须由认证身份落库（不是手工种入的夹具）：写 NULL 会让归属判定判成"无主"。
    assert_eq!(
        receipt_row(&db, receipt_id).await.created_by,
        Some(other_user_id),
        "收回单创建归属必须取创建请求的认证身份"
    );
    confirm_receipt(&app, receipt_id).await;
    let piece = piece_of_lot(&db, LOT_MEASURED).await;
    assert_eq!(
        piece.created_by,
        Some(owner.user_id),
        "产匹归属必须取确认人，而非收回单创建人"
    );
    // 自动质检的检验人同样取确认人（确认即判定），不得回落创建人、更不得回落 0 号用户。
    let inspection = quality_inspection_record::Entity::find()
        .filter(quality_inspection_record::Column::RelatedType.eq("outsourcing_receipt"))
        .filter(quality_inspection_record::Column::RelatedId.eq(receipt_id))
        .one(db.as_ref())
        .await
        .expect("查询自动质检记录失败")
        .expect("确认收回单必须产出一条质检记录");
    assert_eq!(
        inspection.inspector_id,
        Some(owner.user_id),
        "质检检验人必须取确认人，而非收回单创建人或 0 号用户"
    );

    for (name, user_id, scope, members, can_read) in [
        ("owner-self", owner.user_id, Some("self"), None, true),
        (
            "owner-dept-no-members",
            owner.user_id,
            Some("dept"),
            None,
            true,
        ),
        (
            "department-member",
            other_user_id,
            Some("dept"),
            Some(owner.user_id.to_string()),
            true,
        ),
        ("other-self", other_user_id, Some("self"), None, false),
        (
            "other-dept-no-members",
            other_user_id,
            Some("dept"),
            None,
            false,
        ),
        (
            "other-dept-excludes-owner",
            other_user_id,
            Some("dept"),
            Some(other_user_id.to_string()),
            false,
        ),
        ("other-all", other_user_id, Some("all"), None, true),
        ("owner-unloaded-scope", owner.user_id, None, None, true),
        ("other-unloaded-scope", other_user_id, None, None, false),
    ] {
        let mut auth = owner.clone();
        auth.user_id = user_id;
        auth.username = format!("receipt_scope_{name}");
        auth.data_scope = scope.map(str::to_string);
        auth.dept_member_user_ids = members.map(Arc::new);
        let scoped_app = build_app(&db, auth);
        eprintln!(
            "[piece-scope] case={name} user_id={user_id} piece_id={} expected_read={can_read}",
            piece.id
        );

        let (list_status, list_bytes) = send(
            &scoped_app,
            Method::GET,
            &format!(
                "/erp/inventory/pieces?piece_no={}&page=1&page_size=20",
                piece.piece_no
            ),
            None,
        )
        .await;
        let list = json_body(&list_bytes);
        assert_eq!(list_status, StatusCode::OK, "{name}: 列表失败 {list}");
        let items = list["data"]["items"]
            .as_array()
            .expect("列表必须返回 items 数组");
        let expected_count = if can_read { 1 } else { 0 };
        assert_eq!(
            items.len(),
            expected_count,
            "{name}: 列表归属范围错误 {list}"
        );
        assert_eq!(
            list["data"]["total"],
            json!(expected_count),
            "{name}: total 必须与可见行同源"
        );
        if can_read {
            assert_eq!(
                items[0]["id"],
                json!(piece.id),
                "{name}: 列表必须是同一真实匹"
            );
        }

        let (trace_status, trace_bytes) = send(
            &scoped_app,
            Method::GET,
            &format!("/erp/inventory/pieces/{}/trace", piece.id),
            None,
        )
        .await;
        let trace = json_body(&trace_bytes);
        if can_read {
            assert_eq!(
                trace_status,
                StatusCode::OK,
                "{name}: 合法追溯被误拒绝 {trace}"
            );
            assert_eq!(trace["data"]["piece"]["id"], json!(piece.id));
            assert_eq!(trace["data"]["piece"]["piece_no"], json!(piece.piece_no));
            assert_eq!(trace["data"]["piece"]["created_by"], json!(owner.user_id));
        } else {
            assert_eq!(
                trace_status,
                StatusCode::FORBIDDEN,
                "{name}: 不可见匹被按 ID 绕过 {trace}"
            );
            assert_eq!(trace["code"], json!("FORBIDDEN"));
            assert!(
                trace.get("data").is_none(),
                "{name}: 越权错误信封不得携带追溯数据"
            );
        }
        let print_status = assert_piece_label_scope(&scoped_app, &piece, can_read, name).await;
        eprintln!(
            "[piece-scope] case={name} list_status={list_status} trace_status={trace_status} print_status={print_status} assertions=passed"
        );
    }
}

/// 历史无主匹只允许 all 范围读取；读链路不得根据当前会话猜测并回填归属。
#[tokio::test]
async fn ownerless_piece_is_hidden_from_restricted_scopes_without_reassigning_owner() {
    let db = seeded_db().await;
    let owner = make_auth();
    let app = build_app(&db, owner.clone());
    let created = create_receipt(
        &app,
        "OSR-220-OWNERLESS",
        LOT_MEASURED,
        Some((dec("21.5"), dec("185.0"), dec("200.0"))),
    )
    .await;
    let receipt_id = created["id"].as_i64().expect("收回单必须返回 id") as i32;
    confirm_receipt(&app, receipt_id).await;
    let piece = piece_of_lot(&db, LOT_MEASURED).await;
    assert_eq!(piece.created_by, Some(owner.user_id));

    // 仅在测试库将本轮真实产匹置为历史无主状态，不改变生产写入路径。
    let historical = inventory_piece::ActiveModel {
        id: Set(piece.id),
        created_by: Set(None),
        ..Default::default()
    }
    .update(db.as_ref())
    .await
    .expect("必须成功落库历史无主匹前置");
    assert_eq!(historical.id, piece.id);
    assert_eq!(historical.created_by, None);
    eprintln!(
        "[piece-ownerless] fixture piece_id={} created_by=null",
        piece.id
    );

    for (name, scope, can_read) in [
        ("self", Some("self"), false),
        ("dept", Some("dept"), false),
        ("unloaded", None, false),
        ("all", Some("all"), true),
    ] {
        let mut auth = owner.clone();
        auth.data_scope = scope.map(str::to_string);
        auth.dept_member_user_ids = Some(Arc::new(owner.user_id.to_string()));
        let scoped_app = build_app(&db, auth);
        eprintln!(
            "[piece-ownerless] case={name} piece_id={} expected_read={can_read}",
            piece.id
        );
        let (list_status, list_bytes) = send(
            &scoped_app,
            Method::GET,
            &format!(
                "/erp/inventory/pieces?piece_no={}&page=1&page_size=20",
                piece.piece_no
            ),
            None,
        )
        .await;
        let list = json_body(&list_bytes);
        assert_eq!(list_status, StatusCode::OK, "{name}: 列表失败 {list}");
        let items = list["data"]["items"]
            .as_array()
            .expect("列表必须返回 items");
        let expected_count = if can_read { 1 } else { 0 };
        assert_eq!(
            items.len(),
            expected_count,
            "{name}: 无主匹列表范围错误 {list}"
        );
        assert_eq!(list["data"]["total"], json!(expected_count));
        if can_read {
            assert_eq!(items[0]["id"], json!(piece.id));
        }

        let (trace_status, trace_bytes) = send(
            &scoped_app,
            Method::GET,
            &format!("/erp/inventory/pieces/{}/trace", piece.id),
            None,
        )
        .await;
        let trace = json_body(&trace_bytes);
        if can_read {
            assert_eq!(
                trace_status,
                StatusCode::OK,
                "{name}: all 范围误拒绝 {trace}"
            );
            assert_eq!(trace["data"]["piece"]["id"], json!(piece.id));
            assert_eq!(trace["data"]["piece"]["piece_no"], json!(piece.piece_no));
            assert_eq!(
                trace["data"]["piece"].get("created_by"),
                Some(&Json::Null),
                "{name}: 必须显式返回 null 归属，缺键不能冒充 null"
            );
        } else {
            assert_eq!(
                trace_status,
                StatusCode::FORBIDDEN,
                "{name}: 无主匹不得向受限范围放行 {trace}"
            );
            assert_eq!(trace["code"], json!("FORBIDDEN"));
            assert!(
                trace.get("data").is_none(),
                "{name}: 拒绝时不得泄漏追溯数据"
            );
        }
        let print_status = assert_piece_label_scope(&scoped_app, &piece, can_read, name).await;
        eprintln!(
            "[piece-ownerless] case={name} list_status={list_status} trace_status={trace_status} print_status={print_status} assertions=passed"
        );
    }
    let after_reads = inventory_piece::Entity::find_by_id(piece.id)
        .one(db.as_ref())
        .await
        .expect("必须能查询历史无主匹")
        .expect("读链路不得删除历史无主匹");
    assert_eq!(
        after_reads.created_by, None,
        "读链路不得猜测归属并写回数据库"
    );
    eprintln!(
        "[piece-ownerless] persisted piece_id={} created_by=null assertions=passed",
        piece.id
    );
}

#[tokio::test]
async fn receipt_measured_values_land_on_piece_and_enable_label() {
    let db = seeded_db().await;
    let app = build_app(&db, make_auth());

    let created = create_receipt(
        &app,
        "OSR-220-HIT",
        LOT_MEASURED,
        Some((dec("21.5"), dec("185.0"), dec("200.0"))),
    )
    .await;
    let receipt_id = created["id"].as_i64().expect("创建响应应回收回单 id") as i32;

    // 出参契约锁（前端回读口的真实形状）：收回单端点直接序列化 outsourcing_receipt::Model
    // （handlers/outsourcing_handler.rs:303-310 返回类型直书 Model，无 rename ⇒ 键=列名 snake_case）。
    // 三键必须存在且等于提交值：缺键会被前端 `?? / ||` 兜底掩盖成"已实测"，与标签 fail-closed 口径分裂。
    let created_obj = created.as_object().expect("收回单出参应是对象");
    for key in ["weight", "width", "gram_weight"] {
        assert!(
            created_obj.contains_key(key),
            "POST /outsourcing-receipts 出参必须回传 {key} 键（前端补录回读依赖），实得键集: {:?}",
            created_obj.keys().collect::<Vec<_>>()
        );
    }
    assert_eq!(json_dec(&created["weight"]), Some(dec("21.5")));
    assert_eq!(json_dec(&created["width"]), Some(dec("185.0")));
    assert_eq!(json_dec(&created["gram_weight"]), Some(dec("200.0")));

    // 收回单行：三列如实落库（值与提交值逐列相等）
    let receipt = receipt_row(&db, receipt_id).await;
    assert_eq!(
        receipt.weight,
        Some(dec("21.5")),
        "weight 必须取收回单录入实测值"
    );
    assert_eq!(
        receipt.width,
        Some(dec("185.0")),
        "width 必须取收回单录入实测值"
    );
    assert_eq!(
        receipt.gram_weight,
        Some(dec("200.0")),
        "gram_weight 必须取收回单录入实测值"
    );

    confirm_receipt(&app, receipt_id).await;

    // 匹行三列 = 收回单实测值（**不是** products 的 150/300 标称值）
    let piece = piece_of_lot(&db, LOT_MEASURED).await;
    assert_eq!(
        piece.created_by,
        Some(make_auth().user_id),
        "委外回仓产匹必须保留真实确认人的归属，不能生成对 self/dept 不可见的无主匹"
    );
    assert_eq!(piece.weight, Some(dec("21.5")));
    assert_eq!(piece.width, Some(dec("185.0")));
    assert_eq!(piece.gram_weight, Some(dec("200.0")));
    assert_eq!(piece.piece_type, PIECE_TYPE_DYED);
    assert!(
        piece.barcode.is_some(),
        "收回产匹必须带条码（=piece_no 口径）"
    );

    // 标签：这条匹现在打得出来，且印的是实测值
    let (status, bytes) = send(
        &app,
        Method::GET,
        &format!("/erp/inventory/pieces/{}/print", piece.id),
        None,
    )
    .await;
    assert!(
        status.is_success(),
        "补齐实测值的委外收回匹必须能打出标签（此前该链路三列恒 NULL ⇒ 断链），实际 {status}: {}",
        String::from_utf8_lossy(&bytes)
            .chars()
            .take(300)
            .collect::<String>()
    );
    let text = docx_label_text(&bytes);
    for expect in [
        "成品布入库标签",
        LOT_MEASURED,            // 缸号（取收回单缸号）
        "OS220C",                // 色号
        "45",                    // 米数（return_quantity）
        "21.5",                  // 实测重量
        "185",                   // 实测幅宽
        "200",                   // 实测克重
        piece.piece_no.as_str(), // 匹号 = 条码文本
        "FAB-OS220",             // 款号（JOIN products.code）
        "红色成品布",            // 品名（JOIN products.name）
    ] {
        assert!(
            text.contains(expect),
            "标签正文必须含真实值 {expect}，实得: {text}"
        );
    }
    // 反兜底：products 标称幅宽/克重绝不得出现在标签上
    assert!(
        !text.contains("150") && !text.contains("300"),
        "标签出现主数据标称值即为回落 products（违背成品布标签已锁口径），实得: {text}"
    );
}

// ---------------------------------------------------------------------------
// ③ 未补录：匹行保持 NULL（不塞 0/不兜底），标签继续逐列点名拒绝
// ---------------------------------------------------------------------------

#[tokio::test]
async fn missing_measured_values_keep_piece_null_and_label_names_three_columns() {
    let db = seeded_db().await;
    let app = build_app(&db, make_auth());

    let created = create_receipt(&app, "OSR-220-MISS", LOT_UNMEASURED, None).await;
    let receipt_id = created["id"].as_i64().unwrap() as i32;

    // 未补录形态的出参同样是"键在、值为 null"（省略键会让前端 `?? '-'` 兜底把缺值
    // 与"已实测但恰好为空"混为一谈；本仓禁止响应结构随值形态变化）
    let created_obj = created.as_object().expect("收回单出参应是对象");
    for key in ["weight", "width", "gram_weight"] {
        assert!(
            created_obj.contains_key(key),
            "未补录时 {key} 键仍须在场且值为 null，实得键集: {:?}",
            created_obj.keys().collect::<Vec<_>>()
        );
        assert!(
            created_obj[key].is_null(),
            "未补录不得被写成 0 或其它默认值，实得: {created}"
        );
    }

    let receipt = receipt_row(&db, receipt_id).await;
    assert_eq!(
        (receipt.weight, receipt.width, receipt.gram_weight),
        (None, None, None),
        "未补录必须保持 NULL：DEFAULT 0 会把无据伪装成实测值（m0075 文件头论证）"
    );

    confirm_receipt(&app, receipt_id).await;
    let piece = piece_of_lot(&db, LOT_UNMEASURED).await;
    assert_eq!(
        (piece.weight, piece.width, piece.gram_weight),
        (None, None, None),
        "匹行三列必须原样 NULL，不得由 confirm 侧兜底"
    );

    let (status, bytes) = send(
        &app,
        Method::GET,
        &format!("/erp/inventory/pieces/{}/print", piece.id),
        None,
    )
    .await;
    let v = json_body(&bytes);
    assert_eq!(status, StatusCode::BAD_REQUEST, "缺实测值须 400，信封: {v}");
    assert_eq!(
        v["code"], "VALIDATION_ERROR",
        "缺列属字段必填族 ⇒ VALIDATION_ERROR，信封: {v}"
    );
    let msg = v["message"].as_str().unwrap_or_default();
    assert_ne!(msg, "请求参数验证失败", "缺字段须外显点名，不得是脱敏常量");
    for named in ["重量(weight)", "幅宽(width)", "克重(gram_weight)"] {
        assert!(msg.contains(named), "message 应点名 {named}，实际: {msg}");
    }
    assert!(
        msg.contains(&piece.piece_no),
        "message 须带用户可见匹号，实际: {msg}"
    );
}

/// 直接渲染与任务受理都须先校验归属，越权不得借缺实测值探出匹号，拒绝不得落任务行。
#[tokio::test]
async fn piece_print_task_rejects_out_of_scope_before_measured_validation_without_persisting() {
    let db = seeded_db().await;
    let owner = make_auth();
    let app = build_app(&db, owner.clone());
    let created = create_receipt(&app, "OSR-220-PRINT-SCOPE", LOT_UNMEASURED, None).await;
    let receipt_id = created["id"].as_i64().expect("收回单必须返回 id") as i32;
    confirm_receipt(&app, receipt_id).await;
    let piece = piece_of_lot(&db, LOT_UNMEASURED).await;
    assert_eq!(piece.created_by, Some(owner.user_id));
    assert_eq!(
        (piece.weight, piece.width, piece.gram_weight),
        (None, None, None)
    );

    // 目标仅供同步受理解析：池成员没有设备登记，也不含任何设备地址或命令。
    // 本用例所有请求都须在任务落库/派发之前拒绝，不把硬件不可达当权限通过。
    let target_code = "OS220-SCOPE-POOL";
    print_target::ActiveModel {
        target_code: Set(target_code.to_string()),
        display_name: Set("权限契约隔离池".to_string()),
        kind: Set("cups".to_string()),
        is_pool: Set(true),
        pool_members: Set(json!(["OS220-NO-DEVICE"])),
        default_copies: Set(1),
        enabled: Set(true),
        created_at: Set(now().into()),
        updated_at: Set(now().into()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("同步受理解析用启用目标必须成功落库");
    let before = print_task::Entity::find()
        .count(db.as_ref())
        .await
        .expect("任务基线可读");

    for ownerless in [false, true] {
        if ownerless {
            inventory_piece::ActiveModel {
                id: Set(piece.id),
                created_by: Set(None),
                ..Default::default()
            }
            .update(db.as_ref())
            .await
            .expect("历史无主匹前置必须落库");
        }
        for (name, user_id, scope, members, visible_when_owned) in [
            ("owner-self", owner.user_id, Some("self"), None, true),
            ("owner-dept", owner.user_id, Some("dept"), None, true),
            (
                "department-member",
                owner.user_id + 1,
                Some("dept"),
                Some(owner.user_id.to_string()),
                true,
            ),
            ("other-self", owner.user_id + 1, Some("self"), None, false),
            ("other-dept", owner.user_id + 1, Some("dept"), None, false),
            ("owner-unloaded", owner.user_id, None, None, true),
            ("other-unloaded", owner.user_id + 1, None, None, false),
            ("other-all", owner.user_id + 1, Some("all"), None, true),
        ] {
            let mut auth = owner.clone();
            auth.user_id = user_id;
            auth.data_scope = scope.map(str::to_string);
            auth.dept_member_user_ids = members.map(Arc::new);
            let scoped_app = build_app(&db, auth);
            let visible = scope == Some("all") || (!ownerless && visible_when_owned);
            let expected_status = if visible {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::FORBIDDEN
            };
            let expected_code = if visible {
                "VALIDATION_ERROR"
            } else {
                "FORBIDDEN"
            };
            for (method, path, body) in [
                (
                    Method::GET,
                    format!("/erp/inventory/pieces/{}/print", piece.id),
                    None,
                ),
                (
                    Method::POST,
                    "/erp/print-tasks".to_string(),
                    Some(json!({
                        "doc_type": "inventory_piece_label",
                        "doc_id": piece.id,
                        "target_name": target_code,
                    })),
                ),
            ] {
                let (status, bytes) = send(&scoped_app, method.clone(), &path, body).await;
                let error = json_body(&bytes);
                assert_eq!(
                    status, expected_status,
                    "{name} ownerless={ownerless} {method} {path}: {error}"
                );
                assert_eq!(error["code"], json!(expected_code));
                assert!(error.get("data").is_none(), "拒绝不得携带文档/任务 data");
                let message = error["message"]
                    .as_str()
                    .expect("错误必须有 message 字符串");
                if visible {
                    for field in [
                        "重量(weight)",
                        "幅宽(width)",
                        "克重(gram_weight)",
                        piece.piece_no.as_str(),
                    ] {
                        assert!(
                            message.contains(field),
                            "合法范围须进入实测校验并点名 {field}: {message}"
                        );
                    }
                } else {
                    for secret in [
                        piece.piece_no.as_str(),
                        piece.dye_lot_no.as_str(),
                        "weight",
                        "width",
                        "gram_weight",
                    ] {
                        assert!(
                            !message.contains(secret),
                            "越权响应不得泄漏匹信息或缺列 {secret}: {message}"
                        );
                    }
                }
                assert_eq!(
                    print_task::Entity::find()
                        .count(db.as_ref())
                        .await
                        .expect("拒绝后任务表必须可读"),
                    before,
                    "拒绝不能留下 pending/failed 等任务行"
                );
                eprintln!(
                    "[piece-print-accept] case={name} ownerless={ownerless} method={method} status={status} persisted_delta=0 assertions=passed"
                );
            }

            // 同一请求者/同一目标下换成不存在的 ID，须到达取数层返回 NOT_FOUND，不能一律 403。
            let (missing_status, missing_bytes) = send(
                &scoped_app,
                Method::POST,
                "/erp/print-tasks",
                Some(json!({
                    "doc_type": "inventory_piece_label", "doc_id": -1, "target_name": target_code,
                })),
            )
            .await;
            let missing = json_body(&missing_bytes);
            assert_eq!(
                missing_status,
                StatusCode::NOT_FOUND,
                "任务入口必须可达: {missing}"
            );
            assert_eq!(missing["code"], json!("NOT_FOUND"));
            assert!(missing.get("data").is_none());
            assert_eq!(
                print_task::Entity::find()
                    .count(db.as_ref())
                    .await
                    .expect("不存在 ID 拒绝后任务表必须可读"),
                before
            );
        }
    }
    let after = inventory_piece::Entity::find_by_id(piece.id)
        .one(db.as_ref())
        .await
        .expect("匹回读必须成功")
        .expect("拒绝链路不能删除匹");
    assert_eq!(
        after.created_by, None,
        "打印取数不得给历史无主匹猜测并回填归属"
    );
    assert_eq!(
        (after.weight, after.width, after.gram_weight),
        (None, None, None),
        "拒绝不得补造实测值"
    );
}

/// 同步渲染腿必须按请求时刻的归属判定范围，不得沿用受理/缓存时的归属快照。
///
/// 覆盖点：标签取数不再经过通用预检，归属门落在单次 JOIN 行上，因此归属漂移后
/// 同步渲染必须直接读到新归属并拒绝。两次查询之间的极窄窗口由后台腿用例
/// （`print_background_job_rechecks_owner_after_acceptance` 的 AFTER INSERT 触发器）
/// 证明，本用例只证明"渲染腿执行的是当前归属"。
#[tokio::test]
async fn piece_label_render_rechecks_owner_from_joined_row() {
    let db = seeded_db().await;
    let owner = make_auth();
    let setup_app = build_app(&db, owner.clone());
    let created = create_receipt(
        &setup_app,
        "OSR-220-PRINT-SYNC",
        "OS220LOTPRINTSYNC",
        Some((dec("12.34"), dec("152.00"), dec("235.00"))),
    )
    .await;
    let receipt_id = created["id"].as_i64().expect("收回单必须返回 id") as i32;
    confirm_receipt(&setup_app, receipt_id).await;
    let piece = piece_of_lot(&db, "OS220LOTPRINTSYNC").await;
    assert_eq!(piece.created_by, Some(owner.user_id));
    assert_ne!(
        (piece.weight, piece.width, piece.gram_weight),
        (None, None, None),
        "同步渲染用例必须使用已补录实测值的匹，避免把字段校验当权限通过"
    );

    // 直接改写归属，证明渲染腿读取的是本次 JOIN 行而非受理时的归属快照。
    let shifted_owner = owner.user_id + 1300;
    let update_sql = format!(
        "UPDATE inventory_piece SET created_by = {shifted_owner} WHERE id = {}",
        piece.id
    );
    db.execute_unprepared(&update_sql)
        .await
        .expect("归属漂移 SQL 必须执行成功");
    let shifted = inventory_piece::Entity::find_by_id(piece.id)
        .one(db.as_ref())
        .await
        .expect("归属漂移后匹回读失败")
        .expect("归属漂移不能删除匹");
    assert_eq!(shifted.created_by, Some(shifted_owner));

    let mut requester = owner.clone();
    requester.data_scope = Some("self".to_string());
    let app = build_app(&db, requester);
    let (status, bytes) = send(
        &app,
        Method::GET,
        &format!("/erp/inventory/pieces/{}/print", piece.id),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "归属漂移后同步渲染必须拒绝");
    let error = json_body(&bytes);
    assert_eq!(error["code"], json!("FORBIDDEN"));
    assert_eq!(error["message"], json!("无权限"), "越权响应必须统一脱敏");
    assert!(error.get("data").is_none(), "拒绝不得携带标签文档");
    let body = String::from_utf8_lossy(&bytes);
    for secret in [
        piece.piece_no.as_str(),
        piece.dye_lot_no.as_str(),
        "weight",
        "width",
        "gram_weight",
    ] {
        assert!(
            !body.contains(secret),
            "越权响应不得泄漏匹信息或缺列 {secret}: {body}"
        );
    }
}

/// 同步校验后的归属漂移必须被后台执行腿重新拒绝。
#[tokio::test]
async fn print_background_job_rechecks_owner_after_acceptance() {
    use futures::FutureExt;
    use std::panic::AssertUnwindSafe;
    let db = seeded_db().await;
    let owner = make_auth();
    let setup_app = build_app(&db, owner.clone());
    let created = create_receipt(
        &setup_app,
        "OSR-220-PRINT-BG",
        "OS220LOTPRINTBG",
        Some((dec("12.34"), dec("152.00"), dec("235.00"))),
    )
    .await;
    let receipt_id = created["id"].as_i64().expect("收回单必须返回 id") as i32;
    confirm_receipt(&setup_app, receipt_id).await;
    let piece = piece_of_lot(&db, "OS220LOTPRINTBG").await;
    assert_eq!(piece.created_by, Some(owner.user_id));
    assert_ne!(
        (piece.weight, piece.width, piece.gram_weight),
        (None, None, None),
        "后台执行用例必须使用已补录实测值的匹，避免把字段校验当权限通过"
    );

    let isolation_key = uuid::Uuid::new_v4().simple().to_string();
    let target_code = format!("OS220-BG-SCOPE-{isolation_key}");
    let function_name = format!("piece_print_scope_{isolation_key}");
    let trigger_name = format!("{function_name}_trg");
    print_target::ActiveModel {
        target_code: Set(target_code.clone()),
        display_name: Set("后台权限契约隔离池".to_string()),
        kind: Set("cups".to_string()),
        is_pool: Set(true),
        pool_members: Set(json!(["OS220-NO-DEVICE"])),
        default_copies: Set(1),
        enabled: Set(true),
        created_at: Set(now().into()),
        updated_at: Set(now().into()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("后台执行用例目标必须成功落库");

    let shifted_owner = owner.user_id + 1200;
    let mut requester = owner.clone();
    requester.data_scope = Some("self".to_string());
    let app = build_app(&db, requester);
    let acceptance = AssertUnwindSafe(async {
        for sql in [
            format!(
                r#"CREATE FUNCTION {function_name}() RETURNS trigger AS $$
                BEGIN
                    UPDATE inventory_piece
                    SET created_by = {shifted_owner}
                    WHERE id = NEW.doc_id::int;
                    RETURN NEW;
                END;
                $$ LANGUAGE plpgsql"#
            ),
            // 唯一目标门阻止进程中止后残留的触发器命中其他用例复用的匹 ID。
            format!(
                "CREATE TRIGGER {trigger_name}
                AFTER INSERT ON print_tasks
                FOR EACH ROW WHEN (
                    NEW.doc_type = 'inventory_piece_label'
                    AND NEW.doc_id = {}
                    AND NEW.target_name = '{target_code}'
                ) EXECUTE FUNCTION {function_name}()",
                piece.id
            ),
        ] {
            db.execute_unprepared(&sql)
                .await
                .expect("创建归属漂移触发器失败");
            eprintln!("[piece-print-background] trigger={trigger_name} install_sql=passed");
        }
        tokio::time::timeout(
            Duration::from_secs(15),
            send(
                &app,
                Method::POST,
                "/erp/print-tasks",
                Some(json!({
                    "doc_type": "inventory_piece_label",
                    "doc_id": piece.id,
                    "target_name": target_code,
                })),
            ),
        )
        .await
        .expect("打印任务受理未在 15 秒内返回")
    })
    .catch_unwind()
    .await;

    let mut cleanup_errors = Vec::new();
    for sql in [
        format!("DROP TRIGGER IF EXISTS {trigger_name} ON print_tasks"),
        format!("DROP FUNCTION IF EXISTS {function_name}()"),
    ] {
        match db.execute_unprepared(&sql).await {
            Ok(_) => eprintln!("[piece-print-background] cleanup_sql={sql} status=passed"),
            Err(error) => {
                eprintln!("[piece-print-background] cleanup_sql={sql} status=failed error={error}");
                cleanup_errors.push(error.to_string());
            }
        }
    }
    let (status, bytes) = match acceptance {
        Ok(response) => response,
        Err(payload) => std::panic::resume_unwind(payload),
    };
    assert!(
        cleanup_errors.is_empty(),
        "归属漂移触发器清理失败: {cleanup_errors:?}"
    );
    let accepted = json_body(&bytes);
    assert_eq!(
        status,
        StatusCode::OK,
        "受理时归属仍在范围内，且实测值已补录，应成功受理: {accepted}"
    );
    let job_id = accepted["data"]["id"]
        .as_i64()
        .expect("受理必须返回任务 id") as i32;
    let shifted = inventory_piece::Entity::find_by_id(piece.id)
        .one(db.as_ref())
        .await
        .expect("归属漂移后匹回读失败")
        .expect("归属漂移不能删除匹");
    assert_eq!(
        shifted.created_by,
        Some(shifted_owner),
        "触发器必须让后台腿读到范围外归属"
    );

    let deadline = Instant::now() + Duration::from_secs(15);
    let final_body = loop {
        let (poll_status, poll_bytes) = send(
            &app,
            Method::GET,
            &format!("/erp/print-tasks/{job_id}"),
            None,
        )
        .await;
        assert_eq!(poll_status, StatusCode::OK, "任务详情端点必须可达");
        let body = json_body(&poll_bytes);
        let state = body["data"]["status"]
            .as_str()
            .expect("任务详情必须带 status 字符串");
        if state == "failed" || state == "succeeded" {
            break body;
        }
        assert!(
            Instant::now() < deadline,
            "后台任务未在 15 秒内到达终态，最后状态={state}"
        );
        sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(
        final_body["data"]["status"],
        json!("failed"),
        "后台腿必须因范围外归属失败，不得进入设备派发或误判成功"
    );
    let message = final_body["data"]["error_message"]
        .as_str()
        .expect("failed 任务必须写 error_message");
    assert!(
        message.contains("无权打印该单据（数据范围限制）"),
        "后台失败原因必须是归属门，而不是无设备目标/字段校验: {message}"
    );
    assert!(
        final_body["data"]
            .get("external_job_id")
            .is_some_and(|value| value.is_null()),
        "越权失败必须显式返回 external_job_id=null 且不得产生外部作业号"
    );
}

// ---------------------------------------------------------------------------
// ④ 更新口三态 + 值域门（0/负数属伪造实测值）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn receipt_update_three_state_and_measured_value_domain() {
    let db = seeded_db().await;
    let app = build_app(&db, make_auth());

    let created = create_receipt(
        &app,
        "OSR-220-UPD",
        "OS220LOTUPD",
        Some((dec("21.5"), dec("185.0"), dec("200.0"))),
    )
    .await;
    let id = created["id"].as_i64().unwrap() as i32;

    // 键全缺席 ⇒ 三列保持原值（RFC 7386 三态，"键缺席"不等于"清空"）
    let (status, v) = update_receipt(&app, id, json!({"remarks": "补录核对中"})).await;
    assert_eq!(status, StatusCode::OK, "仅改备注应成功，信封: {v}");
    let row = receipt_row(&db, id).await;
    assert_eq!(
        (row.weight, row.width, row.gram_weight),
        (Some(dec("21.5")), Some(dec("185.0")), Some(dec("200.0"))),
        "键缺席必须保持原实测值（不得被洗成 NULL 或 0）"
    );

    // 显式 null ⇒ 清空回"未补录"（DB 可空列语义），其余两列不动
    let (status, v) = update_receipt(&app, id, json!({"width": null})).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "清空可空列应成功（未补录是合法形态），信封: {v}"
    );
    let row = receipt_row(&db, id).await;
    assert_eq!(row.width, None, "显式 null 须清空为 NULL");
    assert_eq!(
        row.weight,
        Some(dec("21.5")),
        "清空 width 不得连带改动 weight"
    );
    assert_eq!(
        row.gram_weight,
        Some(dec("200.0")),
        "清空 width 不得连带改动 gram_weight"
    );

    // 0 幅宽 = 伪造实测值 ⇒ 400 点名该列，库内零变化（不得让 0 绕过标签 fail-closed）
    let (status, v) = update_receipt(&app, id, json!({"width": "0"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "0 幅宽须 400，信封: {v}");
    assert_eq!(
        v["code"], "VALIDATION_ERROR",
        "值域越界须 VALIDATION_ERROR，信封: {v}"
    );
    let msg = v["message"].as_str().unwrap_or_default();
    assert!(
        msg.contains("幅宽(width)"),
        "拒绝必须点名幅宽列，实际: {msg}"
    );
    assert_eq!(
        receipt_row(&db, id).await.width,
        None,
        "被拒的更新不得落库（零变化）"
    );

    // 负克重同样被拒并点名
    let (status, v) = update_receipt(&app, id, json!({"gram_weight": "-1"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "负克重须 400，信封: {v}");
    assert!(
        v["message"]
            .as_str()
            .unwrap_or_default()
            .contains("克重(gram_weight)"),
        "拒绝必须点名克重列，实际: {}",
        v["message"]
    );
    assert_eq!(receipt_row(&db, id).await.gram_weight, Some(dec("200.0")));

    // 有值 ⇒ 覆盖（按实补录的正向路径）
    let (status, v) =
        update_receipt(&app, id, json!({"width": "186.5", "gram_weight": "205.0"})).await;
    assert_eq!(status, StatusCode::OK, "补录覆盖应成功，信封: {v}");
    let row = receipt_row(&db, id).await;
    assert_eq!(row.width, Some(dec("186.5")));
    assert_eq!(row.gram_weight, Some(dec("205.0")));
}

// ---------------------------------------------------------------------------
// ⑤a 拆匹继承：同一卷布剪开 ⇒ 幅宽/克重物理同源；weight 仍按 cut_weight
// ---------------------------------------------------------------------------

#[tokio::test]
async fn piece_split_inherits_parent_measured_width_and_gram() {
    let db = seeded_db().await;
    let app = build_app(&db, make_auth());

    seed_parent(
        &db,
        ParentSeed {
            id: 100,
            piece_no: "OS220-P100",
            dye_lot_no: "OS220LOTSPLIT",
            width: Some(dec("185.0")),
            gram_weight: Some(dec("200.0")),
            weight: Some(dec("30.0")),
            created_by: Some(221),
        },
    )
    .await;

    let (status, v) = split(
        &app,
        json!({
            "parent_piece_id": 100,
            "cut_length": "10.0000",
            "cut_weight": "5.0000",
            "new_barcode": "OS220-CHILD-101",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "拆匹应成功，信封: {v}");

    let children = inventory_piece::Entity::find()
        .filter(inventory_piece::Column::ParentPieceId.eq(100))
        .all(db.as_ref())
        .await
        .unwrap();
    assert_eq!(children.len(), 1, "拆一刀应恰得一子卷");
    let child = &children[0];
    assert_eq!(
        child.width,
        Some(dec("185.0")),
        "子卷幅宽必须继承母卷实测值（同一卷布横向剪开不改变幅宽）"
    );
    assert_eq!(
        child.gram_weight,
        Some(dec("200.0")),
        "子卷克重必须继承母卷实测值（同布同克重）"
    );
    assert_eq!(
        child.weight,
        Some(dec("5.0")),
        "子卷重量仍是本次剪裁的 cut_weight（不得继承整卷重量）"
    );
    assert_eq!(child.length, dec("10.0"));

    // 母卷剩余重量按剪裁扣减（既有语义不得被改动），实测幅宽/克重不受拆分影响
    let parent = inventory_piece::Entity::find_by_id(100)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(parent.weight, Some(dec("25.0")));
    assert_eq!(parent.width, Some(dec("185.0")), "拆分不得改动母卷实测幅宽");

    // 继承后的子卷具备打标签依据（这就是补录链的业务目的）
    let (status, bytes) = send(
        &app,
        Method::GET,
        &format!("/erp/inventory/pieces/{}/print", child.id),
        None,
    )
    .await;
    assert!(
        status.is_success(),
        "继承到实测幅宽/克重的子卷应可打标签，实际 {status}: {}",
        String::from_utf8_lossy(&bytes)
            .chars()
            .take(300)
            .collect::<String>()
    );
    let text = docx_label_text(&bytes);
    assert!(
        text.contains("OS220-CHILD-101"),
        "标签应是被拆出的子卷自身（匹号/条码），实得: {text}"
    );
    assert!(text.contains("185"), "标签须含继承的幅宽");
    assert!(text.contains("200"), "标签须含继承的克重");
    assert!(text.contains("10"), "标签须含子卷米数（10 米）");
}

// ---------------------------------------------------------------------------
// ⑤b 母卷 NULL ⇒ 子卷 NULL（不猜值），标签仍点名且只点名缺的两列
// ---------------------------------------------------------------------------

#[tokio::test]
async fn piece_split_with_null_parent_keeps_child_null_and_label_still_refuses() {
    let db = seeded_db().await;
    let app = build_app(&db, make_auth());

    seed_parent(
        &db,
        ParentSeed {
            id: 102,
            piece_no: "OS220-P102",
            dye_lot_no: "OS220LOTSPLN",
            width: None,
            gram_weight: None,
            weight: Some(dec("30.0")),
            created_by: Some(221),
        },
    )
    .await;

    let (status, v) = split(
        &app,
        json!({
            "parent_piece_id": 102,
            "cut_length": "10.0000",
            "cut_weight": "5.0000",
            "new_barcode": "OS220-CHILD-103",
        }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "母卷缺幅宽/克重不阻止拆匹（缺值由标签环节 fail-closed 拦），信封: {v}"
    );

    let child = inventory_piece::Entity::find()
        .filter(inventory_piece::Column::ParentPieceId.eq(102))
        .one(db.as_ref())
        .await
        .unwrap()
        .expect("子卷应落库");
    assert_eq!(
        child.width, None,
        "母卷无实测幅宽时子卷必须 NULL（禁止猜值/回落主数据）"
    );
    assert_eq!(child.gram_weight, None, "母卷无实测克重时子卷必须 NULL");
    assert_eq!(child.weight, Some(dec("5.0")));

    let (status, bytes) = send(
        &app,
        Method::GET,
        &format!("/erp/inventory/pieces/{}/print", child.id),
        None,
    )
    .await;
    let v = json_body(&bytes);
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "子卷缺实测值须 400，信封: {v}"
    );
    assert_eq!(v["code"], "VALIDATION_ERROR", "信封: {v}");
    let msg = v["message"].as_str().unwrap_or_default();
    assert!(msg.contains("幅宽(width)"), "应点名幅宽，实际: {msg}");
    assert!(msg.contains("克重(gram_weight)"), "应点名克重，实际: {msg}");
    assert!(
        !msg.contains("重量(weight)"),
        "子卷重量由 cut_weight 提供，属已实测列，不得被一起点名（逐列点名精度锁），实际: {msg}"
    );
}

// ---------------------------------------------------------------------------
// ⑤c 拆匹写门：行级数据范围门先于任何扣减/建子；受限范围越权零写入
// ---------------------------------------------------------------------------

/// 拆匹入口归属门（写前）与子匹归属：
/// - 受限账号（self / dept 成员集合不含归属人）对他人母卷必须 403，且母卷长度/重量/原始值
///   与子行数完全不变（门在任何写入之前，事务回滚后零痕迹）；
/// - 本人与部门成员可拆，子匹 `created_by` 取本次操作人（与生产报工/扫码入库/收回确认
///   同口径），母卷归属不被改写；
/// - 拆出的子匹对操作人的 self 范围下游列表可见，对无关账号不可见（归属门与列表判据同源）。
#[tokio::test]
async fn piece_split_rejects_out_of_scope_parent_without_any_write_and_assigns_child_to_operator() {
    let db = seeded_db().await;
    let owner_id = 221;
    let other_id = 222;
    seed_parent(
        &db,
        ParentSeed {
            id: 120,
            piece_no: "OS220-S120",
            dye_lot_no: "OS220LOTSPLITGATE",
            width: Some(dec("185.0")),
            gram_weight: Some(dec("200.0")),
            weight: Some(dec("30.0")),
            created_by: Some(owner_id),
        },
    )
    .await;
    let parent_before = inventory_piece::Entity::find_by_id(120)
        .one(db.as_ref())
        .await
        .unwrap()
        .expect("母卷种子应已落库");

    let split_body = |barcode: String| {
        json!({
            "parent_piece_id": 120,
            "cut_length": "10.0000",
            "cut_weight": "5.0000",
            "new_barcode": barcode,
        })
    };

    for (name, user_id, scope, members) in [
        ("other-self", other_id, Some("self"), None),
        ("other-scope-unloaded", other_id, None, None),
        ("other-dept-no-members", other_id, Some("dept"), None),
        (
            "other-dept-excludes-owner",
            other_id,
            Some("dept"),
            Some(other_id.to_string()),
        ),
    ] {
        let mut auth = make_auth();
        auth.user_id = user_id;
        auth.data_scope = scope.map(str::to_string);
        auth.dept_member_user_ids = members.map(Arc::new);
        let app = build_app(&db, auth);
        let (status, v) = split(&app, split_body(format!("OS220-SPLIT-{name}"))).await;
        eprintln!("[piece-split-gate] case={name} user_id={user_id} status={status}");
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{name}: 越权拆匹必须 403，信封: {v}"
        );
        assert_eq!(v["code"], json!("FORBIDDEN"), "{name}: {v}");
        assert!(v.get("data").is_none(), "{name}: 拒绝信封不得携带母子实体");

        let parent_after = inventory_piece::Entity::find_by_id(120)
            .one(db.as_ref())
            .await
            .unwrap()
            .expect("越权拆匹不得删除母卷");
        assert_eq!(
            parent_after.length, parent_before.length,
            "{name}: 越权拆匹不得扣减母卷长度"
        );
        assert_eq!(
            parent_after.weight, parent_before.weight,
            "{name}: 越权拆匹不得扣减母卷重量"
        );
        assert_eq!(
            parent_after.original_length, None,
            "{name}: 越权拆匹不得写原始长度"
        );
        assert_eq!(
            parent_after.original_weight, None,
            "{name}: 越权拆匹不得写原始重量"
        );
        assert_eq!(
            parent_after.updated_at, parent_before.updated_at,
            "{name}: 越权拆匹不得触碰母卷更新时间"
        );
        let children = inventory_piece::Entity::find()
            .filter(inventory_piece::Column::ParentPieceId.eq(120))
            .count(db.as_ref())
            .await
            .unwrap();
        assert_eq!(children, 0, "{name}: 越权拆匹不得建子卷");
    }

    // 本人 self 与部门成员（归属人 ∈ 可见成员集合）均可拆；子匹归属取操作人
    for (name, user_id, scope, members) in [
        ("owner-self", owner_id, Some("self"), None),
        (
            "department-member",
            other_id,
            Some("dept"),
            Some(owner_id.to_string()),
        ),
    ] {
        let mut auth = make_auth();
        auth.user_id = user_id;
        auth.data_scope = scope.map(str::to_string);
        auth.dept_member_user_ids = members.map(Arc::new);
        let app = build_app(&db, auth);
        let (status, v) = split(&app, split_body(format!("OS220-SPLIT-OK-{name}"))).await;
        eprintln!("[piece-split-gate] case={name} user_id={user_id} status={status}");
        assert_eq!(status, StatusCode::OK, "{name}: 合法拆匹应成功，信封: {v}");
        assert_eq!(
            v["data"]["new_piece"]["created_by"],
            json!(user_id),
            "{name}: 子匹归属必须取本次操作人"
        );
        assert_eq!(
            v["data"]["parent_piece"]["created_by"],
            json!(owner_id),
            "{name}: 母卷归属不得被拆匹改写"
        );
    }

    let parent_after = inventory_piece::Entity::find_by_id(120)
        .one(db.as_ref())
        .await
        .unwrap()
        .expect("母卷应存在");
    assert_eq!(
        parent_after.length,
        dec("30.00"),
        "两刀各 10 米后母卷应余 30 米"
    );
    assert_eq!(
        parent_after.weight,
        Some(dec("20.0")),
        "两刀各 5 公斤后母卷应余 20 公斤"
    );
    assert_eq!(parent_after.original_length, Some(dec("50.00")));

    // 子匹归属正确后，下游列表对操作人 self 可见、对无关账号不可见
    let child_no = "OS220-SPLIT-OK-department-member";
    for (name, user_id, can_read) in [
        ("creator-self", other_id, true),
        ("unrelated-self", owner_id + 100, false),
    ] {
        let mut auth = make_auth();
        auth.user_id = user_id;
        auth.data_scope = Some("self".to_string());
        let app = build_app(&db, auth);
        let (status, bytes) = send(
            &app,
            Method::GET,
            &format!("/erp/inventory/pieces?piece_no={child_no}&page=1&page_size=20"),
            None,
        )
        .await;
        let list = json_body(&bytes);
        assert_eq!(status, StatusCode::OK, "{name}: 列表失败 {list}");
        let items = list["data"]["items"]
            .as_array()
            .expect("列表必须返回 items");
        let expected = if can_read { 1 } else { 0 };
        assert_eq!(
            items.len(),
            expected,
            "{name}: 子匹下游列表可见性与归属不一致 {list}"
        );
        eprintln!(
            "[piece-split-gate] case={name} visible={} assertions=passed",
            items.len()
        );
    }
}

/// 历史无主母卷（created_by = NULL）不得被受限范围认领：受限账号一律 403 零写入；
/// All 范围可拆，但子匹归属仍是本次操作人，母卷 NULL 归属保持原样（不擅自补归属）。
#[tokio::test]
async fn piece_split_does_not_claim_ownerless_parent_under_restricted_scope() {
    let db = seeded_db().await;
    seed_parent(
        &db,
        ParentSeed {
            id: 121,
            piece_no: "OS220-S121",
            dye_lot_no: "OS220LOTSPLITNULL",
            width: Some(dec("185.0")),
            gram_weight: Some(dec("200.0")),
            weight: Some(dec("30.0")),
            created_by: None,
        },
    )
    .await;

    let parent_before = inventory_piece::Entity::find_by_id(121)
        .one(db.as_ref())
        .await
        .expect("读取无主母卷初始快照失败")
        .expect("无主母卷种子必须存在");
    let mut restricted = make_auth();
    restricted.user_id = 222;
    restricted.data_scope = Some("self".to_string());
    let restricted_app = build_app(&db, restricted);
    let (status, v) = split(
        &restricted_app,
        json!({
            "parent_piece_id": 121,
            "cut_length": "10.0000",
            "cut_weight": "5.0000",
            "new_barcode": "OS220-SPLIT-NULL-DENIED",
        }),
    )
    .await;
    eprintln!("[piece-split-gate] case=ownerless-restricted status={status}");
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "无主母卷不得向受限范围放行，信封: {v}"
    );
    assert_eq!(v["code"], json!("FORBIDDEN"));
    assert!(v.get("data").is_none(), "拒绝信封不得携带母子实体");
    let parent_after_denial = inventory_piece::Entity::find_by_id(121)
        .one(db.as_ref())
        .await
        .expect("拒绝后回读无主母卷失败")
        .expect("拒绝后无主母卷必须存在");
    assert_eq!(
        parent_after_denial, parent_before,
        "拒绝不得改写母卷任一字段"
    );
    assert_eq!(
        inventory_piece::Entity::find()
            .filter(inventory_piece::Column::ParentPieceId.eq(121))
            .count(db.as_ref())
            .await
            .unwrap(),
        0,
        "拒绝后不得建子卷"
    );

    let operator = make_auth();
    let app = build_app(&db, operator.clone());
    let (status, v) = split(
        &app,
        json!({
            "parent_piece_id": 121,
            "cut_length": "10.0000",
            "cut_weight": "5.0000",
            "new_barcode": "OS220-SPLIT-NULL-ALLOWED",
        }),
    )
    .await;
    eprintln!("[piece-split-gate] case=ownerless-all status={status}");
    assert_eq!(status, StatusCode::OK, "All 范围可拆，信封: {v}");
    assert_eq!(
        v["data"]["new_piece"]["created_by"],
        json!(operator.user_id),
        "子匹归属必须取本次操作人，不得沿用母卷 NULL"
    );
    let parent = inventory_piece::Entity::find_by_id(121)
        .one(db.as_ref())
        .await
        .unwrap()
        .expect("母卷应存在");
    assert_eq!(
        parent.created_by, None,
        "拆匹不得擅自给历史无主母卷补写归属"
    );
}

// ---------------------------------------------------------------------------
// ⑥ 回读闭环：PieceResponse 回传三列 + barcode（三实测列缺值如实回 null；barcode 非缺值
//    考察对象，按生产口径恒为 piece_no 派生值，见用例内族F 注记）
// ---------------------------------------------------------------------------

/// Decimal 出参按本仓口径序列化为字符串，按串解码后数值比较（不做 .toFixed 造数）
fn json_dec(v: &Json) -> Option<Decimal> {
    match v.as_str() {
        Some(s) => {
            Some(Decimal::from_str(s).unwrap_or_else(|e| panic!("Decimal 串 {s} 解码失败: {e}")))
        }
        None => {
            assert!(v.is_null(), "数量列只可能是 Decimal 串或 null，实得 {v}");
            None
        }
    }
}

#[tokio::test]
async fn pieces_list_returns_measured_columns_and_barcode() {
    let db = seeded_db().await;
    let app = build_app(&db, make_auth());

    // 一条三值齐全、一条缺幅宽/克重（同一查询同时锁"有值回传"与"NULL 如实回 null"）
    seed_parent(
        &db,
        ParentSeed {
            id: 110,
            piece_no: "OS220-L110",
            dye_lot_no: "OS220LOTLIST",
            width: Some(dec("185.0")),
            gram_weight: Some(dec("200.0")),
            weight: Some(dec("21.5")),
            created_by: Some(221),
        },
    )
    .await;
    seed_parent(
        &db,
        ParentSeed {
            id: 111,
            piece_no: "OS220-L111",
            dye_lot_no: "OS220LOTLIST",
            width: None,
            gram_weight: None,
            weight: None,
            created_by: Some(221),
        },
    )
    .await;

    let (status, bytes) = send(
        &app,
        Method::GET,
        "/erp/inventory/pieces?page=1&page_size=50&dye_lot_no=OS220LOTLIST",
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "匹列表应 200，body={}",
        String::from_utf8_lossy(&bytes)
    );
    let v = json_body(&bytes);
    let items = v["data"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("分页列表唯一读法是 data.items，信封: {v}"));
    assert_eq!(items.len(), 2, "两条种子都应在结果内");

    let hit = items
        .iter()
        .find(|i| i["id"] == json!(110))
        .expect("id=110 行应存在");
    let obj = hit.as_object().expect("条目应是对象");
    for key in ["weight", "width", "gram_weight", "barcode"] {
        assert!(
            obj.contains_key(key),
            "PieceResponse 必须回传 {key} 键（读键与后端输出同为 snake_case 且同源），实得键集: {:?}",
            obj.keys().collect::<Vec<_>>()
        );
    }
    assert_eq!(json_dec(&hit["weight"]), Some(dec("21.5")));
    assert_eq!(json_dec(&hit["width"]), Some(dec("185.0")));
    assert_eq!(json_dec(&hit["gram_weight"]), Some(dec("200.0")));
    assert_eq!(hit["barcode"], json!("OS220-L110"));

    let miss = items
        .iter()
        .find(|i| i["id"] == json!(111))
        .expect("id=111 行应存在");
    let miss_obj = miss.as_object().expect("条目应是对象");
    // 缺值考察对象仅为三实测列（本例种子有意缺 width/gram_weight/weight）；
    // barcode **不在**本清单：生产全部产匹路径都按"由 piece_no 派生"落库
    // （piece_domain_service.rs:186/:657、fabric_inspection_service.rs:688、
    // piece_split_handler.rs:229），本文件 seed_parent:428 同口径写入 ⇒ 它恒非 null，
    // 旧断言循环把它列进"缺值必须回 null"是测试自身矛盾（CI 族F 实得
    // barcode="OS220-L111" 判红）。双向覆盖：这里改钉"键存在 + 等于生产派生值"。
    for key in ["weight", "width", "gram_weight"] {
        assert!(
            miss_obj.contains_key(key),
            "缺值行的 {key} 键必须仍存在且值为 null（省略键会让前端 ?? 兜底掩盖缺值），实得: {miss}"
        );
        assert!(
            miss_obj[key].is_null(),
            "缺值列必须如实回 null，实得 {miss}"
        );
    }
    assert!(
        miss_obj.contains_key("barcode"),
        "缺值行的 barcode 键必须仍存在（省略键同样会被前端 ?? 兜底掩盖），实得键集: {:?}",
        miss_obj.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        miss["barcode"],
        json!("OS220-L111"),
        "barcode 必须等于生产口径派生值（= 该匹 piece_no），不是随便非空；实得 {miss}"
    );
}

// ---------------------------------------------------------------------------
// ⑦ 活库结构锁 + 约束活性锁（m0075 不是"写在迁移文本里"就算生效）
// ---------------------------------------------------------------------------

/// 结构锁用的收回单裸行（除 receipt_no/width 外全部固定；绕开服务口直插真库）
fn bare_receipt(receipt_no: &str, width: Option<Decimal>) -> outsourcing_receipt::ActiveModel {
    outsourcing_receipt::ActiveModel {
        receipt_no: Set(receipt_no.to_string()),
        outsourcing_order_id: Set(ORDER_ID),
        receipt_date: Set(today()),
        product_id: Set(PRODUCT_ID),
        return_quantity: Set(dec("10.00")),
        loss_quantity: Set(Decimal::ZERO),
        is_loss_normal: Set(true),
        unit_cost: Set(Decimal::ZERO),
        total_cost: Set(Decimal::ZERO),
        abnormal_loss_amount: Set(Decimal::ZERO),
        status: Set("draft".to_string()),
        is_deleted: Set(false),
        width: Set(width),
        weight: Set(None),
        gram_weight: Set(None),
        created_at: Set(now().into()),
        updated_at: Set(now().into()),
        ..Default::default()
    }
}

#[tokio::test]
async fn m0075_column_shape_and_positive_check_are_live() {
    let db = test_common::setup_test_db().await;

    // 结构：三列存在、numeric、可空、**无默认值**（默认值即伪造实测值）
    for column in ["weight", "width", "gram_weight"] {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT data_type, is_nullable, COALESCE(column_default, '<null>') \
                   FROM information_schema.columns \
                  WHERE table_schema = 'public' \
                    AND table_name = 'outsourcing_receipt' \
                    AND column_name = $1"
                    .to_string(),
                vec![Value::String(Some(column.to_string()))],
            ))
            .await
            .unwrap_or_else(|e| panic!("查询 outsourcing_receipt.{column} 结构失败: {e}"));
        assert_eq!(
            rows.len(),
            1,
            "outsourcing_receipt.{column} 应恰好 1 列（0=迁移未生效，>1=schema 泄漏）"
        );
        let data_type: String = rows[0]
            .try_get_by_index(0)
            .unwrap_or_else(|e| panic!("{column} data_type 解码失败: {e}"));
        let is_nullable: String = rows[0]
            .try_get_by_index(1)
            .unwrap_or_else(|e| panic!("{column} is_nullable 解码失败: {e}"));
        let column_default: String = rows[0]
            .try_get_by_index(2)
            .unwrap_or_else(|e| panic!("{column} column_default 解码失败: {e}"));
        assert_eq!(
            data_type, "numeric",
            "{column} 应为 numeric（DECIMAL(18,4)，与 inventory_piece 同型以保证透传无损）"
        );
        assert_eq!(is_nullable, "YES", "{column} 必须可空（NULL=未补录）");
        assert_eq!(
            column_default, "<null>",
            "{column} 不得带 DEFAULT：默认 0 会把无据伪装成实测值并绕过标签 fail-closed"
        );
    }

    // 三条逐列正值 CHECK 必须真实存在（按列命名 ⇒ 23514 可归因到列）
    let chk_rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT conname FROM pg_constraint \
              WHERE conrelid = 'public.outsourcing_receipt'::regclass AND contype = 'c' \
                AND conname LIKE 'chk_outsourcing_receipt_%_positive' ORDER BY conname"
                .to_string(),
        ))
        .await
        .unwrap_or_else(|e| panic!("查询 outsourcing_receipt CHECK 失败: {e}"));
    let mut live: Vec<String> = Vec::new();
    for r in &chk_rows {
        live.push(
            r.try_get_by_index::<String>(0)
                .unwrap_or_else(|e| panic!("conname 解码失败: {e}")),
        );
    }
    for want in [
        "chk_outsourcing_receipt_gram_weight_positive",
        "chk_outsourcing_receipt_weight_positive",
        "chk_outsourcing_receipt_width_positive",
    ] {
        assert!(
            live.contains(&want.to_string()),
            "缺少 CHECK {want}，实得 {live:?}"
        );
    }

    // 活性：真库直写 0 幅宽必须被数据库拒绝（并发/旁路写入的兜底，不是装饰）
    let err = bare_receipt("OSR-220-CHECK-ZERO", Some(Decimal::ZERO))
        .insert(&db)
        .await
        .expect_err("0 幅宽不得落库（m0075 正值 CHECK 必须真实生效）");
    let msg = err.to_string();
    assert!(
        msg.contains("chk_outsourcing_receipt_width_positive") || msg.contains("23514"),
        "拒绝原因必须是该列 CHECK 违例（chk_outsourcing_receipt_width_positive / 23514），实际: {msg}"
    );

    // 对照：三列 NULL（未补录）必须是合法形态
    let null_row = bare_receipt("OSR-220-CHECK-NULL", None)
        .insert(&db)
        .await
        .unwrap_or_else(|e| {
            panic!("三列 NULL 的收回单必须可落库（本批口径=可空但如实透传），实际: {e}")
        });
    assert_eq!(null_row.width, None);
    assert_eq!(null_row.weight, None);
    assert_eq!(null_row.gram_weight, None);

    let leftovers = outsourcing_receipt::Entity::find()
        .filter(outsourcing_receipt::Column::ReceiptNo.eq("OSR-220-CHECK-ZERO"))
        .all(&db)
        .await
        .unwrap();
    assert!(
        leftovers.is_empty(),
        "被 CHECK 拒掉的写入应零落库（不得留下半行）"
    );
}

// ---------------------------------------------------------------------------
// ⑧ 扫码出库 / 按匹发货的归属门（#95）：两个写端点都必须按行级归属判据拦截，
//    受限范围不得把他人或无主布卷置为 SHIPPED，拒绝时库内零变化；All 范围可正常发货。
// ---------------------------------------------------------------------------

async fn scan_to_ship(app: &Router, barcode: &str, order_id: i32) -> (StatusCode, Json) {
    let (status, bytes) = send(
        app,
        Method::POST,
        "/erp/scanner/scan-to-ship",
        Some(json!({ "barcode": barcode, "order_id": order_id })),
    )
    .await;
    (status, json_body(&bytes))
}

async fn ship_by_piece(app: &Router, piece_no: &str, order_id: i32) -> (StatusCode, Json) {
    let (status, bytes) = send(
        app,
        Method::POST,
        "/erp/scanner/ship-by-piece",
        Some(json!({
            "piece_no": piece_no,
            "_order_id": order_id,
        })),
    )
    .await;
    (status, json_body(&bytes))
}

async fn piece_status_of(db: &Arc<sea_orm::DatabaseConnection>, id: i32) -> inventory_piece::Model {
    inventory_piece::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .expect("回读布卷失败")
        .expect("布卷必须存在")
}

#[tokio::test]
async fn scanner_ship_endpoints_reject_out_of_scope_pieces_and_allow_in_scope() {
    let db = seeded_db().await;
    for (id, piece_no, owner) in [
        (131, "OS220-SCAN-OWN", Some(221)),
        (132, "OS220-SCAN-OTHER", Some(999)),
        (133, "OS220-SCAN-NULL", None),
        (134, "OS220-SCAN-SELF", Some(221)),
        (135, "OS220-PIECE-SELF", Some(221)),
    ] {
        seed_parent(
            &db,
            ParentSeed {
                id,
                piece_no,
                dye_lot_no: "OS220LOTSCAN",
                width: Some(dec("185.0")),
                gram_weight: Some(dec("200.0")),
                weight: Some(dec("20.0")),
                created_by: owner,
            },
        )
        .await;
    }

    // 受限范围（self，user 222）对三个端点入口都必须拒绝且零写入
    let mut restricted = make_auth();
    restricted.user_id = 222;
    restricted.data_scope = Some("self".to_string());
    let restricted_app = build_app(&db, restricted);

    for (piece_id, piece_no, barcode) in [
        (131, "OS220-SCAN-OWN", "OS220-SCAN-OWN"),
        (132, "OS220-SCAN-OTHER", "OS220-SCAN-OTHER"),
        (133, "OS220-SCAN-NULL", "OS220-SCAN-NULL"),
    ] {
        let before = piece_status_of(&db, piece_id).await;

        let (status, v) = scan_to_ship(&restricted_app, barcode, ORDER_ID).await;
        eprintln!("[scanner-gate] case=scan-to-ship piece={piece_no} status={status}");
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "扫码出库越权必须 403，信封: {v}"
        );
        assert_eq!(v["code"], json!("FORBIDDEN"));
        assert_eq!(
            piece_status_of(&db, piece_id).await,
            before,
            "扫码出库被拒后布卷任一字段不得变化（{piece_no}）"
        );

        let (status, v) = ship_by_piece(&restricted_app, piece_no, ORDER_ID).await;
        eprintln!("[scanner-gate] case=ship-by-piece piece={piece_no} status={status}");
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "按匹发货越权必须 403，信封: {v}"
        );
        assert_eq!(v["code"], json!("FORBIDDEN"));
        assert_eq!(
            piece_status_of(&db, piece_id).await,
            before,
            "按匹发货被拒后布卷任一字段不得变化（{piece_no}）"
        );
    }

    let mut owner_auth = make_auth();
    owner_auth.data_scope = Some("self".to_string());
    let owner_app = build_app(&db, owner_auth);
    for (id, piece_no, by_barcode) in [
        (134, "OS220-SCAN-SELF", true),
        (135, "OS220-PIECE-SELF", false),
    ] {
        let before = piece_status_of(&db, id).await;
        assert_eq!(before.created_by, Some(221));
        assert_eq!(before.status, piece_status::AVAILABLE);
        let (status, body) = if by_barcode {
            scan_to_ship(&owner_app, piece_no, ORDER_ID).await
        } else {
            ship_by_piece(&owner_app, piece_no, ORDER_ID).await
        };
        eprintln!("[scanner-gate] case=self-owned piece={piece_no} status={status}");
        assert_eq!(status, StatusCode::OK, "SELF 本人布卷应可发货：{body}");
        assert_eq!(body["data"]["piece_no"], json!(piece_no));
        let after = piece_status_of(&db, id).await;
        let mut expected = before;
        expected.status = piece_status::SHIPPED.to_string();
        expected.updated_at = after.updated_at;
        assert_eq!(after, expected, "SELF 发货只能改变状态和更新时间");
    }

    let operator_app = build_app(&db, make_auth());
    let (status, v) = scan_to_ship(&operator_app, "OS220-SCAN-OWN", ORDER_ID).await;
    eprintln!("[scanner-gate] case=scan-to-ship-allowed status={status}");
    assert_eq!(status, StatusCode::OK, "All 范围扫码出库应成功，信封: {v}");
    assert_eq!(
        piece_status_of(&db, 131).await.status,
        piece_status::SHIPPED.to_string(),
        "扫码出库成功后布卷状态必须落 SHIPPED"
    );

    let (status, v) = ship_by_piece(&operator_app, "OS220-SCAN-OTHER", ORDER_ID).await;
    eprintln!("[scanner-gate] case=ship-by-piece-allowed status={status}");
    assert_eq!(status, StatusCode::OK, "All 范围按匹发货应成功，信封: {v}");
    assert_eq!(
        piece_status_of(&db, 132).await.status,
        piece_status::SHIPPED.to_string(),
        "按匹发货成功后布卷状态必须落 SHIPPED"
    );

    // 已发货再扫必须被状态门拦下（归属门在前，状态门仍生效）
    let (status, v) = scan_to_ship(&operator_app, "OS220-SCAN-OWN", ORDER_ID).await;
    eprintln!("[scanner-gate] case=scan-to-ship-twice status={status}");
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "重复扫码出库必须 400，信封: {v}"
    );

    // 不存在的条码仍是 404，不能被归属门改写成 403（错误语义不可串）
    let (status, v) = scan_to_ship(&operator_app, "OS220-SCAN-MISSING", ORDER_ID).await;
    eprintln!("[scanner-gate] case=scan-to-ship-missing status={status}");
    assert_eq!(status, StatusCode::NOT_FOUND, "未知条码必须 404，信封: {v}");
}
