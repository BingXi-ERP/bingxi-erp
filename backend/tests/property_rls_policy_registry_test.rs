//! RLS 策略与关键 CHECK 约束的真实库登记契约锁
//!
//! 不变量：迁移声明的 RLS 策略必须在迁移后真实存在——建库与策略漂移在此失败，
//! 而不是在生产被发现。夹具 `setup_test_db()` 跑完全部迁移但只 TRUNCATE 业务表
//! 数据，不删除策略/约束定义，因此本测试观测到的是迁移后的真实目录状态。

mod test_common;

use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use test_common::setup_test_db;

/// 迁移中声明过的 RLS 策略名（去重后的权威集合）。
///
/// 来源（逐文件 CREATE POLICY）：
/// - backend/migration/src/domain/finance/mod.rs:123/139/155/171/185（首次创建 5 张表策略）
/// - backend/migration/src/domain/rls_dept/mod.rs:146/163/179/195/213（DROP+CREATE 同名重建）
/// - backend/migration/src/domain/rls_mode/mod.rs:26/45/63/81/99（DROP+CREATE 同名重建）
/// 三个迁移对同一组 5 个策略名反复重建，最终库中应恰好存在这 5 个名字。
const DECLARED_RLS_POLICIES: &[(&str, &str)] = &[
    ("customers_isolation", "customers"),
    ("suppliers_isolation", "suppliers"),
    ("sales_orders_isolation", "sales_orders"),
    ("crm_lead_isolation", "crm_lead"),
    ("crm_opportunity_isolation", "crm_opportunity"),
];

/// 迁移中显式启用 RLS 的表（ENABLE ROW LEVEL SECURITY）。
///
/// 来源：backend/migration/src/domain/finance/mod.rs:122/138/154/170/184
/// （后续 rls_dept/rls_mode 仅 DROP/CREATE POLICY，未再关闭 RLS）。
const RLS_ENABLED_TABLES: &[&str] = &[
    "customers",
    "suppliers",
    "sales_orders",
    "crm_lead",
    "crm_opportunity",
];

/// 读取 public schema 下所有 RLS 策略（policyname, tablename）。
async fn load_pg_policies(db: &sea_orm::DatabaseConnection) -> Vec<(String, String)> {
    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT policyname::text, tablename::text \
             FROM pg_policies \
             WHERE schemaname = 'public' \
             ORDER BY tablename, policyname"
                .to_owned(),
        ))
        .await
        .expect("查询 pg_policies 失败：需要真实 PostgreSQL 且迁移已应用");

    rows.into_iter()
        .map(|row| {
            let policyname: String = row
                .try_get("", "policyname")
                .expect("pg_policies.policyname 列必须可读为 String");
            let tablename: String = row
                .try_get("", "tablename")
                .expect("pg_policies.tablename 列必须可读为 String");
            (policyname, tablename)
        })
        .collect()
}

/// 读取 public schema 下已启用 RLS 的表名（relrowsecurity = true）。
async fn load_rls_enabled_tables(db: &sea_orm::DatabaseConnection) -> Vec<String> {
    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Postgres,
            "SELECT c.relname::text AS relname \
             FROM pg_class c \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE n.nspname = 'public' AND c.relrowsecurity = true \
             ORDER BY c.relname"
                .to_owned(),
        ))
        .await
        .expect("查询 pg_class.relrowsecurity 失败：需要真实 PostgreSQL 且迁移已应用");

    rows.into_iter()
        .map(|row| {
            row.try_get("", "relname")
                .expect("pg_class.relname 列必须可读为 String")
        })
        .collect()
}

#[ignore = "需要 PostgreSQL：运行 cargo test --test property_rls_policy_registry_test -- --ignored --nocapture"]
#[tokio::test]
async fn test_rls策略_迁移声明的策略与启用表在真实库中全部存在() {
    let db = setup_test_db().await;

    let policies = load_pg_policies(&db).await;
    let policy_pairs: Vec<(String, String)> = policies.clone();

    for (policy, table) in DECLARED_RLS_POLICIES {
        let found = policy_pairs.iter().any(|(p, t)| p == policy && t == table);
        assert!(
            found,
            "迁移声明的 RLS 策略缺失：policy={} table={}；pg_policies 实际内容={:?}。\
             这意味着迁移未应用/策略被漂移删除，生产会失去行级隔离。",
            policy, table, policy_pairs
        );
    }

    // 只要求“声明的都在且不少于声明数”，不禁止未来迁移新增策略（extras 由新迁移负责登记）。
    assert!(
        policy_pairs.len() >= DECLARED_RLS_POLICIES.len(),
        "pg_policies 中 public schema 策略总数({}) 小于迁移声明数({})，存在策略丢失；实际={:?}",
        policy_pairs.len(),
        DECLARED_RLS_POLICIES.len(),
        policy_pairs
    );

    let rls_tables = load_rls_enabled_tables(&db).await;
    for table in RLS_ENABLED_TABLES {
        assert!(
            rls_tables.iter().any(|t| t == table),
            "迁移声明启用 RLS 的表未开启 relrowsecurity：table={}；实际已开启 RLS 的表={:?}",
            table,
            rls_tables
        );
    }
}

