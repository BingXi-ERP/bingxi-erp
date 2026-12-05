//! BI 分析 DTO 子模块（bi_analysis_ops/types）
//!
//! 批次 490 D10-3a 拆分：从原 `bi_analysis_service.rs` L24-230 迁移。
//! 包含 8 个对外 response struct（BiResponse + 7 个业务 DTO）+ 13 个 FromQueryResult 中间结构
//! + 1 个内部传递结构（KpiCurrentMetrics）。
//!
//! 金额出参口径（唯一规则，勿逐字段例外）：凡金额字段一律 `String`，值由**聚合查询取回的
//! `Decimal` 源**直接 `to_string()` 产出（见 `sales.rs` / `profit.rs` 的映射点），
//! 绝不经 `f64` 中转再格式化——`f64` 只有 15~17 位有效数字，`0.1+0.2`、`999999999999.99`
//! 一类金额会在二进制往返中被改写，前端严格十进制 schema 会判 `INVALID_RESPONSE`。
//! 非金额派生量（`quantity` 数量、`percentage` 占比、`gross_margin` 毛利率、
//! `yoy_growth`/`mom_growth` 增长率）保持 `f64`：它们是比率/数量而非货币金额，
//! 不参与金额精度契约。

use rust_decimal::Decimal;
use sea_orm::FromQueryResult;
use serde::{Deserialize, Serialize};

// ============================================================================
// 通用响应包装
// ============================================================================

/// 通用响应包装
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BiResponse<T> {
    pub code: i32,
    pub message: String,
    pub data: T,
}

impl<T> BiResponse<T> {
    pub fn success(data: T) -> Self {
        Self {
            code: 0,
            message: "success".to_string(),
            data,
        }
    }
}

// ============================================================================
// 对外 Response DTO
// ============================================================================

/// 时间序列点
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TimeSeriesPoint {
    /// 周期标识（YYYY-MM-DD / YYYY-MM / YYYY-Q1 / YYYY）
    pub period: String,
    /// 销售额（十进制字符串，源自 `sales_orders.total_amount` 的 `Decimal` 聚合）
    pub total_amount: String,
    /// 订单数
    pub order_count: i64,
    /// 销售数量（非金额，保留后端数值语义）
    pub quantity: f64,
    /// 利润 = 销售额 − 成本（十进制字符串，两腿均来自 `Decimal` 聚合）
    pub profit_amount: String,
}

/// 客户排行
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CustomerRank {
    pub customer_id: i64,
    pub customer_name: String,
    /// 累计销售额（十进制字符串）
    pub total_amount: String,
    pub order_count: i64,
    /// 占比百分比（非金额比率，保留 f64）
    pub percentage: f64,
}

/// 产品排行
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProductRank {
    pub product_id: i64,
    pub product_name: String,
    pub product_code: String,
    pub category: String,
    /// 累计销售额（十进制字符串）
    pub total_amount: String,
    /// 销售数量（非金额，保留 f64）
    pub quantity: f64,
    pub order_count: i64,
}

/// 区域统计
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegionStat {
    pub region: String,
    /// 区域销售额（十进制字符串）
    pub total_amount: String,
    pub order_count: i64,
    pub customer_count: i64,
}

/// 品类统计
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CategoryStat {
    pub category: String,
    /// 品类销售额（十进制字符串）
    pub total_amount: String,
    /// 占比百分比（非金额比率，保留 f64）
    pub percentage: f64,
}

/// 利润分析
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfitAnalysis {
    /// 营业收入（十进制字符串）
    pub total_revenue: String,
    /// 成本合计（十进制字符串；无字段权限时整键省略）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_cost: Option<String>,
    /// 利润合计（十进制字符串；无字段权限时整键省略）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_profit: Option<String>,
    /// 毛利率百分比（非金额比率，保留 f64；无字段权限时整键省略）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gross_margin: Option<f64>,
    pub order_count: i64,
    /// 客单价（十进制字符串）
    pub avg_order_value: String,
}

