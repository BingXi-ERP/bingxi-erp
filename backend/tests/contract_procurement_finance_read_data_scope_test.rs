//! 采购/财务聚合读端点的行级数据范围真库 HTTP 契约锁。
//!
//! 被测端点：`cost_collection_handler::get_cost_analysis_summary`、
//! `get_cost_by_batch`、`purchase_price_handler::get_price_history_by_product`、
//! `report_engine_handler::aggregate_report`；生产分别挂在成本归集分析、采购价目历史
//! 与报表聚合路由下。本测按既有契约测惯例直挂 handler，身份经 `inject_auth` 注入，
//! 完整认证/RBAC 归 E2E 层。
//!
//! 修复前四个 handler 均丢弃 AuthContext：成本汇总与批次分析全表合计、采购价目历史
//! 只按 product_id 查全表、报表聚合跨四域汇总金额，任意登录用户都能读到供应商进价、
//! 染厂加工费与财务金额。修复后成本读端点在下推归属过滤的同一集合上汇总/投影，
//! 价目历史按 created_by 过滤并对"整产品范围外"返回 403，报表聚合仅 all 可读全域。
//!
//! 判据：self 只见本人金额与条目；dept 成员集合内可见他人行、范围外与无主行不可见；
//! all 可见全部。拒绝统一 403 + FORBIDDEN + 四键齐全且不携带 data。dept 夹具同时含
//! 本人行、另一成员行与范围外成员行，避免"本人行"造成的假绿。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL` 直接 panic，
//! 禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。供应商取迁移种子行，
//! 用户/产品/成本归集/采购价目均由本测自建。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::{
    cost_collection_handler, purchase_price_handler, report_engine_handler,
};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::{cost_collection, product, purchase_price, supplier, user};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, DatabaseConnection, EntityTrait, QuerySelect};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use tower::ServiceExt;

const DEPT_ID: i32 = 1;
const PRODUCT_A: i32 = 9401;
const PRODUCT_B: i32 = 9402;

const COST_A1: i32 = 9501;
const COST_A2: i32 = 9502;
const COST_B1: i32 = 9503;
const COST_C1: i32 = 9504;
const COST_ORPHAN: i32 = 9505;

const PRICE_A1: i32 = 9601;
const PRICE_A2: i32 = 9602;
const PRICE_C1: i32 = 9603;
const PRICE_ORPHAN: i32 = 9604;
const PRICE_B1: i32 = 9605;

fn now() -> chrono::DateTime<Utc> {
    Utc::now()
}

fn unique_tag() -> i64 {
    Utc::now()
        .timestamp_nanos_opt()
        .expect("Utc::now 纳秒必落在 chrono 可表示区间")
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("测试日期合法")
}

/// 注入用身份。scope 为 self/dept/all；members 为 dept_member_user_ids 成员集合。
fn auth_for(user_id: i32, name: &str, scope: &str, members: &[i32]) -> AuthContext {
    let dept_member_user_ids = if members.is_empty() {
        None
    } else {
        Some(Arc::new(
            members
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(","),
        ))
    };
    AuthContext {
        user_id,
        username: name.to_string(),
        role_id: Some(2),
        department_id: Some(DEPT_ID),
        data_scope: Some(scope.to_string()),
        dept_ids: None,
        dept_member_user_ids,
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

fn build_app(db: &Arc<DatabaseConnection>, auth: AuthContext) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/cost-collections/analysis/summary",
            get(cost_collection_handler::get_cost_analysis_summary),
        )
        .route(
            "/erp/cost-collections/analysis/by-batch",
            get(cost_collection_handler::get_cost_by_batch),
        )
        .route(
            "/erp/purchase-prices/history/{product_id}",
            get(purchase_price_handler::get_price_history_by_product),
        )
        .route(
            "/erp/aggregate",
            post(report_engine_handler::aggregate_report),
        )
        .with_state(state)
        .layer(axum::middleware::from_fn_with_state(auth, inject_auth))
}

async fn parse_body(resp: Response, uri: &str) -> (StatusCode, Json) {
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 8 * 1024 * 1024)
        .await
        .expect("读取响应体失败")
        .to_vec();
    let parsed = serde_json::from_slice::<Json>(&bytes).unwrap_or_else(|e| {
        panic!(
            "{uri}: 期望 JSON 信封（err={e}），body={}…",
            String::from_utf8_lossy(&bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    });
    (status, parsed)
}

async fn send_get(app: &Router, uri: &str) -> (StatusCode, Json) {
    let req = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .expect("构造 GET 请求失败");
    parse_body(app.clone().oneshot(req).await.expect("GET 请求失败"), uri).await
}

async fn send_post(app: &Router, uri: &str, body: &Json) -> (StatusCode, Json) {
    let bytes = serde_json::to_vec(body).expect("请求体序列化失败");
    let req = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(bytes))
        .expect("构造 POST 请求失败");
    parse_body(app.clone().oneshot(req).await.expect("POST 请求失败"), uri).await
}

