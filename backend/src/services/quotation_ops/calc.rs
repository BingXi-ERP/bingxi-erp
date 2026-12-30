//! 报价单计算与校验 impl 子模块（quotation_ops/calc）
//!
//! D11 拆分：从原 `quotation_service.rs` 迁移计算与校验相关方法。
//! 包含 calculate_totals（金额计算）/ validate_create（业务校验）/ validate_price_terms（贸易术语校验）。

use rust_decimal::Decimal;
use std::collections::HashMap;

use crate::models::quotation_create_dto::{CreateQuotationDto, CreateQuotationItemDto};
use crate::services::quotation_service::{QuotationService, ServiceError};

impl QuotationService {
    /// 计算小计/税额/总金额
    ///
    /// 调用方：quotation_ops/crud.rs 的 create_draft，结果写入 sales_quotations 的
    /// subtotal / tax_amount / total_amount 三列。
    /// 入参：CreateQuotationDto，消费其 items（净单价、含税单价）、tax_inclusive、tax_rate；
    /// `pricing_kgs` 为与 items 等长的行计价重量（kg，称重优先/换算兜底，由
    /// crud 层查产品元数据后经 weight::resolve_pricing_kg 算出传入）。
    /// 含税态：含税总额是行腿录入事实（重量乘含税单价）的聚合，税额取含税总额减净额小计
    /// 的差额，保证单头三键与报价明细无分差；表达式与行腿落库口径同源。
    /// 不含税态：维持小计乘税率加计的既有口径。
    pub fn calculate_totals(
        &self,
        dto: &CreateQuotationDto,
        pricing_kgs: &[Option<Decimal>],
    ) -> Result<(Decimal, Decimal, Decimal), ServiceError> {
        if pricing_kgs.len() != dto.items.len() {
            return Err(ServiceError::Validation(format!(
                "报价计价重量数组长度 {} 与明细行数 {} 不一致，无法按重量计价",
                pricing_kgs.len(),
                dto.items.len()
            )));
        }
        // 金额聚合按 round_dp(2) 精度归一化，与行腿落库口径一致；
        // 重量计价口径（#1777 G2）：金额 = 计价基数 × 单价
        // （面料行=计价重量 kg；辅料行 pricing_kg=None 回退数量，与行腿同源）
        let subtotal: Decimal = dto
            .items
            .iter()
            .zip(pricing_kgs.iter())
            .map(|(i, kg)| {
                let basis = kg.unwrap_or(i.quantity);
                (basis * i.unit_price).round_dp(2)
            })
            .sum::<Decimal>()
            .round_dp(2);

        let (tax_amount, total_amount) = if dto.tax_inclusive {
            // 含税：总额聚合行腿含税事实，税额取差额，不用乘法造含税
            let total_with_tax: Decimal = dto
                .items
                .iter()
                .zip(pricing_kgs.iter())
                .map(|(i, kg)| {
                    let basis = kg.unwrap_or(i.quantity);
                    (basis * i.unit_price_with_tax).round_dp(2)
                })
                .sum::<Decimal>()
                .round_dp(2);
            ((total_with_tax - subtotal).round_dp(2), total_with_tax)
        } else {
            // 不含税：税额 = 小计 * 税率，总额 = 小计 + 税额
            let tax = (subtotal * dto.tax_rate / Decimal::from(100)).round_dp(2);
            (tax, (subtotal + tax).round_dp(2))
        };

        Ok((subtotal, tax_amount, total_amount))
    }

    /// 业务校验
    pub fn validate_create(&self, dto: &CreateQuotationDto) -> Result<(), ServiceError> {
        if dto.items.is_empty() {
            return Err(ServiceError::Validation("明细至少 1 条".to_string()));
        }
        // 数量与单价必须为正：金额由 quantity × unit_price 派生，任一为 0 都会让行金额、
        // 表头小计与转销售订单金额静默落 0，且前端默认值就是 0，故在此拦截（第三方工单 BUG-004）。
        for (idx, item) in dto.items.iter().enumerate() {
            if item.quantity <= Decimal::ZERO {
                return Err(ServiceError::Validation(format!(
                    "第 {} 行数量必须大于 0",
                    idx + 1
                )));
            }
            if item.unit_price < Decimal::ZERO {
                return Err(ServiceError::Validation(format!(
                    "第 {} 行单价不能为负",
                    idx + 1
                )));
            }
        }
        if dto.valid_until < dto.quotation_date {
            return Err(ServiceError::Validation(
                "有效期截止必须不早于报价日期".to_string(),
            ));
        }
        Self::validate_item_price_consistency(&dto.items).map_err(ServiceError::Validation)?;
        //  P1-2：接入 utils/incoterms.rs，用 Incoterms2020::from_code 解析+校验并记录业务元数据
        let incoterm = Self::validate_price_terms(&dto.price_terms)?;
        tracing::info!(
            incoterm_code = %dto.price_terms,
            incoterm_description = %incoterm.description(),
            includes_insurance = %incoterm.includes_insurance(),
            includes_freight = %incoterm.includes_freight(),
            requires_duty_paid = %incoterm.requires_duty_paid(),
            "报价单贸易术语已校验"
        );
        Ok(())
    }

    /// 同一报价单内相同产品必须同一报价；不同产品可同价可不同价。
    /// 净价与含税价均比对，避免单据在不同税率展示口径下出现同产品两套价格。
    pub fn validate_item_price_consistency(items: &[CreateQuotationItemDto]) -> Result<(), String> {
        let mut seen: HashMap<i64, (usize, Decimal, Decimal)> = HashMap::new();
        for (idx, item) in items.iter().enumerate() {
            if let Some(&(first_idx, first_price, first_price_with_tax)) =
                seen.get(&item.product_id)
            {
                if item.unit_price != first_price
                    || item.unit_price_with_tax != first_price_with_tax
                {
                    return Err(format!(
                        "同一报价单内相同产品的报价必须一致：第 {} 行与第 {} 行单价不同",
                        first_idx + 1,
                        idx + 1
                    ));
                }
            } else {
                seen.insert(
                    item.product_id,
                    (idx, item.unit_price, item.unit_price_with_tax),
                );
            }
        }
        Ok(())
    }

    /// 校验价格条款（贸易术语）并返回解析后的 Incoterms2020 枚举
    ///  P1-2：接入 utils/incoterms.rs，用 all()+code() 派生合法代码列表
    pub fn validate_price_terms(
        code: &str,
    ) -> Result<crate::utils::incoterms::Incoterms2020, ServiceError> {
        crate::utils::incoterms::Incoterms2020::from_code(code).map_err(|msg| {
            // 派生合法代码列表用于错误提示（同时使用 all() + code() 接入业务）
            let valid: Vec<&'static str> = crate::utils::incoterms::Incoterms2020::all()
                .iter()
                .map(|t| t.code())
                .collect();
            ServiceError::Validation(format!("{}（合法取值: {}）", msg, valid.join("/")))
        })
    }
}
