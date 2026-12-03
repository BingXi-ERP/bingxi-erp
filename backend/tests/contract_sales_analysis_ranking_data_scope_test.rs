//! 销售分析排名端点（产品/客户）行级数据范围真库 HTTP 契约锁。
//!
//! 被测端点：`sales_analysis_handler::get_product_ranking` / `get_customer_ranking`，
//! 生产挂载在 `/api/v1/erp/sales-analysis/product-ranking` 与
//! `/api/v1/erp/sales-analysis/customer-ranking`；本测按既有契约测惯例在 `/erp`
//! 前缀下直挂 handler，身份经 `inject_auth` 注入，完整认证/RBAC 归 E2E 层。
//!
//! 判红根因（修复前为何必红）：两个 handler 此前以 `_auth` 丢弃登录者身份，且 service
//! 只读零写入方的 `sales_statistics` 死表（该表对实际销售零写入，仅 target 行），无论
//! 怎么过滤都结构性恒空。修复后 handler 传 `auth.to_data_scope_context()`，service 方法
//! 委托 `BiAnalysisService::sales_by_product`/`sales_by_customer`（自带 `sales_orders`
//! 现算、状态排除门、行级数据范围注入与缓存），映射到 `ProductRankingItem`/
//! `CustomerRankingItem`。
//!
//! 判据（聚合端点无资源 ID，越权口径是“结果集归属错配”，不是伪造 403）：
//! ① self 只见本人订单聚合；② dept 只见本部门成员订单，范围外部门 0 行；
//! ③ all 见全量有效订单，draft 状态被状态门排除不计入。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL` 直接
//! panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。用户、客户、
//! 产品、销售订单、订单明细均为本测自建，不依赖迁移种子 id；订单状态按写入方权威小写
//! 词表（`models/status/sales.rs::sales_order`）落库。
//!
//! 种子设计说明：`sales_by_product` 聚合明细行 `si.total_amount`（LEFT JOIN 不丢 draft
//! 明细），`sales_by_customer` 聚合订单头 `s.total_amount`（draft 被 ON 条件排除）。故
//! draft 订单只给头不给明细——既避免 draft 明细干扰产品排名断言，又验证客户排名的状态
//! 排除门（draft 头不计入客户聚合）。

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
use bingxi_backend::handlers::sales_analysis_handler::{get_customer_ranking, get_product_ranking};
use bingxi_backend::middleware::auth_context::AuthContext;
use sea_orm::ConnectionTrait;
use serde_json::Value as Json;
use std::sync::Arc;
use tower::ServiceExt;

const USER_A: i32 = 50;
const USER_B: i32 = 60;
const USER_OUTSIDE: i32 = 70;
const DEPT_A: i32 = 1;
const DEPT_OUTSIDE: i32 = 2;
const TS: &str = "2026-12-01T00:00:00Z";

fn auth_for(
    user_id: i32,
    scope: &str,
    dept_ids: Option<&str>,
    dept_member_user_ids: Option<&str>,
) -> AuthContext {
    AuthContext {
        user_id,
        username: format!("rank-sales-user-{user_id}"),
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
            "/erp/sales-analysis/product-ranking",
            get(get_product_ranking),
        )
        .route(
            "/erp/sales-analysis/customer-ranking",
            get(get_customer_ranking),
        )
        .with_state(state)
        .layer(from_fn_with_state(auth, inject_auth))
}

