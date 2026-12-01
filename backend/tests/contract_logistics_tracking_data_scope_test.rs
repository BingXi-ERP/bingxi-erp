//! 物流运单行级数据范围（SELF/DEPT/ALL）真库 HTTP 契约锁
//!
//! 锁定四个物流跟踪端点（路径段与 backend/src/routes/logistics_tracking.rs 逐字一致，
//! 生产前缀 `/api/v1/erp`）：
//! POST /logistics-tracking/waybills/{id}/link-purchase-order
//! POST /logistics-tracking/waybills/{id}/tracking-events
//! GET  /logistics-tracking/waybills/{id}/tracking-events
//! POST /logistics-tracking/waybills/{id}/calculate-freight
//! GET  /logistics-tracking/waybills/{id}/print（打印腿，归属门同源复用）
//!
//! 根因（修复前）：四个 handler 只接收 `_auth` 而完全不用，服务层也不做任何归属判定，
//! 任何持有路由权限的用户都能读/写任意运单的轨迹、回写他人运单运费，并把任意运单
//! 改指他人采购单（跨账号挂账）。
//!
//! 归属语义：logistics_waybills 无 created_by/department_id 列，归属由其多态父单
//! （order_type → sales_order / purchase_order）的 created_by 推导，判据复用
//! `check_resource_owner_by_member_scope`（All 放行；Dept 为本人或归属人 ∈ 可见部门
//! 成员集合；Self 仅本人）。归属未知（父单不存在/类型未知/父单 created_by 为 NULL）
//! 一律拒绝，不放宽成无主可读写。
//!
//! 钉死行为：
//! ① SELF 用户对他人运单的四个动作全部 403 FORBIDDEN，且被拒后运单行与轨迹行逐字段不变；
//! ② 本人运单四动作 200，轨迹落库、freight_fee 按三通道取大值回写；
//! ③ link-purchase-order 双端校验：运单归本人但目标采购单归他人 → 403，order_id 不变；
//!    目标采购单归本人 → 200 且 order_id/order_type 真实落库；
//! ④ DEPT 用户（成员集合含双方）能看到同部门他人运单（正向对照，防"全部拒绝"假绿）；
//! ⑤ ALL 用户跨 owner 可读；不存在的运单仍 404 NOT_FOUND（拒绝不是 blanket 403）。
//!
//! 夹具：真 PostgreSQL（test_common::setup_test_db），每次 TRUNCATE 业务表并 RESTART
//! IDENTITY；suppliers 为 sealed 参照表不清空，故按 first_supplier_id 取既有行。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::{logistics_handler, logistics_tracking_handler, print_handler};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::status::common as common_status;
use bingxi_backend::models::status::print::print_template_status;
use bingxi_backend::models::{
    ar_invoice, customer, logistics_tracking_event, logistics_waybill, print_template,
    purchase_order, sales_order, supplier, user, warehouse,
};
use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter,
};
use serde_json::{Value as Json, json};
use std::str::FromStr;
use std::sync::Arc;
use tower::ServiceExt;

const OWNER_A: i32 = 9001;
const OWNER_B: i32 = 9002;
const DEPT_ID: i32 = 1;
const CUSTOMER_ID: i32 = 9100;
const WAREHOUSE_ID: i32 = 9200;
const SO_A: i32 = 9301;
const SO_B: i32 = 9302;
const PO_A: i32 = 9401;
const PO_B: i32 = 9402;
const WB_A: i32 = 9501;
const WB_B: i32 = 9502;

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap_or_else(|e| panic!("十进制字面量非法 {s}: {e}"))
}

