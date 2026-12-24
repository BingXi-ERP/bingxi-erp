//! 微信小程序身份绑定表下线（产品下线：项目只保留手机端与 Web 端）。
//!
//! ## 根因（业务裁定）
//! - 2026-12-24 用户裁定：项目不需要微信小程序，只保留手机端（App）与 Web 端。
//! - 小程序登录通道 `POST /api/v1/erp/auth/miniapp/login` 及其身份绑定表
//!   （`miniapp_identity`，由 `domain/miniapp_identity` 域建）随之失去唯一使用方：
//!   `backend/src/handlers/auth_handler.rs` 的小程序登录 handler、`backend/src/services/
//!   wechat_miniapp_service.rs` 微信接口服务、`backend/models/src/miniapp_identity.rs`
//!   实体模型均已删除，手机端（`mobile-app/`）不引用该登录通道。
//!
//! ## 收敛动作
//! - up：删除 `miniapp_identity` 表（绑定数据随小程序下线一并作废；表内只存
//!   `(appid, openid) → user_id` 绑定关系，无其它业务数据，无备份留存必要）。
//! - down：按 `domain/miniapp_identity/m0001_create_miniapp_identity.rs` 的同构 DDL
//!   重建该表（真实可逆，不留空实现）。
//!
//! ## 幂等
//! up 用 `DROP TABLE IF EXISTS`；down 用 `CREATE TABLE IF NOT EXISTS` 同构建表 ⇒ 均可重跑。
//!
//! ## 为什么是链尾新顶层域而不是删掉历史建表域
//! 历史建表域 `m_miniapp_identity` 已记入 `seaql_migrations` 台账，删链条目会让已应用库
//! 的迁移台账与代码链不一致（复用库上行为不可预期）。按仓库既有惯例
//! （`piece_inventory_status_drop`、`bom_mrp_table_drop` 等下线域）新增链尾顶层条目。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE IF EXISTS \"miniapp_identity\";")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(MiniappIdentity::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(MiniappIdentity::Id)
                            .big_integer()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(MiniappIdentity::Appid).string().not_null())
                    .col(ColumnDef::new(MiniappIdentity::Openid).string().not_null())
                    .col(ColumnDef::new(MiniappIdentity::UserId).integer().not_null())
                    .col(
                        ColumnDef::new(MiniappIdentity::CreatedAt)
                            .timestamp_with_time_zone()
                            .default(SimpleExpr::current_timestamp())
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(MiniappIdentity::UpdatedAt)
                            .timestamp_with_time_zone()
                            .default(SimpleExpr::current_timestamp())
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_miniapp_identity_user")
                            .from(MiniappIdentity::Table, MiniappIdentity::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .index(
                        Index::create()
                            .name("uq_miniapp_identity_appid_openid")
                            .unique()
                            .col(MiniappIdentity::Appid)
                            .col(MiniappIdentity::Openid),
                    )
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum MiniappIdentity {
    Table,
    Id,
    Appid,
    Openid,
    UserId,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}