/// 拒绝信封硬断言：403 + FORBIDDEN + 恰好四键 + 不携带 data。
fn assert_forbidden(status: StatusCode, v: &Json, case: &str) {
    assert_eq!(status, StatusCode::FORBIDDEN, "{case}: 越权必须 403: {v}");
    assert_eq!(v["code"], json!("FORBIDDEN"), "{case}: 拒绝码: {v}");
    let obj = v
        .as_object()
        .unwrap_or_else(|| panic!("{case}: 拒绝信封必须是 JSON 对象: {v}"));
    assert_eq!(obj.len(), 4, "{case}: 拒绝信封必须恰好四键: {v}");
    for key in ["message", "trace_id", "timestamp"] {
        assert!(obj.contains_key(key), "{case}: 拒绝信封缺 {key}: {v}");
    }
    assert!(
        obj.get("data").is_none(),
        "{case}: 越权信封不得携带实体: {v}"
    );
}

fn assert_summary(
    status: StatusCode,
    v: &Json,
    case: &str,
    record_count: i32,
    total_cost: &str,
    total_material: &str,
    total_meters: &str,
) {
    assert_eq!(status, StatusCode::OK, "{case}: 汇总应放行: {v}");
    assert_eq!(
        v["data"]["record_count"],
        json!(record_count),
        "{case}: 汇总条目数错配: {v}"
    );
    assert_eq!(
        v["data"]["total_cost"],
        json!(total_cost),
        "{case}: 汇总成本错配: {v}"
    );
    assert_eq!(
        v["data"]["total_direct_material"],
        json!(total_material),
        "{case}: 汇总材料费错配: {v}"
    );
    assert_eq!(
        v["data"]["total_output_meters"],
        json!(total_meters),
        "{case}: 汇总产量错配: {v}"
    );
}

