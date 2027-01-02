//! C4 权限越权收口域：撤回 hr 与 operator 两岗位的超额授权（存量库通道）。
//!
//! ## 背景
//! 测试反馈 C4：hr 岗位可见用户管理与角色页签（应只保留部门/员工/考勤工资域），
//! operator 岗位可新建/编辑用户、可写公告与通知（应只读+自助查询面）。
//! 初始化矩阵 `services/init_service_ops/permission.rs` 已同批收紧新装库种子；
//! 本域把存量库 `role_permissions` 里已落库的超额行一并撤回，并把 operator 的
//! `oa-announcements` 通配行收为显式 `read` 键。逐项判定见同批提交说明。
//!
//! ## 注册位置
//! 作为链尾新顶层域而非并入既有域：并入已应用的域（如 role_permission_matrix）
//! 会在复用库上因台账已记账被整体跳过，撤权动作永不执行。
//! 依赖 `roles` 与 `role_permissions` 建表（system 域）以及
//! `uq_role_permissions_role_resource_action` 唯一索引（v15 域），两者均早于本域。

mod m0152_revoke_hr_operator_excess;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_role_permission_scope_c4"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0152_revoke_hr_operator_excess::Migration.up(manager).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0152_revoke_hr_operator_excess::Migration
            .down(manager)
            .await
    }
}
