#![allow(dead_code)]
use rust_decimal::Decimal;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 销售报价单明细实体
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq, Serialize, Deserialize)]
#[sea_orm(table_name = "sales_quotation_items")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub quotation_id: i64,

    pub product_id: i64,
    pub color_id: Option<i64>,
    pub color_code: Option<String>,
    pub pantone_code: Option<String>,
    pub cncs_code: Option<String>,

    pub specification: Option<String>,
    pub unit: String,

    pub quantity: Decimal,
    /// 实际称重（kg，手工录入；重量计价时优先于米数换算值）
    pub quantity_kg: Option<Decimal>,
    /// 行计价重量快照（kg；实际称重优先，否则按 米数×克重×幅宽(m)÷1000 换算）；
    /// NULL=存量单，按原金额不再重算
    pub pricing_kg: Option<Decimal>,
    pub unit_price: Decimal,
    pub unit_price_with_tax: Decimal,
    pub amount: Decimal,
    pub amount_with_tax: Decimal,

    pub tier_pricing: Option<Json>,
    pub discount_rate: Option<Decimal>,
    pub discount_amount: Option<Decimal>,

    pub notes: Option<String>,
    pub sequence: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::sales_quotation::Entity",
        from = "Column::QuotationId",
        to = "super::sales_quotation::Column::Id"
    )]
    Quotation,
    #[sea_orm(
        belongs_to = "super::product::Entity",
        from = "Column::ProductId",
        to = "super::product::Column::Id"
    )]
    Product,
    #[sea_orm(
        belongs_to = "super::product_color::Entity",
        from = "Column::ColorId",
        to = "super::product_color::Column::Id"
    )]
    Color,
}

impl Related<super::sales_quotation::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Quotation.def()
    }
}

impl Related<super::product::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Product.def()
    }
}

impl Related<super::product_color::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Color.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
