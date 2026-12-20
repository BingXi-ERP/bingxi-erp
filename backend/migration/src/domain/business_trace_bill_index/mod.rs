//! 业务追溯链按业务单号检索索引（链尾独立域）
//!
//! ## 六要素
//! - **功能**：为 `business_trace_chain` 补 `(current_bill_type, current_bill_no)` 复合索引，
//!   支撑「五维追溯 = 单据号五选一（销售/出货/运单/客户编码/采购）正反查」按单号定位链锚点。
//! - **调用方**：`business_trace_service` 的按单号解析链路（resolve_by_bill），
//!   五类单号先映射到 SALES_DELIVERY / PURCHASE_RECEIPT 锚点再沿链游走。
//! - **入参**：无。表名与列名是编译期常量。
//! - **传给谁**：`SchemaManager` 裸 SQL，索引仅被 PG 查询规划器消费。
//! - **存什么**：`pg_indexes` 一行二级索引，不改表结构与数据。
//! - **存哪里**：PostgreSQL `public`.business_trace_chain。
//!
//! ## 幂等与安全
//! `CREATE INDEX IF NOT EXISTS`，复用库 pending 必执行且重跑等价；down 精确 DROP。
//! 建普通（非唯一）索引：同单号可能对应多条链节点（多产品/色号），唯一约束会误伤。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_business_trace_bill_index"
    }
}

const INDEX_NAME: &str = "idx_business_trace_chain_bill";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"CREATE INDEX IF NOT EXISTS "idx_business_trace_chain_bill"
                   ON "business_trace_chain" ("current_bill_type", "current_bill_no")"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(&format!(r#"DROP INDEX IF EXISTS "{INDEX_NAME}""#))
            .await?;
        Ok(())
    }
}
