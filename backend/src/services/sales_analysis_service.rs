// 保留旧路径 re-export，避免外部引用断裂
pub use crate::models::dto::sales_analysis_dto::*;
use crate::models::sales_analysis;
// 概览统计现算成交源：sales_orders 实体与订单状态权威词表（小写，禁字面量）
use crate::models::sales_order;
// 硬编码 "active" 替换为 master_data 常量
use crate::models::status::master_data;
use crate::services::bi_analysis_service::{
    BiAnalysisService, CustomerRank, ProductRank, TimeSeriesPoint,
};
use crate::utils::cache::AppCache;
use crate::utils::data_scope::{DataScopeContext, apply_department_scope};
use crate::utils::error::AppError;
use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, ExprTrait, Order,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set, sea_query::Expr,
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{info, warn};

/// 趋势分桶粒度词表。与聚合实现点 `bi_analysis_ops/sales.rs::build_period_expr`
/// 的 match 分支同源，仅作入参合法性判定，不在此重写第二套分桶口径。
const TREND_GRANULARITIES: [&str; 5] = ["day", "week", "month", "quarter", "year"];

/// 趋势缺省粒度：键缺失与非法值回落共用同一取值（与同聚合实现点的兜底分支同词）
const TREND_DEFAULT_GRANULARITY: &str = "month";

/// 销售趋势查询入参（键名与 handler `TrendQuery` 一致；空串形态已由边界中间件剔除）
#[derive(Debug, Clone, Default)]
pub struct SalesTrendQueryParams {
    /// 分桶粒度：`day`/`week`/`month`/`quarter`/`year`；缺省 `month`，
    /// 非法值回落 `month` 并 `tracing::warn` 留痕（不 400、不静默）
    pub granularity: Option<String>,
    /// 起始日期 `YYYY-MM-DD`；与 `end_date` 成对，缺省两者时按粒度回看 12 桶
    pub start_date: Option<String>,
    /// 结束日期 `YYYY-MM-DD`；`end_date < start_date` → 400 `VALIDATION_ERROR`
    pub end_date: Option<String>,
    /// 桶键等值过滤（如月粒度 `2026-08`）；缺省不过滤（已提交的 Option 语义）
    pub period: Option<String>,
}

/// 销售趋势出参行 —— 按粒度分桶的时间序列（`data` 恒为数组，无销量窗口为 `[]`）。
///
/// 金额类键 `amount`/`profit` 直接沿用复用点产出的十进制文本（本仓 Decimal=字符串口径，
/// 对齐同域 targets DTO）：文本由 `sales_orders.total_amount`（DECIMAL(14,2)）的 `Decimal`
/// 聚合直接 `to_string()` 得到，**不在此处二次格式化、不经 `f64` 中转**——金额一旦先落
/// `f64`（`dec_to_f64`/`utils::decimal::from_f64`），再渲染就是"浮点转字符串补救"，
/// 末位被二进制改写（判据与示例见 `bi_analysis_ops/types.rs` 的金额口径注释）。
/// `quantity` 是数量（非金额），仍按两位小数渲染，对齐契约示例 `"5.00"`。
/// Model 列 `total_amount` → 出参键 `amount` 的改名**只发生在**
/// `SalesAnalysisService::to_trend_point` 这一处，全仓禁止第二个映射点。
#[derive(Debug, Clone, Serialize)]
pub struct SalesTrendPoint {
    /// 桶键（day: `YYYY-MM-DD`、week: `IYYY-IW`、month: `YYYY-MM`、
    /// quarter: 与 BI 聚合实现点当前产出形态一致、year: `YYYY`）
    pub period: String,
    /// 该桶销售额（`sales_orders.total_amount` 求和，十进制文本原样透传）
    pub amount: String,
    /// 该桶订单数
    pub order_count: i64,
    /// 该桶销售数量（明细行数量求和，两位小数文本）
    pub quantity: String,
    /// 该桶利润（销售额 − 成本，十进制文本原样透传；成本口径见聚合实现点业务规则注释）
    pub profit: String,
}

/// 数量类出参的字符串形态：固定两位小数。
///
/// 只服务 `quantity`（数量不是货币金额，不参与金额精度契约）：复用点把数量聚合值
/// 以 `f64` 出参，此处按两位小数渲染成文本，不输出 JSON number。
fn format_trend_quantity(v: f64) -> String {
    format!("{v:.2}")
}

/// 金额文本 → `Decimal`：文本由复用点 `dec_to_money_string` 产出，恒为合法十进制字面量。
///
/// 解析失败只可能来自上游金额口径被改动（不再走 `Decimal` 文本），故 `warn!` 留痕后
/// 返回 `None`，由调用方按"该值不可用"处置（比率出 `null`），绝不 `0` 兜底冒充真实成交。
fn parse_trend_money(raw: &str) -> Option<Decimal> {
    match raw.parse::<Decimal>() {
        Ok(value) => Some(value),
        Err(error) => {
            warn!(
                raw = %raw,
                error = %error,
                "销售分析收到的金额文本不是合法十进制（复用点金额口径被改动？），该值按不可用处理"
            );
            None
        }
    }
}

/// 粒度入参归一：合法值原样透传；非法值回落缺省月桶并 `warn` 留痕。
/// 处置口径与同聚合实现点对未知粒度的兜底一致（回落而非 400），但绝不静默。
fn normalize_trend_granularity(raw: Option<&str>) -> String {
    match raw {
        Some(g) if TREND_GRANULARITIES.contains(&g) => g.to_string(),
        Some(g) => {
            warn!(
                granularity = %g,
                fallback = %TREND_DEFAULT_GRANULARITY,
                "销售趋势收到非法粒度，已回落缺省月桶：合法词表 {:?}，\
                 分桶表达式唯一实现见 bi_analysis_ops/sales.rs::build_period_expr",
                TREND_GRANULARITIES
            );
            TREND_DEFAULT_GRANULARITY.to_string()
        }
        None => TREND_DEFAULT_GRANULARITY.to_string(),
    }
}

