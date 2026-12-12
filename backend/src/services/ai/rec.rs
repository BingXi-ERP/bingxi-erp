//! AI 智能推荐服务（ai/rec）
//!
//! 提供四类推荐与配套的库存分析能力：
//! - `optimize_inventory` 库存优化（安全库存 + 再订货点 + 建议订货量）
//! - `get_abc_classification` ABC 分类（A 类累计 0-80%，B 80-95%，C 95-100%）
//! - `get_inventory_turnover` 库存周转率（按产品聚合出库与库存）
//! - `generate_recommendations` 智能推荐入口（REORDER / BUNDLE / TREND / PRICE_ADJUST）
//!
//! 拆分自原 `ai_analysis_service.rs` 的 `// 库存优化` + `// 智能推荐` 两段方法集合。

use chrono::{Duration, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect};
use std::collections::HashMap;

use crate::models::inventory_stock::{
    Entity as InventoryStockEntity, Model as InventoryStockModel,
};
use crate::models::product::Entity as ProductEntity;
use crate::models::sales_order_item::Entity as SalesOrderItemEntity;
use crate::utils::error::AppError;

use super::{
    AbcClassification, AiAnalysisService, InventorySuggestion, InventoryTurnover,
    SmartRecommendation, mean, std_deviation,
};

/// 共现统计结果（拆分复杂元组返回类型，避免 clippy::type_complexity）
struct CoOccurrenceStats {
    co_occurrence: HashMap<(i32, i32), usize>,
    product_count: HashMap<i32, usize>,
    total_orders: usize,
}

impl AiAnalysisService {
    /// 计算单产品的需求统计（日均值、标准差）和库存优化建议
    fn compute_inventory_suggestion(
        &self,
        stock: &InventoryStockModel,
        daily_outbound: Option<&HashMap<chrono::NaiveDate, f64>>,
        abc: &str,
        lead_time_days: i32,
    ) -> InventorySuggestion {
        let pid = stock.product_id;
        let current = stock.quantity_available.to_f64().unwrap_or(0.0);

        // 计算出库统计：avg/std/安全库存/再订货点/建议量
        let (
            _avg_daily_demand,
            _demand_std,
            safety_stock,
            reorder_point,
            reorder_quantity,
            suggested,
        ) = self.compute_demand_stats(daily_outbound, abc, lead_time_days);

        let reason = Self::build_suggestion_reason(
            current,
            abc,
            safety_stock,
            reorder_point,
            reorder_quantity,
            suggested,
        );

        InventorySuggestion {
            product_id: pid,
            current_stock: stock.quantity_available,
            suggested_stock: Decimal::try_from(suggested.max(0.0)).unwrap_or(Decimal::ZERO),
            reorder_point: Decimal::try_from(reorder_point.max(0.0)).unwrap_or(Decimal::ZERO),
            reorder_quantity: Decimal::try_from(reorder_quantity.max(0.0)).unwrap_or(Decimal::ZERO),
            reason,
        }
    }

    /// 计算需求统计：日均值、标准差、安全库存、再订货点、建议量（返回 (avg, std, safety_stock, reorder_point, reorder_quantity, suggested)）
    fn compute_demand_stats(
        &self,
        daily_outbound: Option<&HashMap<chrono::NaiveDate, f64>>,
        abc: &str,
        lead_time_days: i32,
    ) -> (f64, f64, f64, f64, f64, f64) {
        if let Some(daily_map) = daily_outbound {
            let daily_values: Vec<f64> = daily_map.values().copied().collect();
            let avg = if daily_values.is_empty() {
                0.0
            } else {
                mean(&daily_values)
            };
            let std = if daily_values.len() > 1 {
                std_deviation(&daily_values)
            } else {
                avg * 0.3
            };

            // ABC 分类影响服务水平
            let service_level_z = match abc {
                "A" => 2.33, // 99% 服务水平
                "B" => 1.65, // 95% 服务水平
                _ => 1.28,   // 90% 服务水平
            };

            // 安全库存 = Z * σ * √(LT)  A.8 修复：从物料主数据读 lead_time（默认 7 兜底）
            let lead_time = if lead_time_days > 0 {
                lead_time_days as f64
            } else {
                7.0_f64
            };
            let ss = service_level_z * std * lead_time.sqrt();
            let rp = avg * lead_time + ss;
            let rq = avg * 30.0;
            let sg = ss + avg * 30.0;

            (avg, std, ss, rp, rq, sg)
        } else {
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        }
    }

