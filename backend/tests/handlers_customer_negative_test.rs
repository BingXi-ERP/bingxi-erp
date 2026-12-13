//! 客户 Handler 负路径（4xx）回归测试
//!
//! 覆盖 `handlers/customer_handler.rs` 中**不触库**的拒绝分支：`payload.validate()`、
//! 信用额度解析与 `customer_type` 词表校验都发生在 `CustomerService::new(...)` 之前，
//! 故用 `AppState::default()`（mock DB）即可，不需要真库夹具。
//! 1. `create_customer` `customer_type` 越界 → 400 + `VALIDATION_ERROR`
//!    （`constants::customer_type::ALLOWED` 五值是渠道 token，分层词/自造词一律拒绝）
//! 2. `create_customer` 邮箱格式非法 → 400 + `VALIDATION_ERROR`
//! 3. `create_customer` 信用额度非数字 → 400 + `VALIDATION_ERROR`
//!    （历史 `ok().unwrap_or(ZERO)` 会把非法输入静默洗成 0）
//! 4. `get_customer` 路径 ID 非数值 → 400 + `VALIDATION_ERROR`（提取器拒绝归一）
//! 5. 匿名创建 → 401 + `UNAUTHORIZED`

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::{Next, from_fn, from_fn_with_state},
    response::Response,
    routing::{get, post},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::customer_handler::{create_customer, get_customer};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::trace_context::catch_panic_middleware;
use bingxi_backend::utils::error::{CODE_UNAUTHORIZED, REQUEST_DECODING_PUBLIC};
use serde_json::{Value, json};
use tower::ServiceExt;

const CUSTOMERS: &str = "/api/v1/erp/crm/customers";

/// 测试用认证上下文（拒绝分支在鉴权之后、触库之前）
fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 13,
        username: "customer_negative_user".to_string(),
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
        .route(CUSTOMERS, post(create_customer))
        .route("/api/v1/erp/crm/customers/{id}", get(get_customer))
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

/// 创建客户：`customer_type` 不在渠道词表内 → 400（不得静默兜底成 other）
#[tokio::test]
async fn customer_create_invalid_type_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        CUSTOMERS,
        Some(json!({
            "customer_name": "越界类型客户",
            "customer_type": "火星客户"
        })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "客户类型越界应在建单前拒绝为 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("customer_type: invalid_customer_type"),
        "自定义校验器无 message 时应回落到「字段名: 规则码」，实际响应: {text}"
    );
}

/// 创建客户：邮箱格式非法 → 400
#[tokio::test]
async fn customer_create_invalid_email_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        CUSTOMERS,
        Some(json!({
            "customer_name": "邮箱非法客户",
            "contact_email": "not-an-email"
        })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "邮箱格式非法应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(body["message"], json!("邮箱格式不正确"), "实际响应: {text}");
}

/// 创建客户：信用额度非数字 → 400（不得被洗成 0 元额度）
#[tokio::test]
async fn customer_create_invalid_credit_limit_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        CUSTOMERS,
        Some(json!({
            "customer_name": "额度非法客户",
            "credit_limit": "abc"
        })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "信用额度非数字应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    let message = body["message"].as_str().unwrap_or("");
    assert!(
        message.starts_with("信用额度格式错误："),
        "拒绝文案必须点名字段与外显原因（rust_decimal 原文除外），实际: {text}"
    );
}

/// 详情：路径 ID 非数值 → `Path<i32>` 解码拒绝被归一为 400 信封
#[tokio::test]
async fn customer_get_non_numeric_path_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{CUSTOMERS}/abc"),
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

/// 匿名创建客户 → 缺 `AuthContext` 提取器拒绝 → 401
#[tokio::test]
async fn customer_create_anonymous_returns_401_unauthorized() {
    let (status, body, text) = send(
        &build_app(None),
        Method::POST,
        CUSTOMERS,
        Some(json!({ "customer_name": "匿名客户" })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "匿名创建客户应 401，实际响应: {text}"
    );
    assert_eq!(body["code"], json!(CODE_UNAUTHORIZED), "实际响应: {text}");
}
