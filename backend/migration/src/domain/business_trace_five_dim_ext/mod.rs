//! 业务追溯链补 5W1H 内容维度字段（链尾独立域）
//!
//! ## 六要素
//! - **功能**：为 `business_trace_chain` 补三个内容维度列，把「五维追溯」从仅
//!   Who/What/Where 扩到含 When/Why/How 的 5W1H：
//!   - `stage_occurred_at`（When）：该环节业务实际发生时间，区别于落库记录时间 created_at；
//!   - `stage_purpose`（Why）：环节业务目的（PRODUCTION/TRANSFER/QC/RECYCLE/SALE/PURCHASE…）；
//!   - `process_params`（How）：工艺/设备/参数快照 JSONB（设备号、工艺参数、检验项等）。
//! - **调用方**：`business_trace_service` 写入（record_* 各环节）与查询出参；
//!   前端业务追溯结果表渲染 How/When/Why 三列。
//! - **入参**：无。列名编译期常量。
//! - **传给谁**：`SchemaManager` 裸 SQL（ALTER TABLE ADD COLUMN）。
//! - **存什么**：三列元数据，默认 NULL（历史节点无内容不伪造）。
//! - **存哪里**：PostgreSQL public.business_trace_chain。
//!
//! ## 幂等与安全
//! `ADD COLUMN IF NOT EXISTS`，复用库 pending 必执行且重跑等价；down 依次 DROP。
//! 新列全部可空：历史链节点无 When/Why/How 属真实「未采集」，不以默认值冒充。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_business_trace_five_dim_ext"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"ALTER TABLE "business_trace_chain"
                 ADD COLUMN IF NOT EXISTS "stage_occurred_at" TIMESTAMPTZ,
                 ADD COLUMN IF NOT EXISTS "stage_purpose" VARCHAR(50),
                 ADD COLUMN IF NOT EXISTS "process_params" JSONB"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"ALTER TABLE "business_trace_chain"
                 DROP COLUMN IF EXISTS "process_params",
                 DROP COLUMN IF EXISTS "stage_purpose",
                 DROP COLUMN IF EXISTS "stage_occurred_at""#,
        )
        .await?;
        Ok(())
    }
}
