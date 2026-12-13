//! 采购订单 Handler 负路径（4xx）回归测试
//!
//! 覆盖 `handlers/purchase_order_handler.rs` 中**不触库**的拒绝分支：
//! 入参 `validate()`、空白理由门与 `Path<i32>` 解码都发生在
//! `PurchaseOrderService::new(...)` 之前，故用 `AppState::default()`（mock DB）即可。
//! 1. `create_order` 供应商 ID = 0 → 400 + `VALIDATION_ERROR`（range 规则）
//! 2. `create_order` 明细为空数组 → 400 + `VALIDATION_ERROR`（至少一行明细）
//! 3. `reject_order` 理由纯空白 → 400 + `VALIDATION_ERROR`（trim 后为空的显式门）
//! 4. `reject_order` 理由空串 → 400 + `VALIDATION_ERROR`（validator min=1）
//! 5. `get_order` 路径 ID 非数值 → 400 + `VALIDATION_ERROR`（提取器拒绝归一）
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
use bingxi_backend::handlers::purchase_order_handler::{create_order, get_order, reject_order};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::trace_context::catch_panic_middleware;
use bingxi_backend::utils::error::{CODE_UNAUTHORIZED, REQUEST_DECODING_PUBLIC};
use serde_json::{Value, json};
use tower::ServiceExt;

const ORDERS: &str = "/api/v1/erp/purchase/orders";

/// 测试用认证上下文（拒绝分支在鉴权之后、触库之前）
fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 11,
        username: "po_negative_user".to_string(),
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
        .route("/api/v1/erp/purchase/orders/{id}", get(get_order))
        .route(
            "/api/v1/erp/purchase/orders/{id}/reject",
            post(reject_order),
        )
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

/// 创建采购订单：供应商 ID = 0 违反 `range(min = 1)` → 400
#[tokio::test]
async fn po_create_zero_supplier_id_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        ORDERS,
        Some(json!({ "supplier_id": 0, "order_date": "2026-01-05" })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "供应商 ID 为 0 应在建单前拒绝为 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("供应商ID必须大于0"),
        "实际响应: {text}"
    );
}

/// 创建采购订单：`items: []` 违反「至少一行明细」→ 400（不得落一张零明细订单）
#[tokio::test]
async fn po_create_empty_items_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        ORDERS,
        Some(json!({
            "supplier_id": 1,
            "order_date": "2026-01-05",
            "items": []
        })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "零明细采购订单应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("订单至少需要一行明细"),
        "实际响应: {text}"
    );
}

/// 拒绝采购订单：理由纯空白 → 400（validator 的 min=1 拦不住空白，trim 门必须在）
#[tokio::test]
async fn po_reject_blank_reason_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        &format!("{ORDERS}/1/reject"),
        Some(json!({ "reason": "   " })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "纯空白拒绝理由应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("审批拒绝理由不能为空"),
        "实际响应: {text}"
    );
}

/// 拒绝采购订单：理由空串 → 400（validator `length(min = 1)`）
#[tokio::test]
async fn po_reject_empty_reason_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::POST,
        &format!("{ORDERS}/1/reject"),
        Some(json!({ "reason": "" })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "空拒绝理由应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("拒绝原因不能为空且最长255字符"),
        "实际响应: {text}"
    );
}

/// 详情：路径 ID 非数值 → `Path<i32>` 解码拒绝被归一为 400 信封
#[tokio::test]
async fn po_get_non_numeric_path_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{ORDERS}/abc"),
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

/// 匿名创建采购订单 → 缺 `AuthContext` 提取器拒绝 → 401
#[tokio::test]
async fn po_create_anonymous_returns_401_unauthorized() {
    let (status, body, text) = send(
        &build_app(None),
        Method::POST,
        ORDERS,
        Some(json!({ "supplier_id": 1, "order_date": "2026-01-05" })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "匿名创建采购订单应 401，实际响应: {text}"
    );
    assert_eq!(body["code"], json!(CODE_UNAUTHORIZED), "实际响应: {text}");
}
