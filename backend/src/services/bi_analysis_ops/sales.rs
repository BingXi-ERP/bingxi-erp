//! 销售聚合分析 Service impl 子模块（bi_analysis_ops/sales）
//!
//! 批次 490 D10-3a 拆分：从原 `bi_analysis_service.rs` L342-706 迁移。
//! 包含 BiAnalysisService 的 6 个公开方法 + 5 个私有 helper：
//! - sales_by_time / sales_by_customer / sales_by_product / sales_by_region
//!   / sales_by_category / sales_trend（6 公开方法）
//! - build_period_expr / map_time_series_rows / query_customer_rank_rows
//!   / query_total_sales / build_customer_ranks（5 私有 helper）
//!
//! 业务规则：
//! - 排除 cancelled（已取消）和 draft（草稿）状态的订单——取值来自权威词表
//!   `crate::models::status::sales::sales_order`（小写），SQL 中一律以绑定参数引用，
//!   禁止再写 `'CANCELLED'`/`'DRAFT'` 大写硬编码字面量（Postgres 大小写敏感，大写比较
//!   恒不命中，会把草稿/已取消单误计入聚合）。
//! - 利润 = 销售额 - 成本，成本 = SUM(sales_order_items.quantity * products.cost_price)
//! - V15 P0-B10：所有查询注入行级数据权限过滤

use rust_decimal::Decimal;
use sea_orm::{DatabaseConnection, FromQueryResult, Statement};

use crate::models::status::sales::sales_order;
use crate::services::bi_analysis_ops::types::{
    CategoryStat, CategoryStatRow, CustomerRank, CustomerRankRow, ProductRank, ProductRankRow,
    RegionStat, RegionStatRow, TimeSeriesPoint, TimeSeriesRow, TotalRow,
};
use crate::services::bi_analysis_service::{
    BiAnalysisService, build_bi_cache_key, dec_or_zero, dec_to_f64, dec_to_money_string,
};
use crate::utils::data_scope::{DataScopeContext, build_data_scope_sql};
use crate::utils::error::AppError;

impl BiAnalysisService {
    /// 按时间聚合销售
    /// 根据 granularity（day/week/month/quarter/year）分组聚合销售额、订单数、数量、利润。；利润 = 销售额 - 成本，成本 = SUM(sales_order_items.quantity * products.cost_price)。
    pub async fn sales_by_time(
        &self,
        start_date: chrono::NaiveDate,
        end_date: chrono::NaiveDate,
        granularity: &str,
    ) -> Result<Vec<TimeSeriesPoint>, AppError> {
        if end_date < start_date {
            return Err(AppError::validation_displayable("结束日期不能早于开始日期"));
        }

        // 缺陷 3.1 修复：先查缓存，命中则直接返回
        let cache_key = build_bi_cache_key(
            &self.data_scope,
            &[
                "sales_by_time",
                &start_date.to_string(),
                &end_date.to_string(),
                granularity,
            ],
        );
        if let Some(cached) = self.try_get_cache::<Vec<TimeSeriesPoint>>(&cache_key) {
            return Ok(cached);
        }

        let period_expr = Self::build_period_expr(granularity);

        // V15 P0-B10：注入数据范围过滤（sales_orders 别名为 s，已有 $1/$2 日期、$3/$4 状态参数）
        let (scope_sql, scope_values) = self.scope_sql("s", 5);

        let sql = format!(
            r#"
            SELECT
                {period} as period,
                SUM(s.total_amount) as total_amount,
                COUNT(*) as order_count,
                COALESCE(SUM((
                    SELECT SUM(si.quantity) FROM sales_order_items si WHERE si.order_id = s.id
                )), 0) as quantity,
                COALESCE(SUM((
                    SELECT SUM(si.quantity * COALESCE(p.cost_price, 0))
                    FROM sales_order_items si
                    LEFT JOIN products p ON p.id = si.product_id
                    WHERE si.order_id = s.id
                )), 0) as profit_amount
            FROM sales_orders s
            WHERE s.order_date >= $1 AND s.order_date <= $2
              AND s.status NOT IN ($3, $4)
              {scope_sql}
            GROUP BY period
            ORDER BY period ASC
            "#,
            period = period_expr,
            scope_sql = scope_sql,
        );

        let mut values = vec![
            start_date.into(),
            end_date.into(),
            sales_order::CANCELLED.into(),
            sales_order::DRAFT.into(),
        ];
        values.extend(scope_values);
        let stmt = Statement::from_sql_and_values(sea_orm::DatabaseBackend::Postgres, sql, values);

        let rows = TimeSeriesRow::find_by_statement(stmt)
            .all(&*self.db)
            .await?;

        let result = Self::map_time_series_rows(rows);
        // 缺陷 3.1 修复：写入缓存供后续相同查询命中
        self.set_cache(&cache_key, &result);
        Ok(result)
    }

