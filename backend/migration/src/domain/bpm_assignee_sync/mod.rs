//! BPM 首节点审批人同步域：销售/生产订单审批首节点由旧单人 admin 配置同步为岗位或签。
//!
//! 出厂种子（`bpm_definition_seed`）在启动/初始化时只补缺失定义，并会同步存量旧单人首节点；
//! 本域在迁移链尾做一次同口径的存量同步，覆盖未跑新启动链的既有库。同步只命中首节点
//! 仍无 `assignee_ids` 且未配 `orsign` 的定义，已是或签新配置或用户调整过的定义不重写。

mod m0151_bpm_assignee_sync;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_bpm_assignee_sync"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0151_bpm_assignee_sync::Migration.up(manager).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0151_bpm_assignee_sync::Migration.down(manager).await
    }
}
