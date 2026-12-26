//! 生产订单提交人列域：production_orders 补 submitted_by，用于自审拦截。
//!
//! 报价单已有 submitted_by 列并在 approve/reject 内校验提交人≠审批人；
//! 生产订单此前只能从 created_by 或审计日志反推提交人，审批端点缺自审门。
//! 本域在链尾加可空 INTEGER 列并按存量 created_by 回填，写入方为
//! submit_for_approval，读方为 approve_order 的锁内校验。

mod m0150_add_production_submitted_by;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_production_submitted_by"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0150_add_production_submitted_by::Migration
            .up(manager)
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0150_add_production_submitted_by::Migration
            .down(manager)
            .await
    }
}
