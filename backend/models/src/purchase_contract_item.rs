//! 采购合同产品明细模型（purchase_contract_items 表，重量计价快照）
#![allow(dead_code)]
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 采购合同产品明细：行金额与计价重量在创建时落快照，存量单不重算。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, Default)]
#[sea_orm(table_name = "purchase_contract_items")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    /// 所属采购合同 ID（外键 → purchase_contracts）
    pub contract_id: i32,
    /// 行号
    pub line_no: i32,
    /// 产品 ID（外键 → products）
    pub product_id: i32,
    /// 色号
    pub color_no: Option<String>,
    /// 缸号
    pub dye_lot_no: Option<String>,
    /// 匹号
    pub piece_no: Option<String>,
    /// 数量（米数/件数）
    #[sea_orm(column_type = "Decimal(Some((14, 4)))")]
    pub quantity: Decimal,
    /// 单位（m/kg 等码位，与全局单位字典同源）
    pub unit: String,
    /// 实际称重（kg；>0 时优先作为计价重量）
    #[sea_orm(column_type = "Decimal(Some((14, 4)))")]
    pub quantity_kg: Option<Decimal>,
    /// 克重（g/m²；行值优先，缺省回产品档案）
    #[sea_orm(column_type = "Decimal(Some((10, 2)))")]
    pub gram_weight: Option<Decimal>,
    /// 幅宽（cm；行值优先，缺省回产品档案）
    #[sea_orm(column_type = "Decimal(Some((10, 2)))")]
    pub width: Option<Decimal>,
    /// 计价重量快照（kg）：称重优先，否则 米数×克重×幅宽(m)÷1000，创建时计算
    #[sea_orm(column_type = "Decimal(Some((14, 4)))")]
    pub pricing_kg: Option<Decimal>,
    /// 单价（按 kg 或按件，随产品类型）
    #[sea_orm(column_type = "Decimal(Some((14, 4)))")]
    pub unit_price: Decimal,
    /// 行金额 = 计价重量（或数量，辅料）× 单价，创建时落快照
    #[sea_orm(column_type = "Decimal(Some((16, 2)))")]
    pub amount: Decimal,
    pub remarks: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
