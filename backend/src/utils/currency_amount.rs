//! 金额按币种管理主档（symbol + name）展示格式化（测试方口径）。
//!
//! 口径：`¥1,130.00（人民币）`、`$/美元`、`€/欧元` 等，符号与币种名称取自同一币种主数据
//! 记录，不得只换符号不换单位；symbol/name 缺省时不伪造符号或单位名称。
//! 金额部分由调用方先用 Decimal 精确格式化传入（本函数不引入 f64 中转）。

/// 组装「符号 + 已格式化金额 + （币种名称）」文本。
pub fn format_currency_amount(
    amount_text: &str,
    symbol: Option<&str>,
    name: Option<&str>,
) -> String {
    let prefix = symbol
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("");
    let unit = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| format!("（{n}）"))
        .unwrap_or_default();
    format!("{prefix}{amount_text}{unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cny_symbol_and_name() {
        assert_eq!(
            format_currency_amount("1,130.00", Some("¥"), Some("人民币")),
            "¥1,130.00（人民币）"
        );
    }

    #[test]
    fn usd_eur_switch_both_symbol_and_unit() {
        assert_eq!(
            format_currency_amount("12.50", Some("$"), Some("美元")),
            "$12.50（美元）"
        );
        assert_eq!(
            format_currency_amount("0.00", Some("€"), Some("欧元")),
            "€0.00（欧元）"
        );
    }

    #[test]
    fn missing_symbol_or_name_not_fabricated() {
        assert_eq!(format_currency_amount("100.00", None, None), "100.00");
        assert_eq!(format_currency_amount("100.00", Some("¥"), None), "¥100.00");
        assert_eq!(
            format_currency_amount("100.00", None, Some("人民币")),
            "100.00（人民币）"
        );
    }
}
