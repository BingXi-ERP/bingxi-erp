//! 采购交期计算服务
//!
//! 根据供应商历史交货数据自动计算建议交货日期

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use std::sync::Arc;

use crate::models::status::purchase_order;
use crate::utils::error::AppError;

/// 交期计算请求
#[derive(Debug, Clone)]
pub struct DeliveryCalculationRequest {
    pub supplier_id: i32,
    pub order_date: NaiveDate,
    pub items: Vec<OrderItemInfo>,
}

/// 订单物料信息
#[derive(Debug, Clone)]
pub struct OrderItemInfo {
    pub product_id: i32,
    pub quantity: Decimal,
}

/// 交期计算结果
#[derive(Debug, Clone)]
pub struct DeliveryCalculationResult {
    /// 建议交货日期
    pub suggested_date: NaiveDate,
    /// 供应商平均交货周期（天）
    pub avg_lead_time_days: i32,
    /// 最大生产周期（天）
    pub max_production_days: i32,
    /// 计算依据说明
    pub calculation_basis: String,
    /// 历史订单数量
    pub historical_orders: i64,
}

/// 采购交期计算服务
pub struct PurchaseDeliveryCalculator {
    db: Arc<DatabaseConnection>,
}

impl PurchaseDeliveryCalculator {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    /// 计算建议交货日期
    pub async fn calculate_delivery_date(
        &self,
        req: &DeliveryCalculationRequest,
    ) -> Result<DeliveryCalculationResult, AppError> {
        // 1. 获取供应商平均交货周期
        let (avg_lead_time, historical_orders) =
            self.get_supplier_avg_lead_time(req.supplier_id).await?;

        // 2. 获取最大生产周期（简化实现，基于物料复杂度）
        let max_production_days = self.estimate_production_days(&req.items).await?;

        // 3. 计算总准备时间
        let total_days = avg_lead_time + max_production_days;

        // 4. 考虑节假日，计算实际交货日期
        let suggested_date = self.add_business_days(req.order_date, total_days);

        let calculation_basis = if historical_orders > 0 {
            format!(
                "基于供应商历史{}笔订单数据，平均交货周期{}天",
                historical_orders, avg_lead_time
            )
        } else {
            format!("供应商无历史交货数据，使用默认交货周期{}天", avg_lead_time)
        };

        Ok(DeliveryCalculationResult {
            suggested_date,
            avg_lead_time_days: avg_lead_time,
            max_production_days,
            calculation_basis,
            historical_orders,
        })
    }

    /// 获取供应商平均交货周期
    ///
    /// 样本口径：仅统计**有到货记录**的历史订单。采购订单确认入库后按收货程度推进为
    /// 全部收货 `COMPLETED` / 部分收货 `PARTIAL_RECEIVED`
    /// （写入方依据：`services/purchase_receipt_ops/crud.rs` 的 `link_receipt_items_to_order_items`）。
    /// `purchase_order` 词表（`models/status/purchase_inventory.rs`）中**没有** RECEIVED 状态，
    /// 部分收货的权威拼写是 PARTIAL_RECEIVED；状态取值一律引用词表常量并以 $N 绑定
    /// （`IN ($2, $3)`），禁止在 SQL 里手写状态字面量。
    /// 已关闭单（CLOSED，收货后终态，见 `po/order_ops/lifecycle.rs` 的 close_order 门控）
    /// 是否纳入交货周期样本属业务口径问题，本查询未擅自扩充，待产品拍板。
    async fn get_supplier_avg_lead_time(&self, supplier_id: i32) -> Result<(i32, i64), AppError> {
        let result: Option<sea_orm::QueryResult> = self
            .db
            .query_one_raw(Statement::from_sql_and_values(
                sea_orm::DatabaseBackend::Postgres,
                r#"
                SELECT
                    COALESCE(
                        AVG(
                            CASE
                                WHEN actual_delivery_date IS NOT NULL AND order_date IS NOT NULL
                                THEN actual_delivery_date - order_date
                                ELSE NULL
                            END
                        )::INTEGER,
                        7
                    ) as avg_days,
                    COUNT(*) as order_count
                FROM purchase_orders
                WHERE supplier_id = $1
                AND order_status IN ($2, $3)
                AND actual_delivery_date IS NOT NULL
                "#,
                vec![
                    supplier_id.into(),
                    purchase_order::COMPLETED.into(),
                    purchase_order::PARTIAL_RECEIVED.into(),
                ],
            ))
            .await?;

        if let Some(row) = result {
            let avg_days: Option<i32> = row.try_get_by_index::<i32>(0).ok();
            let order_count: Option<i64> = row.try_get_by_index::<i64>(1).ok();
            // 缺记录时默认 7 天交货 + 0 单（业务接受估算）
            Ok((avg_days.unwrap_or(7), order_count.unwrap_or_default()))
        } else {
            Ok((7, 0))
        }
    }

    /// 估算生产周期
    ///
    /// 口径（T-08 方案 A，产品级标准天数查表优先）：
    /// - 优先用产品主数据 `product.lead_time`（交货期天数，产品档案可维护）作为该产品的
    ///   基准生产天数；多行取最大值（整体并行生产时上浮 20%），最少 1 天。
    /// - 产品未维护 `lead_time`（NULL）时兜底沿用按订购数量分档的历史口径（>1000→5 /
    ///   >100→2 / >500→3 / 其余 1），保证主数据未补齐的产品仍有可解释的估算，不造缺省 0。
    /// 入参 `items` 是订单行的产品与订购数量；出参取各行基准天数的最大值。
    async fn estimate_production_days(&self, items: &[OrderItemInfo]) -> Result<i32, AppError> {
        // 批量取产品主数据的 lead_time（一次 IN 查询，禁逐行查）
        let product_ids: Vec<i32> = items.iter().map(|i| i.product_id).collect();
        let lead_time_map: std::collections::HashMap<i32, Option<i32>> =
            crate::models::product::Entity::find()
                .filter(crate::models::product::Column::Id.is_in(product_ids))
                .all(self.db.as_ref())
                .await?
                .into_iter()
                .map(|p| (p.id, p.lead_time))
                .collect();

        let mut total_days = 0;

        for item in items {
            // 优先产品级标准天数（查表）；未维护时兜底按订购数量分档
            let base_days = match lead_time_map
                .get(&item.product_id)
                .copied()
                .flatten()
            {
                Some(days) if days > 0 => days,
                _ => {
                    if item.quantity > Decimal::from(1000) {
                        5
                    } else if item.quantity > Decimal::from(500) {
                        3
                    } else if item.quantity > Decimal::from(100) {
                        2
                    } else {
                        1
                    }
                }
            };

            total_days = std::cmp::max(total_days, base_days);
        }

        // 批量生产效率提升（多产品并行生产）
        if items.len() > 1 {
            total_days = (total_days as f64 * 1.2) as i32; // 增加20%的时间
        }

        Ok(total_days.max(1))
    }

    /// 添加工作日（跳过周末）
    fn add_business_days(&self, start: NaiveDate, days: i32) -> NaiveDate {
        let mut current = start;
        let mut remaining = days;

        while remaining > 0 {
            current = current.succ_opt().unwrap_or(current);
            let weekday = current.weekday();
            if weekday != chrono::Weekday::Sat && weekday != chrono::Weekday::Sun {
                remaining -= 1;
            }
        }

        current
    }
}
