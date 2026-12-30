//! 销售报价单指导价校验服务
//!
//! 业务功能：
//! - 取报价明细行对应的默认指导销售价（`product_color_price.base_price`，
//!   默认口径：产品 + 币种 + 生效期内 + 启用 + 已审批 + 未绑定特定客户；
//!   行已选色号时再限定该色号，未选色号时按产品默认色价行取价）
//! - 判定行单价是否低于指导价：低于 ⇒ 报价必须走审批；不低于（高于或等于）⇒ 不用批
//! - 批量口径：`guide_price_map` 一次查询算出整单各行指导价，供详情/试价出参透出，
//!   与单行审批门 `evaluate` 共用同一套选行与折扣规则，杜绝两套口径分叉
//!
//! 口径与 `services/quotation_pricing_service.rs` 对齐：指导价先按客户等级选行，
//! 再扣同口径的客户等级折扣（VIP 95 折），得到该行的「应价」——比较基准必须是
//! 应价而不是基础价，否则 VIP 客户的报价会恒被判为「低于指导价」。
//!
//! 取不到指导价（无生效默认色价）时按「无法证明不低于」处理，需走审批：
//! 自批腿写入的 approved 是可下发给客户的外部态，不能在没有价格基准时放行。

use std::collections::HashMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::models::status::approval as price_approval_status;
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
/// 报价指导价校验服务（无状态：全部查询走传入的连接，以支持事务内调用）。
pub struct QuotationGuidePriceService;

