//! m0155：坏账核销审批授权补齐——finance 与 gm 两岗位补 bad-debts approve/reject
//! 授权行（存量库通道）。
//!
//! ## 背景
//! 核销自审拦截改为按 bad-debts approve/reject 权限键判定后，初始化种子同步补入
//! 两岗位四行授予，但种子只在新装初始化时落库；存量库 system 域早已记账、升级不
//! 重放，财务/总经理拿不到审批键，二级审批链在存量库上断在终点（无人可审）。
//! 本迁移把存量库缺的授权行补齐，与种子同源，两通道缺一即回归。
//!
//! ## 幂等
//! 补插用 `WHERE NOT EXISTS` 按 (role_id, resource_type, action) 判重，重跑等价；
//! 命中行数以 RAISE NOTICE 外显不静默。down 精确删本域补入的四行，不碰其它授权。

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
    SELECT r."id", 'bad-debts', k.act, true, NOW(), NOW()
      FROM "roles" r
     CROSS JOIN (VALUES
        ('finance', 'approve'),
        ('finance', 'reject'),
        ('gm', 'approve'),
        ('gm', 'reject')
     ) AS k(role_code, act)
     WHERE r."code" = k.role_code
       AND NOT EXISTS (SELECT 1 FROM "role_permissions" q
                        WHERE q."role_id" = r."id" AND q."resource_type" = 'bad-debts' AND q."action" = k.act);
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0155：finance/gm 坏账核销审批/驳回授权补齐，role_permissions 实际写入 % 行（0 行=已存在或重跑，等价）', hit;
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
       AND r."code" IN ('finance', 'gm')
       AND rp."resource_type" = 'bad-debts'
       AND rp."action" IN ('approve', 'reject');
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0155 down：删除本域补入的坏账核销审批授权行，命中删除 % 行（0 行=已删，重复回退等价）', hit;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
