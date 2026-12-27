use sea_orm_migration::prelude::*;

mod m0001_grant_batches_read;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_readonly_batches_grant"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_grant_batches_read::Migration.up(manager).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_grant_batches_read::Migration.down(manager).await
    }
}