async fn ranking(app: &Router, kind: &str) -> (StatusCode, Json) {
    let uri = format!("/erp/sales-analysis/{kind}");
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

async fn seeded_db() -> Arc<sea_orm::DatabaseConnection> {
    let db = test_common::setup_test_db().await;
    // users：销售订单 created_by 的父行；trg_sales_orders_dept 按 created_by 的
    // department_id 回填行部门，dept 分支可见集依赖其为 DEPT_A / DEPT_OUTSIDE。
    exec(
        &db,
        "INSERT INTO users (id,username,password_hash,is_active,is_totp_enabled,department_id,created_at,updated_at) VALUES
         (50,'rank_sales_a','x',TRUE,FALSE,1,'2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (60,'rank_sales_b','x',TRUE,FALSE,1,'2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (70,'rank_sales_out','x',TRUE,FALSE,2,'2026-12-01T00:00:00Z','2026-12-01T00:00:00Z')",
    )
    .await;
    // customers：sales_orders.customer_id 真 FK，必须自建父行。
    exec(
        &db,
        "INSERT INTO customers (id,customer_code,customer_name,credit_limit,payment_terms,
         status,customer_type,owner_id,created_at,updated_at) VALUES
         (1,'CUS-R-001','排名契约客户甲',0,30,'active','retail',50,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (2,'CUS-R-002','排名契约客户乙',0,30,'active','retail',60,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z')",
    )
    .await;
    // products：sales_order_items.product_id 真 FK。
    exec(
        &db,
        "INSERT INTO products (id,name,code,unit,status,is_deleted,created_at,updated_at,product_type) VALUES
         (101,'排名契约面料甲','PRD-R-101','米','active',FALSE,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','成品布'),
         (102,'排名契约面料乙','PRD-R-102','米','active',FALSE,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','成品布')",
    )
    .await;
    // sales_orders：A/B 在 DEPT_A（created_by 50/60），OUTSIDE 在 DEPT_OUTSIDE（created_by 70），
    // DRAFT 由 A 创建但状态 draft 应被聚合排除（只给头不给明细）。
    exec(
        &db,
        "INSERT INTO sales_orders (id,order_no,customer_id,order_date,status,subtotal,tax_amount,
         discount_amount,shipping_cost,total_amount,paid_amount,balance_amount,created_by,department_id,created_at,updated_at) VALUES
         (1001,'SO-R-1001',1,'2026-12-01T00:00:00Z','completed',1000,0,0,0,1000,0,1000,50,1,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (1002,'SO-R-1002',2,'2026-12-01T00:00:00Z','completed',2000,0,0,0,2000,0,2000,60,1,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (1003,'SO-R-1003',1,'2026-12-01T00:00:00Z','completed',3000,0,0,0,3000,0,3000,70,2,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z'),
         (1004,'SO-R-1004',1,'2026-12-01T00:00:00Z','draft',500,0,0,0,500,0,500,50,1,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z')",
    )
    .await;
    // sales_order_items：有效三单各一条明细，total_amount 与订单头一致；DRAFT 单不给明细。
    exec(
        &db,
        "INSERT INTO sales_order_items (id,order_id,product_id,quantity,unit_price,discount_percent,
         tax_percent,subtotal,tax_amount,discount_amount,total_amount,shipped_quantity,created_at,updated_at,
         color_no,quantity_meters,quantity_kg,color_extra_cost,grade_price_diff,shipped_quantity_meters,shipped_quantity_kg) VALUES
         (2001,1001,101,10,100,0,0,1000,0,0,1000,0,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','C001',10,0,0,0,0,0),
         (2002,1002,102,20,100,0,0,2000,0,0,2000,0,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','C002',20,0,0,0,0,0),
         (2003,1003,101,30,100,0,0,3000,0,0,3000,0,
         '2026-12-01T00:00:00Z','2026-12-01T00:00:00Z','C001',30,0,0,0,0,0)",
    )
    .await;
    Arc::new(db)
}

fn assert_ok(status: StatusCode, v: &Json, case: &str) {
    assert_eq!(status, StatusCode::OK, "{case}: 应放行: {v}");
    assert!(v.get("data").is_some(), "{case}: 成功信封缺 data: {v}");
}

fn product_rows(v: &Json, case: &str) -> Vec<(String, f64)> {
    let arr = v["data"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: data 必须是数组: {v}"));
    arr.iter()
        .map(|row| {
            let name = row["product_name"]
                .as_str()
                .unwrap_or_else(|| panic!("{case}: 缺 product_name: {row}"))
                .to_string();
            let amount = row["amount"]
                .as_str()
                .unwrap_or_else(|| panic!("{case}: amount 必须是 Decimal 字符串: {row}"))
                .parse::<f64>()
                .unwrap_or_else(|e| panic!("{case}: amount 解析失败（err={e}）: {row}"));
            (name, amount)
        })
        .collect()
}

fn customer_rows(v: &Json, case: &str) -> Vec<(String, f64)> {
    let arr = v["data"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: data 必须是数组: {v}"));
    arr.iter()
        .map(|row| {
            let name = row["customer_name"]
                .as_str()
                .unwrap_or_else(|| panic!("{case}: 缺 customer_name: {row}"))
                .to_string();
            let amount = row["amount"]
                .as_str()
                .unwrap_or_else(|| panic!("{case}: amount 必须是 Decimal 字符串: {row}"))
                .parse::<f64>()
                .unwrap_or_else(|e| panic!("{case}: amount 解析失败（err={e}）: {row}"));
            (name, amount)
        })
        .collect()
}

#[tokio::test]
async fn product_ranking_scope_isolation_self_dept_all() {
    let db = seeded_db().await;

    let a_self = build_app(&db, auth_for(USER_A, "self", None, None));
    let b_self = build_app(&db, auth_for(USER_B, "self", None, None));
    let dept_member = build_app(&db, auth_for(USER_A, "dept", Some("1"), Some("50,60")));
    let dept_outside = build_app(&db, auth_for(USER_OUTSIDE, "dept", Some("2"), Some("70")));
    let all = build_app(&db, auth_for(USER_OUTSIDE, "all", None, None));

    // self A：只见本人订单 ORDER_A（产品甲 1000），跨账号单不计入。
    let (status, body) = ranking(&a_self, "product-ranking").await;
    assert_ok(status, &body, "self A 产品排名");
    let rows = product_rows(&body, "self A 产品排名");
    assert_eq!(
        rows,
        vec![("排名契约面料甲".to_string(), 1000.0)],
        "self A 产品排名归属错配: {body}"
    );

    // self B：只见本人订单 ORDER_B（产品乙 2000）。
    let (status, body) = ranking(&b_self, "product-ranking").await;
    assert_ok(status, &body, "self B 产品排名");
    let rows = product_rows(&body, "self B 产品排名");
    assert_eq!(
        rows,
        vec![("排名契约面料乙".to_string(), 2000.0)],
        "self B 产品排名归属错配: {body}"
    );

    // dept 成员：见本部门 A+B 两单（产品甲 1000 + 产品乙 2000），按金额降序。
    let (status, body) = ranking(&dept_member, "product-ranking").await;
    assert_ok(status, &body, "dept 成员产品排名");
    let rows = product_rows(&body, "dept 成员产品排名");
    assert_eq!(
        rows,
        vec![
            ("排名契约面料乙".to_string(), 2000.0),
            ("排名契约面料甲".to_string(), 1000.0)
        ],
        "dept 成员产品排名归属错配: {body}"
    );

    // dept 范围外：只见本部门 OUTSIDE 单（产品甲 3000），不见 A/B 单。
    let (status, body) = ranking(&dept_outside, "product-ranking").await;
    assert_ok(status, &body, "dept 范围外产品排名");
    let rows = product_rows(&body, "dept 范围外产品排名");
    assert_eq!(
        rows,
        vec![("排名契约面料甲".to_string(), 3000.0)],
        "dept 范围外产品排名归属错配: {body}"
    );

    // all：见全量有效订单（产品甲 1000+3000=4000、产品乙 2000），按金额降序。
    let (status, body) = ranking(&all, "product-ranking").await;
    assert_ok(status, &body, "all 产品排名");
    let rows = product_rows(&body, "all 产品排名");
    assert_eq!(
        rows,
        vec![
            ("排名契约面料甲".to_string(), 4000.0),
            ("排名契约面料乙".to_string(), 2000.0)
        ],
        "all 产品排名归属错配: {body}"
    );
}

#[tokio::test]
async fn customer_ranking_scope_isolation_self_dept_all() {
    let db = seeded_db().await;

    let a_self = build_app(&db, auth_for(USER_A, "self", None, None));
    let b_self = build_app(&db, auth_for(USER_B, "self", None, None));
    let dept_member = build_app(&db, auth_for(USER_A, "dept", Some("1"), Some("50,60")));
    let dept_outside = build_app(&db, auth_for(USER_OUTSIDE, "dept", Some("2"), Some("70")));
    let all = build_app(&db, auth_for(USER_OUTSIDE, "all", None, None));

    // self A：只见本人订单 ORDER_A（客户甲 1000）。
    let (status, body) = ranking(&a_self, "customer-ranking").await;
    assert_ok(status, &body, "self A 客户排名");
    let rows = customer_rows(&body, "self A 客户排名");
    assert_eq!(
        rows,
        vec![("排名契约客户甲".to_string(), 1000.0)],
        "self A 客户排名归属错配: {body}"
    );

    // self B：只见本人订单 ORDER_B（客户乙 2000）。
    let (status, body) = ranking(&b_self, "customer-ranking").await;
    assert_ok(status, &body, "self B 客户排名");
    let rows = customer_rows(&body, "self B 客户排名");
    assert_eq!(
        rows,
        vec![("排名契约客户乙".to_string(), 2000.0)],
        "self B 客户排名归属错配: {body}"
    );

    // dept 成员：见本部门 A+B 两单（客户甲 1000 + 客户乙 2000），按金额降序。
    let (status, body) = ranking(&dept_member, "customer-ranking").await;
    assert_ok(status, &body, "dept 成员客户排名");
    let rows = customer_rows(&body, "dept 成员客户排名");
    assert_eq!(
        rows,
        vec![
            ("排名契约客户乙".to_string(), 2000.0),
            ("排名契约客户甲".to_string(), 1000.0)
        ],
        "dept 成员客户排名归属错配: {body}"
    );

    // dept 范围外：只见本部门 OUTSIDE 单（客户甲 3000）。
    let (status, body) = ranking(&dept_outside, "customer-ranking").await;
    assert_ok(status, &body, "dept 范围外客户排名");
    let rows = customer_rows(&body, "dept 范围外客户排名");
    assert_eq!(
        rows,
        vec![("排名契约客户甲".to_string(), 3000.0)],
        "dept 范围外客户排名归属错配: {body}"
    );

    // all：见全量有效订单（客户甲 1000+3000=4000、客户乙 2000），draft 头被状态门排除。
    let (status, body) = ranking(&all, "customer-ranking").await;
    assert_ok(status, &body, "all 客户排名");
    let rows = customer_rows(&body, "all 客户排名");
    assert_eq!(
        rows,
        vec![
            ("排名契约客户甲".to_string(), 4000.0),
            ("排名契约客户乙".to_string(), 2000.0)
        ],
        "all 客户排名归属错配（draft 头应被状态门排除）: {body}"
    );
}
