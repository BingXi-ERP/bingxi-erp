//! AR 收款确认/取消端点的行级归属写门真库契约锁。
//!
//! 被测端点：`ar_payment_handler::confirm_payment` / `cancel_payment`，生产挂载在
//! `/api/v1/erp/ar/payments/{id}/confirm` 与 `/api/v1/erp/ar/payments/{id}/cancel`。
//! 本测按既有契约测惯例在 `/erp` 前缀下直挂 handler，身份经 `inject_auth` 注入，
//! 完整认证/RBAC 归 E2E 层。
//!
//! 判红根因（修复前为何必红）：confirm/cancel 直接进 service 状态机与核销回滚链路，
//! 不调 `get_payment(id, Some(&ctx))`；同文件 list/get/update 已有 IDOR 门。跨账号可
//! 直接确认/取消他人收款，造成财务状态与金额漂移。修复后写前先过与 update 同源的
//! 详情归属门，越权返回 403 + FORBIDDEN 且不回显实体。
//!
//! 判据：
//! ① self 跨 owner 确认/取消 → 403 四键齐全且无 data，DB 状态/金额/确认人/更新时间零漂移；
//! ② dept 可见集不含目标 owner 时同样 403；
//! ③ 本人确认/取消放行；确认态下跨账号取消仍是 403（证明归属门在状态门前）。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL`
//! 直接 panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。
//! 用户、客户、收款单均为本测自建，不依赖迁移种子 id。

mod test_common;

use test_common::setup_test_db;

use axum::{
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::{from_fn_with_state, Next},
    response::Response,
    routing::post,
    Router,
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::ar_payment_handler;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::ar_collection;
use bingxi_backend::models::status::ar::{
    COLLECTION_CANCELLED, COLLECTION_CONFIRMED, COLLECTION_PENDING,
};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, EntityTrait, Set, Statement};
use serde_json::{json, Value as Json};
use std::str::FromStr;
use std::sync::Arc;
use tower::ServiceExt;

const OWNER_A: i32 = 50;
const OWNER_B: i32 = 60;
const CUSTOMER_ID: i32 = 1;
const PAYMENT_A: i32 = 401;
const PAYMENT_B: i32 = 402;
const AMOUNT_A: &str = "1280.00";
const AMOUNT_B: &str = "2560.00";

fn auth_for(user_id: i32, scope: &str, dept_members: Option<&[i32]>) -> AuthContext {
    AuthContext {
        user_id,
        username: format!("ar-scope-user-{user_id}"),
        role_id: Some(2),
        department_id: Some(1),
        data_scope: Some(scope.to_string()),
        dept_ids: None,
        dept_member_user_ids: dept_members.map(|ids| {
            Arc::new(
                ids.iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            )
        }),
    }
}

async fn inject_auth(
    State(auth): State<AuthContext>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    request.extensions_mut().insert(auth);
    next.run(request).await
}

fn build_app(db: &Arc<sea_orm::DatabaseConnection>, auth: AuthContext) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/ar/payments/{id}/confirm",
            post(ar_payment_handler::confirm_payment),
        )
        .route(
            "/erp/ar/payments/{id}/cancel",
            post(ar_payment_handler::cancel_payment),
        )
        .with_state(state)
        .layer(from_fn_with_state(auth, inject_auth))
}

async fn send(app: &Router, method: Method, uri: &str) -> (StatusCode, Json) {
    let req = Request::builder()
        .method(method)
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
            "{uri}: 期望 JSON 信封（err={e}），body={}…",
            String::from_utf8_lossy(&bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    });
    (status, parsed)
}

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

fn assert_ok(status: StatusCode, v: &Json, case: &str) {
    assert_eq!(status, StatusCode::OK, "{case}: 应放行: {v}");
    assert!(v.get("data").is_some(), "{case}: 成功信封缺 data: {v}");
}

fn dec(value: &str) -> Decimal {
    Decimal::from_str(value).expect("测试金额必须是合法 Decimal")
}

async fn seed_user(db: &sea_orm::DatabaseConnection, id: i32) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO users (id, username, password_hash, is_active, is_totp_enabled, department_id, created_at, updated_at)
           VALUES ($1, $2, $3, TRUE, FALSE, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![id.into(), format!("ar-scope-{id}").into(), "x".repeat(60).into()],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子用户 {id} 插入失败: {e}"));
}

async fn seed_customer(db: &sea_orm::DatabaseConnection) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO customers (id, customer_code, customer_name, credit_limit, payment_terms, status, customer_type, owner_id, created_at, updated_at)
           VALUES ($1, $2, $3, 0, 30, 'active', 'retail', $4, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            CUSTOMER_ID.into(),
            "AR-SCOPE-C01".to_string().into(),
            "收款范围锁客户".to_string().into(),
            OWNER_A.into(),
        ],
    ))
    .await
    .expect("种子客户插入失败（ar_collections FK 前置）");
}

async fn seed_payment(
    db: &sea_orm::DatabaseConnection,
    id: i32,
    collection_no: &str,
    owner: i32,
    amount: &str,
) {
    let now = Utc::now();
    ar_collection::ActiveModel {
        id: Set(id),
        collection_no: Set(collection_no.to_string()),
        collection_date: Set(NaiveDate::from_ymd_opt(2026, 12, 1).expect("测试日期合法")),
        customer_id: Set(CUSTOMER_ID),
        customer_name: Set(Some("收款范围锁客户".to_string())),
        collection_amount: Set(dec(amount)),
        collection_method: Set(Some("BANK_TRANSFER".to_string())),
        bank_account: Set(None),
        check_no: Set(None),
        remark: Set(None),
        request_id: Set(None),
        request_no: Set(None),
        status: Set(COLLECTION_PENDING.to_string()),
        confirmed_by: Set(None),
        confirmed_at: Set(None),
        created_by: Set(owner),
        created_at: Set(now),
        updated_at: Set(now),
    }
    .insert(db)
    .await
    .unwrap_or_else(|e| panic!("种子收款单 {id} 插入失败: {e}"));
}

