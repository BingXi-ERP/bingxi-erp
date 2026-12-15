//! 业务模式配置 mode_code 唯一索引（并发重复防护）。
//!
//! 问题：create() 在应用层按 mode_code 查重，但无 DB 唯一约束 + 无事务行锁，
//! 两个并发请求可能都通过查重而创建相同 mode_code 的配置。
//! 独立顶层域：business/v15 域在存量库已应用会跳过其 up 链，加进其中不会执行。
//!
//! 幂等：CREATE UNIQUE INDEX IF NOT EXISTS；加索引前先检测存量重复并点名（不自动删，
//! 人工改判数据不能被迁移擅自清理），有重复时索引创建会失败并由迁移框架红显，fail-visible。
//! down 对称回收索引。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 先点名存量重复（若有）——不自动删，交人工处置；索引创建失败即 fail-visible
        let dup = manager
            .query_one_raw(Statement::from_sql_and_values(
                manager.get_database_backend(),
                "SELECT COUNT(*) AS dup_count FROM (
                   SELECT mode_code FROM business_mode_config
                   WHERE is_deleted = false
                   GROUP BY mode_code HAVING COUNT(*) > 1
                 ) d",
                [],
            ))
            .await?;
        let dup_count: i64 = dup
            .and_then(|r| r.try_get_by_index("dup_count").ok())
            .unwrap_or(0);
        if dup_count > 0 {
            return Err(DbErr::Custom(format!(
                "business_mode_config 存在 {dup_count} 组重复 mode_code（未删除），请先人工清理再加唯一索引"
            )));
        }
        // 部分唯一索引：仅约束未删除行（软删除的历史同 code 行不算冲突）
        manager
            .execute_unprepared(
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_business_mode_config_mode_code_active                  ON business_mode_config (mode_code) WHERE is_deleted = false",
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .execute_unprepared("DROP INDEX IF EXISTS uq_business_mode_config_mode_code_active")
            .await
    }
}
