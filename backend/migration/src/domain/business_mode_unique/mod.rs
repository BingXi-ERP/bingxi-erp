//! 业务模式配置唯一约束顶层域（见子迁移域头）。

mod m0001_unique_mode_code;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &str {
        "business_mode_unique"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_unique_mode_code::Migration.up(manager).await
    }
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_unique_mode_code::Migration.down(manager).await
    }
}
