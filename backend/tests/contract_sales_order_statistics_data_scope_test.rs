//! `SalesService::get_order_statistics` 行级数据范围真库契约锁。
//!
//! 审计复核结论：`/api/v1/erp/sales/orders/statistics` 此前把 `AuthContext` 写成
//! `_auth`，service 直接对全表 `sales_orders` 做 `COUNT/SUM(total_amount)` 聚合，
//! 受限范围可拿全库销售金额汇总，属跨 owner/跨部门越权读。修复后 service 在聚合前
//! 按 `sales_orders.created_by` / `department_id` 下推 `apply_department_scope`，
//! 与订单列表/详情同源；handler 传登录者数据范围上下文。
//!
//! 覆盖：self 只汇总本人订单；dept 按可见部门集合收敛；all 汇总全量；不传范围
//! 保持内部受信调用口径（全量）。金额与计数精确断言，不使用“非空/非零”假绿。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL`
//! 直接 panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。

mod test_common;

use test_common::setup_test_db;

use bingxi_backend::search::{ElasticClient, SearchClient};
use bingxi_backend::services::so::order::SalesService;
use bingxi_backend::utils::data_scope::{DataScope, DataScopeContext};
use rust_decimal::Decimal;
use sea_orm::{ConnectionTrait, DbBackend, Statement};
use serde_json::Value as JsonValue;
use std::sync::Arc;

const CUSTOMER_ID: i32 = 77;
const PRODUCT_ID: i32 = 88;
const OWNER_A: i32 = 9101;
const OWNER_B: i32 = 9102;
const OWNER_C: i32 = 9103;

fn as_count(v: &JsonValue, key: &str) -> i64 {
    match &v[key] {
        JsonValue::Number(n) => n
            .as_i64()
            .unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        JsonValue::String(s) => s.parse::<f64>().unwrap_or(0.0) as i64,
        other => panic!("字段 {key} 无法解码为整数，实际: {other}"),
    }
}

fn as_amount(v: &JsonValue, key: &str) -> f64 {
    match &v[key] {
        JsonValue::Number(n) => n.as_f64().unwrap_or(0.0),
        JsonValue::String(s) => s
            .parse::<f64>()
            .unwrap_or_else(|_| panic!("金额字段无法解析: {s}")),
        other => panic!("字段 {key} 无法解码为金额，实际: {other}"),
    }
}

fn scope_ctx(scope: DataScope, user_id: i32, dept_ids: Vec<i32>) -> DataScopeContext {
    DataScopeContext {
        scope,
        user_id,
        department_id: dept_ids.first().copied(),
        dept_ids: dept_ids.clone(),
        dept_member_user_ids: dept_ids.clone(),
    }
}

async fn seed_user(db: &sea_orm::DatabaseConnection, id: i32, dept_id: i32) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO users (id, username, password_hash, is_active, department_id, created_at, updated_at)
           VALUES ($1, $2, $3, true, $4, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            id.into(),
            format!("stat-scope-user-{id}").into(),
            "x".repeat(60).into(),
            dept_id.into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子用户 {id} 插入失败: {e}"));
}

async fn seed_reference(db: &sea_orm::DatabaseConnection) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "INSERT INTO customers (id, customer_code, customer_name, customer_type, status, payment_terms)
         VALUES ($1, $2, $3, 'retail', 'active', 30)",
        vec![
            CUSTOMER_ID.into(),
            "SO-STAT-SCOPE-C".to_string().into(),
            "统计范围锁客户".to_string().into(),
        ],
    ))
    .await
    .expect("种子客户插入失败（sales_orders FK 前置）");
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "INSERT INTO products (id, code, name) VALUES ($1, $2, $3)",
        vec![
            PRODUCT_ID.into(),
            "SO-STAT-SCOPE-P".to_string().into(),
            "统计范围锁产品".to_string().into(),
        ],
    ))
    .await
    .expect("种子产品插入失败（sales_order_items FK 前置）");
}