/// 缺省窗口起点：按粒度回看 12 个桶，并对齐到首桶起点（保证最老一桶键完整）。
/// 仅服务缺省路径；显式窗口不做对齐，尊重调用方提交值。
fn trend_default_start(end: NaiveDate, granularity: &str) -> NaiveDate {
    let first_of_month = end.with_day(1).expect("day=1 对任意有效日期恒合法");
    match granularity {
        "day" => end - chrono::Duration::days(11),
        // 12 个 ISO 周桶：窗口长 12*7-1 天
        "week" => end - chrono::Duration::days(83),
        "month" => first_of_month
            .checked_sub_months(chrono::Months::new(11))
            .expect("当前日期回拨 11 个月必在 NaiveDate 有效范围内"),
        "quarter" => {
            // 对齐到当季首月（月序号 (m-1)/3*3+1），再回拨 11 个季度 = 33 个月
            let quarter_first_month =
                NaiveDate::from_ymd_opt(end.year(), (end.month() - 1) / 3 * 3 + 1, 1)
                    .expect("合法年内的季度首月恒存在");
            quarter_first_month
                .checked_sub_months(chrono::Months::new(33))
                .expect("当前日期回拨 33 个月必在 NaiveDate 有效范围内")
        }
        "year" => NaiveDate::from_ymd_opt(end.year() - 11, 1, 1)
            .expect("当前年份回拨 11 年必在 NaiveDate 有效范围内"),
        _ => first_of_month
            .checked_sub_months(chrono::Months::new(11))
            .expect("当前日期回拨 11 个月必在 NaiveDate 有效范围内"),
    }
}

/// 解析窗口参数为 (start, end)。
/// - 两者都缺 ⇒ 按粒度回看 12 桶；只给一半 ⇒ 400 `VALIDATION_ERROR`（成对契约）；
/// - 形态非 `YYYY-MM-DD` ⇒ 400 `VALIDATION_ERROR`（文案只描述用户自己提交的字段）；
/// - `end < start` 不在此处判——唯一判点在复用点 `sales_by_time`（400 + 同机器码），
///   避免两处门各自演化。
fn resolve_trend_window(
    start: Option<&str>,
    end: Option<&str>,
    granularity: &str,
) -> Result<(NaiveDate, NaiveDate), AppError> {
    match (start, end) {
        (None, None) => {
            let end_date = chrono::Local::now().date_naive();
            Ok((trend_default_start(end_date, granularity), end_date))
        }
        (Some(_), None) | (None, Some(_)) => Err(AppError::validation_displayable(
            "start_date 与 end_date 必须成对提供（格式 YYYY-MM-DD）",
        )),
        (Some(s), Some(e)) => Ok((
            parse_trend_date("start_date", s)?,
            parse_trend_date("end_date", e)?,
        )),
    }
}

/// 单个日期字段的形态解析：非法即 400 `VALIDATION_ERROR`，文案携带用户提交的原值。
fn parse_trend_date(field: &str, raw: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| {
        AppError::validation_displayable(format!("{field} 必须为 YYYY-MM-DD 格式，实际收到：{raw}"))
    })
}

/// 目标周期键 → (窗口起点, 窗口终点, 分桶粒度)。
/// 形态与聚合实现点 `bi_analysis_ops/sales.rs::build_period_expr` 的桶键逐字对齐：
/// `YYYY`（年）/ `YYYY-MM`（月）/ `YYYY-MM-DD`（日）/ `YYYY-Q`（季，Q 为 1 到 4 单数字，
/// 即 `to_char(order_date, 'YYYY-Q')` 的产出形态）。
/// 七字符形态 `YYYY-MM` 与 ISO 周键 `IYYY-IW` 天然同形，按"目标周期为月或更粗口径"
/// 的业务语义一律解析为月，不识别周。
/// 返回 None 表示该周期键无法对齐任何桶口径（调用方出参必须渲染 null，不得回落 0 兜底）。
/// 调用方：本文件 `SalesAnalysisService::fetch_actual_amounts`（唯一消费点）。
fn parse_target_period(period: &str) -> Option<(NaiveDate, NaiveDate, &'static str)> {
    let p = period.trim();
    match p.len() {
        4 => {
            let year: i32 = p.parse().ok()?;
            Some((
                NaiveDate::from_ymd_opt(year, 1, 1)?,
                NaiveDate::from_ymd_opt(year, 12, 31)?,
                "year",
            ))
        }
        6 => {
            let year: i32 = p.get(..4)?.parse().ok()?;
            if p.as_bytes().get(4) != Some(&b'-') {
                return None;
            }
            let q: u32 = p.get(5..)?.parse().ok()?;
            if !(1..=4).contains(&q) {
                return None;
            }
            let start = NaiveDate::from_ymd_opt(year, (q - 1) * 3 + 1, 1)?;
            let end = start.checked_add_months(chrono::Months::new(3))? - chrono::Duration::days(1);
            Some((start, end, "quarter"))
        }
        7 => {
            let first = NaiveDate::parse_from_str(&format!("{p}-01"), "%Y-%m-%d").ok()?;
            Some((
                first,
                first.checked_add_months(chrono::Months::new(1))? - chrono::Duration::days(1),
                "month",
            ))
        }
        10 => {
            let day = NaiveDate::parse_from_str(p, "%Y-%m-%d").ok()?;
            Some((day, day, "day"))
        }
        _ => None,
    }
}

pub struct SalesAnalysisService {
    db: Arc<DatabaseConnection>,
}

impl SalesAnalysisService {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    pub async fn get_statistics_list(
        &self,
        params: SalesStatisticQueryParams,
    ) -> Result<(Vec<sales_analysis::Model>, u64), AppError> {
        let mut query = sales_analysis::Entity::find();

        if let Some(statistic_type) = &params.statistic_type {
            query = query.filter(sales_analysis::Column::StatisticType.eq(statistic_type));
        }

        if let Some(period) = &params.period {
            query = query.filter(sales_analysis::Column::Period.eq(period));
        }

        let total = query.clone().count(&*self.db).await?;

        let statistics = query
            .order_by(sales_analysis::Column::Id, Order::Desc)
            //  P2-A 修复（v5 复审）：page clamp 防 DoS
            .offset((params.page.clamp(1, 1000).saturating_sub(1) * params.page_size) as u64)
            .limit(params.page_size as u64)
            .all(&*self.db)
            .await?;

        Ok((statistics, total))
    }

