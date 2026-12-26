//! m0151：八角色权限矩阵存量库对齐。
//!
//! 与 `init_service_ops/permission.rs` 种子同口径：给 8 个内置角色补差集授权键，
//! 并把 production_manager 的 `production-orders/*` 通配行收为显式动作键。
//! 补插幂等（`WHERE NOT EXISTS`，角色级 allowed=true），不覆盖既有显式拒绝行
//! （`allowed=false` 的行不满足补插条件，拒绝语义原样保留）。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0151_align_role_permission_matrix"
    }
}

/// (角色码, [(资源, 动作)]) —— 与种子矩阵逐项同源。
const GRANTS: &[(&str, &[(&str, &str)])] = &[
    (
        "sales_manager",
        &[
            ("stock", "read"),
            ("quality-inspections", "read"),
            ("logistics", "read"),
        ],
    ),
    (
        "sales_rep",
        &[
            ("products", "read"),
            ("stock", "read"),
            ("quality-inspections", "read"),
            ("logistics", "read"),
            ("sales-analysis", "read"),
        ],
    ),
    (
        "production_manager",
        &[
            ("production-orders", "read"),
            ("production-orders", "create"),
            ("production-orders", "update"),
            ("production-orders", "delete"),
            ("production-orders", "submit"),
            ("quality-inspections", "read"),
        ],
    ),
    (
        "quality_inspector",
        &[
            ("production-orders", "read"),
            ("stock", "read"),
            ("bpm-tasks", "read"),
        ],
    ),
    (
        "warehouse_keeper",
        &[("logistics", "read"), ("quality-inspections", "read")],
    ),
    (
        "logistics_coordinator",
        &[
            ("stock", "read"),
            ("warehouses", "read"),
            ("orders", "read"),
            ("bpm-tasks", "read"),
        ],
    ),
    (
        "finance_manager",
        &[
            ("ar-invoices", "read"),
            ("ar-payments", "read"),
            ("ar-verifications", "read"),
            ("ar-collections", "read"),
            ("ar-aging", "read"),
            ("ar-daily", "read"),
            ("ar-monthly", "read"),
            ("ar-statistics", "read"),
            ("customers", "read"),
            ("suppliers", "read"),
            ("orders", "read"),
            ("purchase-orders", "read"),
            ("stock", "read"),
        ],
    ),
    (
        "purchase_clerk",
        &[
            ("warehouses", "read"),
            ("stock", "read"),
            ("ap-invoices", "read"),
            ("ap-payments", "read"),
            ("ap-verifications", "read"),
            ("ap-reconciliations", "read"),
            ("ap-aging", "read"),
            ("ap-daily", "read"),
            ("ap-monthly", "read"),
            ("ap-statistics", "read"),
            ("bpm-tasks", "read"),
        ],
    ),
];

fn grant_rows_sql() -> String {
    let mut rows = String::new();
    for (role, pairs) in GRANTS {
        for (resource, action) in pairs.iter() {
            if !rows.is_empty() {
                rows.push_str(",\n                ");
            }
            rows.push_str(&format!("('{}','{}','{}')", role, resource, action));
        }
    }
    rows
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = format!(
            r#"
DO $$
BEGIN
    DELETE FROM "role_permissions" p
     WHERE p."resource_type" = 'production-orders' AND p."action" = '*'
       AND p."role_id" IN (SELECT id FROM "roles" WHERE "code" = 'production_manager');

    FOR r IN SELECT id FROM "roles" WHERE "code" IN
        ('sales_manager','sales_rep','production_manager','quality_inspector',
         'warehouse_keeper','logistics_coordinator','finance_manager','purchase_clerk')
    LOOP
        FOR rec IN SELECT * FROM (VALUES
                {rows}
            ) AS grant_row(role_code, res, act)
        WHERE grant_row.role_code = (SELECT code FROM "roles" WHERE id = r.id)
        LOOP
            INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
            SELECT r.id, rec.res, rec.act, TRUE, NOW(), NOW()
             WHERE NOT EXISTS (
                   SELECT 1 FROM "role_permissions" q
                    WHERE q."role_id" = r.id AND q."resource_type" = v.res
                      AND q."action" = v.act AND q."allowed" = TRUE
             );
        END LOOP;
    END LOOP;
    RAISE NOTICE '八角色权限矩阵存量对齐完成';
END
$$;
"#,
            rows = grant_rows_sql()
        );
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
                   SELECT id, 'production-orders', '*', TRUE, NOW(), NOW()
                     FROM "roles" WHERE "code" = 'production_manager'
                     AND NOT EXISTS (SELECT 1 FROM "role_permissions" q
                                      WHERE q."role_id" = "roles".id AND q."resource_type" = 'production-orders'
                                        AND q."action" = '*');"#,
            )
            .await?;
        Ok(())
    }
}
