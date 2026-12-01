//! 库存流水读端点（GET /inventory/stock/transactions）行级数据范围真库 HTTP 契约锁。
//!
//! 被测端点：`backend/src/routes/inventory.rs::stock_routes()` 的 `/stock/transactions`，
//! 生产挂载在 `/api/v1/erp/inventory/stock/transactions`；本测按既有契约测惯例在 `/erp`
//! 前缀下直挂 handler，身份经 `inject_auth` 注入，完整认证/RBAC 归 E2E 层。
//!
//! 判红根因（修复前为何必红）：handler 把 AuthContext 写成 `_auth`，service 按全部流水
//! 分页查询。流水表 `inventory_transactions.created_by` 是真实写入列，故 A 业务员可读
//! B/C 业务员的流水。修复后在构造查询时用 `apply_data_scope` 下推 created_by 过滤，
//! items 与 total 出自同一查询，不做取回后内存筛选。
//!
//! 判据（self/dept/all × 精确 id 集合 + total）：
//! ① self 只见本人流水，无主流水不可见；
//! ② dept 成员集合内可见、集合外不可见（成员集合不含本人以外的行时不得放大）；
//! ③ all 可见全部（含无主流水）；筛选与分页仍与未过滤前同口径，total 与可见集合同源。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL` 直接 panic，
//! 禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。产品、仓库、流水均为
//! 本测自建；users 为业务表每次清空，created_by 指向本测 seed_user 回读的真实 user.id。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
    response::Response,
    routing::get,
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::inventory_stock_handler_query;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::{inventory_transaction, product, user, warehouse};
use chrono::{Duration, Utc};
use rust_decimal_macros::dec;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, DatabaseConnection};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use tower::ServiceExt;

const DEPT_ID: i32 = 1;
const PRODUCT_ID: i32 = 9501;
const WH_ID: i32 = 9501;

const TX_A1: i32 = 9601;
const TX_A2: i32 = 9602;
const TX_B1: i32 = 9603;
const TX_C1: i32 = 9604;
const TX_ORPHAN: i32 = 9605;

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
            "/erp/stock/transactions",
            get(inventory_stock_handler_query::list_transactions),
        )
        .with_state(state)
        .layer(axum::middleware::from_fn_with_state(auth, inject_auth))
}