fn auth_for(user_id: i32, scope: Option<&str>, members: Option<&str>) -> AuthContext {
    AuthContext {
        user_id,
        username: format!("logistics_owner_{user_id}"),
        role_id: Some(2),
        department_id: Some(DEPT_ID),
        data_scope: scope.map(str::to_string),
        dept_ids: None,
        dept_member_user_ids: members.map(|s| Arc::new(s.to_string())),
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

fn build_app(db: &Arc<sea_orm::DatabaseConnection>, auth: AuthContext) -> Router {
    app_without_auth(db).layer(axum::middleware::from_fn_with_state(auth, inject_auth))
}

fn app_without_auth(db: &Arc<sea_orm::DatabaseConnection>) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/inventory/logistics",
            get(logistics_handler::list_waybills).post(logistics_handler::create_waybill),
        )
        .route(
            "/erp/inventory/logistics/{id}",
            get(logistics_handler::get_waybill)
                .put(logistics_handler::update_waybill)
                .delete(logistics_handler::delete_waybill),
        )
        .route(
            "/erp/inventory/logistics/{id}/sign",
            post(logistics_handler::sign_waybill),
        )
        .route(
            "/erp/logistics-tracking/waybills/{waybill_id}/link-purchase-order",
            post(logistics_tracking_handler::link_purchase_order),
        )
        .route(
            "/erp/logistics-tracking/waybills/{waybill_id}/tracking-events",
            post(logistics_tracking_handler::record_tracking_event),
        )
        .route(
            "/erp/logistics-tracking/waybills/{waybill_id}/tracking-events",
            get(logistics_tracking_handler::list_tracking_events),
        )
        .route(
            "/erp/logistics-tracking/waybills/{waybill_id}/calculate-freight",
            post(logistics_tracking_handler::calculate_freight),
        )
        .route(
            "/erp/logistics-tracking/waybills/{waybill_id}/print",
            get(print_handler::logistics_waybill_print_docx),
        )
        .with_state(state)
}

