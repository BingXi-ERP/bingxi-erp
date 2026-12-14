//! TOCTOU 生产域状态列词表 CHECK 收口域（单支迁移）。
//!
//! ## 缺口来源
//! RLS 策略注册表属性测试枚举迁移声明时发现：五张 TOCTOU 状态机表中
//! wage_record、energy_allocation_record 已有词表 CHECK（wage_energy_vocab_check
//! 的 m0103），而 dye_batch_rework、chemical_requisition、outsourcing_order 三表
//! status 列无 CHECK——词表只在应用层防护，旁路写入可落词表外脏值。
//!
//! ## 注册位置
//! 作为链尾新顶层域而非并入 m0103 所在域：并入已应用的域在复用库上会因台账
//! 已记账被整体跳过，CHECK 永不施加。链尾新域名在复用库上属 pending，必然执行。
//! 依赖 v15 建表域（三表已建），早于本域完成。
//!
//! ## 词表单源
//! 三份 ALLOWED 字面量与 backend/src/models/status/ 下三个词表模块的 ALL 常量
//! 逐字符一致，迁移内不 import backend crate（migration 是独立 crate），由
//! m0149 文件头纸面锁钉。

mod m0149_apply_toctou_vocab_checks;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_toctou_vocab_check"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0149_apply_toctou_vocab_checks::Migration
            .up(manager)
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0149_apply_toctou_vocab_checks::Migration
            .down(manager)
            .await?;
        Ok(())
    }
}