async fn payment_row(db: &sea_orm::DatabaseConnection, id: i32) -> ar_collection::Model {
    ar_collection::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap_or_else(|e| panic!("读取收款单 {id} 失败: {e}"))
        .unwrap_or_else(|| panic!("收款单 {id} 不存在"))
}

fn assert_row_unchanged(before: &ar_collection::Model, after: &ar_collection::Model, case: &str) {
    assert_eq!(after.status, before.status, "{case}: 状态漂移: {after:?}");
    assert_eq!(
        after.collection_amount, before.collection_amount,
        "{case}: 金额漂移: {after:?}"
    );
    assert_eq!(
        after.confirmed_by, before.confirmed_by,
        "{case}: 确认人漂移: {after:?}"
    );
    assert_eq!(
        after.confirmed_at, before.confirmed_at,
        "{case}: 确认时间漂移: {after:?}"
    );
    assert_eq!(
        after.updated_at, before.updated_at,
        "{case}: 更新时间漂移: {after:?}"
    );
}

#[tokio::test]
async fn confirm_and_cancel_enforce_owner_scope_with_zero_drift() {
    let db = setup_test_db().await;
    seed_user(&db, OWNER_A).await;
    seed_user(&db, OWNER_B).await;
    seed_customer(&db).await;
    seed_payment(&db, PAYMENT_A, "AR-SCOPE-401", OWNER_A, AMOUNT_A).await;
    seed_payment(&db, PAYMENT_B, "AR-SCOPE-402", OWNER_B, AMOUNT_B).await;
    let db = Arc::new(db);

    let a_self = build_app(&db, auth_for(OWNER_A, "self", None));
    let b_self = build_app(&db, auth_for(OWNER_B, "self", None));
    let b_dept_outside = build_app(&db, auth_for(OWNER_B, "dept", Some(&[OWNER_B])));
    let all = build_app(&db, auth_for(OWNER_B, "all", None));

    let before_a = payment_row(&db, PAYMENT_A).await;

    // ① self 跨 owner 确认/取消：均 403，且 DB 完全不漂移。
    let (status, body) = send(
        &b_self,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_A}/confirm"),
    )
    .await;
    assert_forbidden(status, &body, "self B 跨 owner 确认");
    assert_row_unchanged(
        &before_a,
        &payment_row(&db, PAYMENT_A).await,
        "self B 跨 owner 确认",
    );

    let (status, body) = send(
        &b_self,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_A}/cancel"),
    )
    .await;
    assert_forbidden(status, &body, "self B 跨 owner 取消");
    assert_row_unchanged(
        &before_a,
        &payment_row(&db, PAYMENT_A).await,
        "self B 跨 owner 取消",
    );

    // ② dept 可见集不含目标 owner 时同样 403（ar_collection 无 department_id，成员集合语义）。
    let (status, body) = send(
        &b_dept_outside,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_A}/confirm"),
    )
    .await;
    assert_forbidden(status, &body, "dept 范围外确认");
    assert_row_unchanged(
        &before_a,
        &payment_row(&db, PAYMENT_A).await,
        "dept 范围外确认",
    );

    // ③ 本人确认放行；确认态下跨账号取消仍是 403，证明归属门先于状态门。
    let (status, body) = send(
        &a_self,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_A}/confirm"),
    )
    .await;
    assert_ok(status, &body, "owner A 确认本人收款");
    let confirmed = payment_row(&db, PAYMENT_A).await;
    assert_eq!(
        confirmed.status, COLLECTION_CONFIRMED,
        "本人确认应落 confirmed"
    );
    assert_eq!(
        confirmed.collection_amount,
        dec(AMOUNT_A),
        "本人确认金额不应变化"
    );
    assert_eq!(confirmed.confirmed_by, Some(OWNER_A), "确认人应为登录者");

    let (status, body) = send(
        &b_self,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_A}/cancel"),
    )
    .await;
    assert_forbidden(status, &body, "self B 对已确认他人收款取消");
    let after_confirmed = payment_row(&db, PAYMENT_A).await;
    assert_eq!(
        after_confirmed.status, COLLECTION_CONFIRMED,
        "越权取消不得改状态"
    );
    assert_eq!(
        after_confirmed.collection_amount,
        dec(AMOUNT_A),
        "越权取消不得改金额"
    );

    // ④ all 可读全域，取消本人可见的 B 行应放行；self B 取消本人行同样放行。
    let (status, body) = send(
        &b_self,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_B}/cancel"),
    )
    .await;
    assert_ok(status, &body, "self B 取消本人收款");
    let cancelled = payment_row(&db, PAYMENT_B).await;
    assert_eq!(
        cancelled.status, COLLECTION_CANCELLED,
        "本人取消应落 cancelled"
    );
    assert_eq!(
        cancelled.collection_amount,
        dec(AMOUNT_B),
        "本人取消金额不应变化"
    );

    let (status, body) = send(
        &all,
        Method::POST,
        &format!("/erp/ar/payments/{PAYMENT_A}/confirm"),
    )
    .await;
    // PAYMENT_A 已 confirmed，all 能过归属门但会撞业务状态门（400），不是 403。
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "all 应越过归属门进入状态门: {body}"
    );
    assert_eq!(body["code"], json!("BAD_REQUEST"), "状态门错误码: {body}");
}
