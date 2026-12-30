use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_sales_order_item_weight_pricing"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
ALTER TABLE "sales_order_items"
    ADD COLUMN IF NOT EXISTS "pricing_kg" DECIMAL(14, 3) NULL;

COMMENT ON COLUMN "sales_order_items"."pricing_kg" IS
    '行计价重量快照（kg；实际称重优先，否则按 米数×克重×幅宽(m)÷1000 换算；面料行金额=计价重量×单价，辅料行 NULL 回退数量）；NULL=存量单按原金额不再重算';
"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"ALTER TABLE "sales_order_items"
    DROP COLUMN IF EXISTS "pricing_kg";"#,
        )
        .await?;
        Ok(())
    }
}
