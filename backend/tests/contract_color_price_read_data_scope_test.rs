//! 色价详情与价格历史读端点的行级数据范围真库 HTTP 契约锁。
//!
//! 被测端点：`color_price_handler::get_color_price` 与 `get_color_price_history`，生产挂载在
//! `/api/v1/erp/color-prices/{id}` 与 `/api/v1/erp/color-prices/{id}/history`；本测按既有契约测
//! 惯例在 `/erp` 前缀下直挂 handler，身份经 `inject_auth` 注入，完整认证/RBAC 归 E2E 层。
//!
//! 判红根因（修复前为何必红）：列表 `list_color_prices` 已按 `created_by` 下推 data_scope，
//! 但详情按 ID 裸查实体、历史只按父 ID 查表，丢弃身份的调用方可以绕过列表直接读取他人
//! 客户专属底价及调价记录。修复后两端点都必须执行单点归属门：详情按实体 `created_by`，
//! 历史按父价格 `created_by`（历史表无归属列，可见性继承父实体）。
//!
//! 判据：
//! ① self 读本人价格详情/历史 → 2xx 且 data 回显对应 price_id；
//! ② self 读他人价格详情/历史 → 403 + FORBIDDEN + 四键齐全 + 不携带 data；
//! ③ dept 成员集合内放行、范围外拒绝；all 放行。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL` 直接 panic，
//! 禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY，用例互不串库）。产品、色号、
//! 色价、历史均为本测自建，不依赖迁移种子 id。

mod test_common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
    response::Response,
    routing::get,
    Router,
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::color_price_handler;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::{
    color_price_history, product, product_color, product_color_price, user,
};
use chrono::{NaiveDate, Utc};
use rust_decimal_macros::dec;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, DatabaseConnection};
use serde_json::{json, Value as Json};
use std::sync::Arc;
use tower::ServiceExt;

const DEPT_ID: i32 = 1;
const PRICE_A: i64 = 9201;
const PRICE_B: i64 = 9202;
const HISTORY_A: i64 = 9301;

fn now() -> chrono::DateTime<Utc> {
    Utc::now()
}

