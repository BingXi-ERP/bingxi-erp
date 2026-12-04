//! `CrmService` 预测/转化率/销售漏斗聚合端点行级数据范围真库契约锁。
//!
//! 审计复核结论：`/api/v1/erp/crm/opportunities/forecast-accuracy`、
//! `/conversion-rate`、`/sales-funnel` 三个 handler 此前丢弃 `AuthContext`
//! （`_auth`），service 对 `crm_opportunity` 等表全表聚合无范围下推，
//! 受限范围可拿全库商机金额与漏斗统计，属跨 owner/跨部门越权读。修复后：
//! - `forecast_accuracy` / `conversion_rate_analysis` 在日期筛选前按
//!   `apply_department_scope(crm_opportunity, OwnerId, DepartmentId)` 下推范围；
//! - `sales_funnel_report` 对四张表各自下推：crm_lead 走公海池语义
//!   （`apply_department_scope_with_pool` + `PoolVisibility::Open`），
//!   crm_opportunity/sales_order 走 `apply_department_scope`，
//!   sales_quotation 无 department_id 走 `apply_data_scope`（CreatedBy 成员集合）。
//!
//! 覆盖：self 只汇总本人行；dept 按可见部门集合收敛（含同部门他人行，
//! 独立证明 OR 支，避免退化成 self 假绿）；all 汇总全量。
//! 金额与计数精确断言，不使用"非空/非零"假绿。
//!
//! 夹具口径：真 PostgreSQL（`test_common::setup_test_db`，缺 `TEST_DATABASE_URL`
//! 直接 panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY）。

mod test_common;

use test_common::setup_test_db;

use bingxi_backend::services::crm::cust::CrmService;
use bingxi_backend::utils::data_scope::{DataScope, DataScopeContext};
use chrono::{Datelike, Months};
use rust_decimal::Decimal;
use sea_orm::{ConnectionTrait, DbBackend, Statement};
use serde_json::Value as JsonValue;
use std::sync::Arc;

const CUSTOMER_ID: i32 = 77;
const OWNER_A: i32 = 9101;
const OWNER_B: i32 = 9102;
// 同部门不同 owner：让 dept 的「本人行 OR 部门∈集合」OR 支可被独立证明，
// 避免 dept 断言退化成 self 断言的假绿（opportunity C 仅因部门 1 对 A 可见）。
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
    member_scope_ctx(scope, user_id, dept_ids, vec![user_id])
}

fn member_scope_ctx(
    scope: DataScope,
    user_id: i32,
    dept_ids: Vec<i32>,
    dept_member_user_ids: Vec<i32>,
) -> DataScopeContext {
    DataScopeContext {
        scope,
        user_id,
        department_id: dept_ids.first().copied(),
        dept_ids,
        dept_member_user_ids,
    }
}

async fn seed_user(db: &sea_orm::DatabaseConnection, id: i32, dept_id: i32) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO users (id, username, password_hash, is_active, department_id, created_at, updated_at)
           VALUES ($1, $2, $3, true, $4, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            id.into(),
            format!("crm-funnel-scope-user-{id}").into(),
            "x".repeat(60).into(),
            dept_id.into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子用户 {id} 插入失败: {e}"));
}

async fn seed_customer(db: &sea_orm::DatabaseConnection) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "INSERT INTO customers (id, customer_code, customer_name, customer_type, status, payment_terms)
         VALUES ($1, $2, $3, 'retail', 'active', 30)",
        vec![
            CUSTOMER_ID.into(),
            "SO-CRM-FUNNEL-C".to_string().into(),
            "漏斗范围锁客户".to_string().into(),
        ],
    ))
    .await
    .expect("种子客户插入失败（crm_opportunity/sales_order FK 前置）");
}