    /// 根据 granularity 返回 Postgres to_char 分组表达式
    fn build_period_expr(granularity: &str) -> &'static str {
        match granularity {
            "day" => "to_char(order_date, 'YYYY-MM-DD')",
            "week" => "to_char(order_date, 'IYYY-IW')",
            "month" => "to_char(order_date, 'YYYY-MM')",
            "quarter" => "to_char(order_date, 'YYYY-Q')",
            "year" => "to_char(order_date, 'YYYY')",
            _ => "to_char(order_date, 'YYYY-MM')",
        }
    }

    /// 将查询行映射为 TimeSeriesPoint（profit_amount = 收入 - 成本）
    ///
    /// 金额两腿（收入、成本）都取自 `Decimal` 聚合列，差值也在 `Decimal` 域内算完再转文本；
    /// 只有数量 `quantity` 走 f64（非金额语义）。
    fn map_time_series_rows(rows: Vec<TimeSeriesRow>) -> Vec<TimeSeriesPoint> {
        rows.into_iter()
            .map(|r| {
                let revenue = dec_or_zero(r.total_amount);
                // SQL 列名沿用历史叫法 profit_amount，实际聚合的是成本
                // （SUM(si.quantity * p.cost_price)），见本文件方法体注释。
                let cost = dec_or_zero(r.profit_amount);
                TimeSeriesPoint {
                    period: r.period,
                    total_amount: dec_to_money_string(r.total_amount),
                    order_count: r.order_count.unwrap_or(0),
                    quantity: dec_to_f64(r.quantity),
                    profit_amount: (revenue - cost).to_string(),
                }
            })
            .collect()
    }

    /// 按客户聚合销售（返回销售额 TOP N 客户排行，percentage = 客户销售额 / 全部销售额 * 100。）
    pub async fn sales_by_customer(&self, limit: i64) -> Result<Vec<CustomerRank>, AppError> {
        let limit = limit.clamp(1, 100);

        // 缺陷 3.1 修复：先查缓存，命中则直接返回
        let cache_key =
            build_bi_cache_key(&self.data_scope, &["sales_by_customer", &limit.to_string()]);
        if let Some(cached) = self.try_get_cache::<Vec<CustomerRank>>(&cache_key) {
            return Ok(cached);
        }

        let rows = Self::query_customer_rank_rows(&self.db, &self.data_scope, limit).await?;
        let total_sales = Self::query_total_sales(&self.db, &self.data_scope).await?;
        let result = Self::build_customer_ranks(rows, total_sales);

        // 缺陷 3.1 修复：写入缓存供后续相同查询命中
        self.set_cache(&cache_key, &result);
        Ok(result)
    }

    /// 查询客户销售排行原始行（应用数据范围过滤）
    async fn query_customer_rank_rows(
        db: &DatabaseConnection,
        scope_ctx: &DataScopeContext,
        limit: i64,
    ) -> Result<Vec<CustomerRankRow>, AppError> {
        // V15 P0-B10：注入数据范围过滤（LEFT JOIN sales_orders s，过滤条件加在 WHERE）
        // 注：将过滤加到 WHERE 会把 LEFT JOIN 变为 INNER JOIN 效果，
        //     即只返回有符合数据范围订单的客户（业务期望：员工只看到自己客户的排行）
        // 参数顺序：$1=limit、$2=cancelled、$3=draft、$4 起=数据范围
        let (scope_sql, scope_values) = build_data_scope_sql(scope_ctx, "s", 4);
        let sql = format!(
            r#"
            SELECT
                c.id as customer_id,
                c.customer_name,
                COALESCE(SUM(s.total_amount), 0) as total_amount,
                COUNT(s.id) as order_count
            FROM customers c
            LEFT JOIN sales_orders s ON s.customer_id = c.id
                AND s.status NOT IN ($2, $3)
            WHERE 1=1 {scope_sql}
            GROUP BY c.id, c.customer_name
            ORDER BY total_amount DESC
            LIMIT $1
            "#,
            scope_sql = scope_sql,
        );
        let mut values = vec![
            limit.into(),
            sales_order::CANCELLED.into(),
            sales_order::DRAFT.into(),
        ];
        values.extend(scope_values);
        let stmt = Statement::from_sql_and_values(sea_orm::DatabaseBackend::Postgres, sql, values);
        Ok(CustomerRankRow::find_by_statement(stmt).all(db).await?)
    }

    /// 查询全部销售额（应用数据范围过滤，用于 percentage 计算）
    ///
    /// 返回 `Decimal` 而非 f64：`percentage` 是比率可以容忍浮点误差，但同一行的
    /// `total_amount` 出参必须是原始十进制，二者不得共用一条 f64 通道。
    async fn query_total_sales(
        db: &DatabaseConnection,
        scope_ctx: &DataScopeContext,
    ) -> Result<Decimal, AppError> {
        // 参数顺序：$1=cancelled、$2=draft、$3 起=数据范围
        let (total_scope_sql, total_scope_values) =
            build_data_scope_sql(scope_ctx, "sales_orders", 3);
        let total_sql = format!(
            r#"SELECT COALESCE(SUM(total_amount), 0) as total FROM sales_orders
               WHERE status NOT IN ($1, $2) {scope_sql}"#,
            scope_sql = total_scope_sql,
        );
        let mut total_values: Vec<sea_orm::Value> =
            vec![sales_order::CANCELLED.into(), sales_order::DRAFT.into()];
        total_values.extend(total_scope_values);
        let total_stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            total_sql,
            total_values,
        );
        let total_row: Option<TotalRow> = TotalRow::find_by_statement(total_stmt).one(db).await?;
        Ok(total_row
            .map(|r| dec_or_zero(r.total))
            .unwrap_or(Decimal::ZERO))
    }

    /// 将原始行转换为客户排行结果（计算 percentage）
    ///
    /// `total_amount` 出参直接取行上的 `Decimal` 文本；`percentage` 是比率，走 f64 计算。
    fn build_customer_ranks(rows: Vec<CustomerRankRow>, total_sales: Decimal) -> Vec<CustomerRank> {
        let total_f64 = total_sales.to_string().parse::<f64>().unwrap_or(0.0);
        rows.into_iter()
            .map(|r| {
                let amount = dec_or_zero(r.total_amount);
                let amount_f64 = amount.to_string().parse::<f64>().unwrap_or(0.0);
                let percentage = if total_f64 > 0.0 {
                    amount_f64 / total_f64 * 100.0
                } else {
                    0.0
                };
                CustomerRank {
                    customer_id: r.customer_id as i64,
                    customer_name: r.customer_name,
                    total_amount: amount.to_string(),
                    order_count: r.order_count.unwrap_or(0),
                    percentage,
                }
            })
            .collect()
    }

    /// 按产品聚合销售（返回销售额 TOP N 产品排行，关联 product_categories 获取品类名。）
    pub async fn sales_by_product(&self, limit: i64) -> Result<Vec<ProductRank>, AppError> {
        let limit = limit.clamp(1, 100);

        // 缺陷 3.1 修复：先查缓存，命中则直接返回
        let cache_key =
            build_bi_cache_key(&self.data_scope, &["sales_by_product", &limit.to_string()]);
        if let Some(cached) = self.try_get_cache::<Vec<ProductRank>>(&cache_key) {
            return Ok(cached);
        }

        // V15 P0-B10：注入数据范围过滤（LEFT JOIN sales_orders s）
        // 参数顺序：$1=limit、$2=cancelled、$3=draft、$4 起=数据范围
        let (scope_sql, scope_values) = self.scope_sql("s", 4);

        let sql = format!(
            r#"
            SELECT
                p.id as product_id,
                p.name as product_name,
                p.code as product_code,
                COALESCE(pc.name, '未分类') as category,
                COALESCE(SUM(si.total_amount), 0) as total_amount,
                COALESCE(SUM(si.quantity), 0) as quantity,
                COUNT(DISTINCT si.order_id) as order_count
            FROM products p
            LEFT JOIN product_categories pc ON pc.id = p.category_id
            LEFT JOIN sales_order_items si ON si.product_id = p.id
            LEFT JOIN sales_orders s ON s.id = si.order_id
                AND s.status NOT IN ($2, $3)
            WHERE 1=1 {scope_sql}
            GROUP BY p.id, p.name, p.code, category
            ORDER BY total_amount DESC
            LIMIT $1
            "#,
            scope_sql = scope_sql,
        );

        let mut values = vec![
            limit.into(),
            sales_order::CANCELLED.into(),
            sales_order::DRAFT.into(),
        ];
        values.extend(scope_values);
        let stmt = Statement::from_sql_and_values(sea_orm::DatabaseBackend::Postgres, sql, values);

        let rows = ProductRankRow::find_by_statement(stmt)
            .all(&*self.db)
            .await?;

        let results = rows
            .into_iter()
            .map(|r| ProductRank {
                product_id: r.product_id as i64,
                product_name: r.product_name,
                product_code: r.product_code,
                category: r.category.unwrap_or("未分类".to_string()),
                total_amount: dec_to_money_string(r.total_amount),
                quantity: dec_to_f64(r.quantity),
                order_count: r.order_count.unwrap_or(0),
            })
            .collect();

        // 缺陷 3.1 修复：写入缓存供后续相同查询命中
        self.set_cache(&cache_key, &results);
        Ok(results)
    }

    /// 按区域聚合销售（按客户所在省份聚合销售额、订单数、客户数。）
    pub async fn sales_by_region(&self) -> Result<Vec<RegionStat>, AppError> {
        // 缺陷 3.1 修复：先查缓存，命中则直接返回
        let cache_key = build_bi_cache_key(&self.data_scope, &["sales_by_region"]);
        if let Some(cached) = self.try_get_cache::<Vec<RegionStat>>(&cache_key) {
            return Ok(cached);
        }

        // V15 P0-B10：注入数据范围过滤（sales_orders 别名为 s）
        // 参数顺序：$1=cancelled、$2=draft、$3 起=数据范围
        let (scope_sql, scope_values) = self.scope_sql("s", 3);

        let sql = format!(
            r#"
            SELECT
                COALESCE(c.province, '未知') as region,
                COALESCE(SUM(s.total_amount), 0) as total_amount,
                COUNT(s.id) as order_count,
                COUNT(DISTINCT c.id) as customer_count
            FROM sales_orders s
            LEFT JOIN customers c ON c.id = s.customer_id
            WHERE s.status NOT IN ($1, $2)
            {scope_sql}
            GROUP BY region
            ORDER BY total_amount DESC
            "#,
            scope_sql = scope_sql,
        );

        let mut values: Vec<sea_orm::Value> =
            vec![sales_order::CANCELLED.into(), sales_order::DRAFT.into()];
        values.extend(scope_values);
        let stmt = Statement::from_sql_and_values(sea_orm::DatabaseBackend::Postgres, sql, values);

        let rows = RegionStatRow::find_by_statement(stmt)
            .all(&*self.db)
            .await?;

        let results = rows
            .into_iter()
            .map(|r| RegionStat {
                region: r.region,
                total_amount: dec_to_money_string(r.total_amount),
                order_count: r.order_count.unwrap_or(0),
                customer_count: r.customer_count.unwrap_or(0),
            })
            .collect();

        // 缺陷 3.1 修复：写入缓存供后续相同查询命中
        self.set_cache(&cache_key, &results);
        Ok(results)
    }

    /// 按品类聚合销售（按 product_categories.name 聚合销售额，percentage = 品类销售额 / 全部销售额 * 100。）
    pub async fn sales_by_category(&self) -> Result<Vec<CategoryStat>, AppError> {
        // 缺陷 3.1 修复：先查缓存，命中则直接返回
        let cache_key = build_bi_cache_key(&self.data_scope, &["sales_by_category"]);
        if let Some(cached) = self.try_get_cache::<Vec<CategoryStat>>(&cache_key) {
            return Ok(cached);
        }

        // V15 P0-B10：注入数据范围过滤（sales_orders 别名为 s）
        // 参数顺序：$1=cancelled、$2=draft、$3 起=数据范围
        let (scope_sql, scope_values) = self.scope_sql("s", 3);

        let sql = format!(
            r#"
            SELECT
                COALESCE(pc.name, '未分类') as category,
                COALESCE(SUM(si.total_amount), 0) as total_amount
            FROM sales_order_items si
            INNER JOIN sales_orders s ON s.id = si.order_id
                AND s.status NOT IN ($1, $2)
            LEFT JOIN products p ON p.id = si.product_id
            LEFT JOIN product_categories pc ON pc.id = p.category_id
            WHERE 1=1 {scope_sql}
            GROUP BY category
            ORDER BY total_amount DESC
            "#,
            scope_sql = scope_sql,
        );

        let mut values: Vec<sea_orm::Value> =
            vec![sales_order::CANCELLED.into(), sales_order::DRAFT.into()];
        values.extend(scope_values);
        let stmt = Statement::from_sql_and_values(sea_orm::DatabaseBackend::Postgres, sql, values);

        let rows = CategoryStatRow::find_by_statement(stmt)
            .all(&*self.db)
            .await?;

        // 占比分母同样是金额：在 Decimal 域内累加，避免 f64 中转改写各品类金额
        let total: Decimal = rows.iter().map(|r| dec_or_zero(r.total_amount)).sum();
        let total_f64 = total.to_string().parse::<f64>().unwrap_or(0.0);

        let results = rows
            .into_iter()
            .map(|r| {
                let amount = dec_or_zero(r.total_amount);
                let amount_f64 = amount.to_string().parse::<f64>().unwrap_or(0.0);
                let percentage = if total_f64 > 0.0 {
                    amount_f64 / total_f64 * 100.0
                } else {
                    0.0
                };
                CategoryStat {
                    category: r.category,
                    total_amount: amount.to_string(),
                    percentage,
                }
            })
            .collect();

        // 缺陷 3.1 修复：写入缓存供后续相同查询命中
        self.set_cache(&cache_key, &results);
        Ok(results)
    }

    /// 销售趋势（时间序列）（返回最近 N 天的按日聚合销售数据。）
    pub async fn sales_trend(&self, days: i32) -> Result<Vec<TimeSeriesPoint>, AppError> {
        let days = days.clamp(1, 365);
        let end = chrono::Local::now().date_naive();
        let start = end - chrono::Duration::days(days as i64);
        self.sales_by_time(start, end, "day").await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 行映射锁：金额两腿在 Decimal 域内出十进制文本并逐字符保留刻度，
    /// 利润差（收入 − 成本）在 Decimal 上算完再转文本——
    /// 任何 `dec_to_f64` 中转都会让 1000.50 − 600.25 的末位被二进制改写，本用例判红。
    #[test]
    fn time_series_money_legs_stay_on_decimal_text() {
        let points = BiAnalysisService::map_time_series_rows(vec![TimeSeriesRow {
            period: "2026-01".to_string(),
            total_amount: Some(Decimal::new(100050, 2)),
            order_count: Some(2),
            quantity: Some(Decimal::new(5000, 2)),
            profit_amount: Some(Decimal::new(60025, 2)),
        }]);
        assert_eq!(points[0].total_amount, "1000.50");
        assert_eq!(
            points[0].profit_amount, "400.25",
            "利润必须等于收入 − 成本在 Decimal 域内的精确差"
        );
        // 数量是非金额量：保持 f64 语义（序列化为 JSON number）
        assert_eq!(points[0].quantity, 50.0);
    }

    /// 序列化形状锁：金额键必须出 JSON 字符串、数量/计数出 number——
    /// 与前端严格十进制 schema（moneySchema 只收十进制文本）逐键同源。
    #[test]
    fn time_series_point_serializes_money_as_text() {
        let points = BiAnalysisService::map_time_series_rows(vec![TimeSeriesRow {
            period: "2026-02".to_string(),
            total_amount: Some(Decimal::new(75, 2)),
            order_count: Some(1),
            quantity: Some(Decimal::new(5, 2)),
            profit_amount: Some(Decimal::new(25, 2)),
        }]);
        let value = serde_json::to_value(&points[0]).expect("TimeSeriesPoint 必须可序列化");
        assert!(value["total_amount"].is_string(), "实际: {value}");
        assert!(value["profit_amount"].is_string(), "实际: {value}");
        assert_eq!(value["total_amount"], "0.75");
        assert!(value["quantity"].is_number(), "实际: {value}");
        assert!(value["order_count"].is_i64(), "实际: {value}");
    }
}
