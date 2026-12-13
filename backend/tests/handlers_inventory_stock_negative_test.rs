//! 库存台账 Handler 负路径（4xx）回归测试
//!
//! 覆盖 `handlers/inventory_stock_handler.rs` 中**不触库**的拒绝分支：
//! 查询参数校验、台账状态词表校验与 NOT NULL 列显式 null 门都在
//! `InventoryStockService::new(...)` 之前完成，故用 `AppState::default()`（mock DB）即可。
//! 1. `list_stock` `stock_status=active` → 400 + `VALIDATION_ERROR`
//!    （`inventory_stocks.stock_status` 取值域是中文 正常/报废/已删除；越界值原样下推
//!    会返回 200 + 零行，前端假筛选永不显红）
//! 2. `list_stock` `page_size=1000` → 400 + `VALIDATION_ERROR`（range 1-100）
//! 3. `update_stock` 对 NOT NULL 列显式传 null → 400 + `BUSINESS_ERROR`
//!    （显式 null 是调用方错误，不是"保持原值"）
//! 4. `get_stock` 路径 ID 非数值 → 400 + `VALIDATION_ERROR`（提取器拒绝归一）
//! 5. 匿名查询 → 401 + `UNAUTHORIZED`

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::{Next, from_fn, from_fn_with_state},
    response::Response,
    routing::{get, put},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::inventory_stock_handler::{get_stock, list_stock, update_stock};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::trace_context::catch_panic_middleware;
use bingxi_backend::utils::error::{CODE_UNAUTHORIZED, REQUEST_DECODING_PUBLIC};
use serde_json::{Value, json};
use tower::ServiceExt;

const STOCK: &str = "/api/v1/erp/inventory/stock";

/// 测试用认证上下文（拒绝分支在鉴权之后、触库之前）
fn make_auth() -> AuthContext {
    AuthContext {
        user_id: 17,
        username: "stock_negative_user".to_string(),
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
        .route(STOCK, get(list_stock))
        .route(
            "/api/v1/erp/inventory/stock/{id}",
            put(update_stock).get(get_stock),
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

/// 列表：`stock_status=active` 越出中文取值域 → 400（不得 200 + 零行假筛选）
#[tokio::test]
async fn stock_list_invalid_status_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{STOCK}?stock_status=active"),
        None,
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "越界台账状态应在查询前拒绝为 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("无效的库存台账状态：active（允许值：正常/报废/已删除）"),
        "拒绝文案必须回显允许值，实际响应: {text}"
    );
}

/// 列表：`page_size=1000` 越过 1-100 → 400
#[tokio::test]
async fn stock_list_page_size_out_of_range_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{STOCK}?page_size=1000"),
        None,
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "每页数量越界应 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("VALIDATION_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("每页数量必须在1-100之间"),
        "实际响应: {text}"
    );
}

/// 更新：对 NOT NULL 列显式传 null → 400 + `BUSINESS_ERROR`（不是"保持原值"）
#[tokio::test]
async fn stock_update_explicit_null_returns_400_business_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::PUT,
        &format!("{STOCK}/1"),
        Some(json!({ "version": 1, "quantity_on_hand": null })),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "NOT NULL 列显式 null 应在触库前拒绝为 400，实际响应: {text}"
    );
    assert_eq!(body["code"], json!("BUSINESS_ERROR"), "实际响应: {text}");
    assert_eq!(
        body["message"],
        json!("在库数量不能清空：该字段为必填项"),
        "实际响应: {text}"
    );
}

/// 详情：路径 ID 非数值 → `Path<i32>` 解码拒绝被归一为 400 信封
#[tokio::test]
async fn stock_get_non_numeric_path_returns_400_validation_error() {
    let (status, body, text) = send(
        &build_app(Some(make_auth())),
        Method::GET,
        &format!("{STOCK}/abc"),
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

/// 匿名查询库存 → 缺 `AuthContext` 提取器拒绝 → 401
#[tokio::test]
async fn stock_list_anonymous_returns_401_unauthorized() {
    let (status, body, text) = send(&build_app(None), Method::GET, STOCK, None).await;

    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "匿名查询库存应 401，实际响应: {text}"
    );
    assert_eq!(body["code"], json!(CODE_UNAUTHORIZED), "实际响应: {text}");
}
