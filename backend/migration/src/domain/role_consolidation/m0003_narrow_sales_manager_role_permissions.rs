//! sales_manager 销售主管职责收窄的存量库同步：回收执行类越界授权、补执行岗落点。
//!
//! ## 背景
//! 职责分离重排（严格 SoD 建审分离）：销售主管只审批 + 只读监督，不持执行类写权。
//! 矩阵（init_service_ops/permission.rs）的 sales_manager 组已收窄，但 init 对存量库
//! 只补不删，下列已落库的越界授权需显式回收：
//! - orders:update / orders:delete（改单删除归 sales_rep）
//! - customers:* / custom-orders:* / color-cards:* / color-prices:*（收窄为 read，写归执行岗）
//! - contract-templates:update（模板维护归 system_admin）
//!
//! ## 动作
//! 1. 回收 sales_manager 上述越界行（通配整行删、orders 的 update/delete 删）；
//! 2. 补齐收窄后的 read 行（customers/custom-orders/color-cards/color-prices，防监督面缩水）；
//! 3. 给 sales_rep 补 custom-orders 的 read/create/update/delete（原仅主管通配持有，
//!    收窄后建改删必须落到执行岗，否则定制订单断链）。
//!
//! ## 幂等
//! 回收用精确 (resource, action) 删除，不存在时 DELETE 0 行属正常；
//! 补插用 WHERE NOT EXISTS 防重。down 恢复被删行、不删补插的 read（read 是通配子集）。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0003_narrow_sales_manager_role_permissions"
    }
}

/// sales_manager 要回收的 (资源, 动作)
const REVOKE: &[(&str, &str)] = &[
    ("orders", "update"),
    ("orders", "delete"),
    ("customers", "*"),
    ("custom-orders", "*"),
    ("color-cards", "*"),
    ("color-prices", "*"),
    ("contract-templates", "update"),
];

/// sales_manager 收窄后补的只读行
const READ_BACKFILL: &[(&str, &str)] = &[
    ("customers", "read"),
    ("custom-orders", "read"),
    ("color-cards", "read"),
    ("color-prices", "read"),
];

/// sales_rep 补的执行行（原仅主管通配持有，收窄后断链）
const REP_BACKFILL: &[(&str, &str)] = &[
    ("custom-orders", "read"),
    ("custom-orders", "create"),
    ("custom-orders", "update"),
    ("custom-orders", "delete"),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_mgr INTEGER;
    v_rep INTEGER;
    v_revoked INTEGER;
    v_reads INTEGER;
    v_reps INTEGER;
BEGIN
    SELECT id INTO v_mgr FROM "roles" WHERE "code" = 'sales_manager' LIMIT 1;
    SELECT id INTO v_rep FROM "roles" WHERE "code" = 'sales_rep' LIMIT 1;

    IF v_mgr IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         USING (VALUES ('orders','update'),('orders','delete'),('customers','*'),
                       ('custom-orders','*'),('color-cards','*'),('color-prices','*'),
                       ('contract-templates','update')) AS v(res, act)
         WHERE p."role_id" = v_mgr AND p."resource_type" = v.res AND p."action" = v.act;
        GET DIAGNOSTICS v_revoked = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_mgr, v.res, 'read', TRUE, NOW(), NOW()
          FROM (VALUES ('customers'),('custom-orders'),('color-cards'),('color-prices')) AS v(res)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_mgr AND q."resource_type" = v.res
                  AND q."action" = 'read' AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_reads = ROW_COUNT;
    END IF;

    IF v_rep IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_rep, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('custom-orders','read'),('custom-orders','create'),
                       ('custom-orders','update'),('custom-orders','delete')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_rep AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_reps = ROW_COUNT;
    END IF;

    RAISE NOTICE 'sales_manager 收窄：回收 % 行、补只读 % 行；sales_rep 补定制订单 % 行',
        v_revoked, v_reads, v_reps;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 恢复被回收的越界行（逆向）；不删收窄后补的 read/rep 行（冗余但无害）。
        let sql = r#"
DO $$
DECLARE
    v_mgr INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_mgr FROM "roles" WHERE "code" = 'sales_manager' LIMIT 1;
    IF v_mgr IS NULL THEN
        RAISE NOTICE 'sales_manager 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_mgr, v.res, v.act, TRUE, NOW(), NOW()
      FROM (VALUES ('orders','update'),('orders','delete'),('customers','*'),
                   ('custom-orders','*'),('color-cards','*'),('color-prices','*'),
                   ('contract-templates','update')) AS v(res, act)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_mgr AND q."resource_type" = v.res
              AND q."action" = v.act AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'sales_manager down：恢复越界行 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
