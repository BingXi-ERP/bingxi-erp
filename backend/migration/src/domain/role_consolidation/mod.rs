//! 内置角色精简（41→29）聚合迁移域。
//!
//! 登记为**新的顶层域**（链尾），不并入既有域：并入已应用的域在复用库上会因台账已记账被整体跳过，
//! 细分岗在存量库里就永远留着。链尾新域在复用库上属 pending，必然执行。
//! - m0001_consolidate_builtin_roles: 把 12 个细分执行岗的用户改指向各域正主、授权行并入正主，
//!   再删角色行（在 data_permissions/field_permissions 有人工配置时保留角色行并 WARNING）。
//! - m0002_narrow_manager_role_permissions: manager 部门经理职责收窄的存量库同步——
//!   回收四枚 * 通配（products/orders/customers/suppliers）、补齐只读面，与新矩阵口径一致。
//! - m0003_narrow_sales_manager_role_permissions: sales_manager 销售主管职责收窄的存量库同步——
//!   回收执行类越界授权（orders 改删/customers/custom-orders/color-* 通配/contract-templates:update），
//!   补只读面，并给 sales_rep 补定制订单建改删落点。
//! - m0004_narrow_purchase_manager_role_permissions: purchase_manager 采购主管职责收窄的存量库同步——
//!   回收执行类越界/幽灵授权（purchase-orders 改删/sku-mappings 维护/supplier-* 通配等），补只读面。
//! - m0005_narrow_inventory_manager_role_permissions: 库存域职责分离的存量库同步——
//!   inventory_manager 收窄为审批+只读（九通配回收为 read），warehouse_keeper 补建改删执行权。
//! - m0006_narrow_production_roles_permissions: 生产域建审分离的存量库同步——
//!   production_manager 收窄为审批+只读、dyeing_master 收窄为执行（建改删不审）。
//! - m0007_narrow_crm_manager_role_permissions: CRM 域职责分离的存量库同步——
//!   crm_manager 收窄为只读监督、crm_rep 补线索/商机/客户执行权。
//! - m0008_narrow_qc_manager_role_permissions: 质检域职责分离的存量库同步——
//!   qc_manager 收窄为只读监督+审批、检验执行归 quality_inspector。
//! - m0009_split_finance_voucher_permissions: 财务域凭证建审分离的存量库同步——
//!   accountant 持建改删提交、finance_manager 持 review/post/unpost，回收两角色的 vouchers 通配。
//!
//! 依赖：`roles`/`users`/`user_role`/`role_permissions`（system 域）建表均早于本域；
//! 12 枚正主码都在 `init_service_ops/role.rs` 保留种子里，12 枚别名码本域起不再播种。
//!
//! `down` 只重建 12 枚角色行本身（按 role.rs 撤销前种子属性），不把已被改指向的用户挪回去——
//! 改指向是一次性收敛，库内没有保留"谁原先挂哪一枚"的历史可供反向恢复。

mod m0001_consolidate_builtin_roles;
mod m0002_narrow_manager_role_permissions;
mod m0003_narrow_sales_manager_role_permissions;
mod m0004_narrow_purchase_manager_role_permissions;
mod m0005_narrow_inventory_manager_role_permissions;
mod m0006_narrow_production_roles_permissions;
mod m0007_narrow_crm_manager_role_permissions;
mod m0008_narrow_qc_manager_role_permissions;
mod m0009_split_finance_voucher_permissions;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_role_consolidation"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0001_consolidate_builtin_roles::Migration
            .up(manager)
            .await?;
        m0002_narrow_manager_role_permissions::Migration
            .up(manager)
            .await?;
        m0003_narrow_sales_manager_role_permissions::Migration
            .up(manager)
            .await?;
        m0004_narrow_purchase_manager_role_permissions::Migration
            .up(manager)
            .await?;
        m0005_narrow_inventory_manager_role_permissions::Migration
            .up(manager)
            .await?;
        m0006_narrow_production_roles_permissions::Migration
            .up(manager)
            .await?;
        m0007_narrow_crm_manager_role_permissions::Migration
            .up(manager)
            .await?;
        m0008_narrow_qc_manager_role_permissions::Migration
            .up(manager)
            .await?;
        m0009_split_finance_voucher_permissions::Migration
            .up(manager)
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0009_split_finance_voucher_permissions::Migration
            .down(manager)
            .await?;
        m0008_narrow_qc_manager_role_permissions::Migration
            .down(manager)
            .await?;
        m0007_narrow_crm_manager_role_permissions::Migration
            .down(manager)
            .await?;
        m0006_narrow_production_roles_permissions::Migration
            .down(manager)
            .await?;
        m0005_narrow_inventory_manager_role_permissions::Migration
            .down(manager)
            .await?;
        m0004_narrow_purchase_manager_role_permissions::Migration
            .down(manager)
            .await?;
        m0003_narrow_sales_manager_role_permissions::Migration
            .down(manager)
            .await?;
        m0002_narrow_manager_role_permissions::Migration
            .down(manager)
            .await?;
        m0001_consolidate_builtin_roles::Migration
            .down(manager)
            .await?;
        Ok(())
    }
}
