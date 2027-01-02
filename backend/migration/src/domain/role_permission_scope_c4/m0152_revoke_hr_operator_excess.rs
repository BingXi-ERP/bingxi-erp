//! m0152：C4 权限越权收口——hr 与 operator 两岗位超额授权撤回（存量库通道）。
//!
//! ## 六要素
//! - **功能**：按测试反馈 C4 越权项，从 `role_permissions` 撤回两岗位的历史超额授权行，
//!   并把 operator 的 `oa-announcements` 通配行收为显式只读键。
//! - **调用方**：SeaORM migrator 链，经 `domain/role_permission_scope_c4` 域注册为链尾新顶层条目。
//! - **入参**：无。角色码与 (资源, 动作) 目标集合是本文件编译期常量，无外部输入拼接。
//! - **传给谁**：判权中间件按 URL 段派生 `resource_type:action` 比对 `role_permissions`；
//!   本迁移执行后，hr 对 `/users`、`/roles` 端点、operator 对用户新建/编辑、公告写操作、
//!   通知新建端点均不再命中授权行。
//! - **存什么**：只删/补 `role_permissions` 授权行，不改表结构、不改约束、不碰其它岗位与其它资源键。
//! - **存哪里**：PostgreSQL `public.role_permissions`。
//!
//! ## 与初始化矩阵的第二写点同源
//! 与 `services/init_service_ops/permission.rs` 种子矩阵同口径（同批提交已摘除这些授予项）：
//! 本迁移删的是**存量库已落库的授权行**，两处同源，否则复用库删了行、新装库矩阵又种回来。
//!
//! ## 幂等
//! up 删除命中 0 行属正常（本就已收紧或已跑过），补插用 `WHERE NOT EXISTS` 判重，重跑等价；
//! 命中行数以 RAISE NOTICE 外显不静默。down 按收紧前基线回插全部被撤键（含 oa-announcements
//! 通配行），冲突目标用真实唯一索引列集合 (role_id, resource_type, action)，重复回退等价；
//! down 属尽力恢复：历史上由管理界面额外授出的其它行无法从本迁移恢复。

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
    DELETE FROM "role_permissions" rp
      USING "roles" r
     WHERE rp."role_id" = r."id"
       AND (
             (r."code" = 'hr' AND rp."resource_type" IN ('users', 'roles'))
          OR (r."code" = 'operator' AND rp."resource_type" = 'users' AND rp."action" IN ('create', 'update'))
          OR (r."code" = 'operator' AND rp."resource_type" = 'notifications' AND rp."action" = 'create')
          OR (r."code" = 'operator' AND rp."resource_type" = 'oa-announcements')
           );
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm_role_permission_scope_c4：撤回 hr/operator 超额授权行，role_permissions 命中删除 % 行（0 行=已收紧或重跑，等价）', hit;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT r."id", 'oa-announcements', 'read', true, NOW(), NOW()
      FROM "roles" r
     WHERE r."code" = 'operator'
       AND NOT EXISTS (SELECT 1 FROM "role_permissions" q
                        WHERE q."role_id" = r."id" AND q."resource_type" = 'oa-announcements' AND q."action" = 'read');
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
    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT r."id", k.rt, k.act, true, NOW(), NOW()
      FROM "roles" r
     CROSS JOIN (VALUES
        ('hr', 'users', 'read'),
        ('hr', 'roles', 'read'),
        ('operator', 'users', 'create'),
        ('operator', 'users', 'update'),
        ('operator', 'notifications', 'create'),
        ('operator', 'oa-announcements', '*')
     ) AS k(role_code, rt, act)
     WHERE r."code" = k.role_code
    ON CONFLICT ("role_id", "resource_type", "action") DO NOTHING;
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm_role_permission_scope_c4 down：回插收紧前基线授权行，实际写入 % 行（0 行=已存在，重复回退等价）', hit;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