    /// 趋势查询 —— 现算 `sales_orders`、按粒度分桶的时间序列。
    ///
    /// 数据源换到 `sales_orders` 的决定性事实：`sales_statistics` 对本表实际销售**零写入方**
    /// （全仓 `sales_analysis::ActiveModel` 仅 `create_target` / `update_target` 两处，均写
    /// `statistic_type="target"`），继续读该表无论怎么过滤都结构性恒空；真实成交只由订单模块
    /// 落在 `sales_orders`。聚合本体**复用** `BiAnalysisService::sales_by_time`
    /// （自带数据范围注入、状态排除门与 5min TTL 缓存），本方法不重写第二套聚合 SQL。
    ///
    /// 处置口径：
    /// - `granularity` 非法 → 回落 `month` 并 `tracing::warn` 留痕（不 400、不静默）；
    /// - `start_date`/`end_date` 必须成对且为 `YYYY-MM-DD`，否则 400 `VALIDATION_ERROR`；
    ///   两者缺省时按粒度回看 12 桶；`end_date < start_date` 由复用点判 400 `VALIDATION_ERROR`；
    /// - `period` = 桶键等值过滤（缺省不过滤，沿用已提交的 `Option` 语义，不退回必填）；
    /// - 排序：复用点已 `ORDER BY period ASC`（桶键定宽前缀，字符串升序＝时间升序）；
    /// - 桶策略 sparse：无成交的桶不补零，窗口内真无销售 ⇒ 空数组（200，不是错误）。
    pub async fn get_trends(
        &self,
        params: SalesTrendQueryParams,
        scope: DataScopeContext,
        cache: Arc<AppCache>,
    ) -> Result<Vec<SalesTrendPoint>, AppError> {
        let granularity = normalize_trend_granularity(params.granularity.as_deref());
        let (start, end) = resolve_trend_window(
            params.start_date.as_deref(),
            params.end_date.as_deref(),
            &granularity,
        )?;
        info!(
            "查询销售趋势（现算 sales_orders 分桶），粒度：{granularity}，窗口：{start}..={end}，桶键过滤：{:?}",
            params.period
        );

        let bi = BiAnalysisService::new_with_cache(self.db.clone(), scope, cache);
        let points = bi.sales_by_time(start, end, &granularity).await?;

        let mut trends: Vec<SalesTrendPoint> =
            points.into_iter().map(Self::to_trend_point).collect();
        if let Some(p) = &params.period {
            trends.retain(|t| &t.period == p);
        }
        Ok(trends)
    }

    /// 唯一映射点：BI 聚合行 `TimeSeriesPoint` → 销售分析出参行 `SalesTrendPoint`。
    /// `total_amount→amount`、`profit_amount→profit` 的键名改名**只允许存在于本函数**，
    /// 全仓出现第二处改名（无论后端 DTO 还是前端适配层）即视为映射点失守。
    /// 金额两键原样透传复用点的十进制文本（不经 `f64` 中转、不二次格式化）；
    /// 只有 `quantity`（数量）按两位小数渲染成文本。
    fn to_trend_point(p: TimeSeriesPoint) -> SalesTrendPoint {
        SalesTrendPoint {
            period: p.period,
            amount: p.total_amount,
            order_count: p.order_count,
            quantity: format_trend_quantity(p.quantity),
            profit: p.profit_amount,
        }
    }

    pub async fn get_rankings(
        &self,
        period: Option<&str>,
        limit: i64,
    ) -> Result<Vec<sales_analysis::Model>, AppError> {
        info!("查询销售排名，周期：{:?}", period);

        let mut query = sales_analysis::Entity::find();

        if let Some(p) = period {
            query = query.filter(sales_analysis::Column::Period.eq(p));
        }

        let rankings = query
            .order_by(sales_analysis::Column::Id, Order::Desc)
            .limit(limit as u64)
            .all(&*self.db)
            .await?;

        Ok(rankings)
    }

    /// 目标"实际成交额"的唯一取数腿：按周期键分组复用 `BiAnalysisService::sales_by_time`
    /// 现算 `sales_orders`（不新写 SQL、不开新查询端点，聚合本体与趋势腿同源）。
    ///
    /// 入参：周期键列表 + 数据范围 + 缓存（透传给复用点，范围门与 5min TTL 由复用点自带）。
    /// 传给谁：`get_targets` 与 `update_target`，产出喂给唯一映射点 `to_target_dto`。
    /// 返回什么：HashMap（周期键 → 该键桶内成交额）。语义三分：
    /// 键存在且值为 0 ＝ 窗口内真无成交（"零完成"）；键不存在 ＝ 周期形态无法对齐任何桶
    /// 口径（"实际额无法判定"，调用方出参渲染 null，禁止 0 兜底掩盖）；
    /// 稀疏桶缺失由 `sales_by_time` 语义决定，插 0 前已确认窗口覆盖该键。
    /// 金额线格式：复用点出参已是十进制文本（`dec_to_money_string`，源自聚合 `Decimal`），
    /// 此处直接 `parse::<Decimal>()` 回到 `Decimal` 域，后续完成率/差额全在 `Decimal` 上算，
    /// **不经 `f64` 中转**（`utils::decimal::from_f64` 会按最宽刻度舍二进制尾数，
    /// 对已经是十进制文本的金额是多余的二次改写）。
    async fn fetch_actual_amounts(
        &self,
        periods: &[String],
        scope: DataScopeContext,
        cache: Arc<AppCache>,
    ) -> Result<HashMap<String, Decimal>, AppError> {
        let mut groups: HashMap<&'static str, (NaiveDate, NaiveDate, Vec<&String>)> =
            HashMap::new();
        for p in periods {
            if let Some((start, end, granularity)) = parse_target_period(p) {
                let entry = groups
                    .entry(granularity)
                    .or_insert((start, end, Vec::new()));
                if start < entry.0 {
                    entry.0 = start;
                }
                if end > entry.1 {
                    entry.1 = end;
                }
                entry.2.push(p);
            }
        }

        let bi = BiAnalysisService::new_with_cache(self.db.clone(), scope, cache);
        let mut result = HashMap::new();
        for (granularity, (start, end, keys)) in groups {
            let points = bi.sales_by_time(start, end, granularity).await?;
            let bucket_amounts: HashMap<&str, &str> = points
                .iter()
                .map(|pt| (pt.period.as_str(), pt.total_amount.as_str()))
                .collect();
            for key in keys {
                match bucket_amounts.get(key.as_str()) {
                    Some(raw) => match parse_trend_money(raw) {
                        Some(amount) => {
                            result.insert(key.clone(), amount);
                        }
                        // 上游金额文本不可解析：留痕后不落键，
                        // 调用方按"键不存在＝实际额无法判定"渲染 null，不 0 兜底、不整列 500
                        None => warn!(
                            period = %key,
                            raw = %raw,
                            "目标实际额文本不是合法十进制，该周期出参按 null 处理"
                        ),
                    },
                    // 窗口内该周期无桶（稀疏桶）：零完成，与旧行为一致
                    None => {
                        result.insert(key.clone(), Decimal::ZERO);
                    }
                }
            }
        }
        Ok(result)
    }

