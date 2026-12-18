//! 生产域建审分离（生产经理 / 染色主管）的存量库同步。
//!
//! 职责分离重排：染色执行（建改删）归 dyeing_master，审批（approve/reject）归
//! production_manager。init 对存量库只补不删，以下已落库行需显式回收：
//! - production_manager：dye-recipes / production-recipes / dye-batch-reworks 的通配 *
//!   （含建+审）收窄为 read + approve(/reject)；
//! - dyeing_master：dye-recipes:* / dye-recipes:approve / production-recipes:* /
//!   dye-batch-reworks:*（含建+审）收窄为执行键（read/create/update/delete），
//!   approve 归经理。
//!
//! production-orders:* 保留（matrix_test 硬锁 + BPM 审批链依赖），不属本次范围。
//! 幂等：精确 (resource, action) 删除，补插用 NOT EXISTS。down 恢复通配/approve。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0006_narrow_production_roles_permissions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_pm INTEGER;
    v_dm INTEGER;
    v_pm_revoked INTEGER;
    v_dm_revoked INTEGER;
    v_pm_added INTEGER;
BEGIN
    SELECT id INTO v_pm FROM "roles" WHERE "code" = 'production_manager' LIMIT 1;
    SELECT id INTO v_dm FROM "roles" WHERE "code" = 'dyeing_master' LIMIT 1;

    IF v_pm IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         USING (VALUES ('dye-recipes','*'),('production-recipes','*'),('dye-batch-reworks','*'),
                       ('greige-fabrics','*')) AS v(res, act)
         WHERE p."role_id" = v_pm AND p."resource_type" = v.res AND p."action" = v.act;
        GET DIAGNOSTICS v_pm_revoked = ROW_COUNT;

        -- greige-fabrics 通配来自 greige_manager 合并（建档岗本职），按显式建改删收敛；
        -- delete 必须落在本岗，否则删除端点除超管外不可达。
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_pm, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('dye-recipes','approve'),('dye-recipes','reject'),
                       ('production-recipes','approve'),
                       ('dye-batch-reworks','approve'),
                       ('lab-dip','create'),
                       ('greige-fabrics','read'),('greige-fabrics','create'),
                       ('greige-fabrics','update'),('greige-fabrics','delete')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_pm AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_pm_added = ROW_COUNT;
    END IF;

    IF v_dm IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         USING (VALUES ('dye-recipes','*'),('dye-recipes','approve'),
                       ('production-recipes','*'),('dye-batch-reworks','*')) AS v(res, act)
         WHERE p."role_id" = v_dm AND p."resource_type" = v.res AND p."action" = v.act;
        GET DIAGNOSTICS v_dm_revoked = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_dm, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('dye-recipes','update'),('dye-batch-reworks','read'),
                       ('dye-batch-reworks','create'),('dye-batch-reworks','update'),
                       ('dye-batch-reworks','delete'),
                       -- 染缸批次页坯布下拉需要读 greige_fabric
                       ('greige-fabrics','read')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_dm AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
    END IF;

    RAISE NOTICE '生产建审分离：PM 回收 % 补审批 % 行；DM 回收建审通配 % 行',
        v_pm_revoked, v_pm_added, v_dm_revoked;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 恢复 PM/DM 被回收的通配；不删补插的审批/执行行。
        let sql = r#"
DO $$
DECLARE
    v_pm INTEGER;
    v_dm INTEGER;
BEGIN
    SELECT id INTO v_pm FROM "roles" WHERE "code" = 'production_manager' LIMIT 1;
    SELECT id INTO v_dm FROM "roles" WHERE "code" = 'dyeing_master' LIMIT 1;

    IF v_pm IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_pm, v.res, '*', TRUE, NOW(), NOW()
          FROM (VALUES ('dye-recipes'),('production-recipes'),('dye-batch-reworks')) AS v(res)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_pm AND q."resource_type" = v.res
                  AND q."action" = '*' AND q."allowed" = TRUE
         );
    END IF;

    IF v_dm IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_dm, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('dye-recipes','*'),('dye-recipes','approve'),
                       ('production-recipes','*'),('dye-batch-reworks','*')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_dm AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
    END IF;

    RAISE NOTICE 'production down：恢复 PM/DM 通配';
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
