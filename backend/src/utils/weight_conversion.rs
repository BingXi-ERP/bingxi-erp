//! 纺织面料全幅重量换算（测试方口径：按行业标准全幅换算）。
//!
//! - 重量kg = 米数 × 克重g/m² × 幅宽m ÷ 1000
//! - 每公斤米数 = 1000 ÷ (克重 × 幅宽m)
//! - 每米价 = 每公斤价 × 克重 × 幅宽m ÷ 1000
//!
//! 全部用 Decimal 精确计算（不经 f64 中转），非法输入与非正值 fail-closed 返回错误。

use rust_decimal::Decimal;

fn positive(value: Decimal, label: &str) -> Result<Decimal, String> {
    if value <= Decimal::ZERO {
        Err(format!("{label}必须大于 0"))
    } else {
        Ok(value)
    }
}

/// 产品主档幅宽单位为 cm，换算为米（全幅公式入参用米）
pub fn width_cm_to_meters(width_cm: Decimal) -> Result<Decimal, String> {
    Ok(positive(width_cm, "幅宽")? / Decimal::from(100))
}

/// 重量kg = 米数 × 克重g/m² × 幅宽m ÷ 1000
pub fn theoretical_weight_kg(
    meters: Decimal,
    gram_weight: Decimal,
    width_meters: Decimal,
) -> Result<Decimal, String> {
    let m = positive(meters, "米数")?;
    let g = positive(gram_weight, "克重")?;
    let w = positive(width_meters, "幅宽")?;
    Ok(((m * g * w) / Decimal::from(1000)).round_dp(2))
}

/// 每公斤米数 = 1000 ÷ (克重 × 幅宽m)
pub fn meters_per_kg(gram_weight: Decimal, width_meters: Decimal) -> Result<Decimal, String> {
    let g = positive(gram_weight, "克重")?;
    let w = positive(width_meters, "幅宽")?;
    Ok((Decimal::from(1000) / (g * w)).round_dp(4))
}

/// 每米价 = 每公斤价 × 克重 × 幅宽m ÷ 1000
pub fn price_per_meter(
    price_per_kg: Decimal,
    gram_weight: Decimal,
    width_meters: Decimal,
) -> Result<Decimal, String> {
    let p = positive(price_per_kg, "每公斤价")?;
    let g = positive(gram_weight, "克重")?;
    let w = positive(width_meters, "幅宽")?;
    Ok(((p * g * w) / Decimal::from(1000)).round_dp(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decs;

    #[test]
    fn width_cm_to_m() {
        assert_eq!(width_cm_to_meters(decs!(150)).unwrap(), decs!(1.5));
        assert_eq!(width_cm_to_meters(decs!(160.5)).unwrap(), decs!(1.605));
    }

    #[test]
    fn weight_kg_formula() {
        assert_eq!(
            theoretical_weight_kg(decs!(100), decs!(200), decs!(1.5)).unwrap(),
            decs!(30)
        );
        assert_eq!(
            theoretical_weight_kg(decs!(40.5), decs!(180), decs!(1.6)).unwrap(),
            decs!(11.66)
        );
    }

    #[test]
    fn meters_per_kg_formula() {
        assert_eq!(meters_per_kg(decs!(250), decs!(2)).unwrap(), decs!(2));
        assert_eq!(
            meters_per_kg(decs!(200), decs!(1.5)).unwrap(),
            decs!(3.3333)
        );
    }

    #[test]
    fn price_per_meter_formula() {
        assert_eq!(
            price_per_meter(decs!(20), decs!(200), decs!(1.5)).unwrap(),
            decs!(6)
        );
        assert_eq!(
            price_per_meter(decs!(35.5), decs!(180), decs!(1.6)).unwrap(),
            decs!(10.22)
        );
    }

    #[test]
    fn non_positive_and_invalid_fail_closed() {
        assert!(theoretical_weight_kg(Decimal::ZERO, decs!(200), decs!(1.5)).is_err());
        assert!(meters_per_kg(decs!(200), Decimal::ZERO).is_err());
        assert!(price_per_meter(decs!(20), Decimal::NEGATIVE_ONE, decs!(1.5)).is_err());
    }
}
