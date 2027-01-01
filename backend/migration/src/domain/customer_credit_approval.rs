//! 客户信用额度财务审批流：新建/修改额度须经财务审批同意才生效，不同意填原因并留痕。
//!
//! 审批请求独立成表，不直接改 customers.credit_limit；审批通过时在同一事务内落生效时间
//! 并同步客户档案额度，审批历史可按客户回查。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_customer_credit_approval_requests"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
CREATE TABLE IF NOT EXISTS "customer_credit_approval_requests" (
    "id" SERIAL PRIMARY KEY,
    "customer_id" INTEGER NOT NULL,
    "requested_limit" NUMERIC(14,2) NOT NULL,
    "previous_limit" NUMERIC(14,2) NOT NULL DEFAULT 0,
    "status" VARCHAR(20) NOT NULL DEFAULT 'pending',
    "applicant_id" INTEGER NOT NULL,
    "approver_id" INTEGER,
    "approval_reason" TEXT,
    "reject_reason" TEXT,
    "effective_at" TIMESTAMPTZ,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "chk_customer_credit_approval_status"
        CHECK ("status" IN ('pending', 'approved', 'rejected')),
    CONSTRAINT "chk_customer_credit_approval_amount" CHECK ("requested_limit" >= 0)
);
CREATE INDEX IF NOT EXISTS "idx_customer_credit_approval_customer"
    ON "customer_credit_approval_requests" ("customer_id");
"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(r#"DROP TABLE IF EXISTS "customer_credit_approval_requests";"#)
            .await?;
        Ok(())
    }
}