/// 关键业务 CHECK 约束抽样：TOCTOU 五表的状态列 CHECK 全覆盖 + 库存状态机核心。
///
/// 选取依据（均有明确迁移来源与业务状态机守卫意义）：
/// - chk_wage_record_status：backend/migration/src/domain/wage_energy_vocab_check/m0103_apply_wage_energy_vocab_checks.rs:78
///   （wage_record 是 TOCTOU 目标表之一，状态词表由迁移钉死）
/// - chk_energy_allocation_record_status：同上 :141
///   （energy_allocation_record 是 TOCTOU 目标表之一）
/// - chk_dye_batch_rework_status / chk_chemical_requisition_status / chk_outsourcing_order_status：
///   backend/migration/src/domain/toctou_vocab_check/m0149_apply_toctou_vocab_checks.rs
///   （TOCTOU 五表其余三张，建表时无 CHECK，由 m0149 收口补齐；本断言锁其不得回退）
/// - chk_inventory_stocks_stock_status：backend/migration/src/domain/status_vocab_check/mod.rs:122
///   （库存状态机核心不变量，阻止词表外脏值）
const CRITICAL_CHECK_CONSTRAINTS: &[(&str, &str)] = &[
    ("chk_wage_record_status", "wage_record"),
    (
        "chk_energy_allocation_record_status",
        "energy_allocation_record",
    ),
    ("chk_dye_batch_rework_status", "dye_batch_rework"),
    ("chk_chemical_requisition_status", "chemical_requisition"),
    ("chk_outsourcing_order_status", "outsourcing_order"),
    ("chk_inventory_stocks_stock_status", "inventory_stocks"),
];

/// 读取 public schema 下指定名称的 CHECK 约束（conname, 表名）。
async fn load_check_constraints(
    db: &sea_orm::DatabaseConnection,
    names: &[&str],
) -> Vec<(String, String)> {
    // 用 IN 列表拼接（名字来自编译期常量，非用户输入）。
    let in_list = names
        .iter()
        .map(|n| format!("'{}'", n.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT c.conname::text AS conname, c.conrelid::regclass::text AS table_name \
         FROM pg_constraint c \
         WHERE c.contype = 'c' \
           AND c.connamespace = 'public'::regnamespace \
           AND c.conname IN ({in_list}) \
         ORDER BY c.conname"
    );
    let rows = db
        .query_all(Statement::from_string(DatabaseBackend::Postgres, sql))
        .await
        .expect("查询 pg_constraint 失败：需要真实 PostgreSQL 且迁移已应用");

    rows.into_iter()
        .map(|row| {
            let conname: String = row
                .try_get("", "conname")
                .expect("pg_constraint.conname 列必须可读为 String");
            let table_name: String = row
                .try_get("", "table_name")
                .expect("pg_constraint.conrelid::regclass 列必须可读为 String");
            (conname, table_name)
        })
        .collect()
}

#[ignore = "需要 PostgreSQL：运行 cargo test --test property_rls_policy_registry_test -- --ignored --nocapture"]
#[tokio::test]
async fn test_check约束_关键状态列约束在真实库中存在() {
    let db = setup_test_db().await;

    let names: Vec<&str> = CRITICAL_CHECK_CONSTRAINTS.iter().map(|(n, _)| *n).collect();
    let found = load_check_constraints(&db, &names).await;

    for (name, expected_table) in CRITICAL_CHECK_CONSTRAINTS {
        let hit = found.iter().find(|(n, _)| n == name);
        assert!(
            hit.is_some(),
            "迁移声明的关键 CHECK 约束缺失：constraint={} table={}；pg_constraint 实际命中={:?}。\
             这意味着状态词表约束未落库，脏状态可绕过应用层直接写入。",
            name,
            expected_table,
            found
        );
        let (_, actual_table) = hit.unwrap();
        // regclass 文本可能带 schema 前缀（public.wage_record）或不带，做宽松匹配。
        assert!(
            actual_table == expected_table
                || actual_table.ends_with(&format!(".{}", expected_table)),
            "CHECK 约束 {} 存在但挂载表不符：期望表={} 实际表={}（pg_constraint 实际命中={:?}）",
            name,
            expected_table,
            actual_table,
            found
        );
    }
}
