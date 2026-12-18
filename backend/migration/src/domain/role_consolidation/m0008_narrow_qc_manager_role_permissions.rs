//! 质检域职责分离（质检经理 / 质检员）的存量库同步。
//!
//! 职责分离重排：具体检验执行（建改删）归 quality_inspector 质检员，
//! qc_manager 质检经理只读监督 + 让步/改判审批。init 对存量库只补不删，
//! 以下已落库行需显式同步：
//! - 回收 qc_manager 的 quality-inspections / fabric-inspections / fabric-defects
//!   三枚通配，改为 read；quality-issues/quality-standards/textile-* 保留
//!   （质量体系主数据维护权，检验员无落点）。
//! - purchase-receipts 的 concession/rejudge（审批语义）本就非通配，保留不动。
//!
//! 幂等：精确通配删除，补插用 NOT EXISTS。down 恢复通配，不删补插的 read。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0008_narrow_qc_manager_role_permissions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_qc INTEGER;
    v_revoked INTEGER;
    v_reads INTEGER;
BEGIN
    SELECT id INTO v_qc FROM "roles" WHERE "code" = 'qc_manager' LIMIT 1;
    IF v_qc IS NULL THEN
        RAISE NOTICE 'qc_manager 不存在，本次未处理';
        RETURN;
    END IF;

    DELETE FROM "role_permissions" p
     USING (VALUES ('quality-inspections','*'),('fabric-inspections','*'),('fabric-defects','*')) AS v(res, act)
     WHERE p."role_id" = v_qc AND p."resource_type" = v.res AND p."action" = v.act;
    GET DIAGNOSTICS v_revoked = ROW_COUNT;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_qc, v.res, 'read', TRUE, NOW(), NOW()
      FROM (VALUES ('quality-inspections'),('fabric-inspections'),('fabric-defects')) AS v(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_qc AND q."resource_type" = v.res
              AND q."action" = 'read' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_reads = ROW_COUNT;

    RAISE NOTICE 'qc_manager 收窄：回收通配 % 行、补只读 % 行', v_revoked, v_reads;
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
    v_qc INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_qc FROM "roles" WHERE "code" = 'qc_manager' LIMIT 1;
    IF v_qc IS NULL THEN
        RAISE NOTICE 'qc_manager 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_qc, v.res, '*', TRUE, NOW(), NOW()
      FROM (VALUES ('quality-inspections'),('fabric-inspections'),('fabric-defects')) AS v(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_qc AND q."resource_type" = v.res
              AND q."action" = '*' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'qc_manager down：恢复通配 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