fn unique_tag() -> i64 {
    Utc::now()
        .timestamp_nanos_opt()
        .expect("Utc::now 纳秒必落在 chrono 可表示区间")
}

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
            "/erp/color-prices/{id}",
            get(color_price_handler::get_color_price),
        )
        .route(
            "/erp/color-prices/{id}/history",
            get(color_price_handler::get_color_price_history),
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

fn detail_uri(id: i64) -> String {
    format!("/erp/color-prices/{id}")
}

fn history_uri(id: i64) -> String {
    format!("/erp/color-prices/{id}/history")
}

fn assert_forbidden(status: StatusCode, v: &Json, case: &str) {
    assert_eq!(status, StatusCode::FORBIDDEN, "{case}: 越权必须 403: {v}");
    assert_eq!(v["code"], json!("FORBIDDEN"), "{case}: 拒绝码: {v}");
    assert!(
        v.get("message").is_some(),
        "{case}: 拒绝信封缺 message: {v}"
    );
    assert!(
        v.get("trace_id").is_some(),
        "{case}: 拒绝信封缺 trace_id: {v}"
    );
    assert!(
        v.get("timestamp").is_some(),
        "{case}: 拒绝信封缺 timestamp: {v}"
    );
    assert!(v.get("data").is_none(), "{case}: 越权信封不得携带实体: {v}");
}

fn assert_detail_ok(status: StatusCode, v: &Json, case: &str, price_id: i64) {
    assert_eq!(status, StatusCode::OK, "{case}: 详情应放行: {v}");
    assert_eq!(
        v["data"]["id"],
        json!(price_id),
        "{case}: 详情 id 错配: {v}"
    );
}

fn assert_history_ok(status: StatusCode, v: &Json, case: &str, price_id: i64) {
    assert_eq!(status, StatusCode::OK, "{case}: 历史应放行: {v}");
    assert_eq!(v["data"]["total"], json!(1), "{case}: 历史总数错配: {v}");
    let items = v["data"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: 历史必须返回 data.items 数组: {v}"));
    assert_eq!(items.len(), 1, "{case}: 历史条目数错配: {v}");
    assert_eq!(
        items[0]["product_color_price_id"],
        json!(price_id),
        "{case}: 历史父价格 id 错配: {v}"
    );
}

async fn seed_user(db: &Arc<DatabaseConnection>, label: &str) -> i32 {
    let ts = now();
    user::ActiveModel {
        username: Set(format!("color-price-scope-{label}-{}", unique_tag())),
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

async fn seed_product_and_color(db: &Arc<DatabaseConnection>) -> (i32, i32) {
    let suffix = unique_tag();
    let ts = now();
    let product_id = product::ActiveModel {
        name: Set(format!("色价范围测试面料-{suffix}")),
        code: Set(format!("CP-SCOPE-{suffix}")),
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
    .expect("种子产品插入失败")
    .id;

    let color_id = product_color::ActiveModel {
        product_id: Set(product_id),
        color_no: Set(format!("CP-SCOPE-COLOR-{suffix}")),
        color_name: Set("范围测试色".to_string()),
        color_type: Set("常规色".to_string()),
        extra_cost: Set(dec!("0")),
        is_active: Set(true),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子色号插入失败")
    .id;

    (product_id, color_id)
}

async fn seed_price(
    db: &Arc<DatabaseConnection>,
    id: i64,
    product_id: i32,
    color_id: i32,
    owner: Option<i32>,
    customer_level: &str,
) -> i64 {
    let ts = now();
    product_color_price::ActiveModel {
        id: Set(id),
        product_id: Set(i64::from(product_id)),
        color_id: Set(i64::from(color_id)),
        currency: Set("CNY".to_string()),
        base_price: Set(dec!("50.00")),
        effective_from: Set(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()),
        effective_to: Set(None),
        customer_level: Set(Some(customer_level.to_string())),
        min_quantity: Set(Some(dec!("1"))),
        notes: Set(None),
        created_at: Set(ts),
        updated_at: Set(ts),
        max_quantity: Set(Some(dec!("1000"))),
        customer_id: Set(None),
        season: Set(None),
        is_active: Set(true),
        priority: Set(0),
        created_by: Set(owner),
        approved_by: Set(None),
        approved_at: Set(None),
        approval_status: Set("APPROVED".to_string()),
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子色价 {id} 插入失败: {e}"))
    .id
}

async fn seed_price_history(db: &Arc<DatabaseConnection>, operator: i32) {
    color_price_history::ActiveModel {
        id: Set(HISTORY_A),
        product_color_price_id: Set(PRICE_A),
        old_price: Set(dec!("50.00")),
        new_price: Set(dec!("55.00")),
        currency: Set("CNY".to_string()),
        change_type: Set("manual".to_string()),
        change_reason: Set(Some("范围测试调价".to_string())),
        change_percent: Set(Some(dec!("0.10"))),
        quantity: Set(Some(dec!("10"))),
        operated_by: Set(operator),
        operated_at: Set(now()),
        approved_by: Set(None),
        approved_at: Set(None),
    }
    .insert(db.as_ref())
    .await
    .expect("种子价格历史插入失败");
}

#[tokio::test]
async fn color_price_detail_and_history_enforce_owner_data_scope() {
    let db = Arc::new(test_common::setup_test_db().await);
    let owner_a = seed_user(&db, "a").await;
    let owner_b = seed_user(&db, "b").await;
    let (product_id, color_id) = seed_product_and_color(&db).await;

    seed_price(&db, PRICE_A, product_id, color_id, Some(owner_a), "LEVEL-A").await;
    seed_price(&db, PRICE_B, product_id, color_id, Some(owner_b), "LEVEL-B").await;
    seed_price_history(&db, owner_a).await;

    let a_self = build_app(&db, auth_for(owner_a, "a-self", "self", &[]));
    let b_self = build_app(&db, auth_for(owner_b, "b-self", "self", &[]));
    let b_dept_member = build_app(
        &db,
        auth_for(owner_b, "b-dept-member", "dept", &[owner_b, owner_a]),
    );
    let b_dept_outside = build_app(&db, auth_for(owner_b, "b-dept-outside", "dept", &[owner_b]));
    let all = build_app(&db, auth_for(owner_a, "all", "all", &[]));

    // ---- ① 详情：实体归属单点门 --------------------------------------------------------
    let (status, body) = send(&a_self, &detail_uri(PRICE_A)).await;
    assert_detail_ok(status, &body, "self 读本人价格详情", PRICE_A);

    let (status, body) = send(&b_self, &detail_uri(PRICE_B)).await;
    assert_detail_ok(status, &body, "self 读本人另一价格详情", PRICE_B);

    for (case, app, price_id) in [
        ("self 读他人价格详情", &b_self, PRICE_A),
        ("dept 范围外读他人价格详情", &b_dept_outside, PRICE_A),
    ] {
        let (status, body) = send(app, &detail_uri(price_id)).await;
        assert_forbidden(status, &body, case);
    }

    let (status, body) = send(&b_dept_member, &detail_uri(PRICE_A)).await;
    assert_detail_ok(status, &body, "dept 成员内读价格详情", PRICE_A);

    let (status, body) = send(&all, &detail_uri(PRICE_A)).await;
    assert_detail_ok(status, &body, "all 读价格详情", PRICE_A);

    // ---- ② 历史：父价格归属单点门 ------------------------------------------------------
    let (status, body) = send(&a_self, &history_uri(PRICE_A)).await;
    assert_history_ok(status, &body, "self 读本人价格历史", PRICE_A);

    for (case, app, price_id) in [
        ("self 读他人价格历史", &b_self, PRICE_A),
        ("dept 范围外读他人价格历史", &b_dept_outside, PRICE_A),
    ] {
        let (status, body) = send(app, &history_uri(price_id)).await;
        assert_forbidden(status, &body, case);
    }

    let (status, body) = send(&b_dept_member, &history_uri(PRICE_A)).await;
    assert_history_ok(status, &body, "dept 成员内读价格历史", PRICE_A);

    let (status, body) = send(&all, &history_uri(PRICE_A)).await;
    assert_history_ok(status, &body, "all 读价格历史", PRICE_A);
}
