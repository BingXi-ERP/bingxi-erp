//! CRM 域职责分离（客户经理 / 客户专员）的存量库同步。
//!
//! 职责分离重排：线索/商机/客户档案的建改删执行归 crm_rep，crm_manager 只审批+只读监督。
//! init 对存量库只补不删，以下已落库行需显式同步：
//! - 回收 crm_manager 的 crm-leads / crm-opportunities / crm-customers / customers 四枚通配，
//!   改为 read；customer-credits / five-dimension / sales-analysis 通配保留（无专员落点 + 授信三通道锁）。
//! - 给 crm_rep 补 crm-opportunities:delete、customers:update/delete 执行键（端点在册）。
//!
//! 幂等：精确通配删除，补插用 NOT EXISTS。down 恢复通配，不删补插的 read/执行行。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0007_narrow_crm_manager_role_permissions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_cm INTEGER;
    v_cr INTEGER;
    v_revoked INTEGER;
    v_reads INTEGER;
    v_added INTEGER;
BEGIN
    SELECT id INTO v_cm FROM "roles" WHERE "code" = 'crm_manager' LIMIT 1;
    SELECT id INTO v_cr FROM "roles" WHERE "code" = 'crm_rep' LIMIT 1;

    IF v_cm IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         USING (VALUES ('crm-leads','*'),('crm-opportunities','*'),
                       ('crm-customers','*'),('customers','*')) AS v(res, act)
         WHERE p."role_id" = v_cm AND p."resource_type" = v.res AND p."action" = v.act;
        GET DIAGNOSTICS v_revoked = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_cm, v.res, 'read', TRUE, NOW(), NOW()
          FROM (VALUES ('crm-leads'),('crm-opportunities'),('crm-customers'),('customers')) AS v(res)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_cm AND q."resource_type" = v.res
                  AND q."action" = 'read' AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_reads = ROW_COUNT;
    END IF;

    IF v_cr IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_cr, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('crm-opportunities','delete'),('customers','update'),('customers','delete')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_cr AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_added = ROW_COUNT;
    END IF;

    RAISE NOTICE 'CRM 职责分离：CM 回收通配 % 补只读 % 行；CR 补执行 % 行',
        v_revoked, v_reads, v_added;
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
    v_cm INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_cm FROM "roles" WHERE "code" = 'crm_manager' LIMIT 1;
    IF v_cm IS NULL THEN
        RAISE NOTICE 'crm_manager 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_cm, v.res, '*', TRUE, NOW(), NOW()
      FROM (VALUES ('crm-leads'),('crm-opportunities'),('crm-customers'),('customers')) AS v(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_cm AND q."resource_type" = v.res
              AND q."action" = '*' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'crm_manager down：恢复通配 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
