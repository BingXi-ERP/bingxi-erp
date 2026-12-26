//! 八角色权限矩阵存量库对齐域：按测试中心 258 项授权清单补差集只读/操作键，
//! 并收回 production_manager 的 production-orders 通配。
//!
//! ## 背景
//! 菜单与路由入口门控已改为细资源键精确匹配（不再做粗域键反向展开）。此前
//! production_manager 持 `production-orders/*` 通配，运行期 `matches_permission`
//! 放行全部动作；对话框只渲染在册动作，`*` 行不可见，管理员保存角色即把通配行
//! 整批替换掉，导致生产订单操作权限悬空。本域按矩阵定义补显式动作键并删通配行。
//! 其余 7 角色补测试中心差集要求的只读键（产品/库存/质检/物流/应收/应付/BPM 等）。
//!
//! ## 幂等
//! 补插全部 `WHERE NOT EXISTS`（角色级 allowed=true），可重复执行；
//! down 恢复被删的 production-orders 通配行，不回删补插的显式键（显式键是通配子集）。

mod m0151_align_role_permission_matrix;

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_role_permission_matrix"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0151_align_role_permission_matrix::Migration
            .up(manager)
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        m0151_align_role_permission_matrix::Migration
            .down(manager)
            .await
    }
}
