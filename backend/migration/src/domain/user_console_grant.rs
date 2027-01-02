//! m0156：用户管理控制台授权补齐——gm 补 company-profile:read（存量库通道）。
//!
//! ## 背景
//! `/users` 五页签原全部借 `users:read` 门控，入口并集也取 `users:read`。gm 持该键可进
//! 用户管理壳页，但 company 页签数据源 `/company-profile/full` 派生资源键 company-profile，
//! gm 未获授权 → 页签可见却 403，形成「半开」并叠加权限不足提示；operator 保留 users:read/
//! departments:read 供辅助人名与部门筛选，却也因此可见用户管理整页。
//! 同批已将 `/users` 入口门解耦为 `roles:read`、五页签改各自模块键，并在初始化矩阵给 gm
//! 补 company-profile:read；本域把存量库缺的授权行补齐（新装库走种子、存量库走本域）。
//!
//! ## 幂等
//! `WHERE NOT EXISTS` 按 (role_id, resource_type, action) 判重，重跑等价；命中行数以
//! RAISE NOTICE 外显不静默。down 精确删除本域补入的一行，不碰其它授权。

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
    SELECT r."id", 'company-profile', 'read', true, NOW(), NOW()
      FROM "roles" r
     WHERE r."code" = 'gm'
       AND NOT EXISTS (SELECT 1 FROM "role_permissions" q
                        WHERE q."role_id" = r."id" AND q."resource_type" = 'company-profile' AND q."action" = 'read');
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0156：gm 公司档案只读授权补齐，role_permissions 实际写入 % 行（0 行=已存在或重跑，等价）', hit;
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
       AND r."code" = 'gm'
       AND rp."resource_type" = 'company-profile'
       AND rp."action" = 'read';
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0156 down：删除本域补入的 gm 公司档案只读行，命中删除 % 行（0 行=已删，重复回退等价）', hit;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
