use sea_orm_migration::prelude::*;

mod m0001_grant_dashboard_notifications;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_dashboard_notifications_grant"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_grant_dashboard_notifications::Migration
            .up(manager)
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_grant_dashboard_notifications::Migration
            .down(manager)
            .await
    }
}
