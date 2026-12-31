//! 付款方式业务字典域：`payment_methods` 表 + 种子 + 各单据列 CHECK 收敛。
//!
//! 业务口径（2026-12-31 测试方反馈 + 用户确认）：付款方式此前散落在各单据的
//! VARCHAR 列里手填，无后台维护；要求可预置更多选项并可后台新增/编辑/停用/排序/默认，
//! 单据下拉同步。本域建独立字典表 `payment_methods`（唯一码 + 名称 + 启用 + 排序 + 默认），
//! 不与 `payment_channel_configs`（支付网关配置，含密钥）混用。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_payment_methods_admin"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
CREATE TABLE IF NOT EXISTS "payment_methods" (
    "id" SERIAL PRIMARY KEY,
    "method_code" VARCHAR(50) NOT NULL UNIQUE,
    "method_name" VARCHAR(100) NOT NULL,
    "enabled" BOOLEAN NOT NULL DEFAULT TRUE,
    "sort_order" INTEGER NOT NULL DEFAULT 0,
    "is_default" BOOLEAN NOT NULL DEFAULT FALSE,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

COMMENT ON TABLE "payment_methods" IS '付款方式业务字典（后台可维护：新增/编辑/停用/排序/默认），单据下拉同步';
COMMENT ON COLUMN "payment_methods"."method_code" IS '付款方式唯一码（单据 payment_method 列存该码）';
COMMENT ON COLUMN "payment_methods"."method_name" IS '付款方式名称（中英文展示名）';

INSERT INTO "payment_methods" ("method_code", "method_name", "enabled", "sort_order", "is_default") VALUES
    ('bank_transfer', '银行转账', TRUE, 1, TRUE),
    ('check', '支票', TRUE, 2, FALSE),
    ('cash', '现金', TRUE, 3, FALSE),
    ('letter_of_credit', '信用证', TRUE, 4, FALSE),
    ('bank_acceptance', '银行承兑', TRUE, 5, FALSE),
    ('commercial_acceptance', '商业承兑', TRUE, 6, FALSE),
    ('wire_transfer', '电汇', TRUE, 7, FALSE),
    ('online_payment', '在线支付', TRUE, 8, FALSE)
ON CONFLICT ("method_code") DO NOTHING;

CREATE INDEX IF NOT EXISTS "idx_payment_methods_enabled" ON "payment_methods" ("enabled");
"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(r#"DROP TABLE IF EXISTS "payment_methods";"#)
            .await?;
        Ok(())
    }
}