impl QuotationGuidePriceService {
    /// 校验报价单全部明细行是否低于默认指导销售价。
    pub async fn evaluate<C: ConnectionTrait>(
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
            match Self::resolve_guide_price(
                conn,
                &quotation,
                item.product_id,
                item.color_id,
                discount_rate,
            )
            .await?
            {
                Some(guide_price) => {
                    verdict.compared_items += 1;
                    if item.unit_price < guide_price {
                        verdict.below_items.push(BelowGuidePriceItem {
                            item_id: item.id,
                            sequence: item.sequence,
                            product_id: item.product_id,
                            color_id: item.color_id,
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
                        color_id: item.color_id,
                        reason: format!(
                            "无生效中的默认指导价（product_id={}, color_id={:?}, currency={}）",
                            item.product_id, item.color_id, quotation.currency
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
    /// 行已选色号时限定该色号；未选色号时取该产品在报价日期生效的默认色价行。
    /// 候选行过滤口径与写入侧一致：启用（is_active）+ 已审批（approval_status）
    /// + 报价日期落在生效期内（effective_from ≤ 报价日期 且 effective_to 为空或 ≥ 报价日期）。
    async fn resolve_guide_price<C: ConnectionTrait>(
        conn: &C,
        quotation: &sales_quotation::Model,
        product_id: i64,
        color_id: Option<i64>,
        discount_rate: Decimal,
    ) -> Result<Option<Decimal>, AppError> {
        let rows = Self::find_candidate_rows(
            conn,
            &quotation.currency,
            quotation.quotation_date,
            &[(product_id, color_id)],
        )
        .await?;

        Ok(Self::select_guide_price(
            &rows,
            quotation.customer_level.as_deref(),
            discount_rate,
        ))
    }

    /// 按报价日期与币种查询一批 (产品, 色号) 对的候选色价行（单次查询，供单行与批量共用同一过滤口径）。
    /// 色号为 None 时匹配该产品的全部色价行，由 `select_guide_price` 按等级与优先级选出默认指导价。
    async fn find_candidate_rows<C: ConnectionTrait>(
        conn: &C,
        currency: &str,
        quotation_date: NaiveDate,
        pairs: &[(i64, Option<i64>)],
    ) -> Result<Vec<product_color_price::Model>, AppError> {
        if pairs.is_empty() {
            return Ok(Vec::new());
        }
        let mut pair_condition = Condition::any();
        for (product_id, color_id) in pairs {
            let mut cond =
                Condition::all().add(product_color_price::Column::ProductId.eq(*product_id));
            if let Some(color_id) = color_id {
                cond = cond.add(product_color_price::Column::ColorId.eq(*color_id));
            }
            pair_condition = pair_condition.add(cond);
        }
        Ok(product_color_price::Entity::find()
            .filter(pair_condition)
            .filter(product_color_price::Column::Currency.eq(currency))
            .filter(product_color_price::Column::IsActive.eq(true))
            .filter(product_color_price::Column::ApprovalStatus.eq(price_approval_status::APPROVED))
            .filter(product_color_price::Column::CustomerId.is_null())
            .filter(product_color_price::Column::EffectiveFrom.lte(quotation_date))
            .filter(
                Condition::any()
                    .add(product_color_price::Column::EffectiveTo.is_null())
                    .add(product_color_price::Column::EffectiveTo.gte(quotation_date)),
            )
            .order_by_asc(product_color_price::Column::Priority)
            .order_by_asc(product_color_price::Column::Id)
            .all(conn)
            .await?)
    }

    /// 在候选行里选行并套客户等级折扣（单行审批门与批量透出共用的唯一规则）。
    /// 客户等级匹配行优先，其次无等级限制的通用行；取不到行返回 None。
    fn select_guide_price(
        rows: &[product_color_price::Model],
        level: Option<&str>,
        discount_rate: Decimal,
    ) -> Option<Decimal> {
        let level = level.map(str::trim).filter(|l| !l.is_empty());
        let selected = level
            .and_then(|l| {
                rows.iter().find(|row| {
                    row.customer_level
                        .as_deref()
                        .map(|cl| cl.trim().eq_ignore_ascii_case(l))
                        .unwrap_or(false)
                })
            })
            .or_else(|| {
                rows.iter().find(|row| {
                    row.customer_level
                        .as_deref()
                        .map(|cl| cl.trim().is_empty())
                        .unwrap_or(true)
                })
            });

        selected.map(|row| {
            let base_price = row.base_price;
            (base_price - (base_price * discount_rate).round_dp(2)).round_dp(2)
        })
    }

    /// 批量计算报价单各明细行的指导价（已扣客户等级折扣的应价）。
    ///
    /// 入参为 (明细行 id, 产品 id, 色号 id) 三元组；返回「行 id → 指导价」映射。
    /// 候选色价行按本单涉及的全部 (产品, 色号) 对一次查出（与单行 `resolve_guide_price`
    /// 同过滤口径：启用 + 已审批 + 未绑定特定客户 + 报价日期在生效期内），
    /// 再在内存里按与单行相同的选行与折扣规则逐行计算，杜绝 N+1 逐行查询。
    ///
    /// 未选色号的行按该产品的默认指导价取价；仍取不到生效默认色价的行，
    /// 映射值为 None（前端显示「-」），绝不以 0 冒充指导价。
    pub async fn guide_price_map<C: ConnectionTrait>(
        conn: &C,
        quotation: &sales_quotation::Model,
        items: &[(i64, i64, Option<i64>)],
    ) -> Result<HashMap<i64, Option<Decimal>>, AppError> {
        let discount_rate = Self::customer_level_discount_rate(quotation.customer_level.as_deref());
        // 先按行 id 全置 None：真正取不到指导价的行保持 None，随后按 (产品, 色号) 覆写
        let mut result: HashMap<i64, Option<Decimal>> = items
            .iter()
            .map(|(item_id, _, _)| (*item_id, None))
            .collect();

        // 收集本单涉及的 (产品, 色号) 对；色号为空以 None 入对，按产品默认指导价取价
        let mut pairs: Vec<(i64, Option<i64>)> = items
            .iter()
            .map(|(_, product_id, color_id)| (*product_id, *color_id))
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        let rows =
            Self::find_candidate_rows(conn, &quotation.currency, quotation.quotation_date, &pairs)
                .await?;
        // 候选行按 (产品, 色号) 分组，供同对多行复用；缺省色号行取 (产品, None) 组
        let mut rows_by_pair: HashMap<(i64, Option<i64>), Vec<product_color_price::Model>> =
            HashMap::new();
        for row in rows {
            rows_by_pair
                .entry((row.product_id, Some(row.color_id)))
                .or_default()
                .push(row);
        }

        for (product_id, color_id) in &pairs {
            let rows_for_pair = rows_by_pair
                .get(&(*product_id, *color_id))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let Some(guide_price) = Self::select_guide_price(
                rows_for_pair,
                quotation.customer_level.as_deref(),
                discount_rate,
            ) else {
                continue;
            };
            for (item_id, item_product_id, item_color_id) in items {
                if *item_product_id == *product_id && *item_color_id == *color_id {
                    result.insert(*item_id, Some(guide_price));
                }
            }
        }

        Ok(result)
    }

    /// 创建态按单 (产品, 色号) 预查指导价应价（与审批门同一选行与折扣规则）。
    /// 色号为空时按产品默认指导价取价；取不到返回 None（前端显示「-」，绝不造 0）。
    pub async fn resolve_for_item<C: ConnectionTrait>(
        conn: &C,
        product_id: i64,
        color_id: Option<i64>,
        currency: &str,
        customer_level: Option<&str>,
        quotation_date: NaiveDate,
    ) -> Result<Option<Decimal>, AppError> {
        let rows =
            Self::find_candidate_rows(conn, currency, quotation_date, &[(product_id, color_id)])
                .await?;
        let discount_rate = Self::customer_level_discount_rate(customer_level);
        Ok(Self::select_guide_price(
            &rows,
            customer_level,
            discount_rate,
        ))
    }

    /// 客户等级折扣率：仅 VIP 有折扣，其余等级无折扣（与定价服务同口径）。
    fn customer_level_discount_rate(customer_level: Option<&str>) -> Decimal {
        match customer_level.map(|l| l.trim().to_ascii_uppercase()) {
            Some(level) if level == "VIP" => vip_discount_rate(),
            _ => Decimal::ZERO,
        }
    }
}