fn assert_batch_entries(status: StatusCode, v: &Json, case: &str, expected: &[(&str, &str)]) {
    assert_eq!(status, StatusCode::OK, "{case}: 批次分析应放行: {v}");
    let items = v["data"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: 批次分析必须返回数组: {v}"));
    assert_eq!(items.len(), expected.len(), "{case}: 批次条目数错配: {v}");
    for (item, (no, cost)) in items.iter().zip(expected.iter()) {
        assert_eq!(
            item["collection_no"],
            json!(no),
            "{case}: 批次条目单号错配: {v}"
        );
        assert_eq!(
            item["total_cost"],
            json!(cost),
            "{case}: 批次条目金额错配: {v}"
        );
    }
}

fn assert_history(status: StatusCode, v: &Json, case: &str, expected: &[(i32, &str)]) {
    assert_eq!(status, StatusCode::OK, "{case}: 价格历史应放行: {v}");
    let items = v["data"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: 价格历史必须返回数组: {v}"));
    assert_eq!(items.len(), expected.len(), "{case}: 历史条目数错配: {v}");
    for (item, (id, price)) in items.iter().zip(expected.iter()) {
        assert_eq!(item["id"], json!(id), "{case}: 历史价目 ID 错配: {v}");
        // price 列为 DECIMAL(18,6)，回读序列化固定 6 位小数（"12.340000"），
        // 与夹具字面量 "12.34" 的字符串形态不等，故按数值比较金额本身。
        let got: Decimal = item["price"]
            .as_str()
            .unwrap_or_else(|| panic!("{case}: 历史进价必须是字符串: {v}"))
            .parse()
            .unwrap_or_else(|e| panic!("{case}: 历史进价不是合法 Decimal: {e}: {v}"));
        let want: Decimal = price
            .parse()
            .unwrap_or_else(|e| panic!("{case}: 期望进价字面量非法 {price}: {e}"));
        assert_eq!(got, want, "{case}: 历史进价金额错配: {v}");
    }
}

fn assert_empty_aggregate(status: StatusCode, v: &Json, case: &str) {
    assert_eq!(status, StatusCode::OK, "{case}: all 聚合应放行: {v}");
    assert_eq!(v["data"]["rows"], json!([]), "{case}: 聚合行应为空: {v}");
    assert_eq!(v["data"]["columns"], json!([]), "{case}: 聚合列应为空: {v}");
    assert_eq!(
        v["data"]["total_count"],
        json!(0),
        "{case}: 聚合总数错配: {v}"
    );
}

async fn seed_user(db: &Arc<DatabaseConnection>, label: &str) -> i32 {
    let ts = now();
    user::ActiveModel {
        username: Set(format!("proc-fin-scope-{label}-{}", unique_tag())),
        password_hash: Set("x".repeat(60)),
        real_name: Set(Some(label.to_string())),
        is_active: Set(true),
        is_totp_enabled: Set(false),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子用户插入失败")
    .id
}

async fn seed_product(db: &Arc<DatabaseConnection>, id: i32, label: &str) -> i32 {
    let suffix = unique_tag();
    let ts = now();
    product::ActiveModel {
        id: Set(id),
        name: Set(format!("采购财务范围测试-{label}-{suffix}")),
        code: Set(format!("PF-SCOPE-{label}-{suffix}")),
        unit: Set("米".to_string()),
        status: Set("active".to_string()),
        is_deleted: Set(false),
        product_type: Set("fabric".to_string()),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子产品 {id} 插入失败: {e}"))
    .id
}

/// 供应商是迁移种子表，测试夹具不清空；取一条真实 ID 满足采购价目外键。
async fn first_supplier_id(db: &Arc<DatabaseConnection>) -> i32 {
    supplier::Entity::find()
        .select_only()
        .column(supplier::Column::Id)
        .into_tuple::<i32>()
        .one(db.as_ref())
        .await
        .expect("查询迁移种子供应商失败")
        .expect("迁移应至少播种一条供应商")
}

#[allow(clippy::too_many_arguments)]
async fn seed_cost(
    db: &Arc<DatabaseConnection>,
    id: i32,
    no: &str,
    batch: &str,
    collection_date: NaiveDate,
    owner: Option<i32>,
    direct_material: Decimal,
    direct_labor: Decimal,
    overhead: Decimal,
    processing: Decimal,
    dyeing: Decimal,
    meters: Decimal,
    kg: Decimal,
) {
    let total = direct_material + direct_labor + overhead + processing + dyeing;
    cost_collection::ActiveModel {
        id: Set(id),
        collection_no: Set(no.to_string()),
        collection_date: Set(collection_date),
        batch_no: Set(Some(batch.to_string())),
        color_no: Set(Some("PF-SCOPE-COLOR".to_string())),
        direct_material: Set(direct_material),
        direct_labor: Set(direct_labor),
        manufacturing_overhead: Set(overhead),
        processing_fee: Set(processing),
        dyeing_fee: Set(dyeing),
        total_cost: Set(total),
        output_quantity_meters: Set(Some(meters)),
        output_quantity_kg: Set(Some(kg)),
        unit_cost_meters: Set(Some(total / meters)),
        unit_cost_kg: Set(Some(total / kg)),
        status: Set("draft".to_string()),
        created_by: Set(owner),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子成本归集 {id} 插入失败: {e}"));
}

async fn seed_price(
    db: &Arc<DatabaseConnection>,
    id: i32,
    product_id: i32,
    supplier_id: i32,
    owner: Option<i32>,
    price: Decimal,
    effective_date: NaiveDate,
) {
    purchase_price::ActiveModel {
        id: Set(id),
        product_id: Set(product_id),
        supplier_id: Set(supplier_id),
        price: Set(price),
        currency: Set("CNY".to_string()),
        unit: Set("米".to_string()),
        min_order_qty: Set(dec!(1)),
        price_type: Set("standard".to_string()),
        effective_date: Set(effective_date),
        expiry_date: Set(None),
        status: Set("approved".to_string()),
        approved_by: Set(None),
        approved_at: Set(None),
        approval_reason: Set(None),
        rejected_reason: Set(None),
        created_by: Set(owner),
        created_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子采购价目 {id} 插入失败: {e}"));
}

#[tokio::test]
async fn procurement_finance_read_endpoints_enforce_owner_data_scope() {
    let db = Arc::new(test_common::setup_test_db().await);
    let owner_a = seed_user(&db, "a").await;
    let owner_b = seed_user(&db, "b").await;
    let owner_c = seed_user(&db, "c").await;
    let supplier_id = first_supplier_id(&db).await;
    let product_a = seed_product(&db, PRODUCT_A, "a").await;
    let product_b = seed_product(&db, PRODUCT_B, "b").await;

    // 成本：A 两行、B 一行、C 一行（范围外成员）、无主一行（dept 亦不可见）。
    seed_cost(
        &db,
        COST_A1,
        "COST-READ-A1",
        "BATCH-A",
        date(2026, 3, 1),
        Some(owner_a),
        dec!(10.00),
        dec!(2.00),
        dec!(2.00),
        dec!(2.00),
        dec!(4.00),
        dec!(10.00),
        dec!(4.00),
    )
    .await;
    seed_cost(
        &db,
        COST_A2,
        "COST-READ-A2",
        "BATCH-B",
        date(2026, 3, 2),
        Some(owner_a),
        dec!(20.00),
        dec!(4.00),
        dec!(4.00),
        dec!(4.00),
        dec!(8.00),
        dec!(20.00),
        dec!(8.00),
    )
    .await;
    seed_cost(
        &db,
        COST_B1,
        "COST-READ-B1",
        "BATCH-A",
        date(2026, 3, 3),
        Some(owner_b),
        dec!(100.00),
        dec!(20.00),
        dec!(20.00),
        dec!(20.00),
        dec!(40.00),
        dec!(100.00),
        dec!(40.00),
    )
    .await;
    seed_cost(
        &db,
        COST_C1,
        "COST-READ-C1",
        "BATCH-C",
        date(2026, 3, 4),
        Some(owner_c),
        dec!(1000.00),
        dec!(200.00),
        dec!(200.00),
        dec!(200.00),
        dec!(400.00),
        dec!(1000.00),
        dec!(400.00),
    )
    .await;
    seed_cost(
        &db,
        COST_ORPHAN,
        "COST-READ-ORPHAN",
        "BATCH-A",
        date(2026, 2, 1),
        None,
        dec!(5000.00),
        dec!(1000.00),
        dec!(1000.00),
        dec!(1000.00),
        dec!(2000.00),
        dec!(1000.00),
        dec!(400.00),
    )
    .await;

    // 采购进价：产品 A 含本人/成员/范围外成员/无主四档；产品 B 仅他人，用于验 403。
    seed_price(
        &db,
        PRICE_A1,
        product_a,
        supplier_id,
        Some(owner_a),
        dec!(12.34),
        date(2026, 1, 1),
    )
    .await;
    seed_price(
        &db,
        PRICE_A2,
        product_a,
        supplier_id,
        Some(owner_b),
        dec!(56.78),
        date(2026, 2, 1),
    )
    .await;
    seed_price(
        &db,
        PRICE_C1,
        product_a,
        supplier_id,
        Some(owner_c),
        dec!(99.00),
        date(2026, 3, 1),
    )
    .await;
    seed_price(
        &db,
        PRICE_ORPHAN,
        product_a,
        supplier_id,
        None,
        dec!(777.77),
        date(2026, 4, 1),
    )
    .await;
    seed_price(
        &db,
        PRICE_B1,
        product_b,
        supplier_id,
        Some(owner_b),
        dec!(45.00),
        date(2026, 1, 15),
    )
    .await;

    let a_self = build_app(&db, auth_for(owner_a, "a-self", "self", &[]));
    let b_self = build_app(&db, auth_for(owner_b, "b-self", "self", &[]));
    let c_self = build_app(&db, auth_for(owner_c, "c-self", "self", &[]));
    let a_dept = build_app(
        &db,
        auth_for(owner_a, "a-dept", "dept", &[owner_a, owner_b]),
    );
    let a_dept_self_only = build_app(&db, auth_for(owner_a, "a-dept-outside", "dept", &[owner_a]));
    let all = build_app(&db, auth_for(owner_a, "all", "all", &[]));

    // ---- ① 成本分析汇总：合计只取可见行 --------------------------------------------
    let (status, body) = send_get(&a_self, "/erp/cost-collections/analysis/summary").await;
    assert_summary(status, &body, "self 成本汇总", 2, "60.00", "30.00", "30.00");
    let (status, body) = send_get(&b_self, "/erp/cost-collections/analysis/summary").await;
    assert_summary(
        status,
        &body,
        "另一 self 成本汇总",
        1,
        "200.00",
        "100.00",
        "100.00",
    );
    let (status, body) = send_get(&a_dept, "/erp/cost-collections/analysis/summary").await;
    assert_summary(
        status,
        &body,
        "dept 成员内成本汇总",
        3,
        "260.00",
        "130.00",
        "130.00",
    );
    let (status, body) =
        send_get(&a_dept_self_only, "/erp/cost-collections/analysis/summary").await;
    assert_summary(
        status,
        &body,
        "dept 范围外成本汇总",
        2,
        "60.00",
        "30.00",
        "30.00",
    );
    let (status, body) = send_get(&all, "/erp/cost-collections/analysis/summary").await;
    assert_summary(
        status,
        &body,
        "all 成本汇总",
        5,
        "12260.00",
        "6130.00",
        "2130.00",
    );
    let (status, body) = send_get(
        &a_self,
        "/erp/cost-collections/analysis/summary?start_date=2026-03-02",
    )
    .await;
    assert_summary(
        status,
        &body,
        "self 日期过滤后成本汇总",
        1,
        "40.00",
        "20.00",
        "20.00",
    );

    // ---- ② 按批次成本：条目与金额逐笔收敛 ------------------------------------------
    let uri = "/erp/cost-collections/analysis/by-batch?batch_no=BATCH-A";
    let (status, body) = send_get(&a_self, uri).await;
    assert_batch_entries(status, &body, "self 批次成本", &[("COST-READ-A1", "20.00")]);
    let (status, body) = send_get(&b_self, uri).await;
    assert_batch_entries(
        status,
        &body,
        "另一 self 批次成本",
        &[("COST-READ-B1", "200.00")],
    );
    let (status, body) = send_get(&a_dept, uri).await;
    assert_batch_entries(
        status,
        &body,
        "dept 成员内批次成本",
        &[("COST-READ-B1", "200.00"), ("COST-READ-A1", "20.00")],
    );
    let (status, body) = send_get(&c_self, uri).await;
    assert_batch_entries(status, &body, "范围外成员批次成本", &[]);
    let (status, body) = send_get(&all, uri).await;
    assert_batch_entries(
        status,
        &body,
        "all 批次成本",
        &[
            ("COST-READ-B1", "200.00"),
            ("COST-READ-A1", "20.00"),
            ("COST-READ-ORPHAN", "10000.00"),
        ],
    );

    // ---- ③ 采购价目历史：供应商进价按价目行归属过滤 --------------------------------
    let history_a = format!("/erp/purchase-prices/history/{product_a}");
    let history_b = format!("/erp/purchase-prices/history/{product_b}");
    let (status, body) = send_get(&a_self, &history_a).await;
    assert_history(status, &body, "self 采购价目历史", &[(PRICE_A1, "12.34")]);
    let (status, body) = send_get(&b_self, &history_a).await;
    assert_history(
        status,
        &body,
        "另一 self 采购价目历史",
        &[(PRICE_A2, "56.78")],
    );
    let (status, body) = send_get(&a_dept, &history_a).await;
    assert_history(
        status,
        &body,
        "dept 成员内采购价目历史",
        &[(PRICE_A2, "56.78"), (PRICE_A1, "12.34")],
    );
    let (status, body) = send_get(&all, &history_a).await;
    assert_history(
        status,
        &body,
        "all 采购价目历史",
        &[
            (PRICE_ORPHAN, "777.77"),
            (PRICE_C1, "99.00"),
            (PRICE_A2, "56.78"),
            (PRICE_A1, "12.34"),
        ],
    );
    let (status, body) = send_get(&a_self, &history_b).await;
    assert_forbidden(status, &body, "self 读整产品范围外采购价目历史");
    let (status, body) = send_get(&a_dept_self_only, &history_b).await;
    assert_forbidden(status, &body, "dept 范围外读整产品采购价目历史");
    let (status, body) = send_get(&all, &history_b).await;
    assert_history(
        status,
        &body,
        "all 读另一产品采购价目历史",
        &[(PRICE_B1, "45.00")],
    );

    // ---- ④ 报表聚合：无逐源行级过滤能力，受限范围一律拒绝 --------------------------
    for source in ["purchase", "finance"] {
        let payload = json!({
            "data_source": source,
            "aggregation_type": "sum",
            "group_by": ["month"],
            "page": 1,
            "page_size": 50,
        });
        for (case, app) in [("self 报表聚合", &a_self), ("dept 报表聚合", &a_dept)] {
            let (status, body) = send_post(app, "/erp/aggregate", &payload).await;
            assert_forbidden(status, &body, case);
        }
        let (status, body) = send_post(&all, "/erp/aggregate", &payload).await;
        assert_empty_aggregate(status, &body, "all 报表聚合");
    }
}
