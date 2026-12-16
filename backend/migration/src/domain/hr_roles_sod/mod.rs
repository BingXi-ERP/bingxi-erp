//! 人事域职责分离（人事经理 / 人事专员）的存量库同步。
//!
//! ## 为什么是独立顶层域
//! 角色收窄的存量迁移必须落在**链尾新顶层域**：并入已应用的 `role_consolidation` 域
//! 在复用库上会因台账已按域名记账被整体跳过，收窄动作永不执行。本域只做人事域一条，
//! 与财务域、质检域等各域迁移彼此独立、顺序无关。
//!
//! ## 职责分离重排
//! 员工/部门/工价/工资记录的建改删执行归 hr_specialist 人事专员；
//! hr_manager 人事经理只读监督 + 工资审批（confirm/pay）。init 对存量库只补不删，
//! 以下已落库行需显式同步：
//! - 回收 hr_manager 的 employees/departments/wages/wage-rates/wage-records 五枚通配，
//!   改为 read（wage-records 另补 confirm/pay 审批键与 export 导出键）；
//! - 给 hr_specialist 补 departments 建改删、wages/wage-rates/wage-records 建改删、
//!   wage-records:cancel 执行键（端点均在册；activate/disable/calculate 不在动作关键字表，
//!   由各资源 create 键覆盖，不单列）。
//!
//! 幂等：精确通配删除，补插用 NOT EXISTS。down 恢复 hr_manager 通配，不删补插的显式键。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_hr_roles_sod"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_hm INTEGER;
    v_hs INTEGER;
    v_revoked INTEGER;
    v_hm_added INTEGER;
    v_hs_added INTEGER;
BEGIN
    SELECT id INTO v_hm FROM "roles" WHERE "code" = 'hr_manager' LIMIT 1;
    SELECT id INTO v_hs FROM "roles" WHERE "code" = 'hr_specialist' LIMIT 1;

    IF v_hm IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         USING (VALUES ('employees'),('departments'),('wages'),('wage-rates'),('wage-records')) AS v(res)
         WHERE p."role_id" = v_hm AND p."resource_type" = v.res AND p."action" = '*';
        GET DIAGNOSTICS v_revoked = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_hm, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('employees','read'),('departments','read'),('wages','read'),
                       ('wages','print'),('wage-rates','read'),('wage-records','read'),
                       ('wage-records','confirm'),('wage-records','pay'),
                       ('wage-records','export')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_hm AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_hm_added = ROW_COUNT;
    ELSE
        RAISE NOTICE 'hr_manager 不存在，本次未处理';
    END IF;

    IF v_hs IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_hs, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('departments','create'),('departments','update'),('departments','delete'),
                       ('wages','create'),
                       ('wage-rates','create'),('wage-rates','update'),('wage-rates','delete'),
                       ('wage-records','create'),('wage-records','update'),('wage-records','delete'),
                       ('wage-records','cancel')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_hs AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_hs_added = ROW_COUNT;
    ELSE
        RAISE NOTICE 'hr_specialist 不存在，本次未补执行键';
    END IF;

    RAISE NOTICE '人事域职责分离：hr_manager 回收通配 % 行/补 % 行；hr_specialist 补执行键 % 行',
        v_revoked, v_hm_added, v_hs_added;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_hm INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_hm FROM "roles" WHERE "code" = 'hr_manager' LIMIT 1;
    IF v_hm IS NULL THEN
        RAISE NOTICE 'hr_manager 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_hm, v.res, '*', TRUE, NOW(), NOW()
      FROM (VALUES ('employees'),('departments'),('wages'),('wage-rates'),('wage-records')) AS v(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_hm AND q."resource_type" = v.res
              AND q."action" = '*' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'hr_manager down：恢复通配 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
