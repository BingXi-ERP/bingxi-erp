//! 付款方式业务字典 Model（后台可维护：新增/编辑/停用/排序/默认）。
use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 付款方式 Entity
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "payment_methods")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// 付款方式唯一码（单据 payment_method 列存该码）
    #[sea_orm(unique)]
    pub method_code: String,
    /// 付款方式名称
    pub method_name: String,
    pub enabled: bool,
    /// 排序权重（越小越靠前）
    pub sort_order: i32,
    /// 是否默认选项（同一时间只应有一条默认）
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
