use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_quotation_weight_pricing"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
ALTER TABLE "sales_quotation_items"
    ADD COLUMN IF NOT EXISTS "quantity_kg" DECIMAL(14, 3) NULL,
    ADD COLUMN IF NOT EXISTS "pricing_kg" DECIMAL(14, 3) NULL;

COMMENT ON COLUMN "sales_quotation_items"."quantity_kg" IS
    '实际称重（kg，手工录入；重量计价时优先于米数换算值）';
COMMENT ON COLUMN "sales_quotation_items"."pricing_kg" IS
    '行计价重量快照（kg；实际称重优先，否则按 米数×克重×幅宽(m)÷1000 换算，落库防产品元数据变更致金额漂移）；NULL=存量单按原金额不再重算';
"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"ALTER TABLE "sales_quotation_items"
    DROP COLUMN IF EXISTS "quantity_kg",
    DROP COLUMN IF EXISTS "pricing_kg";"#,
        )
        .await?;
        Ok(())
    }
}
