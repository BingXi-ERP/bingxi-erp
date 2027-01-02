//! 不合格品台账补缸号列并按质检记录回填：染色链批次口径统一为缸号，
//! 台账行经 inspection_id 关联质检记录取 dye_lot_no；列可空，存量行语义不变。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0153_add_unqualified_dye_lot"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"ALTER TABLE "unqualified_products" ADD COLUMN IF NOT EXISTS "dye_lot_no" VARCHAR(50);"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"COMMENT ON COLUMN "unqualified_products"."dye_lot_no" IS '缸号：建单时从关联质检记录回填，染色链批次展示口径';"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"UPDATE "unqualified_products" u
               SET "dye_lot_no" = q."dye_lot_no"
              FROM "quality_inspection_records" q
             WHERE u."inspection_id" = q."id"
               AND u."dye_lot_no" IS NULL
               AND q."dye_lot_no" IS NOT NULL;"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"ALTER TABLE "unqualified_products" DROP COLUMN IF EXISTS "dye_lot_no";"#,
            )
            .await?;
        Ok(())
    }
}
