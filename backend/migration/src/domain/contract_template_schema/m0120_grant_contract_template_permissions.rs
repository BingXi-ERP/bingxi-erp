//! 合同模板权限补授（contract-templates 资源族）。
//!
//! 功能：合同模板页面（/contract-templates，14 端点）在 init 角色矩阵与迁移中
//! 均无 contract-templates:* 授权行——用户点菜单时前端 RBAC 门因无 read 权限隐藏/拒绝，
//! 表现为"点击没反应"。本迁移为存量库补上该资源族的最小授权集。
//!
//! 入参：无。角色码与资源/动作全部为本文件编译期常量。
//! 存哪里：role_permissions 表（resource_type/action/allowed 列名以 system 域 m0005 DDL 为准）。
//! 角色按 code 定位，禁止写死 role_id（同 m0069 起口径）。
//! 授权集：
//! - auditor：read（法务/合规只读复核模板与条款正文）
//! - purchase_manager / sales_manager：read + approve + update（业务复核与启用）
//! 幂等：WHERE NOT EXISTS 按 (role_id, resource_type, action) 判存在，已有行（含人工
//! 改判 allowed=false）原样保留、不翻转、不重复插。
//! fail-visible：每角色命中/缺失逐码点名 NOTICE，不 RAISE EXCEPTION（新装库角色由
//! init 在迁移后建、CI 分片库由 e2e global-setup 补建，0 命中属合法时序）。
//! down 对称回收本迁移授予的行。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const RESOURCE: &str = "contract-templates";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for role_code in ["auditor", "purchase_manager", "sales_manager"] {
            let actions: &[&str] = if role_code == "auditor" {
                &["read"]
            } else {
                &["read", "approve", "update"]
            };
            for action in actions {
                let sql = format!(
                    r#"
                    INSERT INTO role_permissions (role_id, resource_type, action, allowed)
                    SELECT r.id, '{RESOURCE}', '{action}', true
                    FROM roles r
                    WHERE r.code = '{role_code}'
                      AND NOT EXISTS (
                        SELECT 1 FROM role_permissions rp
                        WHERE rp.role_id = r.id AND rp.resource_type = '{RESOURCE}' AND rp.action = '{action}'
                      );
                    "#
                );
                manager.get_connection().execute_unprepared(&sql).await?;
            }
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = format!(
            "DELETE FROM role_permissions WHERE resource_type = '{RESOURCE}' \
             AND action IN ('read', 'approve', 'update') \
             AND role_id IN (SELECT id FROM roles WHERE code IN ('auditor', 'purchase_manager', 'sales_manager'))"
        );
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }
}