    /// 唯一映射点：目标存储行 + 取数腿实际额 → `SalesTargetDto`。
    /// GET 列表与 PUT 出参共用本函数构造五枚派生键
    /// （target_amount/actual_amount/completion_rate/variance/status），
    /// 全仓禁止第二个构造点（比照 `to_trend_point` 的映射点纪律）。
    ///
    /// 派生公式只消费入参 `actual_amount` 作分子，绝不回读 `model.total_amount` 自身
    /// （历史缺陷形态：分子分母同源导致完成率恒 100、差额恒 0）。
    /// 两态区分：target 为 0 ＝"未设目标"，completion_rate 为 null（除法无口径，
    /// 不以 0 掩盖）；target 大于 0 且 actual 为 0 ＝"零完成"，completion_rate 为
    /// Some("0.00")。actual 本身为 null（周期无法对齐桶口径）时三枚派生列均为 null。
    /// variance ＝ actual − target（未设目标语境下即成交溢出额，语义自洽）。
    ///
    /// 入参：存储行（target 取 total_amount 列）、取数腿实际额、状态字符串
    /// （status 无存库列：PUT 透传入参、GET 落既有兜底值 master_data::ACTIVE；
    /// 前后端状态词表漂移属产品口径未裁项，本映射点不发明新词）。
    /// 出参线格式：Decimal 序列化为字符串（本仓 rust_decimal 仅开 serde 未开 serde-float）。
    pub fn to_target_dto(
        model: &sales_analysis::Model,
        actual_amount: Option<Decimal>,
        status: String,
    ) -> SalesTargetDto {
        let target = model.total_amount;
        let completion_rate = match actual_amount {
            Some(actual) if target > Decimal::ZERO => Some(
                (actual / target * Decimal::from(100)).round_dp_with_strategy(
                    2,
                    rust_decimal::RoundingStrategy::MidpointAwayFromZero,
                ),
            ),
            _ => None,
        };
        let variance = actual_amount.map(|actual| actual - target);

        SalesTargetDto {
            id: model.id,
            period: model.period.clone(),
            target_amount: target,
            actual_amount,
            completion_rate,
            variance,
            status,
        }
    }

    /// 销售目标列表 —— 出参走唯一映射点 `to_target_dto`（含前端渲染的五枚派生键）。
    ///
    /// 谁调：handler `sales_analysis_handler::get_targets`（GET targets 路由）。
    /// 入参：分页两键 + 数据范围 + 缓存（范围与缓存透传给取数腿复用点）。
    /// 实际成交额来自 `fetch_actual_amounts` 现算 `sales_orders`；周期无法对齐的行的
    /// 三枚派生列为 null（不 0 兜底）。
    pub async fn get_targets(
        &self,
        page: i64,
        page_size: i64,
        scope: DataScopeContext,
        cache: Arc<AppCache>,
    ) -> Result<(Vec<SalesTargetDto>, u64), AppError> {
        info!("查询销售目标列表");

        let query = sales_analysis::Entity::find()
            .filter(sales_analysis::Column::StatisticType.eq("target".to_string()));

        let total = query.clone().count(&*self.db).await?;

        let targets = query
            .order_by(sales_analysis::Column::Id, Order::Desc)
            .offset((page.saturating_sub(1) * page_size) as u64)
            .limit(page_size as u64)
            .all(&*self.db)
            .await?;

        let periods: Vec<String> = targets.iter().map(|t| t.period.clone()).collect();
        let actuals = self.fetch_actual_amounts(&periods, scope, cache).await?;

        let dtos = targets
            .iter()
            .map(|m| {
                // status 无存库列：列表侧统一落既有 DTO 兜底值，词表未裁前不发明新词
                Self::to_target_dto(
                    m,
                    actuals.get(&m.period).copied(),
                    master_data::ACTIVE.to_string(),
                )
            })
            .collect();

        Ok((dtos, total))
    }

    pub async fn create_target(
        &self,
        req: CreateSalesTargetInput,
        _user_id: i32,
    ) -> Result<sales_analysis::Model, AppError> {
        info!("正在创建销售目标");

        let active_target = sales_analysis::ActiveModel {
            statistic_type: Set("target".to_string()),
            period: Set(req.period),
            dimension_type: Set(req.target_type),
            dimension_id: Set(Some(req.target_id)),
            dimension_name: Set(Some(format!(
                "开始日期: {}, 结束日期: {}",
                req.start_date, req.end_date
            ))),
            total_amount: Set(req.target_amount),
            ..Default::default()
        };

        let target = active_target.insert(&*self.db).await?;
        info!("销售目标创建成功，ID: {}", target.id);
        Ok(target)
    }

    /// 概览统计时间窗：返回 `(本月桶键, 上月桶键, 本月首日, 上月首日)`。
    /// 桶键口径与 `parse_target_period` 月支一致（`YYYY-MM`，对应聚合实现点
    /// `build_period_expr` 月支 `to_char(order_date, 'YYYY-MM')` 的零填充形态）。
    /// 月首推导与仪表盘概览 `dashboard_service::compute_start_of_month` **同源**：
    /// 均以 `Utc::now()` 取当前日（不取本地时区），保证两处「本月」月首逐日一致——
    /// 此前本函数取 `Local::now()`，服务器本地时区与 UTC 跨月时两处月首错位，
    /// 销售分析概览因此与仪表盘统计落在不同月份桶（假零/错桶根因之一）。
    /// 传给谁：本文件 `get_overview_stats`（唯一消费点，两桶各一次聚合）。
    fn month_window() -> (String, String, NaiveDate, NaiveDate) {
        let today = Utc::now().date_naive();
        let cur_first = today.with_day(1).expect("day=1 对任意有效日期恒合法");
        let prev_first = cur_first
            .checked_sub_months(chrono::Months::new(1))
            .expect("当前日期回拨 1 个月必在 NaiveDate 有效范围内");
        (
            cur_first.format("%Y-%m").to_string(),
            prev_first.format("%Y-%m").to_string(),
            cur_first,
            prev_first,
        )
    }

