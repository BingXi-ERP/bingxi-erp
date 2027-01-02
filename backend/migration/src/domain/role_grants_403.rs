//! m0157：岗位本职 403 授权补齐——gm 安全日志/统计、cashier 科目树、finance 财务总览卡、
//! quality_safety 8D 与导出审批只读授权行（存量库通道）。
//!
//! ## 背景
//! 15 角色真实登录验证暴露的本职 403：gm 读 /login-logs、/alerts、/locked-accounts、/stats
//! 被拒（company-profile:read 已由 m0156 补齐，本域不重复）；cashier 制单需 GET /subjects/tree
//! 被拒；finance 财务总览现金流量/利润成本卡缺 gate 键；quality_safety 读 /quality-8d-reports
//! 与 /export-approvals 被拒。初始化矩阵 init_service_ops/permission.rs 已同步补入上述九行只读
//! 授予，PERMISSION_RESOURCES 亦补齐缺失资源名；种子只在新装初始化时落库，存量库 system 域
//! 早已记账、升级不重放，故本域把存量库缺的授权行补齐，两通道同源。
//!
//! ## 幂等
//! 补插用 `WHERE NOT EXISTS` 按 (role_id, resource_type, action) 判重，重跑等价（同键人工显式
//! allowed=false 拒绝行不被覆盖）；命中行数以 RAISE NOTICE 外显不静默。down 按
//! (role_code, resource_type, action) 三元组精确删本域补入的九行，不碰其它角色已有授权
//! （如 gm 既有的 export-approvals:read）。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    hit INTEGER;
BEGIN
    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT r."id", k.rt, 'read', true, NOW(), NOW()
      FROM "roles" r
     CROSS JOIN (VALUES
        ('gm', 'login-logs'),
        ('gm', 'alerts'),
        ('gm', 'locked-accounts'),
        ('gm', 'stats'),
        ('cashier', 'subjects'),
        ('finance', 'finance-cash-flow'),
        ('finance', 'finance-income-statement'),
        ('quality_safety', 'quality-8d-reports'),
        ('quality_safety', 'export-approvals')
     ) AS k(role_code, rt)
     WHERE r."code" = k.role_code
       AND NOT EXISTS (SELECT 1 FROM "role_permissions" q
                        WHERE q."role_id" = r."id" AND q."resource_type" = k.rt AND q."action" = 'read');
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0157：岗位本职只读授权补齐，role_permissions 实际写入 % 行（0 行=已存在或重跑，等价）', hit;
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
    hit INTEGER;
BEGIN
    DELETE FROM "role_permissions" rp
      USING "roles" r
     WHERE rp."role_id" = r."id"
       AND (r."code", rp."resource_type", rp."action") IN (
            ('gm', 'login-logs', 'read'),
            ('gm', 'alerts', 'read'),
            ('gm', 'locked-accounts', 'read'),
            ('gm', 'stats', 'read'),
            ('cashier', 'subjects', 'read'),
            ('finance', 'finance-cash-flow', 'read'),
            ('finance', 'finance-income-statement', 'read'),
            ('quality_safety', 'quality-8d-reports', 'read'),
            ('quality_safety', 'export-approvals', 'read')
       );
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0157 down：删除本域补入的九行只读授权，命中删除 % 行（0 行=已删，重复回退等价）', hit;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
