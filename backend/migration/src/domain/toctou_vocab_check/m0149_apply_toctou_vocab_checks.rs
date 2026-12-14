//! 三张 TOCTOU 生产域状态列值域收口（dye_batch_rework / chemical_requisition / outsourcing_order）
//!
//! 缺口来源：RLS 策略注册表属性测试枚举迁移声明时发现，五张 TOCTOU 状态机表中
//! wage_record 与 energy_allocation_record 已由 wage_energy_vocab_check 的 m0103
//! 施加词表 CHECK，而 dye_batch_rework、chemical_requisition、outsourcing_order
//! 三表 status 建表原文为 VARCHAR NOT NULL 且无 CHECK——词表只在应用层防护，
//! 任何绕过服务层入参校验的旁路写入（裸 SQL、批量导入、旧代码路径）可落词表外
//! 脏值，状态机读态门按词表字面量匹配将永远进不了分支。本迁移把取值域钉进数据库。
//!
//! 步骤与 m0103 同形，顺序不可倒：
//! 1. 逐列 DROP CONSTRAINT IF EXISTS，幂等前置；
//! 2. 逐列存量守卫 fail-visible，词表外残留或 NULL 即 RAISE EXCEPTION（带表名、
//!    行数、逐值分布，HINT 指向权威词表文件）。不 UPDATE 造值洗数据，脏行交业务
//!    逐行定性后重跑；
//! 3. 逐列 ADD CONSTRAINT ... CHECK (col IN (...))，约束名统一 chk_表_列；
//! 4. COMMENT ON COLUMN 固化词表指向；
//! 5. 回读自证 contype='c' 且 convalidated 且同名恰一条。
//!
//! down 真实可逆：逐列 DROP CONSTRAINT IF EXISTS，不回退数据、不复活越界值，
//! 口径同 m0103。
//!
//! 词表单源：backend/src/models/status/quality_dyeing.rs::dye_batch_rework_status
//! 与 wage_energy_chemical_business.rs::{chemical_requisition_status,
//! outsourcing_order_status} 的 ALL 常量逐字符一致，由下方 SQL 字面量纸面锁钉。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// 三列的 SQL 字面量清单，与 models::status 下三个词表模块 ALL 逐项逐字符一致。
const DYE_BATCH_REWORK_STATUS_ALLOWED: &str =
    "'draft','approved','in_progress','completed','cancelled'";
const CHEMICAL_REQUISITION_STATUS_ALLOWED: &str =
    "'draft','approved','issued','partial_returned','closed','cancelled'";
const OUTSOURCING_ORDER_STATUS_ALLOWED: &str =
    "'draft','issued','processing','received','settled','closed','cancelled'";

/// 一列的收口配方：表、列、约束名、该列词表、词表模块符号名（列注释与 HINT 用）。
struct ColumnCheck<'a> {
    table: &'a str,
    column: &'a str,
    constraint: &'a str,
    allowed: &'a str,
    vocab: &'a str,
}

const COLUMN_CHECKS: &[ColumnCheck] = &[
    ColumnCheck {
        table: "dye_batch_rework",
        column: "status",
        constraint: "chk_dye_batch_rework_status",
        allowed: DYE_BATCH_REWORK_STATUS_ALLOWED,
        vocab: "models::status::quality_dyeing::dye_batch_rework_status",
    },
    ColumnCheck {
        table: "chemical_requisition",
        column: "status",
        constraint: "chk_chemical_requisition_status",
        allowed: CHEMICAL_REQUISITION_STATUS_ALLOWED,
        vocab: "models::status::wage_energy_chemical_business::chemical_requisition_status",
    },
    ColumnCheck {
        table: "outsourcing_order",
        column: "status",
        constraint: "chk_outsourcing_order_status",
        allowed: OUTSOURCING_ORDER_STATUS_ALLOWED,
        vocab: "models::status::wage_energy_chemical_business::outsourcing_order_status",
    },
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut sql = String::new();

        // 1) 幂等前置，逐列删旧约束。
        for spec in COLUMN_CHECKS {
            sql.push_str(&format!(
                "ALTER TABLE \"{}\" DROP CONSTRAINT IF EXISTS \"{}\";\n",
                spec.table, spec.constraint
            ));
        }

        // 2) 逐列存量守卫，fail-visible，严禁 UPDATE 造值洗数据。
        for spec in COLUMN_CHECKS {
            sql.push_str(&format!(
                r#"
DO $$
DECLARE
    bad_rows INTEGER;
    samples  TEXT;
BEGIN
    SELECT COUNT(*) INTO bad_rows FROM "{table}"
      WHERE "{col}" IS NULL OR "{col}" NOT IN ({allowed});
    IF bad_rows = 0 THEN
        RAISE NOTICE 'TOCTOU 词表收口守卫 {table}.{col} 无词表外存量行，可安全施加 CHECK {constraint}';
    ELSE
        SELECT string_agg(DISTINCT "{col}", ', ') INTO samples FROM "{table}"
          WHERE "{col}" IS NULL OR "{col}" NOT IN ({allowed});
        RAISE EXCEPTION 'TOCTOU 词表收口守卫 {table}.{col} 存在 % 行词表外或 NULL 残留，逐值分布: %，本迁移不洗数据，请业务逐行定性后重跑', bad_rows, samples
          USING HINT = '权威词表: backend/src/models/status/ 下的 {vocab}（ALLOWED 常量）';
    END IF;
END
$$;
"#,
                table = spec.table,
                col = spec.column,
                allowed = spec.allowed,
                constraint = spec.constraint,
                vocab = spec.vocab,
            ));
        }

        // 3) 逐列 ADD CONSTRAINT + 4) 列注释固化词表指向。
        for spec in COLUMN_CHECKS {
            sql.push_str(&format!(
                "ALTER TABLE \"{t}\" ADD CONSTRAINT \"{c}\" CHECK (\"{col}\" IN ({a}));\n",
                t = spec.table,
                c = spec.constraint,
                col = spec.column,
                a = spec.allowed
            ));
            sql.push_str(&format!(
                "COMMENT ON COLUMN \"{t}\".\"{col}\" IS '取值域唯一来源: backend {vocab} 的 ALL 常量，逐字符一致';\n",
                t = spec.table,
                col = spec.column,
                vocab = spec.vocab
            ));
        }

        // 5) 回读自证：约束存在、contype='c'、已校验、同名恰一条。
        for spec in COLUMN_CHECKS {
            sql.push_str(&format!(
                r#"
DO $$
DECLARE
    n INTEGER;
    validated BOOLEAN;
BEGIN
    SELECT COUNT(*), BOOL_OR(convalidated) INTO n, validated
      FROM pg_constraint
      WHERE conname = '{c}' AND conrelid = '{t}'::regclass AND contype = 'c';
    IF n <> 1 OR NOT COALESCE(validated, FALSE) THEN
        RAISE EXCEPTION 'TOCTOU 词表收口自证失败: {t}.{c} 期望恰 1 条已校验 CHECK，实得 n=% validated=%', n, validated;
    END IF;
END
$$;
"#,
                c = spec.constraint,
                t = spec.table,
            ));
        }

        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut sql = String::new();
        for spec in COLUMN_CHECKS {
            sql.push_str(&format!(
                "ALTER TABLE \"{}\" DROP CONSTRAINT IF EXISTS \"{}\";\n",
                spec.table, spec.constraint
            ));
        }
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }
}