    /// 月桶成交聚合：`sales_orders` 上单次标量聚合取 `(订单数, 成交额, 成本额)`。
    ///
    /// 口径与仪表盘概览「本月销售额/订单数」**同源**（缺陷 1591 D13-1 修复）：
    /// 日期字段 `order_date`、边界 `>= 月首`（无上界，与仪表盘 `monthly_sales` 的
    /// `OrderDate.gte(start_of_month)` 逐条件一致）、**不排任何订单状态**
    /// （草稿/已取消等全状态计入——仪表盘概览卡片同样不排状态）。此前本统计走
    /// 复用点 `sales_by_time`，其自带 `status NOT IN (cancelled, draft)` 排除门，
    /// 草稿/已取消订单被结构性剔除，成交单全为草稿时概览恒 0（假零根因）。
    /// 成本列与复用点 `sales_by_time` 同构（`SUM(sales_order_items.quantity *
    /// products.cost_price)`，`COALESCE` 兜底），供毛利率分子使用，不改成本口径。
    /// 入参：窗口起点 `start`（闭）、可选终点 `end_exclusive`（开，`None` 表无上界）。
    /// 数据范围走 `apply_department_scope`（sales_orders 既有先例，与复用点同形态）。
    /// 返回什么：标量聚合恒返 1 行，0 分支为结构不可达（保留解包防驱动层异常整列 500）。
    async fn month_bucket_aggregate(
        &self,
        start: NaiveDate,
        end_exclusive: Option<NaiveDate>,
        scope: &DataScopeContext,
    ) -> Result<(i64, Decimal, Decimal), AppError> {
        let mut query = sales_order::Entity::find()
            .select_only()
            .column_as(Expr::cust("COUNT(*)"), "order_count")
            .column_as(Expr::col(sales_order::Column::TotalAmount).sum(), "revenue")
            .column_as(
                Expr::cust(
                    "COALESCE(SUM((SELECT SUM(si.quantity * COALESCE(p.cost_price, 0)) \
                     FROM sales_order_items si \
                     LEFT JOIN products p ON p.id = si.product_id \
                     WHERE si.order_id = sales_orders.id)), 0)",
                ),
                "cost",
            );
        query = query.filter(sales_order::Column::OrderDate.gte(start));
        if let Some(end) = end_exclusive {
            query = query.filter(sales_order::Column::OrderDate.lt(end));
        }
        query = apply_department_scope(
            query,
            scope,
            sales_order::Column::CreatedBy,
            sales_order::Column::DepartmentId,
        );
        let row = query
            .into_tuple::<(i64, Option<Decimal>, Option<Decimal>)>()
            .one(&*self.db)
            .await?;
        let Some((order_count, revenue, cost)) = row else {
            warn!("month_bucket_aggregate: 月桶成交聚合查询未返回行，兜底返回零值");
            return Ok((0, Decimal::ZERO, Decimal::ZERO));
        };
        Ok((
            order_count,
            revenue.unwrap_or(Decimal::ZERO),
            cost.unwrap_or(Decimal::ZERO),
        ))
    }

    /// 窗口内活跃客户数：`sales_orders` 上 `COUNT(DISTINCT customer_id)` 的唯一只读腿
    /// （复用点无此能力：`sales_by_customer` 受排名 limit clamp 限制且返回 TOP N，不可挪用）。
    ///
    /// 谁调：本文件 `get_overview_stats`（本月/上月各一次，两值走同一 `pct_change`）。
    /// 入参：`(窗口起, 窗口止开区间)` —— `None` 表无上界，与成交额/订单数两腿同边界。
    /// 谓词与 `month_bucket_aggregate` 同源：`order_date` 同向边界 + **不排任何订单状态**
    /// （与仪表盘概览口径一致，缺陷 1591 D13-1 修复）。
    /// 数据范围走仓内 sales_orders 既有先例 `apply_department_scope`。
    /// 返回什么：该窗口内成交（去重）客户数，存内存不落库；无 GROUP BY 的标量聚合
    /// 恒返 1 行，0 分支为结构不可达（保留 map 解包防驱动层异常整列 500）。
    async fn month_active_customer_count(
        &self,
        window: (NaiveDate, Option<NaiveDate>),
        scope: &DataScopeContext,
    ) -> Result<i64, AppError> {
        let (start, end_exclusive) = window;
        let mut query = sales_order::Entity::find()
            .filter(sales_order::Column::OrderDate.gte(start))
            .select_only()
            .column_as(
                Expr::cust("COUNT(DISTINCT customer_id)"),
                "active_customers",
            );
        if let Some(end) = end_exclusive {
            query = query.filter(sales_order::Column::OrderDate.lt(end));
        }
        let row = apply_department_scope(
            query,
            scope,
            sales_order::Column::CreatedBy,
            sales_order::Column::DepartmentId,
        )
        .into_tuple::<(i64,)>()
        .one(&*self.db)
        .await?;
        Ok(row.map(|(count,)| count).unwrap_or(0))
    }

    /// 环比百分比：`(本 - 上) / 上 * 100`。上桶缺失或为 0 ⇒ None（无基数不可比，
    /// 禁止 0 兜底冒充"持平"）；本桶缺失按真 0 参与计算（当月无成交是事实，不是缺数据）。
    ///
    /// 入参是 `Decimal`：金额两腿来自复用点的十进制文本，比较与差值都在 `Decimal` 域内完成，
    /// 只有最终比率落 `f64`（增长率是比率，不参与金额精度契约；出参形态为 JSON number）。
    fn pct_change(cur: Option<Decimal>, prev: Option<Decimal>) -> Option<f64> {
        let prev = prev?;
        if prev.is_zero() {
            return None;
        }
        let cur = cur.unwrap_or(Decimal::ZERO);
        let delta = cur - prev;
        // 比率落 f64：Decimal 本身不支持除后取浮点，此处显式在比率上转换，
        // 不把金额本身改写（金额出参早已以文本形态离开本函数）
        Some(delta.as_f64() / prev.as_f64() * 100.0)
    }

