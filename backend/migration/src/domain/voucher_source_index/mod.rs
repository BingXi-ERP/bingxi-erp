//! 凭证来源单据对账索引域
//!
//! 链尾独立域：存量复用库上属 pending 必然执行（并入既有域会被台账整体跳过）。
//! 只含 m0148：vouchers(source_type, source_bill_id) 复合索引，服务层不改查询。

mod m0148_vouchers_source_lookup_index;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_voucher_source_index"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0148_vouchers_source_lookup_index::Migration
            .up(manager)
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0148_vouchers_source_lookup_index::Migration
            .down(manager)
            .await?;
        Ok(())
    }
}
