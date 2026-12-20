//! 已取消应付发票存量 unpaid_amount 清零（BUG-008 存量迁移）。
//!
//! ## 六要素
//! - 功能：把 ap_invoice 表 invoice_status='CANCELLED' 且 unpaid_amount <> 0 的存量行
//!   unpaid_amount 置 0。取消写入口（services/ap_invoice_ops/crud.rs 的 cancel）在
//!   #1549 起已同步写 unpaid_amount=0，但取消写入口修复之前已存在的存量行没有回填，
//!   应付列表明细行的 Unpaid 列仍显示旧未付额；测试方裁定（Issue #1555）存量迁移后
//!   验收 Unpaid 清零。unpaid_amount 是派生余额列，清零不触碰 amount/paid_amount
//!   与凭证数据，不产生借贷变动。
//! - 调用方：SeaORM migrator 链，注册在 domain/ap_cancelled_unpaid_reset 独立域、
//!   migration/src/lib.rs 链尾新顶层条目。
//! - 入参：无（只读 ap_invoice 自身列）。
//! - 传给谁：写入口由 ap_invoice_ops/crud.rs 创建/更新按 amount-paid 派生、取消置 0；
//!   读出口（应付列表、Total Payable 统计、供应商对账）按 unpaid_amount 列消费，
//!   统计链已排除 CANCELLED，明细行据此显示清零后的未付额。
//! - 存什么：一张只覆盖将被改写行的备份表（invoice_id 加原 unpaid_amount），
//!   另在列注释里固化「取消即清零」的维护口径。
//! - 存哪里：PostgreSQL public.ap_invoice.unpaid_amount 与
//!   public.m_ap_cancelled_unpaid_reset_backup（回退用，down 后删除）。
//!
//! ## 为什么必须新增顶层域
//! UPDATE 进已应用域（如 business 的 m0012 建表域）的 up，在复用库上会因该域台账
//! 已记账而被整体跳过，存量行永远停在旧值；链尾新域名在复用库上属 pending，必然执行
//! （与 customer_credit_name_backfill 域的注册理由同型）。
//!
//! ## 语义与幂等
//! - 备份先于清零：只备份 invoice_status='CANCELLED' 且 unpaid_amount <> 0 的行
//!   （与清零同谓词），down 能逐行还原到清零前的真实旧值。
//! - 清零谓词是 invoice_status='CANCELLED' AND unpaid_amount <> 0：第二次执行起
//!   命中 0 行，实写行数如实打印为 0。
//! - 备份表 CREATE TABLE IF NOT EXISTS 加备份 INSERT 带 NOT EXISTS 守卫，整支可重放。
//! - up 结束后回读自证：仍有 CANCELLED 且 unpaid_amount <> 0 的行数必须为 0，
//!   非 0 视为迁移未达效，RAISE NOTICE 点名样例（不静默）。
//! - down 语义：还原到本域 up 之前的快照；up 之后由业务新发生的取消（写入口已
//!   同步清零）不在本域回退契约内，需要保留时勿对本域做 down。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_ap_cancelled_unpaid_reset"
    }
}

/// 回填前备份（NOT EXISTS 守卫保证重放不重复插行）
const CREATE_AND_BACKUP_SQL: &str = r#"
DO $$
DECLARE
    backed INTEGER;
BEGIN
    CREATE TABLE IF NOT EXISTS "m_ap_cancelled_unpaid_reset_backup" (
        "invoice_id"        INTEGER PRIMARY KEY,
        "old_unpaid_amount" DECIMAL(18,2) NOT NULL
    );
    INSERT INTO "m_ap_cancelled_unpaid_reset_backup" ("invoice_id", "old_unpaid_amount")
    SELECT ai."id", ai."unpaid_amount"
      FROM "ap_invoice" ai
     WHERE ai."invoice_status" = 'CANCELLED'
       AND ai."unpaid_amount" <> 0
       AND NOT EXISTS (
           SELECT 1 FROM "m_ap_cancelled_unpaid_reset_backup" b
           WHERE b."invoice_id" = ai."id"
       );
    GET DIAGNOSTICS backed = ROW_COUNT;
    RAISE NOTICE 'm_ap_cancelled_unpaid_reset：备份待清零行 % 行。', backed;
