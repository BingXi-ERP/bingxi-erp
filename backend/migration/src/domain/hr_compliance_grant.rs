//! m0154：人事合规页授权补齐——hr 与 gm 两岗位补 labor-contracts/social-insurance/
//! occupational-health 三资源 read 授权行（存量库通道）。
//!
//! ## 背景
//! C4 收口（m0152）撤走 hr 的 `users:read` 后，`/wage` 工作区三个 HR 合规页签的
//! 门控键（原 `users:read`）对 hr 不再命中，hr 反而进不了自己的人事合规页；而这三
//! 个资源键此前进不了任何角色的授权面（仅 admin 通配可达），页签可见≠数据可读。
//! 同批已把页签门控改为模块键、初始化矩阵补入两岗位六行只读授予；本迁移把存量库
//! 缺的授权行补齐，两处同源，否则复用库上种子不再重放、授权永不落库。
//!
//! ## 幂等
//! 补插用 `WHERE NOT EXISTS` 按 (role_id, resource_type, action) 判重，重跑等价；
//! 命中行数以 RAISE NOTICE 外显不静默。down 精确删本域补入的六行，不碰其它授权。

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
        ('hr', 'labor-contracts'),
        ('hr', 'social-insurance'),
        ('hr', 'occupational-health'),
        ('gm', 'labor-contracts'),
        ('gm', 'social-insurance'),
        ('gm', 'occupational-health')
     ) AS k(role_code, rt)
     WHERE r."code" = k.role_code
       AND NOT EXISTS (SELECT 1 FROM "role_permissions" q
                        WHERE q."role_id" = r."id" AND q."resource_type" = k.rt AND q."action" = 'read');
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0154：hr/gm 人事合规三模块只读授权补齐，role_permissions 实际写入 % 行（0 行=已存在或重跑，等价）', hit;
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
       AND r."code" IN ('hr', 'gm')
       AND rp."resource_type" IN ('labor-contracts', 'social-insurance', 'occupational-health')
       AND rp."action" = 'read';
    GET DIAGNOSTICS hit = ROW_COUNT;
    RAISE NOTICE 'm0154 down：删除本域补入的人事合规只读行，命中删除 % 行（0 行=已删，重复回退等价）', hit;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
