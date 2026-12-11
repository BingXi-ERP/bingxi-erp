//! 库存预警子模块
//!
//! 拆分自原 `services/inventory_stock_service.rs`。
//!
//! ## 模块职责
//! - 库存上下限预警
//! - 过期预警
//! - 滞销库存预警
//! - 预警规则配置
//!
//! 阈值判定口径由 `inventory_stock_query::compute_alert_type` 消费，
//! 派生结果作为 `alert_type` 字段值返回前端。

/// 预警类型。取值由 `AlertType::code()` 映射为前端约定的稳定字符串。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertType {
    /// 缺货（可用量为 0 且设置了补货点）
    OutOfStock,
    /// 低于下限（可用量 < 补货点）
    LowStock,
    /// 高于上限（可用量 > max_stock_point，且设置了上限）
    OverStock,
    /// 即将过期（expiry_date 距今 ≤ EXPIRING_THRESHOLD_DAYS 天）
    Expiring,
    /// 滞销（last_movement_date 距今 > SLOW_MOVING_THRESHOLD_DAYS 天，或从未发生过库存变动）
    SlowMoving,
    /// 差异（库存状态非"正常"）
    Discrepancy,
}

impl AlertType {
    /// 返回前端约定的稳定字符串代码，作为 `alert_type` 字段值出参。
    pub fn code(&self) -> &'static str {
        match self {
            Self::OutOfStock => "out_of_stock",
            Self::LowStock => "low_stock",
            Self::OverStock => "over_stock",
            Self::Expiring => "expiring",
            Self::SlowMoving => "slow_moving",
            Self::Discrepancy => "discrepancy",
        }
    }
}

/// 库存状态正常（无告警）时的 `alert_type` 取值
pub const ALERT_TYPE_NORMAL: &str = "normal";

/// 即将过期的缺省阈值天数：expiry_date 距当前时间 ≤ 此天数视为"即将过期"。
/// 运行期取值走 `expiring_threshold_days()`，该常量只作缺省。
pub const EXPIRING_THRESHOLD_DAYS: i64 = 30;

/// 滞销的缺省阈值天数：last_movement_date 距当前时间 > 此天数视为"滞销"；
/// `last_movement_date` 为 NULL 且 `quantity_available > 0` 时同样视为滞销
/// （有库存但从未发生过库存变动）。运行期取值走 `slow_moving_threshold_days()`。
pub const SLOW_MOVING_THRESHOLD_DAYS: i64 = 90;

/// 即将过期阈值天数：环境变量 STOCK_EXPIRING_THRESHOLD_DAYS 覆盖，缺省 `EXPIRING_THRESHOLD_DAYS`。
/// 非法值（非数字或 ≤0）回退缺省，不 panic。LazyLock 只读一次，避免逐行库存判定时重复读环境。
pub fn expiring_threshold_days() -> i64 {
    static VALUE: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| {
        std::env::var("STOCK_EXPIRING_THRESHOLD_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(EXPIRING_THRESHOLD_DAYS)
    });
    *VALUE
}

/// 滞销阈值天数：环境变量 STOCK_SLOW_MOVING_THRESHOLD_DAYS 覆盖，缺省 `SLOW_MOVING_THRESHOLD_DAYS`。
/// 非法值（非数字或 ≤0）回退缺省，不 panic。LazyLock 只读一次。
pub fn slow_moving_threshold_days() -> i64 {
    static VALUE: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| {
        std::env::var("STOCK_SLOW_MOVING_THRESHOLD_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(SLOW_MOVING_THRESHOLD_DAYS)
    });
    *VALUE
}