END;
$$;
"#;

/// 存量清零 加 回读自证（残留非 0 点名样例，不静默）
const RESET_AND_VERIFY_SQL: &str = r#"
DO $$
DECLARE
    written      INTEGER;
    residual     INTEGER;
    sample_ids   TEXT;
BEGIN
    UPDATE "ap_invoice" ai
       SET "unpaid_amount" = 0
     WHERE ai."invoice_status" = 'CANCELLED'
       AND ai."unpaid_amount" <> 0;
    GET DIAGNOSTICS written = ROW_COUNT;
    RAISE NOTICE 'm_ap_cancelled_unpaid_reset：已取消应付发票 unpaid_amount 清零，实写 % 行。', written;

    SELECT COUNT(*) INTO residual
      FROM "ap_invoice" ai
     WHERE ai."invoice_status" = 'CANCELLED'
       AND ai."unpaid_amount" <> 0;
    IF residual = 0 THEN
        RAISE NOTICE 'm_ap_cancelled_unpaid_reset：回读自证通过，已取消应付发票 unpaid_amount 已全部清零。';
    ELSE
        SELECT string_agg(sample, ', ') INTO sample_ids
          FROM (SELECT ai."id"::text AS sample
                  FROM "ap_invoice" ai
                 WHERE ai."invoice_status" = 'CANCELLED'
                   AND ai."unpaid_amount" <> 0
                 LIMIT 10) s;
        RAISE NOTICE 'm_ap_cancelled_unpaid_reset：回读自证失败，仍有 % 行 CANCELLED 且 unpaid_amount 非 0（样例 id：%），迁移未达效，需人工核查。', residual, sample_ids;
    END IF;
END;
$$;
"#;

/// 列注释固化派生余额列的维护口径（创建/更新按 amount-paid 派生，取消即清零）
const COMMENT_COLUMN_SQL: &str = r#"
COMMENT ON COLUMN "ap_invoice"."unpaid_amount" IS '未付金额派生列：创建/更新按 amount-paid_amount 派生；发票取消（CANCELLED）时同步清零（写入口由 services/ap_invoice_ops/crud.rs 维护，存量由 m_ap_cancelled_unpaid_reset 迁移修复）。统计链（Total Payable/应付汇总）排除 CANCELLED 行';
"#;

/// 回退：按备份逐行还原（备份表不存在时如实说明，不误报回退成功）
const RESTORE_FROM_BACKUP_SQL: &str = r#"
DO $$
DECLARE
    restored INTEGER;
BEGIN
    IF to_regclass('public.m_ap_cancelled_unpaid_reset_backup') IS NULL THEN
        RAISE NOTICE 'm_ap_cancelled_unpaid_reset down：备份表不在本库上（本域未在此执行过 up），无可回退内容。';
        RETURN;
    END IF;
    UPDATE "ap_invoice" ai
       SET "unpaid_amount" = b."old_unpaid_amount"
      FROM "m_ap_cancelled_unpaid_reset_backup" b
     WHERE b."invoice_id" = ai."id";
    GET DIAGNOSTICS restored = ROW_COUNT;
    RAISE NOTICE 'm_ap_cancelled_unpaid_reset down：按备份逐行还原 unpaid_amount，回退 % 行。', restored;
END;
$$;
"#;

const DROP_BACKUP_TABLE_SQL: &str = r#"
DROP TABLE IF EXISTS "m_ap_cancelled_unpaid_reset_backup";
"#;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(CREATE_AND_BACKUP_SQL).await?;
        conn.execute_unprepared(RESET_AND_VERIFY_SQL).await?;
        conn.execute_unprepared(COMMENT_COLUMN_SQL).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(RESTORE_FROM_BACKUP_SQL).await?;
        conn.execute_unprepared(DROP_BACKUP_TABLE_SQL).await?;
        Ok(())
    }
}
