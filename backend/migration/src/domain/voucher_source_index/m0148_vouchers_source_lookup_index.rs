//! 凭证来源单据对账索引（链尾独立域）
//!
//! ## 六要素
//! - **功能**：为 `vouchers` 表补 `(source_type, source_bill_id)` 复合索引，加速
//!   「按来源单据类型 + 来源单据号定位凭证」的幂等查重与跨环对账查询。
//! - **调用方**：`ap_invoice_ops/receipt.rs` 的入库应付凭证幂等查重、95 采购收货→应付
//!   →付款链 E2E 的凭证回读、报表侧凭证来源追踪。
//! - **入参**：无。表名与字段名是编译期常量，无外部拼接。
//! - **传给谁**：`SchemaManager` 的裸 SQL 连接，索引只被 PG 查询规划器消费。
//! - **存什么**：`pg_indexes` 里一行二级索引，不改表结构与数据行。
//! - **存哪里**：PostgreSQL `public` 模式 `vouchers` 表。
//!
//! ## 幂等与安全
//! 用 `CREATE INDEX IF NOT EXISTS`，复用库 pending 必然执行且重跑等价；`down`
//! 精确 DROP 本域索引。建普通（非唯一）索引：历史库允许同来源单存在多凭证，
//! 唯一约束会误伤存量数据，幂等查重在服务层保证。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const INDEX_NAME: &str = "idx_vouchers_source_type_bill_id";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"CREATE INDEX IF NOT EXISTS "idx_vouchers_source_type_bill_id"
                   ON "vouchers" ("source_type", "source_bill_id")"#,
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
