//! 计量单位全局字典域：`units` 表 + 种子。
//!
//! 业务口径（2026-12-31 测试方反馈）：全局一个计量单位字典，后台增删改停/排序/设默认，
//! 初始预置 米/公斤/匹/卷/吨/件/箱 七种；新增单位后各业务下拉自动跟随，
//! 停用后新单不可选、历史单保留原值。码位取 ASCII 小写 token 与存量业务列
//! （flow_card_materials.unit、outsourcing_order.issue_unit 等存 kg/m）逐字符同源，
//! 公斤=kg、米=m，存量行按字典名自然归一展示，无需数据迁移。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_units_admin"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
CREATE TABLE IF NOT EXISTS "units" (
    "id" SERIAL PRIMARY KEY,
    "unit_code" VARCHAR(50) NOT NULL UNIQUE,
    "unit_name" VARCHAR(100) NOT NULL,
    "enabled" BOOLEAN NOT NULL DEFAULT TRUE,
    "sort_order" INTEGER NOT NULL DEFAULT 0,
    "is_default" BOOLEAN NOT NULL DEFAULT FALSE,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

COMMENT ON TABLE "units" IS '计量单位全局字典（后台可维护：新增/删除/编辑/停用/排序/默认），各业务单位下拉同步';
COMMENT ON COLUMN "units"."unit_code" IS '单位唯一码（业务单位列存该码，kg/m 与存量行同源）';
COMMENT ON COLUMN "units"."unit_name" IS '单位名称（中文展示名，如 公斤/米）';

INSERT INTO "units" ("unit_code", "unit_name", "enabled", "sort_order", "is_default") VALUES
    ('m', '米', TRUE, 1, FALSE),
    ('kg', '公斤', TRUE, 2, TRUE),
    ('piece', '匹', TRUE, 3, FALSE),
    ('roll', '卷', TRUE, 4, FALSE),
    ('ton', '吨', TRUE, 5, FALSE),
    ('pack', '件', TRUE, 6, FALSE),
    ('box', '箱', TRUE, 7, FALSE)
ON CONFLICT ("unit_code") DO NOTHING;
"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(r#"DROP TABLE IF EXISTS "units";"#)
            .await?;
        Ok(())
    }
}
