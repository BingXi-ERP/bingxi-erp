//! 扫码读端点（scan_inventory / scan_history / scan_statistics）行级数据范围（SELF/DEPT/ALL）真库 HTTP 契约锁。
//!
//! 被测端点：`backend/src/routes/analytics.rs::scanner()` 的 `/scan-inventory`、`/history`、
//! `/scan-statistics`，生产挂载在 `/api/v1/erp` 前缀下；本测按既有契约测惯例在 `/erp`
//! 前缀下直挂 handler，身份经 `inject_auth` 注入，完整认证/RBAC 归 E2E 层。
//!
//! 判红根因（修复前为何必红）：三个 handler 把认证上下文写成 `_auth`（丢弃），查库只按
//! barcode / 全表聚合，无归属过滤。故"A 用扫码读接口拿 B 的布卷详情/历史/统计"在修复前
//! 会拿到 2xx 真数据（水平越权读），断言必红。判红关键分叉即修复后：
//! - `scan_inventory` 在取到 piece 后新增单行门 `check_resource_owner_by_member_scope`，
//!   越权 `?` 立即返回 `AppError::permission_denied`（403 + FORBIDDEN），不回显实体；
//! - `scan_history` / `scan_statistics` 在构造查询处下推 `apply_data_scope`，owner 与 dept
//!   两列均传 `inventory_piece::Column::CreatedBy`（本表无 department_id 列），items/total
//!   与聚合计数取自同一已过滤查询，不出现"列表比 total 少"或"统计汇总他人"的错位。
//!
//! 判据（三端点 × SELF/DEPT/ALL）：
//! ① `scan_inventory`：扫本人 barcode → 2xx 且 data 如实回显真实匹字段；扫他人/无主 barcode
//!    → 403 + 机器码 FORBIDDEN + 不携带 data（不得降级成 404 或 2xx 空对象）；ALL 放行。
//! ② `scan_history`：SELF 只含本人匹的 id 集合且 total 同口径；DEPT 含成员集合内匹；
//!    ALL 含全部（含无主）。断言精确到 id 集合，不接受"非空"式假绿。
//! ③ `scan_statistics`：计数按范围精确收敛（本人 / 成员 / 全库），available/shipped 分列
//!    与 total_count 一致，不接受汇总他人数据的假绿。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL` 直接 panic，
//! 禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY，用例互不串库）。三个只读
//! 端点断言合并于单个测试函数，只建一次夹具，避免并行共享库串扰。users 为业务表每次清空，
//! created_by 指向本测 `seed_user` 回读的真实 user.id；warehouse_id=1 / product_id=5 为迁移
//! 种子参照表（与 wave7 实测同口径），不自建。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
    response::Response,
    routing::get,
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::barcode_scanner_handler;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::status::inventory_piece as piece_status;
use bingxi_backend::models::{inventory_piece, product, user, warehouse};
use bingxi_backend::services::piece_domain_service::PIECE_TYPE_DYED;
use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, DatabaseConnection};
use serde_json::{Value as Json, json};
use std::str::FromStr;
use std::sync::Arc;
use tower::ServiceExt;

const DEPT_ID: i32 = 1;
const WH_ID: i32 = 1;
const PRODUCT_ID: i32 = 5;

// 固定主键 + 固定条码：setup_test_db 每次 TRUNCATE + RESTART IDENTITY，不与残留串号。
const PIECE_A1: i32 = 9101; // owner_a / AVAILABLE
const PIECE_A2: i32 = 9102; // owner_a / SHIPPED
const PIECE_B1: i32 = 9103; // owner_b / AVAILABLE
const PIECE_ORPHAN: i32 = 9104; // created_by=None / AVAILABLE

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn now() -> chrono::DateTime<Utc> {
    Utc::now()
}

fn unique_tag() -> i64 {
    Utc::now()
        .timestamp_nanos_opt()
        .expect("Utc::now 纳秒必落在 chrono 可表示区间")
}

/// 注入用身份。scope 为 self/dept/all；members 为 dept_member_user_ids 成员集合（仅 dept
/// 有意义，空集合退化 self）。role_id=2 / department_id=1 依赖迁移种子，不自建角色。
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

