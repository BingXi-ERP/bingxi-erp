use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    routing::get,
};
use bingxi_backend::middleware::cors::build_cors_layer;
use tower::ServiceExt;

const ORIGIN: &str = "https://erp.example.test";

fn preflight_app() -> Router {
    Router::new()
        .route("/api/v1/erp/users", get(|| async { "ok" }))
        .layer(build_cors_layer(vec![ORIGIN.to_string()]))
}

#[tokio::test]
async fn preflight_allows_audit_page_path_header() {
    let response = preflight_app()
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/api/v1/erp/users")
                .header(header::ORIGIN, ORIGIN)
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "x-page-path")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .map(|value| value.as_bytes()),
        Some(ORIGIN.as_bytes())
    );
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            .map(|value| value.as_bytes()),
        Some(b"true".as_slice())
    );
    let allowed_headers = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_HEADERS)
        .expect("CORS 预检必须返回允许头清单")
        .to_str()
        .unwrap();
    assert!(
        allowed_headers
            .split(',')
            .any(|name| name.trim().eq_ignore_ascii_case("x-page-path")),
        "X-Page-Path 必须显式出现在允许头清单中，实际: {allowed_headers}"
    );
}

#[tokio::test]
async fn preflight_still_rejects_unlisted_origin() {
    let response = preflight_app()
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/api/v1/erp/users")
                .header(header::ORIGIN, "https://unlisted.example.test")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "x-page-path")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none()
    );
}
