//! 报价行重量计价的换算与计价重量解析（quotation_ops/weight）
//!
//! 单一真源：本模块的 `resolve_unit_conversion` / `quantity_to_dual_units` 是
//! 报价域「交易单位 + 产品换算元数据 → 米/公斤双计量」的唯一实现，供
//! 报价转订单（quotation_convert_service）与报价明细计价（quotation_ops/crud、update）
//! 共用，禁止任一方另写第二套词表或换算。
//!
//! 口径（#1777 G2 测试方裁定，2026-12-30）：
//! - 价格按重量计算，不能只按米数×单价；行金额 = 计价重量(kg) × 单价。
//! - 重量 kg = 米数 × 克重 × 幅宽(m) ÷ 1000（全幅换算）；有实际称重时实际称重优先。
//! - 批次幅宽、克重从主产品自动带出，不由仓库手填。
//! - 存量单不重算（迁移只加列，旧行 pricing_kg 保持 NULL、金额不动）。
//!
//! 词表依据：全仓无「单位→换算类别」权威枚举（models/status/** 仅状态词表），
//! 本模块只做「token → converter 函数选择」的分派匹配，换算函数本体在
//! utils/dual_unit_converter.rs。

use rust_decimal::Decimal;

use crate::models::product;
use crate::utils::dual_unit_converter::DualUnitConverter;
use crate::utils::error::AppError;

enum UnitStrategy {
    /// 米制：quantity 即米数
    Meters,
    /// 码制：yards_to_meters
    Yards,
    /// 匹制：pieces_to_meters(× meters_per_piece)
    Pieces,
    /// 卷制：rolls_to_meters(× meters_per_piece，一卷即一匹)
    Rolls,
    /// 公斤制：quantity 即公斤数，米数走 kg_to_meters
    Kilograms,
}

/// 报价行交易单位 → 换算策略（对应 dual_unit_converter 的换算函数选择）。
fn resolve_unit_conversion(unit: &str) -> Option<UnitStrategy> {
    match unit.trim().to_lowercase().as_str() {
        "米" | "m" | "meter" | "meters" => Some(UnitStrategy::Meters),
        "码" | "yd" | "yard" | "yards" => Some(UnitStrategy::Yards),
        "匹" | "piece" | "pieces" => Some(UnitStrategy::Pieces),
        "卷" | "roll" | "rolls" => Some(UnitStrategy::Rolls),
        "公斤" | "千克" | "kg" => Some(UnitStrategy::Kilograms),
        _ => None,
    }
}

/// 把 converter 的防御式 Err(String) 包装为带行上下文的 AppError（不吞错、不猜值）。
fn converter_err(unit: &str, context: &str, source: String) -> AppError {
    AppError::validation(format!("{}（单位「{unit}」）：{source}", context))
}