    /// 销售概览统计 —— 现算 `sales_orders` 月桶，不再读 `sales_statistics`。
    ///
    /// 换源的决定性事实与该表零实绩写入方（见 `get_trends` 文档注释同款记录）：
    /// 概览的四枚成交指标只有 `sales_orders` 有实绩来源。
    ///
    /// 谁调：handler `sales_analysis_handler::get_stats`（GET stats 路由）。
    /// 入参：登录者数据范围。成交聚合走本文件 `month_bucket_aggregate`（月粒度本月/上月
    /// 各一次标量聚合），**口径与仪表盘概览「本月销售额/订单数」同源**（缺陷 1591 D13-1
    /// 修复）：日期字段 `order_date`、边界 `>= 月首`（无上界）、不排任何订单状态
    /// （见 `month_bucket_aggregate` 文档注释）；不再走复用点 `sales_by_time`——其自带
    /// `status NOT IN (cancelled, draft)` 排除门，与仪表盘口径相悖，是销售分析概览假零的根因。
    /// 活跃客户数走本文件唯一只读腿 `month_active_customer_count`（本月/上月各一次，
    /// 同边界同状态口径）。两态口径：本桶无成交 = 当月真 0；上桶为 0 = 无环比基数，
    /// 三枚环比出 null，不 0 兜底；毛利率 = 本桶利润 ÷ 本桶成交额 × 100
    /// 后 `round_dp(2)`，本桶成交额为 0 时出 null，不以 0 冒充 0%。
    /// 已知局限：成本口径沿用复用点 `COALESCE(...,0)` 兜底——成本缺失的成交行
    /// 利润按全额计，会系统性虚高毛利率（本层沿用既有行为，不另修成本口径）。
    pub async fn get_overview_stats(
        &self,
        scope: DataScopeContext,
    ) -> Result<SalesOverviewStats, AppError> {
        info!("获取销售概览统计（现算 sales_orders 月桶，口径与仪表盘概览同源）");

        let (_cur_key, _prev_key, cur_first, prev_first) = Self::month_window();

        // 本月桶：order_date >= 本月首日（无上界，与仪表盘 monthly_sales 逐条件一致）
        let (cur_orders, cur_revenue, cur_cost) =
            self.month_bucket_aggregate(cur_first, None, &scope).await?;
        // 上月桶：order_date >= 上月首日 且 < 本月首日（与本月桶无缝分区，不重叠不遗漏）
        let (prev_orders, prev_revenue, prev_cost) = self
            .month_bucket_aggregate(prev_first, Some(cur_first), &scope)
            .await?;

        // 本桶缺失（标量聚合恒返 1 行，此处为结构不可达守卫）= 当月真无成交：真 0
        let month_orders = cur_orders;
        let cur_amount = cur_revenue;
        let cur_profit = cur_revenue - cur_cost;
        let prev_amount = prev_revenue;
        let prev_profit = prev_revenue - prev_cost;

        // 毛利率：分母（本桶成交额）≤0 一律 None（无除法口径，不 0 兜底）
        let gross_profit_rate = match cur_revenue {
            amount if amount > Decimal::ZERO => {
                Some((cur_profit / amount * Decimal::from(100)).round_dp(2))
            }
            _ => None,
        };

        let cur_customers = self
            .month_active_customer_count((cur_first, None), &scope)
            .await?;
        let prev_customers = self
            .month_active_customer_count((prev_first, Some(cur_first)), &scope)
            .await?;

        Ok(SalesOverviewStats {
            month_orders,
            month_amount: cur_amount,
            gross_profit_rate,
            active_customers: cur_customers,
            order_trend: Self::pct_change(
                Some(Decimal::from(cur_orders)),
                Some(Decimal::from(prev_orders)),
            ),
            amount_trend: Self::pct_change(Some(cur_amount), Some(prev_amount)),
            profit_trend: Self::pct_change(Some(cur_profit), Some(prev_profit)),
            customer_trend: Self::pct_change(
                Some(Decimal::from(cur_customers)),
                Some(Decimal::from(prev_customers)),
            ),
        })
    }

    /// 获取产品销售排名 —— 现算 `sales_orders`，复用 `BiAnalysisService::sales_by_product`
    /// （自带行级数据范围注入、状态排除门与缓存），本方法不重写第二套聚合 SQL。
    ///
    /// 数据源换到 `sales_orders` 的决定性事实：`sales_statistics` 对本表实际销售**零写入方**
    /// （全仓 `sales_analysis::ActiveModel` 仅 `create_target`/`update_target` 两处，均写
    /// `statistic_type="target"`），继续读该表无论怎么过滤都结构性恒空；真实成交只由订单模块
    /// 落在 `sales_orders`。聚合本体复用 `BiAnalysisService`，数据范围由登录者 `DataScopeContext`
    /// 透传注入，避免跨账号越权汇总他人销售。
    ///
    /// `dimension_type`/`period` 入参原为过滤死表 `sales_statistics` 的维度与周期键，该表无实际
    /// 销售写入方，故这两个过滤此前结构性恒空；现算路径只服务默认产品维度，入参保留仅为兼容前端
    /// 查询解析，不参与现算过滤。
    pub async fn product_ranking(
        &self,
        params: ProductRankingParams,
        scope: DataScopeContext,
        cache: Arc<AppCache>,
    ) -> Result<Vec<ProductRankingItem>, AppError> {
        info!(
            "获取产品销售排名（现算 sales_orders，limit：{:?}",
            params.limit
        );

        let limit = params.limit.unwrap_or(10);
        let bi = BiAnalysisService::new_with_cache(self.db.clone(), scope, cache);
        let ranks: Vec<ProductRank> = bi.sales_by_product(limit).await?;

        // ProductRank 无 percentage 字段，按返回行 total_amount 之和现算占比（与
        // sales_by_customer 的 build_customer_ranks 同口径：分母为 0 时占比 0）。
        let amounts = ranks
            .iter()
            .map(|r| {
                r.total_amount.parse::<Decimal>().map_err(|e| {
                    AppError::validation_displayable(format!(
                        "产品销售排名金额不是合法十进制文本：{}（{e}）",
                        r.total_amount
                    ))
                })
            })
            .collect::<Result<Vec<Decimal>, AppError>>()?;
        let total: Decimal = amounts.iter().copied().sum();

        let items: Vec<ProductRankingItem> = ranks
            .into_iter()
            .zip(amounts)
            .map(|(r, amount)| {
                let quantity = Decimal::from_f64_retain(r.quantity).ok_or_else(|| {
                    AppError::validation_displayable(format!(
                        "产品销售排名数量不是有限数值：{}",
                        r.quantity
                    ))
                })?;
                let percentage = if total > Decimal::ZERO {
                    (amount / total * Decimal::from(100)).round_dp_with_strategy(
                        2,
                        rust_decimal::RoundingStrategy::MidpointAwayFromZero,
                    )
                } else {
                    Decimal::ZERO
                };
                Ok(ProductRankingItem {
                    product_name: r.product_name,
                    amount,
                    quantity,
                    percentage,
                })
            })
            .collect::<Result<Vec<ProductRankingItem>, AppError>>()?;

        Ok(items)
    }

