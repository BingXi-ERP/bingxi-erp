//! 销售报价单指导价校验服务
//!
//! 业务功能：
//! - 取报价明细行对应的默认指导销售价（`product_color_price.base_price`，
//!   默认口径：产品 + 色号 + 币种 + 生效期内 + 启用 + 未绑定特定客户）
//! - 判定行单价是否低于指导价：低于 ⇒ 报价必须走审批；不低于（高于或等于）⇒ 不用批
//!
//! 口径与 `services/quotation_pricing_service.rs` 对齐：指导价先按客户等级选行，
//! 再扣同口径的客户等级折扣（VIP 95 折），得到该行的「应价」——比较基准必须是
//! 应价而不是基础价，否则 VIP 客户的报价会恒被判为「低于指导价」。
//!
//! 取不到指导价（无色号 / 无生效色价）时按「无法证明不低于」处理，需走审批：
//! 自批腿写入的 approved 是可下发给客户的外部态，不能在没有价格基准时放行。

use rust_decimal::Decimal;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder,
};
use std::sync::Arc;

use crate::models::{product_color_price, sales_quotation, sales_quotation_item};
use crate::utils::error::AppError;

/// VIP 客户等级折扣率（与定价服务一致：VIP 95 折）。
/// `Decimal::new` 不是 const fn，不能放进编译期常量，故按需构造。
fn vip_discount_rate() -> Decimal {
    Decimal::new(5, 2)
}

/// 低于指导价的明细行
#[derive(Debug, Clone)]
pub struct BelowGuidePriceItem {
    pub item_id: i64,
    pub sequence: i32,
    pub product_id: i64,
    pub color_id: Option<i64>,
    /// 报价行不含税单价
    pub unit_price: Decimal,
    /// 该行应价（指导价扣客户等级折扣后）
    pub guide_price: Decimal,
}

/// 取不到指导价的明细行
#[derive(Debug, Clone)]
pub struct MissingGuidePriceItem {
    pub item_id: i64,
    pub sequence: i32,
    pub product_id: i64,
    pub color_id: Option<i64>,
    pub reason: String,
}

/// 指导价校验结论
#[derive(Debug, Clone, Default)]
pub struct GuidePriceVerdict {
    pub below_items: Vec<BelowGuidePriceItem>,
    pub missing_items: Vec<MissingGuidePriceItem>,
    pub compared_items: usize,
}

impl GuidePriceVerdict {
    /// 是否必须走审批：任一行低于指导价，或任一行取不到指导价基准。
    pub fn requires_approval(&self) -> bool {
        !self.below_items.is_empty() || !self.missing_items.is_empty()
    }

    /// 面向提交人的可读原因（低于指导价与缺基准都点名行号）。
    pub fn reason(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for item in &self.below_items {
            parts.push(format!(
                "第{}行单价 {} 低于指导价 {}",
                item.sequence, item.unit_price, item.guide_price
            ));
        }
        for item in &self.missing_items {
            parts.push(format!(
                "第{}行无法取得指导价：{}",
                item.sequence, item.reason
            ));
        }
        parts.join("；")
    }
}

/// 报价指导价校验服务
pub struct QuotationGuidePriceService {
    db: Arc<DatabaseConnection>,
}

impl QuotationGuidePriceService {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    /// 校验报价单全部明细行是否低于默认指导销售价。
    pub async fn evaluate<C: ConnectionTrait>(
        &self,
        conn: &C,
        quotation_id: i64,
    ) -> Result<GuidePriceVerdict, AppError> {
        let quotation = sales_quotation::Entity::find_by_id(quotation_id)
            .one(conn)
            .await?
            .ok_or_else(|| AppError::not_found("报价单不存在"))?;
        let items = sales_quotation_item::Entity::find()
            .filter(sales_quotation_item::Column::QuotationId.eq(quotation_id))
            .order_by_asc(sales_quotation_item::Column::Sequence)
            .all(conn)
            .await?;

        let discount_rate = Self::customer_level_discount_rate(quotation.customer_level.as_deref());
        let mut verdict = GuidePriceVerdict::default();
        for item in items {
            let Some(color_id) = item.color_id else {
                verdict.missing_items.push(MissingGuidePriceItem {
                    item_id: item.id,
                    sequence: item.sequence,
                    product_id: item.product_id,
                    color_id: None,
                    reason: "明细行未指定色号".to_string(),
                });
                continue;
            };
            match self
                .resolve_guide_price(conn, &quotation, item.product_id, color_id, discount_rate)
                .await?
            {
                Some(guide_price) => {
                    verdict.compared_items += 1;
                    if item.unit_price < guide_price {
                        verdict.below_items.push(BelowGuidePriceItem {
                            item_id: item.id,
                            sequence: item.sequence,
                            product_id: item.product_id,
                            color_id: Some(color_id),
                            unit_price: item.unit_price,
                            guide_price,
                        });
                    }
                }
                None => {
                    verdict.missing_items.push(MissingGuidePriceItem {
                        item_id: item.id,
                        sequence: item.sequence,
                        product_id: item.product_id,
                        color_id: Some(color_id),
                        reason: format!(
                            "无生效中的默认色价（product_id={}, color_id={}, currency={}）",
                            item.product_id, color_id, quotation.currency
                        ),
                    });
                }
            }
        }
        Ok(verdict)
    }

    /// 取默认指导价（已扣客户等级折扣的应价）。
    ///
    /// 选行顺序：客户等级匹配行优先，其次无等级限制的通用行；
    /// 仅取未绑定特定客户（customer_id 为空）的记录——客户专属价不是「默认指导价」。
    async fn resolve_guide_price<C: ConnectionTrait>(
        &self,
        conn: &C,
        quotation: &sales_quotation::Model,
        product_id: i64,
        color_id: i64,
        discount_rate: Decimal,
    ) -> Result<Option<Decimal>, AppError> {
        let rows = product_color_price::Entity::find()
            .filter(product_color_price::Column::ProductId.eq(product_id))
            .filter(product_color_price::Column::ColorId.eq(color_id))
            .filter(product_color_price::Column::Currency.eq(&quotation.currency))
            .filter(product_color_price::Column::IsActive.eq(true))
            .filter(product_color_price::Column::CustomerId.is_null())
            .filter(product_color_price::Column::EffectiveFrom.lte(quotation.quotation_date))
            .all(conn)
            .await?;

        let level = quotation
            .customer_level
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty());
        let selected = level
            .and_then(|l| {
                rows.iter().find(|row| {
                    row.customer_level
                        .as_deref()
                        .map(|cl| cl.trim().eq_ignore_ascii_case(l))
                        .unwrap_or(false)
                })
            })
            .or_else(|| rows.iter().find(|row| row.customer_level.is_none()));

        Ok(selected.map(|row| {
            let base_price = row.base_price;
            (base_price - (base_price * discount_rate).round_dp(2)).round_dp(2)
        }))
    }

    /// 客户等级折扣率：仅 VIP 有折扣，其余等级无折扣（与定价服务同口径）。
    fn customer_level_discount_rate(customer_level: Option<&str>) -> Decimal {
        match customer_level.map(|l| l.trim().to_ascii_uppercase()) {
            Some(level) if level == "VIP" => vip_discount_rate(),
            _ => Decimal::ZERO,
        }
    }
}