/// 按报价行单位与产品换算元数据，把交易量换算为米/公斤双计量。
///
/// - 米：quantity 即米数；码：`yards_to_meters`（米↔码率真源在 converter）；
/// - 匹：`pieces_to_meters(× product.meters_per_piece)`；卷：`rolls_to_meters(× product.meters_per_piece)`（一卷即一匹）；
/// - 公斤：quantity 即公斤数，米数走 `kg_to_meters(克重×幅宽)`；
/// - 米→公斤统一走 `meters_to_kg(gram_weight × width_cm ÷ 1000)`；
/// - 元数据缺失（克重、幅宽、每匹米数）或不支持单位（件、条、吨等）：
///   明确报错拒绝，禁止以 0 兜底或猜测数值。
///
/// `context` 为调用方业务语境前缀（如「报价单转订单失败」/「报价明细重量计价失败」）。
pub(crate) fn quantity_to_dual_units(
    quantity: Decimal,
    unit: &str,
    product: &product::Model,
    context: &str,
) -> Result<(Decimal, Decimal), AppError> {
    let strategy = resolve_unit_conversion(unit).ok_or_else(|| {
        AppError::business(format!(
            "{}：产品 {} 的交易单位「{}」不在米/公斤可换算词表内（dual_unit_converter 无对应换算函数），不能猜测米/公斤数；请修正产品主数据交易单位后重试",
            context, product.id, unit
        ))
    })?;

    // 米↔公斤与码/匹/卷→公斤数均强依赖克重×幅宽；缺失即明确报错（converter 对 ≤0 同样拒绝）
    let kg_meta = || -> Result<(Decimal, Decimal), AppError> {
        let gram_weight = product.gram_weight.ok_or_else(|| {
            AppError::validation(format!(
                "{}：产品 {} 缺少克重(gram_weight)元数据，无法完成米↔公斤换算（拒绝以 0 兜底）",
                context, product.id
            ))
        })?;
        let width = product.width.ok_or_else(|| {
            AppError::validation(format!(
                "{}：产品 {} 缺少幅宽(width, cm)元数据，无法完成米↔公斤换算（拒绝以 0 兜底）",
                context, product.id
            ))
        })?;
        Ok((gram_weight, width))
    };
    let meters_to_kg = |meters: Decimal| -> Result<Decimal, AppError> {
        let (gram_weight, width) = kg_meta()?;
        DualUnitConverter::meters_to_kg(meters, gram_weight, width)
            .map_err(|e| converter_err(unit, context, e))
    };

    let (quantity_meters, quantity_kg) = match strategy {
        UnitStrategy::Meters => (quantity, meters_to_kg(quantity)?),
        UnitStrategy::Yards => {
            let meters = DualUnitConverter::yards_to_meters(quantity)
                .map_err(|e| converter_err(unit, context, e))?;
            (meters, meters_to_kg(meters)?)
        }
        UnitStrategy::Pieces => {
            let meters_per_piece = product.meters_per_piece.ok_or_else(|| {
                AppError::validation(format!(
                    "{}：产品 {} 按「匹」计价但缺少每匹米数(meters_per_piece)换算元数据，无法换算米数（拒绝以 0 或猜测值兜底）",
                    context, product.id
                ))
            })?;
            let meters = DualUnitConverter::pieces_to_meters(quantity, meters_per_piece)
                .map_err(|e| converter_err(unit, context, e))?;
            (meters, meters_to_kg(meters)?)
        }
        UnitStrategy::Rolls => {
            // 一卷即一匹的现网口径：按卷换算共用每匹米数列（products 每卷米数列已废弃）
            let meters_per_piece = product.meters_per_piece.ok_or_else(|| {
                AppError::validation(format!(
                    "{}：产品 {} 按「卷」计价但缺少每匹米数(meters_per_piece)换算元数据，无法换算米数（拒绝以 0 或猜测值兜底）",
                    context, product.id
                ))
            })?;
            let meters = DualUnitConverter::rolls_to_meters(quantity, meters_per_piece)
                .map_err(|e| converter_err(unit, context, e))?;
            (meters, meters_to_kg(meters)?)
        }
        UnitStrategy::Kilograms => {
            let (gram_weight, width) = kg_meta()?;
            let meters = DualUnitConverter::kg_to_meters(quantity, gram_weight, width)
                .map_err(|e| converter_err(unit, context, e))?;
            (meters, quantity)
        }
    };
    Ok((quantity_meters, quantity_kg))
}

/// 行计价重量（kg）：实际称重（quantity_kg > 0）优先，否则按单位词表
/// 换算到公斤（米数 × 克重 × 幅宽(m) ÷ 1000）。
///
/// 适用范围（#1777 G2 裁定 + 产品类型权威词表 product_type::FABRIC_TYPES）：
/// - 面料类（坯布/成品布）：必须能取得计价重量——实际称重优先，否则换算；
///   产品缺克重/幅宽等换算元数据即 fail-visible 报错，不静默回退米数计价。
/// - 辅料（product_type::AUXILIARY，无克重概念）：返回 None，调用方沿用 数量×单价，
///   不强制重量计价（辅料按件/条/个计量，没有克重与幅宽元数据）。
pub(crate) fn resolve_pricing_kg(
    quantity: Decimal,
    unit: &str,
    quantity_kg: Option<Decimal>,
    product: &product::Model,
) -> Result<Option<Decimal>, AppError> {
    if product.product_type == crate::models::status::general::product_type::AUXILIARY {
        return Ok(None);
    }
    if let Some(weighed) = quantity_kg {
        if weighed > Decimal::ZERO {
            return Ok(Some(weighed));
        }
        if weighed < Decimal::ZERO {
            return Err(AppError::validation(format!(
                "报价明细重量计价失败：产品 {} 实际称重不能为负（收到 {}），请修正后重试",
                product.id, weighed
            )));
        }
        // weighed == 0：视同未称重，走换算（0 kg 无法计价）
    }
    let (_, kg) = quantity_to_dual_units(quantity, unit, product, "报价明细重量计价失败")?;
    if kg <= Decimal::ZERO {
        return Err(AppError::validation(format!(
            "报价明细重量计价失败：产品 {} 按米数换算出的计价重量为 {}（非正数），无法按重量计价",
            product.id, kg
        )));
    }
    Ok(Some(kg))
}