    /// 获取客户销售排名 —— 现算 `sales_orders`，复用 `BiAnalysisService::sales_by_customer`
    /// （自带行级数据范围注入、状态排除门与缓存），本方法不重写第二套聚合 SQL。
    ///
    /// 数据源换到 `sales_orders` 的决定性事实：`sales_statistics` 对本表实际销售**零写入方**
    /// （全仓 `sales_analysis::ActiveModel` 仅 `create_target`/`update_target` 两处，均写
    /// `statistic_type="target"`），继续读该表无论怎么过滤都结构性恒空；真实成交只由订单模块
    /// 落在 `sales_orders`。聚合本体复用 `BiAnalysisService`，数据范围由登录者 `DataScopeContext`
    /// 透传注入，避免跨账号越权汇总他人销售。
    ///
    /// `dimension_type`/`period` 入参原为过滤死表 `sales_statistics` 的维度与周期键，该表无实际
    /// 销售写入方，故这两个过滤此前结构性恒空；现算路径只服务默认客户维度，入参保留仅为兼容前端
    /// 查询解析，不参与现算过滤。
    pub async fn customer_ranking(
        &self,
        params: CustomerRankingParams,
        scope: DataScopeContext,
        cache: Arc<AppCache>,
    ) -> Result<Vec<CustomerRankingItem>, AppError> {
        info!(
            "获取客户销售排名（现算 sales_orders，limit：{:?}",
            params.limit
        );

        let limit = params.limit.unwrap_or(10);
        let bi = BiAnalysisService::new_with_cache(self.db.clone(), scope, cache);
        let ranks: Vec<CustomerRank> = bi.sales_by_customer(limit).await?;

        let items: Vec<CustomerRankingItem> = ranks
            .into_iter()
            .map(|r| {
                let amount = r.total_amount.parse::<Decimal>().map_err(|e| {
                    AppError::validation_displayable(format!(
                        "客户销售排名金额不是合法十进制文本：{}（{e}）",
                        r.total_amount
                    ))
                })?;
                let percentage = Decimal::from_f64_retain(r.percentage).ok_or_else(|| {
                    AppError::validation_displayable(format!(
                        "客户销售排名占比不是有限数值：{}",
                        r.percentage
                    ))
                })?;
                Ok(CustomerRankingItem {
                    customer_name: r.customer_name,
                    amount,
                    order_count: r.order_count as i32,
                    percentage: percentage.round_dp_with_strategy(
                        2,
                        rust_decimal::RoundingStrategy::MidpointAwayFromZero,
                    ),
                })
            })
            .collect::<Result<Vec<CustomerRankingItem>, AppError>>()?;

        Ok(items)
    }

    /// 更新销售目标 —— PUT 出参与 GET 列表共用唯一映射点 `to_target_dto`。
    ///
    /// 谁调：handler `update_sales_target`（PUT targets/:period 路由）。
    /// 入参：周期键 + 更新请求体 + 登录者数据范围 + 共享缓存（范围与缓存透传取数腿）。
    /// 实际成交额来自 `fetch_actual_amounts` 现算 `sales_orders`（历史缺陷形态
    /// "actual 取 total_amount 自身导致完成率恒 100、差额恒 0" 已摘除，
    /// 契约锁测试对退化形态反向自证）。
    /// remarks 处置：目标表无备注存储列，非空白 remarks 入参 400 显式拒绝（文案只说
    /// 用户该做什么）；纯空白等同未提交，放行。前端编辑弹窗不下发 remarks，
    /// 正常用户路径不触发该拒绝。dimension_name 列只保留 create 侧写入的起止日期语义，
    /// PUT 两处不再挪用该列存备注。
    /// 查找定行口径：PUT 端点只以周期键定位，无维度入参，故本腿只认总体目标行
    /// （statistic_type=target 且 dimension_type=overall 且 dimension_id 为空）。
    /// 新建腿落库的行 dimension_id 恒非空（其 target_id 为必填入参），与本腿查询不相交：
    /// 维度目标行与经新建腿落库的总体行都不可经本端点寻址，也不被静默代改。
    /// 本腿 0 行分支新建的总体行只写周期、类型两键与目标额，存同一目标表。
    /// 命中基数显式判定：0 行走新建（沿用 upsert 语义）；1 行走更新；
    /// 多于 1 行返回可展示业务错误并点名周期与行数，不再依赖单行查询的驱动层异常。
    pub async fn update_target(
        &self,
        period: &str,
        req: UpdateSalesTargetRequest,
        scope: DataScopeContext,
        cache: Arc<AppCache>,
    ) -> Result<SalesTargetDto, AppError> {
        info!("更新销售目标，周期：{}", period);

        if let Some(remarks) = &req.remarks {
            if !remarks.trim().is_empty() {
                return Err(AppError::validation_displayable(
                    "目标备注暂不支持保存，请清空备注后重新提交",
                ));
            }
        }

        let rows = sales_analysis::Entity::find()
            .filter(sales_analysis::Column::Period.eq(period))
            .filter(sales_analysis::Column::StatisticType.eq("target"))
            .filter(sales_analysis::Column::DimensionType.eq("overall"))
            .filter(sales_analysis::Column::DimensionId.is_null())
            .all(&*self.db)
            .await?;
        if rows.len() > 1 {
            return Err(AppError::business_displayable(format!(
                "周期 {period} 存在 {} 条总体目标记录，请先更正为一条后重试",
                rows.len()
            )));
        }
        let existing = rows.into_iter().next();

        let target_amount = req.target_amount.unwrap_or(Decimal::ZERO);
        let status = req
            .status
            .unwrap_or_else(|| master_data::ACTIVE.to_string());

        let updated = if let Some(existing_model) = existing {
            let mut active: sales_analysis::ActiveModel = existing_model.into();
            active.total_amount = Set(target_amount);
            // dimension_name 不触碰：保留 create 侧写入的既有值，备注挪用已摘除
            active.update(&*self.db).await?
        } else {
            let active = sales_analysis::ActiveModel {
                statistic_type: Set("target".to_string()),
                period: Set(period.to_string()),
                dimension_type: Set("overall".to_string()),
                dimension_id: Set(None),
                total_amount: Set(target_amount),
                ..Default::default()
            };
            active.insert(&*self.db).await?
        };

        let actuals = self
            .fetch_actual_amounts(&[period.to_string()], scope, cache)
            .await?;
        Ok(Self::to_target_dto(
            &updated,
            actuals.get(period).copied(),
            status,
        ))
    }

