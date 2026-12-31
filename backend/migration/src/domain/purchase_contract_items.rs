//! 采购合同产品明细域：`purchase_contract_items` 表。
//!
//! 业务口径（#1851 加急⑤）：采购合同须可录入产品明细并按重量计价；
//! 计价重量 kg = 实际称重优先，否则 米数×克重×幅宽(m)÷1000；
//! 计价重量与行金额在创建时算好落快照，存量单不重算。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_purchase_contract_items"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
CREATE TABLE IF NOT EXISTS "purchase_contract_items" (
    "id" SERIAL PRIMARY KEY,
    "contract_id" INTEGER NOT NULL,
    "line_no" INTEGER NOT NULL DEFAULT 1,
    "product_id" INTEGER NOT NULL,
    "color_no" VARCHAR(100),
    "dye_lot_no" VARCHAR(100),
    "piece_no" VARCHAR(100),
    "quantity" NUMERIC(14,4) NOT NULL,
    "unit" VARCHAR(50) NOT NULL DEFAULT 'm',
    "quantity_kg" NUMERIC(14,4),
    "gram_weight" NUMERIC(10,2),
    "width" NUMERIC(10,2),
    "pricing_kg" NUMERIC(14,4),
    "unit_price" NUMERIC(14,4) NOT NULL,
    "amount" NUMERIC(16,2) NOT NULL,
    "remarks" TEXT,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS "idx_purchase_contract_items_contract" ON "purchase_contract_items" ("contract_id");
COMMENT ON TABLE "purchase_contract_items" IS '采购合同产品明细（重量计价：称重优先，否则 米数×克重×幅宽(m)÷1000，创建时落快照不重算）';
COMMENT ON COLUMN "purchase_contract_items"."pricing_kg" IS '计价重量快照（kg）：实际称重优先，否则 米数×克重×幅宽(m)÷1000，创建时计算';
COMMENT ON COLUMN "purchase_contract_items"."amount" IS '行金额 = 计价重量（或数量，辅料无克重时）× 单价，创建时落快照';
"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(r#"DROP TABLE IF EXISTS "purchase_contract_items";"#)
            .await?;
        Ok(())
    }
}
