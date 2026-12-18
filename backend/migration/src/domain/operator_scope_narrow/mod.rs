//! operator 操作员职责面收窄的存量库同步：回收 reports:read。
//!
//! ## 为什么需要本迁移
//! init 矩阵已把 operator 的 `reports:read` 撤销（该岗定位是业务域只读，报表引擎不在其
//! 业务面内），但 init 对存量库只补不删，已落库的授权行不会自己消失。
//!
//! ## 为什么这条键会让人越域
//! `reports` 在 `frontend/src/utils/permissions.ts` 的 `COARSE_DOMAIN_RESOURCES.finance`
//! 展开集内，粗域门把「持本域任一细资源读键」当作「可进本域壳页」。只持 `reports:read`
//! 的操作员因此能打开 `/finance`、`/ar`、`/voucher` 等财务壳页——第三方工单 BUG-012/013
//! 实测「操作员可见全部 9 个一级菜单、可直达 /finance」。
//!
//! ## 为什么改角色而不改粗域成员表
//! auditor / sales_manager / purchase_manager / qc_manager / dyeing_master 在财务域
//! **同样只持 `reports:read`**，把 reports 从 finance 展开集移除会让这五个岗一起失去
//! 财务页可达（已实测导致 4 组权限矩阵判红）。可区分的只有角色本身，故按角色收权。
//!
//! ## 为什么是链尾新顶层域
//! 并入已应用的域在复用库上会因台账已按域名记账被整体跳过，收权动作永不执行。
//!
//! 幂等：精确 (role, resource, action) 删除，缺行 DELETE 0 属正常；down 恢复该行。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_operator_scope_narrow"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_role INTEGER;
    v_revoked INTEGER;
BEGIN
    SELECT id INTO v_role FROM "roles" WHERE "code" = 'operator' LIMIT 1;
    IF v_role IS NULL THEN
        RAISE NOTICE 'operator 角色不存在（新装库未播种或已停用），本次未处理';
        RETURN;
    END IF;

    DELETE FROM "role_permissions" p
     WHERE p."role_id" = v_role
       AND p."resource_type" = 'reports'
       AND p."action" = 'read';
    GET DIAGNOSTICS v_revoked = ROW_COUNT;

    RAISE NOTICE 'operator 职责面收窄：回收 reports:read % 行', v_revoked;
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
    v_role INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_role FROM "roles" WHERE "code" = 'operator' LIMIT 1;
    IF v_role IS NULL THEN
        RAISE NOTICE 'operator 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_role, 'reports', 'read', TRUE, NOW(), NOW()
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_role AND q."resource_type" = 'reports'
              AND q."action" = 'read' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'operator down：恢复 reports:read % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