    /// 导出销售分析报告
    ///   P2-A：接入 ExportParams.format 字段，直接返回 xlsx 字节流；None 或 "xlsx"：返回 xlsx 字节流（规则 3 合规）；"csv"：拒绝（规则 3 禁止 CSV 作为最终交付格式）；其他值：validation 错误
    pub async fn export_report(&self, params: ExportParams) -> Result<Vec<u8>, AppError> {
        const EXPORT_LIMIT: u64 = 10000;
        info!("导出销售分析报告，参数：{:?}", params);

        //   P2-A：接入 format 字段校验
        let format = params.format.as_deref().unwrap_or("xlsx").to_lowercase();
        match format.as_str() {
            "xlsx" => {}
            "csv" => {
                return Err(AppError::validation_displayable(
                    "CSV 格式已禁用，请使用 xlsx 格式导出（规则 3 合规）",
                ));
            }
            other => {
                return Err(AppError::validation_displayable(format!(
                    "不支持的导出格式：{}，当前仅支持 xlsx",
                    other
                )));
            }
        }

        let mut query = sales_analysis::Entity::find();
        if let Some(p) = &params.period {
            query = query.filter(sales_analysis::Column::Period.eq(p));
        }
        let records = query.limit(EXPORT_LIMIT).all(&*self.db).await?;

        //   P2-A：直接构建 xlsx 字节流，消除原 CSV 中间步骤
        // 表头与原 CSV 保持一致，确保导出字段不丢失
        let headers: Vec<String> = vec![
            "ID".to_string(),
            "统计类型".to_string(),
            "周期".to_string(),
            "维度类型".to_string(),
            "维度ID".to_string(),
            "维度名称".to_string(),
            "订单数".to_string(),
            "总金额".to_string(),
            "总数量".to_string(),
            "毛利率".to_string(),
        ];
        let rows: Vec<Vec<String>> = records
            .iter()
            .map(|r| {
                vec![
                    r.id.to_string(),
                    r.statistic_type.clone(),
                    r.period.clone(),
                    r.dimension_type.clone(),
                    r.dimension_id.map(|i| i.to_string()).unwrap_or_default(),
                    r.dimension_name.clone().unwrap_or_default(),
                    r.order_count.to_string(),
                    r.total_amount.to_string(),
                    r.total_qty.to_string(),
                    r.gross_profit_rate.to_string(),
                ]
            })
            .collect();

        let table = crate::utils::xlsx_export::XlsxTable {
            sheet_name: "销售分析报告".to_string(),
            headers,
            rows,
        };
        crate::utils::xlsx_export::build_xlsx(&table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 唯一映射点锁定：金额键逐字符透传复用点的十进制文本（含两位刻度），
    /// 只有数量按两位小数渲染。金额任何"再格式化/再转 f64"都会被本用例判红。
    #[test]
    fn to_trend_point_passes_money_text_through_verbatim() {
        let point = SalesAnalysisService::to_trend_point(TimeSeriesPoint {
            period: "2026-01".to_string(),
            total_amount: "1000.50".to_string(),
            order_count: 2,
            quantity: 50.0,
            profit_amount: "400.25".to_string(),
        });
        assert_eq!(point.amount, "1000.50");
        assert_eq!(point.profit, "400.25");
        assert_eq!(point.order_count, 2);
        assert_eq!(
            point.quantity, "50.00",
            "数量按两位小数渲染（契约示例 \"5.00\" 同型）"
        );
    }

    /// 金额文本解析锁：合法十进制逐值还原（含 0 与宽刻度），坏文本显式 `None`
    /// （调用方按"不可用"处置），绝不 0 兜底把坏值冒充真零。
    #[test]
    fn parse_trend_money_rejects_non_decimal_text() {
        assert_eq!(parse_trend_money("3000.75"), Some(Decimal::new(300075, 2)));
        assert_eq!(parse_trend_money("0"), Some(Decimal::ZERO));
        assert_eq!(parse_trend_money("0.3000"), Some(Decimal::new(3000, 4)));
        assert_eq!(parse_trend_money("NaN"), None);
        assert_eq!(parse_trend_money(""), None);
    }

    /// 环比比率锁：金额两腿在 Decimal 域内，只有比率落 f64；
    /// 无基数（上值缺席或为 0）必须出 None，不 0 兜底冒充"持平"。
    #[test]
    fn pct_change_uses_decimal_legs_and_f64_ratio_only() {
        let up = SalesAnalysisService::pct_change(
            Some(Decimal::new(1100, 2)),
            Some(Decimal::new(1000, 2)),
        );
        assert!(up.is_some_and(|v| (v - 10.0).abs() < 1e-12), "实际: {up:?}");
        // 本桶缺席按真 0：(0 − 10) ÷ 10 × 100 = −100%
        let down = SalesAnalysisService::pct_change(None, Some(Decimal::new(1000, 2)));
        assert!(
            down.is_some_and(|v| (v + 100.0).abs() < 1e-12),
            "实际: {down:?}"
        );
        assert_eq!(
            SalesAnalysisService::pct_change(Some(Decimal::new(1100, 2)), Some(Decimal::ZERO)),
            None,
            "上值为 0 无基数"
        );
        assert_eq!(
            SalesAnalysisService::pct_change(Some(Decimal::new(1100, 2)), None),
            None,
            "上桶缺席无基数"
        );
    }
}