async fn seed_opportunity(
    db: &sea_orm::DatabaseConnection,
    opp_no: &str,
    owner: i32,
    dept: i32,
    estimated: Decimal,
    expected_close: chrono::NaiveDate,
    actual_close: Option<chrono::NaiveDate>,
    stage: Option<&str>,
) {
    let stage_val: Option<String> = stage.map(|s| s.to_string());
    let actual_amount: Decimal = actual_close.map(|_| estimated).unwrap_or(Decimal::ZERO);
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO crm_opportunity
           (opportunity_no, opportunity_name, customer_id, owner_id, department_id,
            estimated_amount, actual_amount, expected_close_date, actual_close_date,
            opportunity_stage, owner_name, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            opp_no.to_string().into(),
            format!("商机 {opp_no}").into(),
            CUSTOMER_ID.into(),
            owner.into(),
            dept.into(),
            estimated.into(),
            actual_amount.into(),
            expected_close.into(),
            actual_close.into(),
            stage_val.into(),
            format!("owner-{owner}").into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子商机 {opp_no} 插入失败: {e}"));
}

async fn seed_lead(
    db: &sea_orm::DatabaseConnection,
    lead_no: &str,
    owner: i32,
    dept: i32,
    lead_status: &str,
) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO crm_lead
           (lead_no, lead_source, lead_status, contact_name, owner_id, department_id, owner_name, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            lead_no.to_string().into(),
            "web".to_string().into(),
            lead_status.to_string().into(),
            format!("联系人 {lead_no}").into(),
            owner.into(),
            dept.into(),
            format!("owner-{owner}").into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子线索 {lead_no} 插入失败: {e}"));
}

async fn seed_quotation(db: &sea_orm::DatabaseConnection, quot_no: &str, created_by: i64) {
    let today = chrono::Utc::now().date_naive();
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO sales_quotations
           (quotation_no, customer_id, sales_user_id, quotation_date, valid_until,
            currency, exchange_rate, base_currency, price_terms, tax_inclusive, tax_rate,
            subtotal, tax_amount, total_amount, status, created_by, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            quot_no.to_string().into(),
            CUSTOMER_ID.into(),
            created_by.into(),
            today.into(),
            today.into(),
            "CNY".to_string().into(),
            Decimal::ONE.into(),
            "CNY".to_string().into(),
            "FOB".to_string().into(),
            false.into(),
            Decimal::ZERO.into(),
            Decimal::ZERO.into(),
            Decimal::ZERO.into(),
            Decimal::ZERO.into(),
            "draft".to_string().into(),
            created_by.into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子报价 {quot_no} 插入失败: {e}"));
}

async fn seed_order(
    db: &sea_orm::DatabaseConnection,
    order_no: &str,
    amount: Decimal,
    created_by: i32,
    dept: i32,
) {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"INSERT INTO sales_orders
           (order_no, customer_id, order_date, subtotal, tax_amount, discount_amount,
            shipping_cost, total_amount, paid_amount, balance_amount, status,
            created_by, department_id, created_at, updated_at)
           VALUES ($1, $2, CURRENT_TIMESTAMP, $3, 0, 0, 0, $3, 0, $3, 'pending', $4, $5, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"#,
        vec![
            order_no.to_string().into(),
            CUSTOMER_ID.into(),
            amount.into(),
            created_by.into(),
            dept.into(),
        ],
    ))
    .await
    .unwrap_or_else(|e| panic!("种子销售订单 {order_no} 插入失败: {e}"));
}

fn json<T: serde::Serialize>(value: T) -> JsonValue {
    serde_json::to_value(value).expect("聚合结果必须可序列化")
}

fn funnel_service(db: sea_orm::DatabaseConnection) -> CrmService {
    CrmService::new(Arc::new(db))
}

#[tokio::test]
async fn forecast_accuracy_applies_owner_and_department_data_scope() {
    let db = setup_test_db().await;
    seed_user(&db, OWNER_A, 1).await;
    seed_user(&db, OWNER_B, 2).await;
    seed_user(&db, OWNER_C, 1).await;
    seed_customer(&db).await;

    let now = chrono::Utc::now().date_naive();
    let month = now.month();
    let year = now.year();
    // WON-A 的预计成交日置于上月，实际成交在本月：代表“上月预计、本月成交”的滞后单，
    // 使“预测支（预计成交）”与“成交支（实际成交）”不再重叠，避免预测统计把已成交
    // 单据重复计入，导致 self/dept/all 的 forecast_count 与预期不符。
    let last_month = now.checked_sub_months(Months::new(1)).unwrap_or(now);

    // 预测支：A/B/C 各一笔当月预计成交商机
    seed_opportunity(
        &db,
        "FUNNEL-FORECAST-A",
        OWNER_A,
        1,
        Decimal::new(10000, 2),
        now,
        None,
        None,
    )
    .await;
    seed_opportunity(
        &db,
        "FUNNEL-FORECAST-B",
        OWNER_B,
        2,
        Decimal::new(20000, 2),
        now,
        None,
        None,
    )
    .await;
    seed_opportunity(
        &db,
        "FUNNEL-FORECAST-C",
        OWNER_C,
        1,
        Decimal::new(30000, 2),
        now,
        None,
        None,
    )
    .await;
    // 实际成交支：A 一笔当月实际成交且 CLOSED_WON
    seed_opportunity(
        &db,
        "FUNNEL-WON-A",
        OWNER_A,
        1,
        Decimal::new(5000, 2),
        last_month,
        Some(now),
        Some("CLOSED_WON"),
    )
    .await;

    let svc = funnel_service(db);

    // self：只汇总本人行
    let result = json(
        svc.forecast_accuracy(
            year,
            month,
            Some(&scope_ctx(DataScope::Self_, OWNER_A, vec![1])),
        )
        .await
        .expect("self 预测应成功"),
    );
    assert_eq!(
        as_count(&result, "forecast_count"),
        1,
        "self 只应汇总本人预测商机: {result}"
    );
    assert!(
        (as_amount(&result, "forecast_amount") - 100.0).abs() < 1e-6,
        "self 预测金额只应为本人商机: {result}"
    );
    assert_eq!(
        as_count(&result, "won_count"),
        1,
        "self 只应汇总本人成交商机: {result}"
    );
    assert!(
        (as_amount(&result, "actual_amount") - 50.0).abs() < 1e-6,
        "self 实际金额只应为本人成交: {result}"
    );

    // dept：本人行 OR 部门∈集合（含 C 的同部门他人行）
    let result = json(
        svc.forecast_accuracy(
            year,
            month,
            Some(&member_scope_ctx(
                DataScope::Dept,
                OWNER_A,
                vec![1],
                vec![OWNER_A, OWNER_C],
            )),
        )
        .await
        .expect("dept 预测应成功"),
    );
    assert_eq!(
        as_count(&result, "forecast_count"),
        2,
        "dept 应汇总本人行+同部门他人行: {result}"
    );
    assert!(
        (as_amount(&result, "forecast_amount") - 400.0).abs() < 1e-6,
        "dept 预测金额应含同部门他人商机: {result}"
    );

    // all：全量
    let result = json(
        svc.forecast_accuracy(
            year,
            month,
            Some(&scope_ctx(DataScope::All, OWNER_A, vec![1])),
        )
        .await
        .expect("all 预测应成功"),
    );
    assert_eq!(
        as_count(&result, "forecast_count"),
        3,
        "all 应汇总全量预测商机: {result}"
    );
    assert!(
        (as_amount(&result, "forecast_amount") - 600.0).abs() < 1e-6,
        "all 预测金额应汇总全量: {result}"
    );

    // 无范围：内部受信调用保持全量口径
    let result = json(
        svc.forecast_accuracy(year, month, None)
            .await
            .expect("无范围预测应成功"),
    );
    assert_eq!(
        as_count(&result, "forecast_count"),
        3,
        "无范围保持全量口径: {result}"
    );
}

#[tokio::test]
async fn conversion_rate_analysis_applies_owner_and_department_data_scope() {
    let db = setup_test_db().await;
    seed_user(&db, OWNER_A, 1).await;
    seed_user(&db, OWNER_B, 2).await;
    seed_user(&db, OWNER_C, 1).await;
    seed_customer(&db).await;

    let now = chrono::Utc::now().date_naive();
    seed_opportunity(
        &db,
        "FUNNEL-CONV-A",
        OWNER_A,
        1,
        Decimal::new(10000, 2),
        now,
        None,
        Some("QUALIFICATION"),
    )
    .await;
    seed_opportunity(
        &db,
        "FUNNEL-CONV-B",
        OWNER_B,
        2,
        Decimal::new(20000, 2),
        now,
        None,
        Some("NEGOTIATION"),
    )
    .await;
    seed_opportunity(
        &db,
        "FUNNEL-CONV-C",
        OWNER_C,
        1,
        Decimal::new(30000, 2),
        now,
        None,
        Some("CLOSED_WON"),
    )
    .await;

    let svc = funnel_service(db);

    // self：仅本人
    let result = json(
        svc.conversion_rate_analysis(12, Some(&scope_ctx(DataScope::Self_, OWNER_A, vec![1])))
            .await
            .expect("self 转化率应成功"),
    );
    assert_eq!(
        as_count(&result, "total_opportunities"),
        1,
        "self 只应统计本人商机: {result}"
    );

    // dept：本人 + 同部门他人
    let result = json(
        svc.conversion_rate_analysis(
            12,
            Some(&member_scope_ctx(
                DataScope::Dept,
                OWNER_A,
                vec![1],
                vec![OWNER_A, OWNER_C],
            )),
        )
        .await
        .expect("dept 转化率应成功"),
    );
    assert_eq!(
        as_count(&result, "total_opportunities"),
        2,
        "dept 应统计本人+同部门他人: {result}"
    );

    // all：全量
    let result = json(
        svc.conversion_rate_analysis(12, Some(&scope_ctx(DataScope::All, OWNER_A, vec![1])))
            .await
            .expect("all 转化率应成功"),
    );
    assert_eq!(
        as_count(&result, "total_opportunities"),
        3,
        "all 应统计全量商机: {result}"
    );

    // 无范围：全量
    let result = json(
        svc.conversion_rate_analysis(12, None)
            .await
            .expect("无范围转化率应成功"),
    );
    assert_eq!(
        as_count(&result, "total_opportunities"),
        3,
        "无范围保持全量口径: {result}"
    );
}

#[tokio::test]
async fn sales_funnel_report_applies_multi_table_data_scope() {
    let db = setup_test_db().await;
    seed_user(&db, OWNER_A, 1).await;
    seed_user(&db, OWNER_B, 2).await;
    seed_user(&db, OWNER_C, 1).await;
    seed_customer(&db).await;

    let now = chrono::Utc::now().date_naive();

    // 线索：A/B/C 各一笔非公海行 + 一笔公海行（pool，所有范围可见）
    seed_lead(&db, "FUNNEL-LEAD-A", OWNER_A, 1, "new").await;
    seed_lead(&db, "FUNNEL-LEAD-B", OWNER_B, 2, "new").await;
    seed_lead(&db, "FUNNEL-LEAD-C", OWNER_C, 1, "new").await;
    seed_lead(&db, "FUNNEL-LEAD-POOL", 0, 0, "pool").await;

    // 商机：A/B/C 各一笔
    seed_opportunity(
        &db,
        "FUNNEL-OPP-A",
        OWNER_A,
        1,
        Decimal::new(10000, 2),
        now,
        None,
        None,
    )
    .await;
    seed_opportunity(
        &db,
        "FUNNEL-OPP-B",
        OWNER_B,
        2,
        Decimal::new(20000, 2),
        now,
        None,
        None,
    )
    .await;
    seed_opportunity(
        &db,
        "FUNNEL-OPP-C",
        OWNER_C,
        1,
        Decimal::new(30000, 2),
        now,
        None,
        None,
    )
    .await;

    // 报价：A/B 各一笔（sales_quotation 无 department_id，按 created_by 成员集合）
    seed_quotation(&db, "FUNNEL-QUOT-A", i64::from(OWNER_A)).await;
    seed_quotation(&db, "FUNNEL-QUOT-B", i64::from(OWNER_B)).await;

    // 订单：A/B/C 各一笔
    seed_order(&db, "FUNNEL-ORD-A", Decimal::new(10000, 2), OWNER_A, 1).await;
    seed_order(&db, "FUNNEL-ORD-B", Decimal::new(20000, 2), OWNER_B, 2).await;
    seed_order(&db, "FUNNEL-ORD-C", Decimal::new(30000, 2), OWNER_C, 1).await;

    let svc = funnel_service(db);

    // self：线索本人行 + 公海行；商机/订单仅本人行；报价仅本人行
    let result = json(
        svc.sales_funnel_report(
            None,
            None,
            Some(&scope_ctx(DataScope::Self_, OWNER_A, vec![1])),
        )
        .await
        .expect("self 漏斗应成功"),
    );
    // 线索：本人 A 的非公海行 + 公海行 = 2
    assert_eq!(
        as_count(&result, "lead_count"),
        2,
        "self 线索应含本人行+公海行: {result}"
    );
    assert_eq!(
        as_count(&result, "opportunity_count"),
        1,
        "self 商机只应汇总本人: {result}"
    );
    assert_eq!(
        as_count(&result, "quotation_count"),
        1,
        "self 报价只应汇总本人: {result}"
    );
    assert_eq!(
        as_count(&result, "order_count"),
        1,
        "self 订单只应汇总本人: {result}"
    );

    // dept：线索本人行 + 同部门他人行 + 公海行；商机/订单含同部门他人
    let result = json(
        svc.sales_funnel_report(
            None,
            None,
            Some(&member_scope_ctx(
                DataScope::Dept,
                OWNER_A,
                vec![1],
                vec![OWNER_A, OWNER_C],
            )),
        )
        .await
        .expect("dept 漏斗应成功"),
    );
    // 线索：A 非公海 + C 非公海 + 公海 = 3
    assert_eq!(
        as_count(&result, "lead_count"),
        3,
        "dept 线索应含本人+同部门他人+公海: {result}"
    );
    assert_eq!(
        as_count(&result, "opportunity_count"),
        2,
        "dept 商机应含本人+同部门他人: {result}"
    );
    assert_eq!(
        as_count(&result, "quotation_count"),
        1,
        "dept 报价应含本人行（报价仅 A/B，C 无报价）: {result}"
    );
    assert_eq!(
        as_count(&result, "order_count"),
        2,
        "dept 订单应含本人+同部门他人: {result}"
    );

    // all：全量（含公海行）
    let result = json(
        svc.sales_funnel_report(
            None,
            None,
            Some(&scope_ctx(DataScope::All, OWNER_A, vec![1])),
        )
        .await
        .expect("all 漏斗应成功"),
    );
    assert_eq!(
        as_count(&result, "lead_count"),
        4,
        "all 线索应含全量+公海: {result}"
    );
    assert_eq!(
        as_count(&result, "opportunity_count"),
        3,
        "all 商机应汇总全量: {result}"
    );
    assert_eq!(
        as_count(&result, "quotation_count"),
        2,
        "all 报价应汇总全量: {result}"
    );
    assert_eq!(
        as_count(&result, "order_count"),
        3,
        "all 订单应汇总全量: {result}"
    );

    // 无范围：全量口径
    let result = json(
        svc.sales_funnel_report(None, None, None)
            .await
            .expect("无范围漏斗应成功"),
    );
    assert_eq!(
        as_count(&result, "lead_count"),
        4,
        "无范围保持全量口径: {result}"
    );
    assert_eq!(
        as_count(&result, "opportunity_count"),
        3,
        "无范围商机全量: {result}"
    );
}
