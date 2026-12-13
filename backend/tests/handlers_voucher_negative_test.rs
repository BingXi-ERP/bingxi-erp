//! 凭证 Handler 负路径（4xx）回归测试
//!
//! 覆盖 `handlers/voucher_handler.rs` 中**不触库**的拒绝分支，全部在
//! `VoucherService::new(...)` 之前完成判定，因此用 `AppState::default()`
//! （mock DB）即可跑通，不需要真库夹具：
//! 1. `create_voucher` 凭证日期不可解析 → 400 + `VALIDATION_ERROR`（脱敏文案）
//! 2. `update_voucher` 凭证日期不可解析 → 400 + `VALIDATION_ERROR`
//! 3. `export_vouchers` 起始日期不可解析 → 400 + `VALIDATION_ERROR`
//!    （历史写法 `parse().ok()` 会把非法日期静默吞成 None，导出退化为全量）
//! 4. `get_voucher` 路径 ID 非数值 → 提取器拒绝被 `catch_panic_middleware`
//!    归一为 400 + `VALIDATION_ERROR` + 固定公开规则文案（不是 axum 纯文本）
//! 5. 匿名创建（缺 `AuthContext`）→ 401 + `UNAUTHORIZED`
//!
//! 断言口径：HTTP 状态码 + 信封 `code`，日期类分支再钉 `message`，避免只判 `is_err()`。

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::{Next, from_fn, from_fn_with_state},
    response::Response,
    routing::{get, post, put},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::voucher_handler::{
    create_voucher, export_vouchers, get_voucher, update_voucher,
};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::trace_context::catch_panic_middleware;
use bingxi_backend::utils::error::{CODE_UNAUTHORIZED, REQUEST_DECODING_PUBLIC};
use bingxi_backend::utils::messages::err_msg;
use serde_json::{Value, json};
use tower::ServiceExt;

const VOUCHERS: &str = "/api/v1/erp/finance/vouchers";

/// 测试用认证上下文（不查角色/部门表，拒绝分支在鉴权之后、触库之前）
fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 7,
        username: "voucher_negative_user".to_string(),
        role_id: Some(2),
        department_id: Some(1),
        data_scope: Some("all".to_string()),
        dept_ids: None,
        dept_member_user_ids: None,
    }
}

/// 按需注入 `AuthContext`：传 `None` 即模拟匿名请求（提取器直接 401）
async fn inject_optional_auth(
    State(auth): State<Option<AuthContext>>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    if let Some(auth) = auth {
        request.extensions_mut().insert(auth);
    }
    next.run(request).await
}

/// 构建最小 Router：真实 handler + 可选 AuthContext + 提取器拒绝归一层
fn build_app(auth: Option<AuthContext>) -> Router {
    Router::new()
        .route(VOUCHERS, post(create_voucher))
        .route(
            "/api/v1/erp/finance/vouchers/{id}",
            put(update_voucher).get(get_voucher),
        )
        .route("/api/v1/erp/finance/vouchers/export", get(export_vouchers))
        .with_state(AppState::default())
        .layer(from_fn_with_state(auth, inject_optional_auth))
        .layer(from_fn(catch_panic_middleware))
}

/// 发一次请求，返回 (状态码, 信封 JSON, 原始文本)
async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).expect("请求构造失败"))
        .await
        .expect("执行请求失败");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("响应体应可读");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let json = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    (status, json, text)
}

/// 创建凭证：`voucher_date` 不是合法日期 → 400，且在触库前拒绝
#[tokio::test]
async fn voucher_create_invalid_date_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        VOUCHERS,
        Some(json!({
            "voucher_type": "记账凭证",
            "voucher_date": "2026-02-30",
            "items": []
        })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "凭证日期非法应在建单前拒绝为 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!(err_msg::VALIDATION_PUBLIC),
        "日期解析失败携带 chrono 原文，出参必须脱敏，实际响应: {text}"
    );
}

/// 更新凭证：`voucher_date` 不可解析 → 400（不得静默忽略该字段继续更新）
#[tokio::test]
async fn voucher_update_invalid_date_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::PUT,
        &format!("{VOUCHERS}/1"),
        Some(json!({ "voucher_date": "not-a-date" })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "更新凭证日期非法应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!(err_msg::VALIDATION_PUBLIC),
        "实际响应: {text}"
    );
}

/// 导出凭证：`start_date` 不可解析 → 400（原 `parse().ok()` 会静默导出全量）
#[tokio::test]
async fn voucher_export_invalid_start_date_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{VOUCHERS}/export?start_date=2026-99-99"),
        None,
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "导出起始日期非法应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!(err_msg::VALIDATION_PUBLIC),
        "实际响应: {text}"
    );
}

/// 详情：路径 ID 非数值 → `Path<i32>` 解码拒绝被归一为 400 信封
#[tokio::test]
async fn voucher_get_non_numeric_path_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{VOUCHERS}/abc"),
        None,
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "路径 ID 非数值应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!(REQUEST_DECODING_PUBLIC),
        "提取器拒绝必须换成固定公开文案（不外显 serde 原文），实际响应: {text}"
    );
}

/// 匿名创建凭证 → 缺 `AuthContext` 提取器拒绝 → 401
#[tokio::test]
async fn voucher_create_anonymous_returns_401_unauthorized() {
    let (status, body, text) = send(
        &build_app(None),
        Method::POST,
        VOUCHERS,
        Some(json!({
            "voucher_type": "记账凭证",
            "voucher_date": "2026-01-05",
            "items": []
        })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "匿名创建凭证应 401，实际响应: {text}"
    );
    assert_eq!(body["code"], json!(CODE_UNAUTHORIZED), "实际响应: {text}");
}
