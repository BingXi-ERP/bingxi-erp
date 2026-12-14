//! 应收单 Handler 负路径（4xx）回归测试
//!
//! 覆盖 `handlers/ar_invoice_handler.rs` 中**不触库**的拒绝分支：
//! `invoice_date`/`due_date` 的 `parse()` 与 `Path<i32>` 解码均发生在
//! `ArInvoiceService::new(...)` 之前，故用 `AppState::default()`（mock DB）即可。
//! 1. `get_ar_invoice` 路径 ID 非数值 → 400 + `VALIDATION_ERROR`（提取器拒绝归一）
//! 2. `create_ar_invoice` invoice_date 格式非法 → 400 + `VALIDATION_ERROR`
//! 3. `create_ar_invoice` due_date 格式非法 → 400 + `VALIDATION_ERROR`
//! 4. 匿名创建 → 401 + `UNAUTHORIZED`
//!
//! 断言口径：HTTP 状态码 + 信封 `code` + 该分支自己的中文拒绝文案。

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
use bingxi_backend::handlers::ar_invoice_handler::{create_ar_invoice, get_ar_invoice};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::trace_context::catch_panic_middleware;
use bingxi_backend::utils::error::{CODE_UNAUTHORIZED, REQUEST_DECODING_PUBLIC};
use serde_json::{Value, json};
use tower::ServiceExt;

const AR_INVOICES: &str = "/api/v1/erp/finance/ar/invoices";

/// 测试用认证上下文（拒绝分支在鉴权之后、触库之前）
fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 31,
        username: "ar_negative_user".to_string(),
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
        .route(AR_INVOICES, post(create_ar_invoice))
        .route("/api/v1/erp/finance/ar/invoices/{id}", get(get_ar_invoice))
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

/// 查询应收单：路径 ID 非数值，提取器拒绝被归一为 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 查询应收单_路径ID非数值时_返回400且信封为提取器规则() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::GET,
        "/api/v1/erp/finance/ar/invoices/abc",
        None,
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], REQUEST_DECODING_PUBLIC, "原始响应: {text}");
}

/// 创建应收单：invoice_date 不可解析 → 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 创建应收单_发票日期格式非法时_返回400且提示日期格式错误() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::POST,
        AR_INVOICES,
        Some(json!({
            "customer_id": 1,
            "invoice_date": "not-a-date"
        })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], "应收单日期格式错误", "原始响应: {text}");
}

/// 创建应收单：due_date 不可解析 → 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 创建应收单_到期日格式非法时_返回400且提示到期日格式错误() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::POST,
        AR_INVOICES,
        Some(json!({
            "customer_id": 1,
            "due_date": "2026/99/99"
        })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], "到期日格式错误", "原始响应: {text}");
}

/// 创建应收单：匿名（缺 AuthContext）→ 401
#[tokio::test]
#[allow(non_snake_case)]
async fn 创建应收单_匿名访问时_返回401且不泄露内部细节() {
    let app = build_app(None);
    let (status, body, text) = send(
        &app,
        Method::POST,
        AR_INVOICES,
        Some(json!({
            "customer_id": 1,
            "invoice_date": "2026-01-01"
        })),
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED, "原始响应: {text}");
    assert_eq!(body["code"], CODE_UNAUTHORIZED, "原始响应: {text}");
    // 匿名访问由 AuthRejection（middleware/auth_context.rs:231）原样外显固定字面量，
    // 不走 AppError 脱敏——不能用 UNAUTHORIZED_PUBLIC（"未授权"），必须逐字符对齐完整文案。
    assert_eq!(body["message"], "未授权：缺少认证信息", "原始响应: {text}");
}