async fn send(app: &Router, uri: &str) -> (StatusCode, Json) {
    let req = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    let parsed = serde_json::from_slice::<Json>(&bytes).unwrap_or_else(|e| {
        panic!(
            "GET {uri}: 期望 JSON 信封（err={e}），body={}…",
            String::from_utf8_lossy(&bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    });
    (status, parsed)
}

fn transaction_ids(v: &Json, case: &str) -> Vec<i32> {
    let mut got: Vec<i32> = v["data"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: 必须返回 data.items 数组: {v}"))
        .iter()
        .map(|item| item["id"].as_i64().expect("条目必须带 id") as i32)
        .collect();
    got.sort_unstable();
    got
}

async fn seed_user(db: &Arc<DatabaseConnection>, label: &str) -> i32 {
    let ts = Utc::now();
    user::ActiveModel {
        username: Set(format!(
            "inv-txn-scope-{label}-{}",
            ts.timestamp_nanos_opt().unwrap()
        )),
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

async fn seed_reference(db: &Arc<DatabaseConnection>) {
    let ts = Utc::now();
    product::ActiveModel {
        id: Set(PRODUCT_ID),
        name: Set("流水范围锁面料".to_string()),
        code: Set("INV-TXN-SCOPE".to_string()),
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
    .expect("种子产品插入失败");

    warehouse::ActiveModel {
        id: Set(WH_ID),
        warehouse_code: Set("INV-TXN-SCOPE".to_string()),
        name: Set("流水范围锁仓".to_string()),
        is_default: Set(false),
        is_active: Set(true),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子仓库插入失败");
}

async fn seed_transaction(
    db: &Arc<DatabaseConnection>,
    id: i32,
    owner: Option<i32>,
    batch: &str,
    seq: i64,
) {
    inventory_transaction::ActiveModel {
        id: Set(id),
        transaction_type: Set("PURCHASE_IN".to_string()),
        product_id: Set(PRODUCT_ID),
        warehouse_id: Set(WH_ID),
        batch_no: Set(batch.to_string()),
        color_no: Set("C-SCOPE".to_string()),
        dye_lot_no: Set(None),
        grade: Set("一等品".to_string()),
        quantity_meters: Set(dec!("10.00")),
        quantity_kg: Set(dec!("1.00")),
        source_bill_type: Set(None),
        source_bill_no: Set(None),
        source_bill_id: Set(None),
        quantity_before_meters: Set(None),
        quantity_before_kg: Set(None),
        quantity_after_meters: Set(None),
        quantity_after_kg: Set(None),
        notes: Set(None),
        created_by: Set(owner),
        created_at: Set(Utc::now() + Duration::seconds(seq)),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子流水 {id} 插入失败: {e}"));
}

#[tokio::test]
async fn inventory_transactions_enforce_created_by_data_scope() {
    let db = Arc::new(test_common::setup_test_db().await);
    let owner_a = seed_user(&db, "a").await;
    let owner_b = seed_user(&db, "b").await;
    let owner_c = seed_user(&db, "c").await;
    seed_reference(&db).await;

    seed_transaction(&db, TX_A1, Some(owner_a), "BATCH-A", 1).await;
    seed_transaction(&db, TX_A2, Some(owner_a), "BATCH-A", 2).await;
    seed_transaction(&db, TX_B1, Some(owner_b), "BATCH-B", 3).await;
    seed_transaction(&db, TX_C1, Some(owner_c), "BATCH-C", 4).await;
    seed_transaction(&db, TX_ORPHAN, None, "BATCH-ORPHAN", 5).await;

    let a_self = build_app(&db, auth_for(owner_a, "a-self", "self", &[]));
    let b_self = build_app(&db, auth_for(owner_b, "b-self", "self", &[]));
    let a_dept_with_b = build_app(
        &db,
        auth_for(owner_a, "a-dept-with-b", "dept", &[owner_a, owner_b]),
    );
    let a_dept_self_only = build_app(
        &db,
        auth_for(owner_a, "a-dept-self-only", "dept", &[owner_a]),
    );
    let b_dept_with_c = build_app(
        &db,
        auth_for(owner_b, "b-dept-with-c", "dept", &[owner_b, owner_c]),
    );
    let all = build_app(&db, auth_for(owner_a, "all", "all", &[]));

    // ---- ① self：仅本人流水，无主行不可见 -----------------------------------------------
    let (status, body) = send(&a_self, "/erp/stock/transactions?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "self 流水列表须放行: {body}");
    assert_eq!(transaction_ids(&body, "a self"), vec![TX_A1, TX_A2]);
    assert_eq!(body["data"]["total"], json!(2), "total 须与 items 同口径");

    let (status, body) = send(&b_self, "/erp/stock/transactions?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "另一 self 流水列表须放行: {body}");
    assert_eq!(transaction_ids(&body, "b self"), vec![TX_B1]);
    assert_eq!(body["data"]["total"], json!(1));

    // ---- ② dept：成员集合精确生效，集合外（含无主）不可见 ---------------------------------
    let (status, body) = send(
        &a_dept_with_b,
        "/erp/stock/transactions?page=1&page_size=20",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "dept 流水列表须放行: {body}");
    assert_eq!(
        transaction_ids(&body, "a dept with b"),
        vec![TX_A1, TX_A2, TX_B1]
    );
    assert_eq!(body["data"]["total"], json!(3));

    let (status, body) = send(
        &a_dept_self_only,
        "/erp/stock/transactions?page=1&page_size=20",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "dept 仅本人成员集须放行: {body}");
    assert_eq!(
        transaction_ids(&body, "a dept self only"),
        vec![TX_A1, TX_A2]
    );
    assert_eq!(body["data"]["total"], json!(2));

    // 成员集合不含 A：B+C 可见、A 不可见，证明不是靠"本人行"通过
    let (status, body) = send(
        &b_dept_with_c,
        "/erp/stock/transactions?page=1&page_size=20",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "另一 dept 流水列表须放行: {body}");
    assert_eq!(transaction_ids(&body, "b dept with c"), vec![TX_B1, TX_C1]);
    assert_eq!(body["data"]["total"], json!(2));

    // ---- ③ all：无主流水也可见 -------------------------------------------------------------
    let (status, body) = send(&all, "/erp/stock/transactions?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "all 流水列表须放行: {body}");
    assert_eq!(
        transaction_ids(&body, "all"),
        vec![TX_A1, TX_A2, TX_B1, TX_C1, TX_ORPHAN]
    );
    assert_eq!(body["data"]["total"], json!(5));

    // ---- ④ 筛选与分页在范围内仍生效，total 不回退成全库 -------------------------------------
    let (status, body) = send(
        &a_dept_with_b,
        "/erp/stock/transactions?product_id=9501&page=1&page_size=2",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "带筛选的流水列表须放行: {body}");
    assert_eq!(transaction_ids(&body, "dept 第一页"), vec![TX_A1, TX_A2]);
    assert_eq!(body["data"]["total"], json!(3));
    assert_eq!(body["data"]["page"], json!(1));
    assert_eq!(body["data"]["page_size"], json!(2));

    let (status, body) = send(
        &a_dept_with_b,
        "/erp/stock/transactions?batch_no=BATCH-B&page=1&page_size=20",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "批次筛选须放行: {body}");
    assert_eq!(transaction_ids(&body, "dept 批次筛选"), vec![TX_B1]);
    assert_eq!(body["data"]["total"], json!(1));

    let (status, body) = send(&a_self, "/erp/stock/transactions?batch_no=BATCH-B").await;
    assert_eq!(status, StatusCode::OK, "范围外批次筛选须返回空集: {body}");
    assert_eq!(transaction_ids(&body, "self 范围外批次"), Vec::<i32>::new());
    assert_eq!(body["data"]["total"], json!(0));
}
