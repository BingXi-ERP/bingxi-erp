//! 采购交期计算服务
//!
//! 业务裁定（2026-12-15）：交货周期由下单人按实际生产情况当场核算手填，
//! 本服务只做"起始日 + 手填天数 → 跳过周末的建议交货日"纯计算，
//! 不再查供应商历史均值、不再用"物料复杂度"估算（后者非真实测算）。

use chrono::{Datelike, NaiveDate};

use crate::utils::error::AppError;

/// 交期计算请求
#[derive(Debug, Clone)]
pub struct DeliveryCalculationRequest {
    pub order_date: NaiveDate,
    /// 用户当场核算填入的交货周期（天），必须为正整数
    pub lead_time_days: i32,
}

/// 交期计算结果
#[derive(Debug, Clone)]
pub struct DeliveryCalculationResult {
    /// 建议交货日期（跳过周末）
    pub suggested_date: NaiveDate,
    /// 用户手填的交货周期（天），保留字段名兼容既有响应契约
    pub avg_lead_time_days: i32,
    /// 用户手填日期计算无"生产周期"分项，恒 0（保留字段兼容）
    pub max_production_days: i32,
    /// 计算依据说明（如实写明来源为用户手填）
    pub calculation_basis: String,
    /// 用户手填模式不查历史订单，恒 0（保留字段兼容）
    pub historical_orders: i64,
}

/// 采购交期计算服务（无状态纯计算，不再持有数据库连接）
#[derive(Debug, Clone, Copy, Default)]
pub struct PurchaseDeliveryCalculator;

impl PurchaseDeliveryCalculator {
    pub fn new() -> Self {
        Self
    }

    /// 按用户当场手填的交货周期核算建议交货日期。
    /// 非正数交期显式拒绝（用户口径错误不静默兜底）。
    pub fn calculate_delivery_date(
        &self,
        req: &DeliveryCalculationRequest,
    ) -> Result<DeliveryCalculationResult, AppError> {
        if req.lead_time_days <= 0 {
            return Err(AppError::validation_displayable(
                "交货周期必须为正整数天，请由下单人当场核算填入",
            ));
        }
        let suggested_date = Self::add_business_days(req.order_date, req.lead_time_days);
        Ok(DeliveryCalculationResult {
            suggested_date,
            avg_lead_time_days: req.lead_time_days,
            max_production_days: 0,
            calculation_basis: format!("用户当场手填交货周期 {} 天", req.lead_time_days),
            historical_orders: 0,
        })
    }

    /// 添加工作日（跳过周末）
    fn add_business_days(start: NaiveDate, days: i32) -> NaiveDate {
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