/// 三端点路径段与 routes/analytics.rs::scanner() 逐字一致。
fn build_app(db: &Arc<DatabaseConnection>, auth: AuthContext) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/scan-inventory",
            get(barcode_scanner_handler::scan_inventory),
        )
        .route("/erp/history", get(barcode_scanner_handler::scan_history))
        .route(
            "/erp/scan-statistics",
            get(barcode_scanner_handler::scan_statistics),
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

/// 拒绝信封硬断言：403 + code=FORBIDDEN + 四键齐全 + 不携带 data（越权不得回显实体）。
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

fn history_ids(v: &Json, case: &str) -> Vec<i32> {
    let mut got: Vec<i32> = v["data"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: scan_history 必须返回 data.items 数组: {v}"))
        .iter()
        .map(|item| item["id"].as_i64().expect("条目必须带 id") as i32)
        .collect();
    got.sort_unstable();
    got
}

async fn seed_user(db: &Arc<DatabaseConnection>, label: &str) -> i32 {
    let ts = now();
    user::ActiveModel {
        username: Set(format!("scan-scope-{label}-{}", unique_tag())),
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

struct PieceSeed {
    id: i32,
    piece_no: &'static str,
    barcode: &'static str,
    status: &'static str,
    created_by: Option<i32>,
}

async fn seed_piece(db: &Arc<DatabaseConnection>, s: PieceSeed) {
    inventory_piece::ActiveModel {
        id: Set(s.id),
        piece_no: Set(s.piece_no.to_string()),
        piece_type: Set(PIECE_TYPE_DYED.to_string()),
        status: Set(s.status.to_string()),
        warehouse_id: Set(WH_ID),
        product_id: Set(PRODUCT_ID),
        batch_no: Set("SCAN-BATCH-001".to_string()),
        color_no: Set("OS220C".to_string()),
        dye_lot_no: Set("SCAN-DYE-001".to_string()),
        length: Set(dec("50.00")),
        barcode: Set(Some(s.barcode.to_string())),
        warehouse_in_at: Set(Some(now())),
        created_by: Set(s.created_by),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子布卷 {} 插入失败: {}", s.id, e));
}

async fn seed_product(db: &Arc<DatabaseConnection>, id: i32) {
    product::ActiveModel {
        id: Set(id),
        name: Set(format!("扫码范围测试产品-{id}")),
        code: Set(format!("SCAN-SCOPE-{id}")),
        unit: Set("米".to_string()),
        status: Set("active".to_string()),
        is_deleted: Set(false),
        product_type: Set("fabric".to_string()),
        created_at: Set(Utc::now()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子产品 {id} 插入失败: {}", e));
}

async fn seed_warehouse(db: &Arc<DatabaseConnection>, id: i32) {
    warehouse::ActiveModel {
        id: Set(id),
        warehouse_code: Set(format!("SCAN-WH-{id:04}")),
        name: Set(format!("扫码范围测试仓库-{id}")),
        is_default: Set(false),
        is_active: Set(true),
        created_at: Set(Utc::now()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap_or_else(|e| panic!("种子仓库 {id} 插入失败: {}", e));
}

#[tokio::test]
async fn scan_read_endpoints_enforce_owner_data_scope() {
    let db = Arc::new(test_common::setup_test_db().await);
    seed_product(&db, PRODUCT_ID).await;
    seed_warehouse(&db, WH_ID).await;
    let owner_a = seed_user(&db, "a").await;
    let owner_b = seed_user(&db, "b").await;

    seed_piece(
        &db,
        PieceSeed {
            id: PIECE_A1,
            piece_no: "SCAN-READ-A1",
            barcode: "BC-SCAN-READ-A1",
            status: piece_status::AVAILABLE,
            created_by: Some(owner_a),
        },
    )
    .await;
    seed_piece(
        &db,
        PieceSeed {
            id: PIECE_A2,
            piece_no: "SCAN-READ-A2",
            barcode: "BC-SCAN-READ-A2",
            status: piece_status::SHIPPED,
            created_by: Some(owner_a),
        },
    )
    .await;
    seed_piece(
        &db,
        PieceSeed {
            id: PIECE_B1,
            piece_no: "SCAN-READ-B1",
            barcode: "BC-SCAN-READ-B1",
            status: piece_status::AVAILABLE,
            created_by: Some(owner_b),
        },
    )
    .await;
    seed_piece(
        &db,
        PieceSeed {
            id: PIECE_ORPHAN,
            piece_no: "SCAN-READ-ORPHAN",
            barcode: "BC-SCAN-READ-ORPHAN",
            status: piece_status::AVAILABLE,
            created_by: None,
        },
    )
    .await;

    let a_self = build_app(&db, auth_for(owner_a, "a-self", "self", &[]));
    let b_self = build_app(&db, auth_for(owner_b, "b-self", "self", &[]));
    let a_dept = build_app(
        &db,
        auth_for(owner_a, "a-dept", "dept", &[owner_a, owner_b]),
    );
    let all = build_app(&db, auth_for(owner_a, "all", "all", &[]));

    // ---- ① scan_inventory：单行归属门 -------------------------------------------------
    let (status, body) = send(&a_self, "/erp/scan-inventory?barcode=BC-SCAN-READ-A1").await;
    assert_eq!(status, StatusCode::OK, "self 扫本人条码须放行: {body}");
    assert_eq!(body["data"]["barcode"], json!("BC-SCAN-READ-A1"));
    assert_eq!(body["data"]["piece_no"], json!("SCAN-READ-A1"));

    for (case, app, barcode) in [
        ("self 扫他人条码", &a_self, "BC-SCAN-READ-B1"),
        ("self 扫无主条码", &a_self, "BC-SCAN-READ-ORPHAN"),
        ("另一 self 扫他人条码", &b_self, "BC-SCAN-READ-A1"),
        ("dept 扫范围外无主条码", &a_dept, "BC-SCAN-READ-ORPHAN"),
    ] {
        let uri = format!("/erp/scan-inventory?barcode={barcode}");
        let (status, body) = send(app, &uri).await;
        assert_forbidden(status, &body, case);
    }

    let (status, body) = send(&a_dept, "/erp/scan-inventory?barcode=BC-SCAN-READ-B1").await;
    assert_eq!(status, StatusCode::OK, "dept 成员集合内条码须放行: {body}");
    assert_eq!(body["data"]["piece_no"], json!("SCAN-READ-B1"));

    let (status, body) = send(&all, "/erp/scan-inventory?barcode=BC-SCAN-READ-ORPHAN").await;
    assert_eq!(status, StatusCode::OK, "all 扫无主条码须放行: {body}");
    assert_eq!(body["data"]["piece_no"], json!("SCAN-READ-ORPHAN"));

    // ---- ② scan_history：列表与 total 同口径下推 ---------------------------------------
    let (status, body) = send(&a_self, "/erp/history?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "self 历史列表须放行: {body}");
    assert_eq!(history_ids(&body, "self 历史"), vec![PIECE_A1, PIECE_A2]);
    assert_eq!(
        body["data"]["total"],
        json!(2),
        "self total 须与 items 同口径"
    );

    let (status, body) = send(&b_self, "/erp/history?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "另一 self 历史列表须放行: {body}");
    assert_eq!(history_ids(&body, "b self 历史"), vec![PIECE_B1]);
    assert_eq!(body["data"]["total"], json!(1));

    let (status, body) = send(&a_dept, "/erp/history?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "dept 历史列表须放行: {body}");
    assert_eq!(
        history_ids(&body, "dept 历史"),
        vec![PIECE_A1, PIECE_A2, PIECE_B1]
    );
    assert_eq!(body["data"]["total"], json!(3));

    let (status, body) = send(&all, "/erp/history?page=1&page_size=20").await;
    assert_eq!(status, StatusCode::OK, "all 历史列表须放行: {body}");
    assert_eq!(
        history_ids(&body, "all 历史"),
        vec![PIECE_A1, PIECE_A2, PIECE_B1, PIECE_ORPHAN]
    );
    assert_eq!(body["data"]["total"], json!(4));

    // ---- ③ scan_statistics：聚合在 select_only 之前下推 --------------------------------
    let (status, body) = send(&a_self, "/erp/scan-statistics").await;
    assert_eq!(status, StatusCode::OK, "self 统计须放行: {body}");
    assert_eq!(body["data"]["total_count"], json!(2), "self 只汇总本人两匹");
    assert_eq!(body["data"]["available_count"], json!(1));
    assert_eq!(body["data"]["shipped_count"], json!(1));

    let (status, body) = send(&b_self, "/erp/scan-statistics").await;
    assert_eq!(status, StatusCode::OK, "另一 self 统计须放行: {body}");
    assert_eq!(body["data"]["total_count"], json!(1));
    assert_eq!(body["data"]["available_count"], json!(1));
    assert_eq!(body["data"]["shipped_count"], json!(0));

    let (status, body) = send(&a_dept, "/erp/scan-statistics").await;
    assert_eq!(status, StatusCode::OK, "dept 统计须放行: {body}");
    assert_eq!(body["data"]["total_count"], json!(3));
    assert_eq!(body["data"]["available_count"], json!(2));
    assert_eq!(body["data"]["shipped_count"], json!(1));

    let (status, body) = send(&all, "/erp/scan-statistics").await;
    assert_eq!(status, StatusCode::OK, "all 统计须放行: {body}");
    assert_eq!(body["data"]["total_count"], json!(4));
    assert_eq!(body["data"]["available_count"], json!(3));
    assert_eq!(body["data"]["shipped_count"], json!(1));
}