/// KPI 概览
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct KpiSummary {
    /// 总销售额（十进制字符串）
    pub total_sales: String,
    /// 订单数
    pub order_count: i64,
    /// 客户数
    pub customer_count: i64,
    /// 客单价（十进制字符串）
    pub avg_order_value: String,
    /// 同比增长率（与上一年同期）；无可比同期基期时为 None
    pub yoy_growth: Option<f64>,
    /// 环比增长率（与上月）；无可比上月基期时为 None
    pub mom_growth: Option<f64>,
}

// ============================================================================
// FromQueryResult 中间结构（仅 ops 子模块内部使用，不对外 re-export）
// ============================================================================

#[derive(Debug, FromQueryResult)]
pub(crate) struct TimeSeriesRow {
    pub(crate) period: String,
    pub(crate) total_amount: Option<Decimal>,
    pub(crate) order_count: Option<i64>,
    pub(crate) quantity: Option<Decimal>,
    pub(crate) profit_amount: Option<Decimal>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct CustomerRankRow {
    pub(crate) customer_id: i32,
    pub(crate) customer_name: String,
    pub(crate) total_amount: Option<Decimal>,
    pub(crate) order_count: Option<i64>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct ProductRankRow {
    pub(crate) product_id: i32,
    pub(crate) product_name: String,
    pub(crate) product_code: String,
    pub(crate) category: Option<String>,
    pub(crate) total_amount: Option<Decimal>,
    pub(crate) quantity: Option<Decimal>,
    pub(crate) order_count: Option<i64>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct RegionStatRow {
    pub(crate) region: String,
    pub(crate) total_amount: Option<Decimal>,
    pub(crate) order_count: Option<i64>,
    pub(crate) customer_count: Option<i64>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct CategoryStatRow {
    pub(crate) category: String,
    pub(crate) total_amount: Option<Decimal>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct ProfitRow {
    pub(crate) total_revenue: Option<Decimal>,
    pub(crate) total_cost: Option<Decimal>,
    pub(crate) order_count: Option<i64>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct KpiRow {
    pub(crate) total_sales: Option<Decimal>,
    pub(crate) order_count: Option<i64>,
    pub(crate) customer_count: Option<i64>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct CustomerOrderRow {
    pub(crate) order_id: i32,
    pub(crate) amount: Option<Decimal>,
    pub(crate) order_date: Option<chrono::NaiveDate>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct ProductOrderRow {
    pub(crate) order_id: i32,
    pub(crate) quantity: Option<Decimal>,
    pub(crate) amount: Option<Decimal>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct TotalRow {
    pub(crate) total: Option<Decimal>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct YoYRow {
    pub(crate) this_year: Option<Decimal>,
    pub(crate) last_year: Option<Decimal>,
}

#[derive(Debug, FromQueryResult)]
pub(crate) struct MoMRow {
    pub(crate) this_month: Option<Decimal>,
    pub(crate) last_month: Option<Decimal>,
}

/// KPI 当前周期指标（内部传递用）
///
/// 金额两腿保持 `Decimal`：`kpi_summary` 的对外出参是十进制文本，若内部先落 f64 再
/// `to_string()` 就是"浮点转字符串补救"（末位被二进制改写），故内部传递也不许降精度。
pub(crate) struct KpiCurrentMetrics {
    pub(crate) total_sales: Decimal,
    pub(crate) order_count: i64,
    pub(crate) customer_count: i64,
    pub(crate) avg_order_value: Decimal,
}

/// 透视矩阵行（v11 批次 144 P1-3：动态 SQL 透视矩阵）
#[derive(Debug, FromQueryResult)]
pub(crate) struct PivotRow {
    pub(crate) row_key: Option<String>,
    pub(crate) row_label: Option<String>,
    pub(crate) col_key: Option<String>,
    pub(crate) col_label: Option<String>,
    pub(crate) measure_value: Option<Decimal>,
}
