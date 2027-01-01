//! 客户预收款入账：额度 0 的客户可通过现金/银行卡转账预付款，入账多少即有多少可用额度。
//!
//! 按 customer_id 与状态归集未作废入账，供建单信用门做累计未结含税校验；不删除历史入账记录。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_customer_prepayments"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
CREATE TABLE IF NOT EXISTS "customer_prepayments" (
    "id" SERIAL PRIMARY KEY,
    "customer_id" INTEGER NOT NULL,
    "amount" NUMERIC(14,2) NOT NULL,
    "payment_method" VARCHAR(40) NOT NULL,
    "bank_reference" VARCHAR(120),
    "received_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "status" VARCHAR(20) NOT NULL DEFAULT 'active',
    "remark" TEXT,
    "created_by" INTEGER,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "chk_customer_prepayments_amount" CHECK ("amount" > 0),
    CONSTRAINT "chk_customer_prepayments_method" CHECK ("payment_method" IN ('cash', 'bank_transfer')),
    CONSTRAINT "chk_customer_prepayments_status" CHECK ("status" IN ('active', 'void'))
);
CREATE INDEX IF NOT EXISTS "idx_customer_prepayments_customer"
    ON "customer_prepayments" ("customer_id");
"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(r#"DROP TABLE IF EXISTS "customer_prepayments";"#)
            .await?;
        Ok(())
    }
}
