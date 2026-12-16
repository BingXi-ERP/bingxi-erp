//! 业务模式配置 mode_code 唯一索引（并发重复防护）。
//!
//! 问题：create() 在应用层按 mode_code 查重，但无 DB 唯一约束 + 无事务行锁，
//! 两个并发请求可能都通过查重而创建相同 mode_code 的配置。
//! 独立顶层域：business/v15 域在存量库已应用会跳过其 up 链，加进其中不会执行。
//!
//! 幂等：CREATE UNIQUE INDEX IF NOT EXISTS。存量若有重复 mode_code，索引创建会
//! 直接被 PostgreSQL 拒绝（could not create unique index），迁移红显 fail-visible，
//! 不自动清理人工数据。down 对称回收索引。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 部分唯一索引：仅约束未删除行（软删除的历史同 code 行不算冲突）。
        // 存量重复时本语句由 PG 报错中断迁移，天然 fail-visible，无需额外预检查询。
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_business_mode_config_mode_code_active ON business_mode_config (mode_code) WHERE is_deleted = false",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS uq_business_mode_config_mode_code_active")
            .await?;
        Ok(())
    }
}
