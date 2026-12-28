//! 供应商编码 9 位化（测试方 2026-12-28 反馈：供应商编码太长，改 3 位前缀+6 位流水共 9 位）。
//!
//! 两件事：
//! 1) 存量重写：`SUP+纯数字` 形态的旧长编码（`SUP{YYYYMMDD}{3位}` 等）按 id 升序重写为
//!    `SUP+6位流水`（基数取既有 6 位号最大值，避免撞号），旧编码先备份到
//!    `supplier_code_nine_digit_backup`，down 按备份还原，可回滚。
//!    演示稳定码（`SUP-DEMO-*`，含非数字字符）不动——`e2e/global-setup.ts` 与
//!    `m0015_seed_supplier_product_catalog` 按该固定码定位，属业务标识而非取号产物。
//! 2) 规则注册：`system_number_rules` 登记 `SUP`（prefix=SUP、seq_width=6、reset_mode=never），
//!    与 m0147 种子同构并补 version 1 修订快照。此后 `insert_with_no_retry` 经
//!    `resolve_rule` 走配置规则，输出 `SUP000001` 形态 9 位码，Rust 侧无需改动
//!    （`DEFAULT_SEQ_WIDTH=3` 命中规则表 seq_width 覆盖分支）。
//!
//! 链尾独立域：suppliers 所在 finance 域在复用库上已记账，并入会被整体跳过。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_supplier_code_nine_digit"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
-- 1) 存量长编码重写为 SUP+6位流水（旧码备份，可回滚；演示稳定码不动）
DO $$
DECLARE
    v_base INTEGER;
    v_target INTEGER;
    v_rows INTEGER;
BEGIN
    SELECT COALESCE(MAX(substring("supplier_code" FROM 4)::INTEGER), 0)
      INTO v_base
      FROM "suppliers"
     WHERE "supplier_code" ~ '^SUP[0-9]{6}$';

    CREATE TABLE IF NOT EXISTS "supplier_code_nine_digit_backup" (
        "supplier_id" INTEGER PRIMARY KEY,
        "old_code" VARCHAR(255) NOT NULL,
        "new_code" VARCHAR(50) NOT NULL
    );

    SELECT COUNT(*) INTO v_target
      FROM "suppliers"
     WHERE "supplier_code" ~ '^SUP[0-9]+$'
       AND "supplier_code" !~ '^SUP[0-9]{6}$';

    IF v_base + v_target > 999999 THEN
        RAISE EXCEPTION '供应商编码 9 位化：既有基数 % 加待重写 % 行超出 6 位流水上限，拒绝执行',
            v_base, v_target;
    END IF;

    IF v_target > 0 THEN
        WITH ranked AS (
            SELECT "id", "supplier_code",
                   v_base + ROW_NUMBER() OVER (ORDER BY "id") AS new_seq
              FROM "suppliers"
             WHERE "supplier_code" ~ '^SUP[0-9]+$'
               AND "supplier_code" !~ '^SUP[0-9]{6}$'
        ), rewritten AS (
            UPDATE "suppliers" s
               SET "supplier_code" = 'SUP' || lpad(r.new_seq::text, 6, '0')
              FROM ranked r
             WHERE s."id" = r."id"
             RETURNING s."id" AS supplier_id, r."supplier_code" AS old_code,
                       s."supplier_code" AS new_code
        )
        INSERT INTO "supplier_code_nine_digit_backup"
            ("supplier_id", "old_code", "new_code")
        SELECT supplier_id, old_code, new_code FROM rewritten
        ON CONFLICT ("supplier_id") DO NOTHING;
        GET DIAGNOSTICS v_rows = ROW_COUNT;
        RAISE NOTICE '供应商编码 9 位化：重写 % 行为 SUP+6位流水，旧编码已备份', v_rows;
    ELSE
        RAISE NOTICE '供应商编码 9 位化：无 SUP+纯数字 形态的存量长编码，跳过重写';
    END IF;
END
$$;

-- 2) 注册取号规则：SUP 前缀、6 位流水、永不重置（输出 9 位码）
INSERT INTO "system_number_rules"
    ("rule_key", "name", "prefix", "seq_width", "reset_mode", "version")
VALUES
    ('SUP', '供应商编码', 'SUP', 6, 'never', 1)
ON CONFLICT ("rule_key") DO NOTHING;
INSERT INTO "system_number_rule_revisions"
    ("rule_id", "version", "config", "change_reason", "changed_by")
SELECT
    r."id",
    1,
    jsonb_build_object(
        'prefix', r."prefix",
        'seq_width', r."seq_width",
        'reset_mode', r."reset_mode"
    ),
    '供应商编码收敛为 9 位（SUP+6位流水）',
    0
FROM "system_number_rules" AS r
WHERE r."rule_key" = 'SUP'
AND NOT EXISTS (
    SELECT 1
    FROM "system_number_rule_revisions" AS rev
    WHERE rev."rule_id" = r."id" AND rev."version" = 1
)
ON CONFLICT ("rule_id", "version") DO NOTHING;
"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
-- 还原旧编码，再删规则（revisions/sequences 外键级联；级联删除在触发器深度>1 时放行）
DO $$
DECLARE
    v_rows INTEGER;
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.tables
        WHERE table_name = 'supplier_code_nine_digit_backup'
    ) THEN
        UPDATE "suppliers" s
           SET "supplier_code" = b."old_code"
          FROM "supplier_code_nine_digit_backup" b
         WHERE s."id" = b."supplier_id";
        GET DIAGNOSTICS v_rows = ROW_COUNT;
        RAISE NOTICE '供应商编码 9 位化回退：按备份还原 % 行', v_rows;
        DROP TABLE "supplier_code_nine_digit_backup";
    ELSE
        RAISE NOTICE '供应商编码 9 位化回退：无备份表，跳过编码还原';
    END IF;

    DELETE FROM "system_number_rules" WHERE "rule_key" = 'SUP';
END
$$;
"#,
            )
            .await?;
        Ok(())
    }
}
