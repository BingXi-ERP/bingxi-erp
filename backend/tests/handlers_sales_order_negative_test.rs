//! 销售订单 Handler 负路径（4xx）回归测试
//!
//! 覆盖 `handlers/sales_order_handler.rs` 中**不触库**的拒绝分支：
//! `validate()` / 空白理由门 / `Path<i32>` 解码均发生在
//! `SalesService::new(...)` 之前，故用 `AppState::default()`（mock DB）即可。
//! 1. `get_order` 路径 ID 非数值 → 400 + `VALIDATION_ERROR`（提取器拒绝归一）
//! 2. `create_order` 客户 ID = 0 → 400 + `VALIDATION_ERROR`（range 规则）
//! 3. `create_order` 明细为空数组 → 400 + `VALIDATION_ERROR`（至少一行明细）
//! 4. `reject_order` 理由纯空白 → 400 + `VALIDATION_ERROR`（trim 后为空的显式门）
//! 5. `reject_order` 理由空串 → 400 + `VALIDATION_ERROR`（validator min=1）
//! 6. 匿名创建 → 401 + `UNAUTHORIZED`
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
use bingxi_backend::handlers::sales_order_handler::{create_order, get_order, reject_order};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::trace_context::catch_panic_middleware;
use bingxi_backend::utils::error::{CODE_UNAUTHORIZED, REQUEST_DECODING_PUBLIC};
use serde_json::{Value, json};
use tower::ServiceExt;

const ORDERS: &str = "/api/v1/erp/sales/orders";

/// 测试用认证上下文（拒绝分支在鉴权之后、触库之前）
fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 21,
        username: "so_negative_user".to_string(),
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
        .route(ORDERS, post(create_order))
        .route("/api/v1/erp/sales/orders/{id}", get(get_order))
        .route("/api/v1/erp/sales/orders/{id}/reject", post(reject_order))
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

/// 查询销售订单：路径 ID 非数值，提取器拒绝被归一为 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 查询销售订单_路径ID非数值时_返回400且信封为提取器规则() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(&app, Method::GET, "/api/v1/erp/sales/orders/abc", None).await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], REQUEST_DECODING_PUBLIC, "原始响应: {text}");
}

/// 创建销售订单：客户 ID = 0 违反 `range(min = 1)` → 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 创建销售订单_客户ID为零时_返回400且提示客户ID非法() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::POST,
        ORDERS,
        Some(json!({
            "customer_id": 0,
            "items": [
                {
                    "product_id": 1,
                    "product_name": "测试面料",
                    "unit": "米",
                    "quantity": "10",
                    "unit_price": "5.00"
                }
            ]
        })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], "客户ID必须大于0", "原始响应: {text}");
}

/// 创建销售订单：明细为空数组，触发 `length(min = 1)` → 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 创建销售订单_明细为空时_返回400且提示至少一行明细() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::POST,
        ORDERS,
        Some(json!({
            "customer_id": 1,
            "items": []
        })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], "订单项不能为空", "原始响应: {text}");
}

/// 拒绝销售订单：理由为纯空白，trim 后显式门拦截 → 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 拒绝销售订单_理由纯空白时_返回400且提示理由不能为空() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::POST,
        "/api/v1/erp/sales/orders/1/reject",
        Some(json!({ "reason": "   " })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], "审批拒绝理由不能为空", "原始响应: {text}");
}

/// 拒绝销售订单：理由空串，validator min=1 拦截 → 400
#[tokio::test]
#[allow(non_snake_case)]
async fn 拒绝销售订单_理由空串时_返回400且提示理由不能为空() {
    let app = build_app(Some(make_auth()));
    let (status, body, text) = send(
        &app,
        Method::POST,
        "/api/v1/erp/sales/orders/1/reject",
        Some(json!({ "reason": "" })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "原始响应: {text}");
    assert_eq!(body["code"], "VALIDATION_ERROR", "原始响应: {text}");
    assert_eq!(body["message"], "拒绝原因不能为空", "原始响应: {text}");
}

/// 创建销售订单：匿名（缺 AuthContext）→ 401
#[tokio::test]
#[allow(non_snake_case)]
async fn 创建销售订单_匿名访问时_返回401且不泄露内部细节() {
    let app = build_app(None);
    let (status, body, text) = send(
        &app,
        Method::POST,
        ORDERS,
        Some(json!({
            "customer_id": 1,
            "items": [
                {
                    "product_id": 1,
                    "product_name": "测试面料",
                    "unit": "米",
                    "quantity": "10",
                    "unit_price": "5.00"
                }
            ]
        })),
    )
    .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED, "原始响应: {text}");
    assert_eq!(body["code"], CODE_UNAUTHORIZED, "原始响应: {text}");
    // 匿名访问由 AuthRejection（middleware/auth_context.rs:231）原样外显固定字面量，
    // 不走 AppError 脱敏——不能用 UNAUTHORIZED_PUBLIC（"未授权"），必须逐字符对齐完整文案。
    assert_eq!(body["message"], "未授权：缺少认证信息", "原始响应: {text}");
}
