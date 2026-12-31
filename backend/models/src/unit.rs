//! 计量单位全局字典 Model（后台可维护：新增/删除/编辑/停用/排序/默认）。
use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 计量单位 Entity
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "units")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// 单位唯一码（业务单位列存该码；kg/m 与存量行同源）
    #[sea_orm(unique)]
    pub unit_code: String,
    /// 单位名称（中文展示名）
    pub unit_name: String,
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