async fn seed_order(
    db: &sea_orm::DatabaseConnection,
    order_no: &str,
    amount: Decimal,
    owner: i32,
    dept_id: i32,
) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO sales_orders (order_no, customer_id, order_date, subtotal,
                                      tax_amount, discount_amount, shipping_cost,
                                      total_amount, paid_amount, balance_amount,
                                      status, created_by, department_id)
           VALUES ($1, $2, CURRENT_TIMESTAMP, $3, 0, 0, 0, $3, 0, $3, 'pending', $4, $5)"#,
        vec![
            order_no.to_string().into(),
            CUSTOMER_ID.into(),
            amount.into(),
            owner.into(),
            dept_id.into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子销售订单 {order_no} 插入失败: {e}"));
}

async fn stats_service(db: sea_orm::DatabaseConnection) -> SalesService {
    let search_client: Arc<dyn SearchClient> = Arc::new(ElasticClient::mock());
    SalesService::new(Arc::new(db), search_client)
}

#[tokio::test]
async fn order_statistics_applies_owner_and_department_data_scope() {
    let db = setup_test_db().await;
    seed_user(&db, OWNER_A, 1).await;
    seed_user(&db, OWNER_B, 2).await;
    // 同部门不同 owner：让 dept 的「本人行 OR 部门∈集合」OR 支可被独立证明，
    // 避免 dept 断言退化成 self 断言的假绿（订单 C 仅因部门 1 对 A 可见）。
    seed_user(&db, OWNER_C, 1).await;
    seed_reference(&db).await;
    seed_order(&db, "SO-STAT-SCOPE-A", Decimal::new(10000, 2), OWNER_A, 1).await;
    seed_order(&db, "SO-STAT-SCOPE-B", Decimal::new(20000, 2), OWNER_B, 2).await;
    seed_order(&db, "SO-STAT-SCOPE-C", Decimal::new(30000, 2), OWNER_C, 1).await;
    let svc = stats_service(db).await;

    let stats = svc
        .get_order_statistics(
            serde_json::json!({}),
            Some(&scope_ctx(DataScope::Self_, OWNER_A, vec![1])),
        )
        .await
        .expect("self 统计应成功");
    assert_eq!(
        as_count(&stats, "total_orders"),
        1,
        "self 只应汇总本人订单: {stats}"
    );
    assert!(
        (as_amount(&stats, "total_amount") - 100.0).abs() < 1e-6,
        "self 金额只应为本人订单: {stats}"
    );

    let stats = svc
        .get_order_statistics(
            serde_json::json!({}),
            Some(&scope_ctx(DataScope::Self_, OWNER_B, vec![2])),
        )
        .await
        .expect("另一 self 统计应成功");
    assert_eq!(
        as_count(&stats, "total_orders"),
        1,
        "另一 self 只应汇总本人订单: {stats}"
    );
    assert!(
        (as_amount(&stats, "total_amount") - 200.0).abs() < 1e-6,
        "另一 self 金额只应为本人订单: {stats}"
    );

    let stats = svc
        .get_order_statistics(
            serde_json::json!({}),
            Some(&scope_ctx(DataScope::Dept, OWNER_A, vec![1])),
        )
        .await
        .expect("dept 统计应成功");
    // dept_ids=[1]：本人行（A 的订单 100）OR 部门 1 的订单（C 的订单 300），
    // 共 2 单 400。若 OR 支失效仅剩本人行，会得到 1 单 100，断言即红。
    assert_eq!(
        as_count(&stats, "total_orders"),
        2,
        "dept 应汇总本人行+同部门他人行: {stats}"
    );
    assert!(
        (as_amount(&stats, "total_amount") - 400.0).abs() < 1e-6,
        "dept 金额应含同部门他人订单: {stats}"
    );

    let stats = svc
        .get_order_statistics(
            serde_json::json!({}),
            Some(&scope_ctx(DataScope::All, OWNER_A, vec![1])),
        )
        .await
        .expect("all 统计应成功");
    assert_eq!(
        as_count(&stats, "total_orders"),
        3,
        "all 应汇总全量订单: {stats}"
    );
    assert!(
        (as_amount(&stats, "total_amount") - 600.0).abs() < 1e-6,
        "all 金额应汇总全量订单: {stats}"
    );

    let stats = svc
        .get_order_statistics(serde_json::json!({}), None)
        .await
        .expect("无范围内部受信调用应成功");
    assert_eq!(
        as_count(&stats, "total_orders"),
        3,
        "无范围保持全量口径: {stats}"
    );
}
