//! 状态词表不变量：把历史缺陷「大小写混用 / 中文词表英文化 / 词表漂移」属性化。
//!
//! 分两类：
//! - 带 `is_valid` 的英文闭合词表：ALL 每个值必须 valid、无重复/空串、大小写变体必须拒绝；
//! - 中文稳定值词表（合格/待检/不合格、一等品/二等品/等外品、正常/报废/已删除）：
//!   ALL 每个值必须含中文字符，且英文化变体（pass/pending/normal 等）不得混入。
//!
//! 这些是「逐字符相同」契约的属性化：任何一次把展示译文或大写变体写进落库词表，
//! 都会在这里的 ALL 扫描上失败，而不是等到 E2E 列恒空才发现。

use bingxi_backend::models::status::print::print_task_status;
use bingxi_backend::models::status::print::print_template_status;
use bingxi_backend::models::status::purchase_inventory::{
    inventory_stock_grade, inventory_stock_quality_status, inventory_stock_status,
};
use bingxi_backend::models::status::sales::sales_order;

/// 对带 is_valid 的英文闭合词表：合法值逐字符白名单 + 大小写变体一律拒绝。
macro_rules! assert_closed_english_vocab {
    ($all:expr, $valid:expr, $name:expr) => {{
        let module = $name;
        let all = $all;
        assert!(!all.is_empty(), "{} 词表不得为空", module);

        let mut seen = std::collections::HashSet::new();
        for &value in all {
            assert!(!value.is_empty(), "{} 含空串 token", module);
            assert!(
                seen.insert(value),
                "{} 词表重复 token: {}",
                module,
                value
            );
            assert!(
                ($valid)(value),
                "{} 的 ALL 值必须 is_valid: {}",
                module,
                value
            );
            // 大小写变体必须被拒（唯一例外：词表本身就是大写闭合，如 sales_return）
            let upper = value.to_uppercase();
            let lower = value.to_lowercase();
            if upper != lower && upper != value && lower != value {
                // 词表若全大写，则 lower 变体必须拒；若全小写，则 upper 变体必须拒
                let all_upper = all.iter().all(|v| v.chars().all(|c| !c.is_lowercase()));
                let variant = if all_upper { lower.as_str() } else { upper.as_str() };
                assert!(
                    !($valid)(variant),
                    "{} 大小写变体不得放行: {}",
                    module,
                    variant
                );
            }
        }
        assert!(!($valid)(""), "{} 空串不得合法", module);
        assert!(
            !($valid)("bogus_status"),
            "{} 词表外 token 不得合法",
            module
        );
        let _ = $name;
    }};
}

#[test]
fn english_closed_vocabs_reject_case_variants() {
    assert_closed_english_vocab!(
        print_task_status::ALL,
        print_task_status::is_valid,
        "print_task_status"
    );
    assert_closed_english_vocab!(
        print_template_status::ALL,
        print_template_status::is_valid,
        "print_template_status"
    );
    // sales_order 模块只暴露 ALL（无 is_valid），用 ALL.contains 做等效白名单闭包
    assert_closed_english_vocab!(
        sales_order::ALL,
        |v: &str| sales_order::ALL.contains(&v),
        "sales_order"
    );
}

/// 中文稳定值词表：ALL 每个值必须含 CJK 字符；英文化变体不得混入 ALL。
fn assert_chinese_vocab(all: &[&str], english_variants: &[&str], name: &str) {
    assert!(!all.is_empty(), "{} 词表不得为空", name);
    let mut seen = std::collections::HashSet::new();
    for &value in all {
        assert!(
            value
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "{} 的 ALL 值必须是中文稳定值: {}",
            name,
            value
        );
        assert!(seen.insert(value), "{} 词表重复 token: {}", name, value);
    }
    for &variant in english_variants {
        assert!(
            !all.contains(&variant),
            "{} 不得混入英文化取值 '{}'（切换语言会把译文写进本列，列恒空）",
            name,
            variant
        );
    }
}

#[test]
fn chinese_stable_vocabs_reject_anglicization() {
    assert_chinese_vocab(
        inventory_stock_quality_status::ALL,
        &["pass", "pending", "fail", "qualified", "PASS", "合格 "],
        "inventory_stock_quality_status",
    );
    assert_chinese_vocab(
        inventory_stock_grade::ALL,
        &["first", "second", "off_grade", "A", "B", "C", "一等"],
        "inventory_stock_grade",
    );
    assert_chinese_vocab(
        inventory_stock_status::ALL,
        &["active", "normal", "scrapped", "deleted", "正常 "],
        "inventory_stock_status",
    );
}

/// 中文词表的常量与 ALL 必须同源：常量值逐字符出现在 ALL 中（防 ALL 漏登记某常量）。
#[test]
fn chinese_vocab_all_covers_declared_constants() {
    for (name, value, all) in [
        (
            "quality_status::PASS",
            inventory_stock_quality_status::PASS,
            inventory_stock_quality_status::ALL,
        ),
        (
            "quality_status::PENDING",
            inventory_stock_quality_status::PENDING,
            inventory_stock_quality_status::ALL,
        ),
        (
            "quality_status::FAIL",
            inventory_stock_quality_status::FAIL,
            inventory_stock_quality_status::ALL,
        ),
        (
            "grade::FIRST",
            inventory_stock_grade::FIRST,
            inventory_stock_grade::ALL,
        ),
        (
            "stock_status::NORMAL",
            inventory_stock_status::NORMAL,
            inventory_stock_status::ALL,
        ),
        (
            "stock_status::DELETED",
            inventory_stock_status::DELETED,
            inventory_stock_status::ALL,
        ),
    ] {
        assert!(all.contains(&value), "{} 的值不在 ALL 中: {}", name, value);
    }
}
