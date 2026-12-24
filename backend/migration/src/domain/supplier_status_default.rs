//! suppliers 启用状态两列归一：NULL 回填 + 成文缺省落 DEFAULT
//!
//! ## 根因（file:line 实测）
//! - `backend/src/services/supplier_service.rs` 的 `CreateSupplierRequest` 早期没有
//!   `status` / `is_enabled` 字段，前端建档弹窗提交的 `status: 'active'` 被 serde
//!   静默丢弃；`build_supplier_active_model` 也不写这两列 ⇒ 建档行两列落 NULL。
//! - `backend/migration/src/domain/finance/mod.rs` 里 suppliers 两列是
//!   `ADD COLUMN IF NOT EXISTS "status" VARCHAR(255);` /
//!   `ADD COLUMN IF NOT EXISTS "is_enabled" BOOLEAN;`（可空、无 DEFAULT）。
//! - 模型 `backend/models/src/supplier.rs` 两列是 `Option<String>` / `Option<bool>`，
//!   所以 NULL 行不会解码失败，但读出口按值判定：
//!   `frontend/src/views/supplier/SupplierList.vue` 用 `row.status === 'active'`
//!   判启用/停用 ⇒ NULL 全部显示为停用；编辑态 `Object.assign(formData, row)`
//!   用 NULL 覆盖表单缺省 ⇒ 启用/停用两个选项都不选中；再提交 `status: null`
//!   被 `if let Some(v) = req.status.take()` 忽略 ⇒ 状态再也改不回来。
//!
//! ## 缺省值词表证据（不是发明值）
//! - `services/supplier_service.rs` 的 `toggle_supplier_status`：`is_enabled` 与
//!   `status` 同步写 `master_data::ACTIVE`('active') / `master_data::INACTIVE`
//!   ('inactive')（`backend/models/src/status/general.rs` 的 master_data 子模块）；
//! - `frontend/src/views/supplier/supplier-form.ts` 新建表单缺省 `status: 'active'`
//!   （注释明示与后端建单缺省对齐）；
//! - `frontend/src/views/supplier/SupplierDialog.vue` 选项只有 active / inactive 两值。
//! ⇒ 存量为 NULL 的行都是「建列之后从未写入过状态」的行，其成文缺省即 'active'；
//!   回填 'active' 是落实既有词表缺省，不是词表外造值。
//!
//! ## 收敛动作
//! - 存量 NULL 行回填：`status` → 'active'、`is_enabled` → true；
//! - 列约束归一：两列 SET DEFAULT（与 `customers_nullable_columns_norm` 同族收敛顺序一致）；
//!   两列保持可空（模型是 Option，且更新路径允许显式不传该字段，不强制 NOT NULL）。
//!
//! ## 幂等
//! UPDATE 在回填后恒无匹配行；SET DEFAULT / COMMENT 重放等价 ⇒ up 可重跑。
//!
//! ## down 真实可逆（本仓纪律：down 不留空实现）
//! 恢复「可空、无默认」的未归一形态。数据无损性论证：up 只把 NULL 归为成文缺省
//! （'active' / true），这两个取值在旧形态同样可表达，down 后不存在被吞掉的取值形态，
//! 无需拒滚探测；但回滚即重新打开「列表显示停用、编辑态选项不选中、状态改不回来」
//! 的缺陷，故 down 仅用于整链回退演练。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
-- 1) 存量回填：NULL = 建列后从未被写入过状态的行，按成文缺省归一（非 NULL 行不触碰）
UPDATE "suppliers" SET "status" = 'active' WHERE "status" IS NULL;
UPDATE "suppliers" SET "is_enabled" = true WHERE "is_enabled" IS NULL;

-- 2) 列缺省归一：后续直接 INSERT 也落到成文缺省，不再依赖应用层每次显式传值
ALTER TABLE "suppliers" ALTER COLUMN "status" SET DEFAULT 'active';
ALTER TABLE "suppliers" ALTER COLUMN "is_enabled" SET DEFAULT true;

-- 3) 列注释固化词表与缺省，防止后续把词表外取值当缺省写入
COMMENT ON COLUMN "suppliers"."status" IS '状态：active-启用（创建缺省），inactive-停用；取值与 backend/models/src/status/general.rs 的 master_data 词表逐字符同源';
COMMENT ON COLUMN "suppliers"."is_enabled" IS '是否启用（创建缺省 true，与 status 同步切换；取值与 status 同源）';
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 恢复为可空、无默认的未归一形态（论证见文件头）。
        let sql = r#"
ALTER TABLE "suppliers" ALTER COLUMN "status" DROP DEFAULT;
ALTER TABLE "suppliers" ALTER COLUMN "is_enabled" DROP DEFAULT;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
