//! m0150：production_orders 补 submitted_by 并按 created_by 回填存量。
use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0150_add_production_submitted_by"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"ALTER TABLE "production_orders" ADD COLUMN IF NOT EXISTS "submitted_by" INTEGER;"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"UPDATE "production_orders" SET "submitted_by" = "created_by" WHERE "submitted_by" IS NULL;"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"COMMENT ON COLUMN "production_orders"."submitted_by" IS '提交审批的操作人 ID，自审拦截依据';"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"ALTER TABLE "production_orders" DROP COLUMN IF EXISTS "submitted_by";"#,
            )
            .await?;
        Ok(())
    }
}