    /// 根据当前库存与统计指标生成建议理由文本
    fn build_suggestion_reason(
        current: f64,
        abc: &str,
        safety_stock: f64,
        reorder_point: f64,
        reorder_quantity: f64,
        suggested: f64,
    ) -> String {
        if current <= 0.0 {
            format!(
                "库存为零! ABC分类={}, 安全库存={:.0}, 建议立即补货 {:.0}",
                abc, safety_stock, reorder_quantity
            )
        } else if current < reorder_point {
            format!(
                "库存({:.0})低于再订货点({:.0}), ABC分类={}, 安全库存={:.0}, 建议补货 {:.0}",
                current, reorder_point, abc, safety_stock, reorder_quantity
            )
        } else if current > suggested * 2.0 {
            format!(
                "库存({:.0})过高, 超过建议水平({:.0})的2倍, ABC分类={}, 建议减少采购或促销",
                current, suggested, abc
            )
        } else {
            format!(
                "库存水平正常, ABC分类={}, 安全库存={:.0}",
                abc, safety_stock
            )
        }
    }

    /// 库存优化建议
    /// 基于历史出库数据计算安全库存，结合 ABC 分类给出建议
    pub async fn optimize_inventory(
        &self,
        product_id: Option<i32>,
    ) -> Result<Vec<InventorySuggestion>, AppError> {
        let mut select = InventoryStockEntity::find();

        if let Some(pid) = product_id {
            select = select.filter(crate::models::inventory_stock::Column::ProductId.eq(pid));
        }

        let stocks = select.all(&*self.db).await?;

        if stocks.is_empty() {
            return Ok(Vec::new());
        }

        // 出库历史按「产品×日」在库端聚合（一次 GROUP BY），不把整行流水搬进内存：
        // 产品合计供 ABC 分类，逐日序列供需求统计（日均/标准差）。
        let start_dt = Utc::now() - Duration::days(90);
        let daily_rows = self
            .db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DatabaseBackend::Postgres,
                r#"
                SELECT product_id,
                       created_at::date AS day,
                       SUM(quantity_meters)::DOUBLE PRECISION AS qty
                FROM inventory_transactions
                WHERE created_at >= $1::TIMESTAMPTZ
                  AND transaction_type IN ('销售出库', '出库')
                GROUP BY product_id, created_at::date
                "#,
                vec![start_dt.into()],
            ))
            .await?;

        let mut daily_by_product: HashMap<i32, HashMap<chrono::NaiveDate, f64>> = HashMap::new();
        let mut outbound_totals: HashMap<i32, f64> = HashMap::new();
        for row in daily_rows {
            let pid: i32 = row.try_get_by_index(0)?;
            let day: chrono::NaiveDate = row.try_get_by_index(1)?;
            let qty: f64 = row.try_get_by_index(2).unwrap_or(0.0);
            *daily_by_product
                .entry(pid)
                .or_default()
                .entry(day)
                .or_insert(0.0) += qty;
            *outbound_totals.entry(pid).or_insert(0.0) += qty;
        }

        // ABC 分类
        let abc_classifications = self.compute_abc_classification(&stocks, &outbound_totals);
        let abc_map: HashMap<i32, &str> = abc_classifications
            .iter()
            .map(|c| (c.product_id, c.category.as_str()))
            .collect();

        // A.8 修复：批量查询物料 lead_time，替代硬编码 7 天
        let product_ids: Vec<i32> = stocks.iter().map(|s| s.product_id).collect();
        let products = ProductEntity::find()
            .filter(crate::models::product::Column::Id.is_in(product_ids))
            .all(&*self.db)
            .await?;
        let lead_time_map: HashMap<i32, i32> = products
            .iter()
            .filter_map(|p| p.lead_time.map(|lt| (p.id, lt)))
            .collect();

        let mut suggestions = Vec::new();

        for stock in stocks {
            let pid = stock.product_id;
            let abc = abc_map.get(&pid).copied().unwrap_or("C");
            // A.8 修复：从批量查询的 lead_time_map 取物料提前期（默认 7）
            let lead_time_days = lead_time_map.get(&pid).copied().unwrap_or(7);

            let suggestion = self.compute_inventory_suggestion(
                &stock,
                daily_by_product.get(&pid),
                abc,
                lead_time_days,
            );

            suggestions.push(suggestion);
        }

        Ok(suggestions)
    }

    /// ABC 分类分析
    /// A 类: 累计销售额占比 0-80%；B 类: 累计销售额占比 80-95%；C 类: 累计销售额占比 95-100%；批次 86 v2 复审 P2-12 修复：加 LIMIT 兜底防止全表加载内存爆炸；原 `.find().all()` 无限制加载所有库存记录，大表会 OOM
    pub async fn get_abc_classification(&self) -> Result<Vec<AbcClassification>, AppError> {
        let stocks = InventoryStockEntity::find()
            .limit(10_000)
            .all(&*self.db)
            .await?;

        // 出库历史按「产品×日」在库端聚合（一次 GROUP BY），不再整行流水入内存；
        // ABC 分类只需每产品 90 天出库合计。
        let start_dt = Utc::now() - Duration::days(90);
        let daily_rows = self
            .db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DatabaseBackend::Postgres,
                r#"
                SELECT product_id,
                       created_at::date AS day,
                       SUM(quantity_meters)::DOUBLE PRECISION AS qty
                FROM inventory_transactions
                WHERE created_at >= $1::TIMESTAMPTZ
                  AND transaction_type IN ('销售出库', '出库')
                GROUP BY product_id, created_at::date
                "#,
                vec![start_dt.into()],
            ))
            .await?;

        let mut outbound_totals: HashMap<i32, f64> = HashMap::new();
        for row in daily_rows {
            let pid: i32 = row.try_get_by_index(0)?;
            let qty: f64 = row.try_get_by_index(2).unwrap_or(0.0);
            *outbound_totals.entry(pid).or_insert(0.0) += qty;
        }

        Ok(self.compute_abc_classification(&stocks, &outbound_totals))
    }

    fn compute_abc_classification(
        &self,
        stocks: &[InventoryStockModel],
        outbound_totals: &HashMap<i32, f64>,
    ) -> Vec<AbcClassification> {
        // 计算每个产品的总出库量
        let mut product_sales: Vec<(i32, f64)> = stocks
            .iter()
            .map(|s| {
                let total = outbound_totals.get(&s.product_id).copied().unwrap_or(0.0);
                (s.product_id, total)
            })
            .collect();

        // 按销售额降序排列
        product_sales.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let grand_total: f64 = product_sales.iter().map(|(_, v)| v).sum();
        if grand_total == 0.0 {
            return product_sales
                .into_iter()
                .map(|(pid, _)| AbcClassification {
                    product_id: pid,
                    category: "C".to_string(),
                    total_sales: Decimal::ZERO,
                    cumulative_ratio: 1.0,
                })
                .collect();
        }

        let mut cumulative = 0.0;
        product_sales
            .into_iter()
            .map(|(pid, sales)| {
                cumulative += sales;
                let ratio = cumulative / grand_total;
                let category = if ratio <= 0.80 {
                    "A"
                } else if ratio <= 0.95 {
                    "B"
                } else {
                    "C"
                };
                AbcClassification {
                    product_id: pid,
                    category: category.to_string(),
                    total_sales: Decimal::try_from(sales).unwrap_or(Decimal::ZERO),
                    cumulative_ratio: (ratio * 1000.0).round() / 1000.0,
                }
            })
            .collect()
    }

    /// 库存周转率计算
    ///
    /// 聚合全部下推 SQL：出库量与时间加权平均库存各一条 GROUP BY 查询在库端算完，
    /// 不把窗口内全量流水拉进内存（原实现 90 天流水全量加载，大库下为性能热点）。
    /// 口径与原内存版逐段等价：窗口起点到首条流水段用 before 水位（缺 before 用 after），
    /// 流水间各段用 after 水位，末段延展到当前时刻；无流水产品回落当前库存。
    pub async fn get_inventory_turnover(
        &self,
        product_id: Option<i32>,
        days: i64,
    ) -> Result<Vec<InventoryTurnover>, AppError> {
        let now = Utc::now();
        let start_dt = now - Duration::days(days);

        // 出库量聚合（transaction_type 字面量与写入方词表逐字一致，禁止英文化）
        let outbound_rows = self
            .db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DatabaseBackend::Postgres,
                r#"
                SELECT product_id,
                       SUM(quantity_meters)::DOUBLE PRECISION AS outbound
                FROM inventory_transactions
                WHERE created_at >= $1::TIMESTAMPTZ
                  AND transaction_type IN ('销售出库', '出库')
                  AND ($2::INT IS NULL OR product_id = $2)
                GROUP BY product_id
                "#,
                vec![start_dt.into(), product_id.into()],
            ))
            .await?;
        let mut outbound_map: HashMap<i32, f64> = HashMap::new();
        for row in outbound_rows {
            let pid: i32 = row.try_get_by_index(0)?;
            let qty: f64 = row.try_get_by_index(1).unwrap_or(0.0);
            outbound_map.insert(pid, qty);
        }

        // 时间加权平均库存：段级窗口函数一次算完
        let avg_rows = self
            .db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DatabaseBackend::Postgres,
                r#"
                WITH tx AS (
                    SELECT product_id, created_at,
                           quantity_before_meters AS before_m,
                           quantity_after_meters AS after_m
                    FROM inventory_transactions
                    WHERE created_at >= $1::TIMESTAMPTZ
                      AND quantity_after_meters IS NOT NULL
                      AND ($2::INT IS NULL OR product_id = $2)
                ),
                first_seg AS (
                    SELECT DISTINCT ON (product_id)
                           product_id,
                           created_at AS t_end,
                           COALESCE(before_m, after_m)::DOUBLE PRECISION AS level
                    FROM tx
                    ORDER BY product_id, created_at
                ),
                steps AS (
                    SELECT product_id,
                           created_at AS t_start,
                           LEAD(created_at) OVER (
                               PARTITION BY product_id ORDER BY created_at
                           ) AS t_next,
                           after_m::DOUBLE PRECISION AS level
                    FROM tx
                ),
                segments AS (
                    SELECT product_id, $1::TIMESTAMPTZ AS t_start, t_end, level
                    FROM first_seg
                    UNION ALL
                    SELECT product_id, t_start, COALESCE(t_next, $3::TIMESTAMPTZ), level
                    FROM steps
                )
                SELECT product_id,
                       SUM(
                           GREATEST(
                               EXTRACT(EPOCH FROM (
                                   LEAST(t_end, $3::TIMESTAMPTZ)
                                   - GREATEST(t_start, $1::TIMESTAMPTZ)
                               )),
                               0
                           ) * level
                       ) AS weighted_sum,
                       EXTRACT(EPOCH FROM ($3::TIMESTAMPTZ - $1::TIMESTAMPTZ))
                           ::DOUBLE PRECISION AS denom_seconds
                FROM segments
                GROUP BY product_id
                "#,
                vec![start_dt.into(), product_id.into(), now.into()],
            ))
            .await?;
        let mut avg_stock_map: HashMap<i32, f64> = HashMap::new();
        for row in avg_rows {
            let pid: i32 = row.try_get_by_index(0)?;
            let weighted_sum: f64 = row.try_get_by_index(1).unwrap_or(0.0);
            let denom: f64 = row.try_get_by_index(2).unwrap_or(0.0);
            if denom > 0.0 {
                avg_stock_map.insert(pid, weighted_sum / denom);
            }
        }

        // 窗口内无流水的回落当前库存（库存恒定，等价于简化口径），不造数、不除零
        let stocks = Self::fetch_turnover_stocks(&self.db, product_id).await?;
        let stock_map = Self::aggregate_stock_by_product(&stocks);
        for (pid, qty) in &stock_map {
            avg_stock_map.entry(*pid).or_insert(*qty);
        }

        let mut results = Self::build_turnover_results(&outbound_map, &avg_stock_map, days);
        // 按周转率降序排列
        results.sort_by(|a, b| {
            b.turnover_rate
                .partial_cmp(&a.turnover_rate)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(results)
    }

    /// 查询当前库存记录（可选按产品过滤）
    async fn fetch_turnover_stocks(
        db: &sea_orm::DatabaseConnection,
        product_id: Option<i32>,
    ) -> Result<Vec<crate::models::inventory_stock::Model>, AppError> {
        let mut stock_select = InventoryStockEntity::find();
        if let Some(pid) = product_id {
            stock_select =
                stock_select.filter(crate::models::inventory_stock::Column::ProductId.eq(pid));
        }
        Ok(stock_select.all(db).await?)
    }

    /// 按产品聚合当前库存量
    fn aggregate_stock_by_product(
        stocks: &[crate::models::inventory_stock::Model],
    ) -> HashMap<i32, f64> {
        let mut stock_map: HashMap<i32, f64> = HashMap::new();
        for s in stocks {
            let qty = s.quantity_on_hand.to_f64().unwrap_or(0.0);
            *stock_map.entry(s.product_id).or_insert(0.0) += qty;
        }
        stock_map
    }

    /// 根据出库量与平均库存构建周转率结果
    fn build_turnover_results(
        outbound_map: &std::collections::HashMap<i32, f64>,
        avg_stock_map: &std::collections::HashMap<i32, f64>,
        days: i64,
    ) -> Vec<InventoryTurnover> {
        let all_pids: std::collections::HashSet<i32> = outbound_map
            .keys()
            .chain(avg_stock_map.keys())
            .cloned()
            .collect();
        let mut results = Vec::new();
        for pid in all_pids {
            let total_outbound = outbound_map.get(&pid).copied().unwrap_or(0.0);
            let avg_stock = avg_stock_map.get(&pid).copied().unwrap_or(0.0);
            let turnover_rate = if avg_stock > 0.0 {
                (total_outbound / avg_stock * 365.0 / days as f64 * 100.0).round() / 100.0
            } else {
                0.0
            };
            results.push(InventoryTurnover {
                product_id: pid,
                turnover_rate,
                avg_stock: Decimal::try_from(avg_stock).unwrap_or(Decimal::ZERO),
                total_outbound: Decimal::try_from(total_outbound).unwrap_or(Decimal::ZERO),
                period_days: days,
            });
        }
        results
    }

    /// 智能推荐 - 基于历史数据生成推荐
    pub async fn generate_recommendations(
        &self,
        recommendation_type: String,
        limit: usize,
    ) -> Result<Vec<SmartRecommendation>, AppError> {
        let mut recommendations = Vec::new();

        match recommendation_type.as_str() {
            "REORDER" => {
                // 基于库存优化的补货推荐
                let suggestions = self.optimize_inventory(None).await?;
                let mut reorder_items: Vec<SmartRecommendation> = suggestions
                    .into_iter()
                    .filter(|s| s.current_stock < s.reorder_point)
                    .map(|s| {
                        let urgency = (s.reorder_point - s.current_stock).to_f64().unwrap_or(0.0);
                        SmartRecommendation {
                            recommendation_type: "REORDER".to_string(),
                            target_id: s.product_id,
                            target_type: "PRODUCT".to_string(),
                            score: urgency,
                            reason: s.reason,
                        }
                    })
                    .collect();

                reorder_items.sort_by(|a, b| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                recommendations = reorder_items.into_iter().take(limit).collect();
            }
            "BUNDLE" => {
                // 基于关联规则的捆绑采购推荐
                // 分析经常一起被销售的产品组合
                recommendations = self.generate_association_recommendations(limit).await?;
            }
            "TREND" => {
                // 基于销售趋势的产品推荐
                recommendations = self.generate_trend_recommendations(limit).await?;
            }
            "PRICE_ADJUST" => {
                // 基于库存水平的价格调整推荐
                recommendations = self.generate_price_recommendations(limit).await?;
            }
            _ => {
                // 默认: 综合推荐
                let mut reorder =
                    Box::pin(self.generate_recommendations("REORDER".to_string(), limit / 2))
                        .await?;
                let mut trend =
                    Box::pin(self.generate_recommendations("TREND".to_string(), limit / 2)).await?;
                recommendations.append(&mut reorder);
                recommendations.append(&mut trend);
            }
        }

        Ok(recommendations)
    }

    /// 基于关联规则的采购推荐
    /// 分析哪些产品经常在同一时期被销售，推荐关联产品
    async fn generate_association_recommendations(
        &self,
        limit: usize,
    ) -> Result<Vec<SmartRecommendation>, AppError> {
        let items = self.query_recent_sales_items(60).await?;
        let stats = Self::compute_co_occurrence_stats(&items);
        let assoc_scores = Self::find_strong_associations(
            &stats.co_occurrence,
            &stats.product_count,
            stats.total_orders,
        );
        let recommendations = Self::build_assoc_recommendations(assoc_scores, limit);
        Ok(recommendations)
    }

    /// 查询近 N 天销售订单明细（只投影 order_id/product_id 两列，共现统计无需整行）
    async fn query_recent_sales_items(&self, days: i64) -> Result<Vec<(i32, i32)>, AppError> {
        let start_date = Utc::now().date_naive() - Duration::days(days);
        SalesOrderItemEntity::find()
            .select_only()
            .column(crate::models::sales_order_item::Column::OrderId)
            .column(crate::models::sales_order_item::Column::ProductId)
            .filter(
                crate::models::sales_order_item::Column::CreatedAt.gte(
                    start_date
                        .and_hms_opt(0, 0, 0)
                        .unwrap_or_default()
                        .and_utc(),
                ),
            )
            .into_tuple::<(i32, i32)>()
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 按订单分组产品并计算共现频率与产品频次
    fn compute_co_occurrence_stats(items: &[(i32, i32)]) -> CoOccurrenceStats {
        let mut order_products: HashMap<i32, Vec<i32>> = HashMap::new();
        for (order_id, product_id) in items {
            order_products
                .entry(*order_id)
                .or_default()
                .push(*product_id);
        }
        let mut co_occurrence: HashMap<(i32, i32), usize> = HashMap::new();
        let mut product_count: HashMap<i32, usize> = HashMap::new();
        for products in order_products.values() {
            let unique: std::collections::HashSet<i32> = products.iter().cloned().collect();
            for &pid in &unique {
                *product_count.entry(pid).or_insert(0) += 1;
            }
            let sorted: Vec<i32> = {
                let mut v: Vec<i32> = unique.into_iter().collect();
                v.sort();
                v
            };
            for i in 0..sorted.len() {
                for j in (i + 1)..sorted.len() {
                    *co_occurrence.entry((sorted[i], sorted[j])).or_insert(0) += 1;
                }
            }
        }
        let total_orders = order_products.len().max(1);
        CoOccurrenceStats {
            co_occurrence,
            product_count,
            total_orders,
        }
    }

    /// 找出强关联规则（support>5%, confidence>30%），返回 (p1,p2,lift,reason)
    fn find_strong_associations(
        co_occurrence: &HashMap<(i32, i32), usize>,
        product_count: &HashMap<i32, usize>,
        total_orders: usize,
    ) -> Vec<(i32, i32, f64, String)> {
        let total = total_orders as f64;
        let mut assoc_scores: Vec<(i32, i32, f64, String)> = Vec::new();
        for ((p1, p2), &count) in co_occurrence {
            let support = count as f64 / total;
            let conf1 = count as f64 / product_count.get(p1).copied().unwrap_or(1).max(1) as f64;
            let _conf2 = count as f64 / product_count.get(p2).copied().unwrap_or(1).max(1) as f64;
            if support > 0.05 && conf1 > 0.3 {
                let lift = support
                    / ((product_count.get(p1).unwrap_or(&0).to_f64().unwrap_or(0.0) / total)
                        * (product_count.get(p2).unwrap_or(&0).to_f64().unwrap_or(0.0) / total));
                assoc_scores.push((
                    *p1,
                    *p2,
                    lift,
                    format!(
                        "产品 {} 与产品 {} 经常一起被购买 (共现率={:.0}%, 提升度={:.2})",
                        p1,
                        p2,
                        conf1 * 100.0,
                        lift
                    ),
                ));
            }
        }
        assoc_scores
    }

    /// 按提升度降序构建关联推荐列表
    fn build_assoc_recommendations(
        mut assoc_scores: Vec<(i32, i32, f64, String)>,
        limit: usize,
    ) -> Vec<SmartRecommendation> {
        assoc_scores.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        assoc_scores
            .into_iter()
            .take(limit)
            .map(|(source, target, score, reason)| SmartRecommendation {
                recommendation_type: "BUNDLE".to_string(),
                target_id: target,
                target_type: "PRODUCT".to_string(),
                score,
                reason: format!("与产品 {} 关联推荐: {}", source, reason),
            })
            .collect()
    }

    /// 查询指定时间区间内的销售明细（start 含, end 不含）
    /// 只投影 product_id/quantity_meters 两列，趋势聚合无需整行 Model
    async fn query_sales_items_between(
        db: &sea_orm::DatabaseConnection,
        start: chrono::DateTime<Utc>,
        end: Option<chrono::DateTime<Utc>>,
    ) -> Result<Vec<(i32, Decimal)>, AppError> {
        let mut query = SalesOrderItemEntity::find()
            .select_only()
            .column(crate::models::sales_order_item::Column::ProductId)
            .column(crate::models::sales_order_item::Column::QuantityMeters)
            .filter(crate::models::sales_order_item::Column::CreatedAt.gte(start));
        if let Some(end) = end {
            query = query.filter(crate::models::sales_order_item::Column::CreatedAt.lt(end));
        }
        Ok(query.into_tuple::<(i32, Decimal)>().all(db).await?)
    }

    /// 按产品聚合同期销售数量（product_id -> 总数量 f64）
    fn aggregate_sales_by_product(items: &[(i32, Decimal)]) -> HashMap<i32, f64> {
        let mut sales: HashMap<i32, f64> = HashMap::new();
        for (product_id, quantity_meters) in items {
            *sales.entry(*product_id).or_insert(0.0) += quantity_meters.to_f64().unwrap_or(0.0);
        }
        sales
    }

    /// 计算各产品销量增长率并按增长率降序排列（返回 (pid, recent, earlier, growth)）
    fn compute_sorted_growth_items(
        recent_sales: &HashMap<i32, f64>,
        earlier_sales: &HashMap<i32, f64>,
    ) -> Vec<(i32, f64, f64, f64)> {
        let mut growth_items: Vec<(i32, f64, f64, f64)> = Vec::new();
        for (pid, &recent) in recent_sales {
            let earlier = earlier_sales.get(pid).copied().unwrap_or(0.0);
            let growth = if earlier > 0.0 {
                (recent - earlier) / earlier
            } else if recent > 0.0 {
                1.0
            } else {
                0.0
            };
            growth_items.push((*pid, recent, earlier, growth));
        }
        growth_items.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));
        growth_items
    }

    /// 按增长率档位格式化趋势推荐理由
    fn format_trend_reason(recent: f64, earlier: f64, growth: f64) -> String {
        if earlier <= 0.0 && recent > 0.0 {
            format!("新品热销: 最近30天销量={:.0}", recent)
        } else if growth > 0.5 {
            format!(
                "销量快速增长: 最近30天={:.0}, 前30天={:.0}, 增长率={:.0}%",
                recent,
                earlier,
                growth * 100.0
            )
        } else if growth > 0.0 {
            format!(
                "销量稳步增长: 最近30天={:.0}, 前30天={:.0}, 增长率={:.0}%",
                recent,
                earlier,
                growth * 100.0
            )
        } else {
            format!(
                "销量下降: 最近30天={:.0}, 前30天={:.0}, 增长率={:.0}%",
                recent,
                earlier,
                growth * 100.0
            )
        }
    }

    /// 基于销售趋势的产品推荐
    async fn generate_trend_recommendations(
        &self,
        limit: usize,
    ) -> Result<Vec<SmartRecommendation>, AppError> {
        let now = Utc::now().date_naive();
        let recent_start_dt = (now - Duration::days(30))
            .and_hms_opt(0, 0, 0)
            .unwrap_or_default()
            .and_utc();
        let earlier_start_dt = (now - Duration::days(60))
            .and_hms_opt(0, 0, 0)
            .unwrap_or_default()
            .and_utc();
        let recent_items = Self::query_sales_items_between(&self.db, recent_start_dt, None).await?;
        let earlier_items =
            Self::query_sales_items_between(&self.db, earlier_start_dt, Some(recent_start_dt))
                .await?;
        let recent_sales = Self::aggregate_sales_by_product(&recent_items);
        let earlier_sales = Self::aggregate_sales_by_product(&earlier_items);
        let growth_items = Self::compute_sorted_growth_items(&recent_sales, &earlier_sales);
        let recommendations: Vec<SmartRecommendation> = growth_items
            .into_iter()
            .take(limit)
            .map(|(pid, recent, earlier, growth)| SmartRecommendation {
                recommendation_type: "TREND".to_string(),
                target_id: pid,
                target_type: "PRODUCT".to_string(),
                score: (growth * 100.0).round() / 100.0,
                reason: Self::format_trend_reason(recent, earlier, growth),
            })
            .collect();
        Ok(recommendations)
    }

    /// 基于库存水平的价格调整推荐（批次 86 v2 复审 P2-13 修复：加 LIMIT 兜底防止全表加载内存爆炸）
    async fn generate_price_recommendations(
        &self,
        limit: usize,
    ) -> Result<Vec<SmartRecommendation>, AppError> {
        let stocks = InventoryStockEntity::find()
            .limit(10_000)
            .all(&*self.db)
            .await?;

        let start_date = Utc::now().date_naive() - Duration::days(30);
        // 出库量聚合下推 SQL：只回 (product_id, 总出库量)，不把 30 天整行流水拉进内存
        let outbound_rows = self
            .db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DatabaseBackend::Postgres,
                r#"
                SELECT product_id,
                       SUM(quantity_meters)::DOUBLE PRECISION AS outbound
                FROM inventory_transactions
                WHERE created_at >= $1::TIMESTAMPTZ
                  AND transaction_type IN ('销售出库', '出库')
                GROUP BY product_id
                "#,
                vec![
                    start_date
                        .and_hms_opt(0, 0, 0)
                        .unwrap_or_default()
                        .and_utc()
                        .into(),
                ],
            ))
            .await?;

        let mut outbound_map: HashMap<i32, f64> = HashMap::new();
        for row in outbound_rows {
            let pid: i32 = row.try_get_by_index(0)?;
            let qty: f64 = row.try_get_by_index(1).unwrap_or(0.0);
            outbound_map.insert(pid, qty);
        }

        let mut recommendations = Vec::new();

        for stock in &stocks {
            let qty = stock.quantity_available.to_f64().unwrap_or(0.0);
            let outbound = outbound_map.get(&stock.product_id).copied().unwrap_or(0.0);

            if qty > 500.0 && outbound < qty * 0.1 {
                recommendations.push(SmartRecommendation {
                    recommendation_type: "PRICE_ADJUST".to_string(),
                    target_id: stock.product_id,
                    target_type: "PRODUCT".to_string(),
                    score: qty / outbound.max(1.0),
                    reason: format!(
                        "库存积压({:.0})且近30天出库量({:.0})低，建议降价促销或捆绑销售",
                        qty, outbound
                    ),
                });
            }
        }

        recommendations.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        recommendations.truncate(limit);

        Ok(recommendations)
    }
}