async fn send(app: &Router, method: Method, uri: &str, body: Option<Json>) -> (StatusCode, Json) {
    println!("[logistics-scope] request {method} {uri} body={body:?}");
    let builder = Request::builder().method(method.clone()).uri(uri);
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
    let parsed = serde_json::from_slice::<Json>(&bytes).unwrap_or_else(|e| {
        panic!(
            "{method} {uri}: 期望 JSON 信封（err={e}），body={}…",
            String::from_utf8_lossy(&bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    });
    println!("[logistics-scope] response {method} {uri} status={status} body={parsed}");
    (status, parsed)
}

fn assert_forbidden(status: StatusCode, v: &Json, label: &str) {
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "{label}: 期望 403，实得 {status}"
    );
    assert_eq!(v["code"], "FORBIDDEN", "{label}: 403 必须归因数据范围门");
    assert!(
        v.get("data").is_none(),
        "{label}: 拒绝信封不得回显实体数据，实得 {}",
        &v["data"]
    );
}

async fn event_count(db: &sea_orm::DatabaseConnection, waybill_id: i32) -> u64 {
    logistics_tracking_event::Entity::find()
        .filter(logistics_tracking_event::Column::WaybillId.eq(waybill_id))
        .count(db)
        .await
        .unwrap()
}

async fn waybill_row(db: &sea_orm::DatabaseConnection, id: i32) -> logistics_waybill::Model {
    logistics_waybill::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap()
        .expect("运单必须存在")
}

async fn first_supplier_id(db: &sea_orm::DatabaseConnection) -> i32 {
    supplier::Entity::find()
        .one(db)
        .await
        .unwrap()
        .expect("suppliers 为 sealed 参照表，迁移必须播种至少一行")
        .id
}

async fn seed(db: &sea_orm::DatabaseConnection) {
    let supplier_id = first_supplier_id(db).await;

    for uid in [OWNER_A, OWNER_B] {
        user::ActiveModel {
            id: Set(uid),
            username: Set(format!("logistics_owner_{uid}")),
            password_hash: Set("test-only-not-a-real-hash".to_string()),
            is_active: Set(true),
            is_totp_enabled: Set(false),
            department_id: Set(Some(DEPT_ID)),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    customer::ActiveModel {
        id: Set(CUSTOMER_ID),
        customer_code: Set("LOG-CUS-0001".to_string()),
        customer_name: Set("物流范围锁客户".to_string()),
        credit_limit: Set(Decimal::ZERO),
        payment_terms: Set(30),
        status: Set("active".to_string()),
        customer_type: Set("retail".to_string()),
        owner_id: Set(OWNER_A),
        created_at: Set(Utc::now()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    warehouse::ActiveModel {
        id: Set(WAREHOUSE_ID),
        warehouse_code: Set("LOG-WH-0001".to_string()),
        name: Set("物流范围锁仓".to_string()),
        is_default: Set(false),
        is_active: Set(true),
        created_at: Set(Utc::now()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    // 两张销售订单分属两个 owner：SO_A→A，SO_B→B
    for (so_id, owner) in [(SO_A, OWNER_A), (SO_B, OWNER_B)] {
        sales_order::ActiveModel {
            id: Set(so_id),
            order_no: Set(format!("SO-LOG-{so_id}")),
            customer_id: Set(CUSTOMER_ID),
            order_date: Set(Utc::now()),
            status: Set("approved".to_string()),
            subtotal: Set(Decimal::ZERO),
            tax_amount: Set(Decimal::ZERO),
            discount_amount: Set(Decimal::ZERO),
            shipping_cost: Set(Decimal::ZERO),
            total_amount: Set(Decimal::ZERO),
            paid_amount: Set(Decimal::ZERO),
            balance_amount: Set(Decimal::ZERO),
            created_by: Set(Some(owner)),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    // 两张采购订单分属两个 owner：PO_A→A，PO_B→B
    for (po_id, owner) in [(PO_A, OWNER_A), (PO_B, OWNER_B)] {
        purchase_order::ActiveModel {
            id: Set(po_id),
            order_no: Set(format!("PO-LOG-{po_id}")),
            supplier_id: Set(supplier_id),
            order_date: Set(Utc::now().date_naive()),
            warehouse_id: Set(WAREHOUSE_ID),
            department_id: Set(DEPT_ID),
            purchaser_id: Set(owner),
            currency: Set("CNY".to_string()),
            exchange_rate: Set(Decimal::ONE),
            total_amount: Set(Decimal::ZERO),
            total_amount_foreign: Set(Decimal::ZERO),
            total_quantity: Set(Decimal::ZERO),
            total_quantity_alt: Set(Decimal::ZERO),
            order_status: Set("DRAFT".to_string()),
            created_by: Set(owner),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    // 两张运单分别挂在两张销售订单上（order_type=sales_order），归属由此推导
    for (wb_id, so_id, tracking_no) in [(WB_A, SO_A, "WB-LOG-0001"), (WB_B, SO_B, "WB-LOG-0002")] {
        logistics_waybill::ActiveModel {
            id: Set(wb_id),
            order_id: Set(so_id),
            order_type: Set(Some("sales_order".to_string())),
            logistics_company: Set("顺达物流".to_string()),
            tracking_number: Set(tracking_no.to_string()),
            freight_fee: Set(Some(Decimal::ZERO)),
            total_weight: Set(Some(dec("10"))),
            total_volume: Set(Some(dec("20"))),
            distance_km: Set(Some(dec("30000"))),
            freight_rate: Set(Some(dec("2"))),
            status: Set(Some("IN_TRANSIT".to_string())),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    for (wb_id, desc) in [(WB_A, "A 的轨迹"), (WB_B, "B 的轨迹")] {
        logistics_tracking_event::ActiveModel {
            waybill_id: Set(wb_id),
            event_time: Set(Utc::now()),
            location: Set(Some("苏州转运中心".to_string())),
            description: Set(desc.to_string()),
            event_type: Set("in_transit".to_string()),
            data_source: Set("manual".to_string()),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }
}

fn events_path(wb: i32) -> String {
    format!("/erp/logistics-tracking/waybills/{wb}/tracking-events")
}

fn freight_path(wb: i32) -> String {
    format!("/erp/logistics-tracking/waybills/{wb}/calculate-freight")
}

fn link_path(wb: i32) -> String {
    format!("/erp/logistics-tracking/waybills/{wb}/link-purchase-order")
}

fn event_body(desc: &str) -> Json {
    json!({
        "event_time": "2026-03-05T08:00:00Z",
        "location": "上海转运中心",
        "description": desc,
        "event_type": "in_transit",
    })
}

// ---------------------------------------------------------------------------
// ① SELF：他人运单四动作全 403，且被拒后数据逐字段不变
// ---------------------------------------------------------------------------
#[tokio::test]
async fn self_user_cannot_touch_foreign_waybill_and_data_unchanged() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let before = waybill_row(&db, WB_B).await;
    let before_events = event_count(&db, WB_B).await;

    let (s, v) = send(&app, Method::GET, &events_path(WB_B), None).await;
    assert_forbidden(s, &v, "SELF 读他人轨迹");

    let (s, v) = send(
        &app,
        Method::POST,
        &events_path(WB_B),
        Some(event_body("越权")),
    )
    .await;
    assert_forbidden(s, &v, "SELF 写他人轨迹");

    let (s, v) = send(&app, Method::POST, &freight_path(WB_B), None).await;
    assert_forbidden(s, &v, "SELF 算他人运费");

    let (s, v) = send(
        &app,
        Method::POST,
        &link_path(WB_B),
        Some(json!({ "po_id": PO_B })),
    )
    .await;
    assert_forbidden(s, &v, "SELF 关联他人运单");

    let after = waybill_row(&db, WB_B).await;
    assert_eq!(after, before, "被拒后他人运单行必须逐字段不变");
    assert_eq!(
        event_count(&db, WB_B).await,
        before_events,
        "被拒的写轨迹不得新增事件行"
    );
    assert_eq!(
        after.freight_fee,
        Some(Decimal::ZERO),
        "被拒的运费腿不得回写 freight_fee"
    );
    assert_eq!(after.order_id, SO_B, "被拒的关联腿不得改写 order_id");
}

// ---------------------------------------------------------------------------
// ② SELF：本人运单四动作 200；轨迹落库、运费按三通道取大值回写
// ---------------------------------------------------------------------------
#[tokio::test]
async fn self_user_operates_own_waybill_successfully() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let (s, v) = send(
        &app,
        Method::POST,
        &events_path(WB_A),
        Some(event_body("已揽收")),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "本人运单写轨迹应成功，实得 {v}");
    assert_eq!(v["data"]["waybill_id"], WB_A);
    assert_eq!(v["data"]["description"], "已揽收");
    assert_eq!(
        event_count(&db, WB_A).await,
        2,
        "本人轨迹应真实落库（种子 1 + 新增 1）"
    );

    let (s, v) = send(&app, Method::GET, &events_path(WB_A), None).await;
    assert_eq!(s, StatusCode::OK, "本人运单读轨迹应成功，实得 {v}");
    let rows = v["data"].as_array().expect("出参是事件数组");
    assert!(
        rows.iter().all(|r| r["waybill_id"] == WB_A),
        "只能读回本人运单事件"
    );

    // 三通道：weight=10*2=20，volume=20*2=40，distance=30000*(2/1000)=60 → 取大 60
    let (s, v) = send(&app, Method::POST, &freight_path(WB_A), None).await;
    assert_eq!(s, StatusCode::OK, "本人运费计算应成功，实得 {v}");
    let freight_str = v["data"].as_str().expect("Decimal 出参必须是字符串");
    assert_eq!(dec(freight_str), dec("60"), "运费应为三通道取大值 60");
    assert_eq!(
        waybill_row(&db, WB_A).await.freight_fee,
        Some(dec("60")),
        "运费必须回写落库"
    );
}

// ---------------------------------------------------------------------------
// ③ 关联双端校验：运单归本人但目标采购单归他人 → 403；归本人 → 200 落库
// ---------------------------------------------------------------------------
#[tokio::test]
async fn link_purchase_order_checks_both_waybill_and_purchase_owner() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let before = waybill_row(&db, WB_A).await;
    assert_eq!(before.order_id, SO_A);

    // 运单归 A，但 PO_B 归 B → 跨账号挂账被拒
    let (s, v) = send(
        &app,
        Method::POST,
        &link_path(WB_A),
        Some(json!({ "po_id": PO_B })),
    )
    .await;
    assert_forbidden(s, &v, "关联他人采购单");
    assert_eq!(
        waybill_row(&db, WB_A).await.order_id,
        SO_A,
        "被拒的关联不得改写 order_id"
    );

    // 运单与采购单都归 A → 成功并真实落库
    let (s, v) = send(
        &app,
        Method::POST,
        &link_path(WB_A),
        Some(json!({ "po_id": PO_A })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "关联本人采购单应成功，实得 {v}");
    assert_eq!(v["data"]["order_id"], PO_A);
    assert_eq!(v["data"]["order_type"], "purchase_order");
    let after = waybill_row(&db, WB_A).await;
    assert_eq!(after.order_id, PO_A, "关联必须真实落库");
    assert_eq!(after.order_type.as_deref(), Some("purchase_order"));
}

// ---------------------------------------------------------------------------
// ④ DEPT 正向对照：成员集合含双方时可见同部门他人运单（防全部拒绝假绿）
// ---------------------------------------------------------------------------
#[tokio::test]
async fn dept_scope_sees_teammate_waybill() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    // DEPT 用户 A，可见部门成员含 A 与 B
    let app = build_app(&db, auth_for(OWNER_A, Some("dept"), Some("9001,9002")));

    let (s, v) = send(&app, Method::GET, &events_path(WB_B), None).await;
    assert_eq!(s, StatusCode::OK, "Dept 用户应可见同部门成员运单，实得 {v}");
    let rows = v["data"].as_array().expect("出参是事件数组");
    assert_eq!(rows.len(), 1, "应读回 B 运单的 1 条轨迹");
    assert_eq!(rows[0]["description"], "B 的轨迹");

    // 对照组：同一 DEPT 用户但成员集合只含本人 → 退化为仅本人，B 的运单 403
    let solo = build_app(&db, auth_for(OWNER_A, Some("dept"), Some("9001")));
    let (s, v) = send(&solo, Method::GET, &events_path(WB_B), None).await;
    assert_forbidden(s, &v, "Dept 成员集合不含 B 时不可见");
}

// ---------------------------------------------------------------------------
// ⑤ ALL 跨 owner 可读；不存在运单仍 404（拒绝不是 blanket 403）
// ---------------------------------------------------------------------------
#[tokio::test]
async fn all_scope_reads_cross_owner_and_missing_waybill_is_404() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let app = build_app(&db, auth_for(OWNER_A, Some("all"), None));

    let (s, v) = send(&app, Method::GET, &events_path(WB_B), None).await;
    assert_eq!(s, StatusCode::OK, "ALL 用户应可读他人运单，实得 {v}");
    assert_eq!(v["data"].as_array().map(Vec::len), Some(1));

    let (s, v) = send(&app, Method::GET, &events_path(999_999), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "不存在的运单必须 404，实得 {v}");
    assert_eq!(v["code"], "NOT_FOUND");

    let (s, v) = send(&app, Method::POST, &freight_path(999_999), None).await;
    assert_eq!(
        s,
        StatusCode::NOT_FOUND,
        "不存在运单算运费必须 404，实得 {v}"
    );
    assert_eq!(v["code"], "NOT_FOUND");
}

// ---------------------------------------------------------------------------
// 物流主入口（/inventory/logistics）归属锁
// ---------------------------------------------------------------------------

fn logistics_path() -> String {
    "/erp/inventory/logistics".to_string()
}

fn waybill_path(id: i32) -> String {
    format!("/erp/inventory/logistics/{id}")
}

fn sign_path(id: i32) -> String {
    format!("/erp/inventory/logistics/{id}/sign")
}

fn create_body(order_id: i32, tracking_no: &str) -> Json {
    json!({
        "order_id": order_id,
        "logistics_company": "顺达物流",
        "tracking_number": tracking_no,
        "freight_fee": 12.5,
    })
}

async fn ar_invoice_row(db: &sea_orm::DatabaseConnection, id: i32) -> ar_invoice::Model {
    ar_invoice::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap()
        .expect("应收单必须存在")
}

async fn seed_ar_invoice(db: &sea_orm::DatabaseConnection, bill_id: i32, status: &str) -> i32 {
    ar_invoice::ActiveModel {
        invoice_no: Set(format!("AR-LOG-{bill_id}")),
        invoice_date: Set(chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()),
        due_date: Set(chrono::NaiveDate::from_ymd_opt(2026, 4, 1).unwrap()),
        customer_id: Set(CUSTOMER_ID),
        source_type: Set(Some("SALES_ORDER".to_string())),
        source_bill_id: Set(Some(i64::from(bill_id))),
        invoice_amount: Set(dec("100")),
        received_amount: Set(Decimal::ZERO),
        unpaid_amount: Set(dec("100")),
        status: Set(status.to_string()),
        approval_status: Set(status.to_string()),
        created_by: Set(OWNER_A),
        created_at: Set(Utc::now()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn create_waybill_checks_order_owner_and_writes_sales_type() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let (s, v) = send(
        &app,
        Method::POST,
        &logistics_path(),
        Some(create_body(SO_B, "WB-CREATE-FOREIGN")),
    )
    .await;
    assert_forbidden(s, &v, "SELF 为他人销售单创建运单");
    assert_eq!(
        logistics_waybill::Entity::find()
            .filter(logistics_waybill::Column::TrackingNumber.eq("WB-CREATE-FOREIGN"))
            .count(&*db)
            .await
            .unwrap(),
        0,
        "被拒的创建不得落库"
    );
    assert_eq!(
        sales_order::Entity::find_by_id(SO_B)
            .one(&*db)
            .await
            .unwrap()
            .unwrap()
            .status,
        "approved",
        "被拒的创建不得推进他人订单状态"
    );

    let (s, v) = send(
        &app,
        Method::POST,
        &logistics_path(),
        Some(create_body(SO_A, "WB-CREATE-OWN")),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "本人销售单创建运单应成功，实得 {v}");
    let created_id = v["data"]["id"].as_i64().unwrap() as i32;
    let created = waybill_row(&db, created_id).await;
    assert_eq!(created.order_type.as_deref(), Some("sales_order"));
    assert_eq!(created.order_id, SO_A);
}

#[tokio::test]
async fn list_waybills_pushes_scope_down_before_pagination() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;

    let self_app = build_app(&db, auth_for(OWNER_A, Some("self"), None));
    let (s, v) = send(&self_app, Method::GET, &logistics_path(), None).await;
    assert_eq!(s, StatusCode::OK, "SELF 列表应成功，实得 {v}");
    let items = v["data"]["items"].as_array().expect("分页 items 数组");
    assert_eq!(items.len(), 1, "SELF 只应看到本人运单");
    assert_eq!(items[0]["id"], WB_A);
    assert_eq!(v["data"]["total"], 1, "total 必须是过滤后的可见行数");

    let dept_app = build_app(&db, auth_for(OWNER_A, Some("dept"), Some("9001,9002")));
    let (s, v) = send(&dept_app, Method::GET, &logistics_path(), None).await;
    assert_eq!(s, StatusCode::OK, "DEPT 列表应成功，实得 {v}");
    assert_eq!(v["data"]["total"], 2, "DEPT 成员集合含双方应看到两张");

    let all_app = build_app(&db, auth_for(OWNER_A, Some("all"), None));
    let (s, v) = send(&all_app, Method::GET, &logistics_path(), None).await;
    assert_eq!(s, StatusCode::OK, "ALL 列表应成功，实得 {v}");
    assert_eq!(v["data"]["total"], 2, "ALL 应看到两张");
}

#[tokio::test]
async fn self_user_cannot_sign_or_mutate_foreign_waybill() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    {
        let mut active: logistics_waybill::ActiveModel = waybill_row(&db, WB_B).await.into();
        active.status = Set(Some("DELIVERED".to_string()));
        active.update(&*db).await.unwrap();
    }
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let (s, v) = send(&app, Method::POST, &sign_path(WB_B), Some(json!({}))).await;
    assert_forbidden(s, &v, "SELF 签收他人已送达运单");
    let after = waybill_row(&db, WB_B).await;
    assert_eq!(after.status.as_deref(), Some("DELIVERED"));
    assert_eq!(after.signed_by, None, "被拒的签收不得写签收人");

    let (s, v) = send(
        &app,
        Method::PUT,
        &waybill_path(WB_B),
        Some(json!({ "driver_name": "越权改司机" })),
    )
    .await;
    assert_forbidden(s, &v, "SELF 更新他人运单");
    let (s, v) = send(&app, Method::DELETE, &waybill_path(WB_B), None).await;
    assert_forbidden(s, &v, "SELF 删除他人运单");
    let after = waybill_row(&db, WB_B).await;
    assert_eq!(after.driver_name, None, "被拒的更新不得改写司机");
    assert_eq!(after.order_id, SO_B, "被拒的更新不得改写父单");
}

#[tokio::test]
async fn purchase_waybill_sign_does_not_confirm_same_id_sales_ar() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let ar_id = seed_ar_invoice(&db, PO_A, common_status::STATUS_DRAFT).await;
    {
        let mut active: logistics_waybill::ActiveModel = waybill_row(&db, WB_A).await.into();
        active.order_id = Set(PO_A);
        active.order_type = Set(Some("purchase_order".to_string()));
        active.status = Set(Some("DELIVERED".to_string()));
        active.update(&*db).await.unwrap();
    }
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let (s, v) = send(&app, Method::POST, &sign_path(WB_A), Some(json!({}))).await;
    assert_eq!(s, StatusCode::OK, "本人采购运单签收应成功，实得 {v}");
    assert_eq!(
        ar_invoice_row(&db, ar_id).await.status,
        common_status::STATUS_DRAFT,
        "采购运单 order_id 与销售单 ID 相同也不得触发该销售应收确认"
    );
    assert_eq!(
        ar_invoice_row(&db, ar_id).await.reviewed_by,
        None,
        "未被触发的应收不得写入审核人"
    );
}

fn print_path(wb: i32) -> String {
    format!("/erp/logistics-tracking/waybills/{wb}/print")
}

/// 打印成功响应是 docx 二进制而非 JSON 信封，走原始请求拿状态码与字节。
async fn send_raw(app: &Router, method: Method, uri: &str) -> (StatusCode, Vec<u8>) {
    let req = Request::builder()
        .method(method.clone())
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    (status, bytes)
}

/// 播种一条启用默认的运单打印模板（打印腿归属门通过后需要模板行才能渲染 docx）。
async fn seed_waybill_print_template(db: &sea_orm::DatabaseConnection) {
    print_template::ActiveModel {
        template_code: Set("TPL-WAYBILL-SCOPE-LOCK".to_string()),
        template_name: Set("运单打印归属门模板".to_string()),
        module: Set("logistics_waybill".to_string()),
        doc_type: Set("logistics_waybill".to_string()),
        status: Set(print_template_status::ACTIVE.to_string()),
        is_default: Set(true),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
}

#[tokio::test]
async fn self_user_cannot_print_foreign_waybill() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let app = build_app(&db, auth_for(OWNER_B, Some("self"), None));

    let (s, v) = send(&app, Method::GET, &print_path(WB_A), None).await;
    assert_forbidden(s, &v, "越权打印他人运单");
}

#[tokio::test]
async fn owner_prints_own_waybill_after_gate() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    seed_waybill_print_template(&db).await;
    let app = build_app(&db, auth_for(OWNER_A, Some("self"), None));

    let (s, bytes) = send_raw(&app, Method::GET, &print_path(WB_A)).await;
    assert_eq!(
        s,
        StatusCode::OK,
        "本人运单打印必须 200，body={}…",
        String::from_utf8_lossy(&bytes)
            .chars()
            .take(400)
            .collect::<String>()
    );
    assert!(
        bytes.starts_with(b"PK"),
        "docx 响应必须是 OOXML zip 包，前 4 字节={:?}",
        &bytes[..bytes.len().min(4)]
    );
}
