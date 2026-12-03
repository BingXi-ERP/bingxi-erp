//! CRM 加权销售预测端点的行级数据范围真库 HTTP 契约锁。
//!
//! 被测端点：`crm_handler::get_weighted_forecast`，生产挂载在
//! `/api/v1/erp/crm/opportunities/weighted-forecast`；本测按既有契约测惯例在 `/erp`
//! 前缀下直挂 handler，身份经 `inject_auth` 注入，完整认证/RBAC 归 E2E 层。
//!
//! 判红根因（修复前为何必红）：handler 以 `_auth` 丢弃身份，service 只按调用方可传的
//! `owner_id` 过滤；该函数是聚合读端点，没有按资源 ID 的单点门，因此范围外调用方只需
//! 传任意 `owner_id` 就能把全公司商机明细、金额和赢率全部拉走。修复后必须先按当前
//! 身份应用 `apply_department_scope`，再把 `owner_id` 作为**范围内**附加过滤条件。
//!
//! 判据（聚合端点没有资源 ID，越权口径是“结果集恒空”，不是伪造 403）：
//! ① self 无附加过滤 → 只见本人商机；self 传他人 owner_id → 2xx 但 0 行、0 汇总；
//! ② dept 可见本部门成员全部商机，范围外部门 0 行；
//! ③ all 可见全部，但传 owner_id 时仍只能得到该归属人的范围内明细。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL` 直接
//! panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。用户、客户、
//! 商机均为本测自建，不依赖迁移种子 id；商机 stage/status 按写入方权威大写词表落库。

mod test_common;

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::{Next, from_fn_with_state},
    response::Response,
    routing::get,
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::crm_handler::get_weighted_forecast;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::crm_opportunity;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, Set, Statement};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use tower::ServiceExt;

const USER_A: i32 = 50;
const USER_B: i32 = 60;
const USER_OUTSIDE: i32 = 70;
const DEPT_A: i32 = 1;
const DEPT_OUTSIDE: i32 = 2;
const OPP_A: i32 = 501;
const OPP_B: i32 = 502;

fn auth_for(
    user_id: i32,
    scope: &str,
    dept_ids: Option<&str>,
    dept_member_user_ids: Option<&str>,
) -> AuthContext {
    AuthContext {
        user_id,
        username: format!("weighted-forecast-user-{user_id}"),
        role_id: Some(2),
        department_id: Some(if user_id == USER_OUTSIDE {
            DEPT_OUTSIDE
        } else {
            DEPT_A
        }),
        data_scope: Some(scope.to_string()),
        dept_ids: dept_ids.map(|csv| Arc::new(csv.to_string())),
        dept_member_user_ids: dept_member_user_ids.map(|csv| Arc::new(csv.to_string())),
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
            "/erp/crm/opportunities/weighted-forecast",
            get(get_weighted_forecast),
        )
        .with_state(state)
        .layer(from_fn_with_state(auth, inject_auth))
}

async fn forecast(app: &Router, owner_id: Option<i32>) -> (StatusCode, Json) {
    let uri = match owner_id {
        Some(id) => format!("/erp/crm/opportunities/weighted-forecast?owner_id={id}"),
        None => "/erp/crm/opportunities/weighted-forecast".to_string(),
    };
    let req = Request::builder()
        .method(Method::GET)
        .uri(&uri)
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

async fn exec(db: &sea_orm::DatabaseConnection, sql: &str) {
    db.execute_unprepared(sql)
        .await
        .unwrap_or_else(|e| panic!("种子执行失败: {e}\nSQL: {sql}"));
}

fn ts() -> DateTime<Utc> {
    NaiveDate::from_ymd_opt(2026, 12, 1)
        .expect("种子日期非法")
        .and_hms_opt(0, 0, 0)
        .expect("种子时间非法")
        .and_utc()
}

async fn insert_opp(
    db: &sea_orm::DatabaseConnection,
    id: i32,
    owner_id: i32,
    owner_name: &str,
    estimated: i64,
) {
    let created_at = ts();
    crm_opportunity::ActiveModel {
        id: Set(id),
        opportunity_no: Set(format!("WF-{id}")),
        opportunity_name: Set(format!("加权预测商机-{id}")),
        customer_id: Set(1),
        lead_id: Set(None),
        opportunity_type: Set(Some("NEW".to_string())),
        opportunity_stage: Set(Some("QUALIFICATION".to_string())),
        win_probability: Set(Some(Decimal::from(10))),
        estimated_amount: Set(Some(Decimal::from(estimated))),
        actual_amount: Set(None),
        currency: Set(Some("CNY".to_string())),
        expected_close_date: Set(Some(created_at.date_naive())),
        actual_close_date: Set(None),
        product_ids: Set(None),
        product_names: Set(None),
        product_desc: Set(None),
        owner_id: Set(owner_id),
        department_id: Set(Some(DEPT_A)),
        owner_name: Set(owner_name.to_string()),
        last_follow_up_date: Set(None),
        next_follow_up_date: Set(None),
        follow_up_plan: Set(None),
        competitor_names: Set(None),
        competitive_advantage: Set(None),
        opportunity_status: Set(Some("OPEN".to_string())),
        won_reason: Set(None),
        lost_reason: Set(None),
        priority: Set(None),
        rating: Set(None),
        tags: Set(None),
        created_at: Set(Some(created_at)),
        updated_at: Set(Some(created_at)),
        created_by: Set(Some(owner_id)),
        updated_by: Set(Some(owner_id)),
    }
    .insert(db)
    .await
    .unwrap_or_else(|e| panic!("商机种子插入失败 id={id}: {e}"));
}

async fn seeded_db() -> Arc<sea_orm::DatabaseConnection> {
    let db = test_common::setup_test_db().await;
    // users 是商机 owner 的父行；trg_crm_opportunity_dept 按 owner 的 department_id
    // 回填行部门，dept 分支可见集依赖其为 DEPT_A。
    exec(
        &db,
        "INSERT INTO users (id,username,password_hash,is_active,is_totp_enabled,department_id,created_at,updated_at) VALUES
         (50,'weighted_forecast_a','x',TRUE,FALSE,1,'2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (60,'weighted_forecast_b','x',TRUE,FALSE,1,'2026-12-01T00:00:00Z','2026-12-01T00:00:00Z')",
    )
    .await;
    // crm_opportunity.customer_id 是真 FK，必须自建父行。
    exec(
        &db,
        "INSERT INTO customers (id,customer_code,customer_name,credit_limit,payment_terms,
         status,customer_type,owner_id,created_at,updated_at) VALUES
         (1,'CUS-WF-001','加权预测契约客户',0,30,'active','retail',50,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z')",
    )
    .await;
    insert_opp(&db, OPP_A, USER_A, "业务员A", 1_000).await;
    insert_opp(&db, OPP_B, USER_B, "业务员B", 2_000).await;
    Arc::new(db)
}

fn assert_ok(status: StatusCode, v: &Json, case: &str) {
    assert_eq!(status, StatusCode::OK, "{case}: 应放行: {v}");
    assert!(v.get("data").is_some(), "{case}: 成功信封缺 data: {v}");
}

fn detail_ids(v: &Json, case: &str) -> Vec<i32> {
    let details = v["data"]["details"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: data.details 必须是数组: {v}"));
    details
        .iter()
        .map(|d| {
            d["opportunity_id"]
                .as_i64()
                .unwrap_or_else(|| panic!("{case}: detail 缺 opportunity_id: {d}"))
                as i32
        })
        .collect()
}

fn decimal_value(v: &Json, key: &str, case: &str) -> f64 {
    let raw = v["data"][key]
        .as_str()
        .unwrap_or_else(|| panic!("{case}: data.{key} 必须是 Decimal JSON 字符串: {v}"));
    raw.parse::<f64>()
        .unwrap_or_else(|e| panic!("{case}: data.{key} 无法解析为数值（err={e}）: {v}"))
}

fn assert_forecast(v: &Json, case: &str, expected: &[i32]) {
    let ids = detail_ids(v, case);
    let mut ids = ids;
    ids.sort_unstable();
    assert_eq!(ids, expected, "{case}: 详情归属集合错配: {v}");
    let expected_count = expected.len() as i64;
    assert_eq!(
        v["data"]["total_opportunities"],
        json!(expected_count),
        "{case}: 商机总数错配: {v}"
    );
    let expected_estimated: f64 = expected
        .iter()
        .map(|id| if *id == OPP_A { 1_000.0 } else { 2_000.0 })
        .sum();
    assert_eq!(
        decimal_value(v, "total_estimated_amount", case),
        expected_estimated,
        "{case}: 预估金额汇总错配: {v}"
    );
    let expected_weighted = expected_estimated * 0.1;
    assert_eq!(
        decimal_value(v, "total_weighted_amount", case),
        expected_weighted,
        "{case}: 加权金额汇总错配: {v}"
    );
}

#[tokio::test]
async fn weighted_forecast_self_scope_cannot_cross_owner_filter() {
    let db = seeded_db().await;

    let a_self = build_app(&db, auth_for(USER_A, "self", None, None));
    let b_self = build_app(&db, auth_for(USER_B, "self", None, None));

    let (status, body) = forecast(&a_self, None).await;
    assert_ok(status, &body, "self A 无附加过滤");
    assert_forecast(&body, "self A 无附加过滤", &[OPP_A]);

    let (status, body) = forecast(&b_self, None).await;
    assert_ok(status, &body, "self B 无附加过滤");
    assert_forecast(&body, "self B 无附加过滤", &[OPP_B]);

    // 聚合端点无资源 ID，范围外 owner_id 的正确口径是结果集恒空而不是 403。
    let (status, body) = forecast(&a_self, Some(USER_B)).await;
    assert_ok(status, &body, "self A 跨 owner_id");
    assert_forecast(&body, "self A 跨 owner_id", &[]);
    assert_eq!(
        decimal_value(&body, "total_weighted_amount", "self A 跨 owner_id"),
        0.0,
        "self A 跨 owner_id 不得泄露加权金额: {body}"
    );
}

#[tokio::test]
async fn weighted_forecast_dept_and_all_scope_respect_owner_filter() {
    let db = seeded_db().await;

    let dept_member = build_app(&db, auth_for(USER_A, "dept", Some("1"), Some("50,60")));
    let dept_outside = build_app(&db, auth_for(USER_OUTSIDE, "dept", Some("2"), Some("70")));
    let all = build_app(&db, auth_for(USER_OUTSIDE, "all", None, None));

    let (status, body) = forecast(&dept_member, None).await;
    assert_ok(status, &body, "dept 成员无附加过滤");
    assert_forecast(&body, "dept 成员无附加过滤", &[OPP_A, OPP_B]);

    let (status, body) = forecast(&dept_outside, None).await;
    assert_ok(status, &body, "dept 范围外无附加过滤");
    assert_forecast(&body, "dept 范围外无附加过滤", &[]);

    let (status, body) = forecast(&all, None).await;
    assert_ok(status, &body, "all 无附加过滤");
    assert_forecast(&body, "all 无附加过滤", &[OPP_A, OPP_B]);

    let (status, body) = forecast(&all, Some(USER_B)).await;
    assert_ok(status, &body, "all 附加 owner_id");
    assert_forecast(&body, "all 附加 owner_id", &[OPP_B]);
}
