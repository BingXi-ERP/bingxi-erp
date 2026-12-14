//! 状态词表不变量：textile_safety 域 21 个闭合词表（历史缺陷族「词表漂移/大小写混用/空串混入」）。
//!
//! 合规域（纺织品安全）的状态词表此前零属性测试覆盖。这些是「逐字符相同」契约：
//! 任何一次把展示译文、大小写变体或空串写进落库词表，都会在这里的 ALL 扫描上失败，
//! 而不是等到送检单状态漂移、DB CHECK 拒绝才在 E2E 发现。
//!
//! 每个词表的通用不变量：
//! - ALL 非空、无重复、无空串；
//! - ALL 的每个值都 is_valid（正向闭包）；
//! - 空串、大小写变体、任意随机串一律拒绝（反向拒绝面）。

use bingxi_backend::models::status::textile_safety::{
    export_market, export_requirement_type, oeko_tex_class, report_acceptance_status,
    report_adoption_reason, report_element_code, sampling_color_role, submission_status,
    textile_basis_standard, textile_check_kind, textile_comparator, textile_contact_type,
    textile_end_user_group, textile_exemption_tag, textile_fastness_grade, textile_flag_value,
    textile_item_kind, textile_item_source, textile_product_form, textile_safety_category,
    textile_verdict,
};

/// 对单个闭合词表断言通用不变量：非空、无重复、无空串、ALL⊆valid、拒绝空串/大小写变体/随机串。
macro_rules! assert_vocab_invariants {
    ($all:expr, $valid:expr, $name:expr) => {{
        let name = $name;
        let all = $all;
        assert!(!all.is_empty(), "{} 词表不得为空", name);

        let mut seen = std::collections::HashSet::new();
        for &value in all {
            assert!(!value.is_empty(), "{} 含空串 token", name);
            assert!(seen.insert(value), "{} 词表重复 token: {}", name, value);
            assert!(
                ($valid)(value),
                "{} 的 ALL 值必须 is_valid: {}",
                name,
                value
            );

            // 大小写变体必须被拒（词表若全大写则拒小写，全小写则拒大写，混合则两种都试）
            let upper = value.to_uppercase();
            let lower = value.to_lowercase();
            if upper != lower {
                if upper != value {
                    assert!(
                        !($valid)(&upper),
                        "{} 的大写变体不得放行: {}",
                        name,
                        upper
                    );
                }
                if lower != value {
                    assert!(
                        !($valid)(&lower),
                        "{} 的小写变体不得放行: {}",
                        name,
                        lower
                    );
                }
            }
        }

        // 拒绝面：空串与随机串恒 false
        assert!(!($valid)(""), "{} 空串不得合法", name);
        assert!(
            !($valid)("__bogus_status__"),
            "{} 随机串不得合法",
            name
        );
    }};
}

#[test]
fn textile_safety_vocab_invariants_hold() {
    assert_vocab_invariants!(
        textile_safety_category::ALL,
        textile_safety_category::is_valid,
        "textile_safety_category"
    );
    assert_vocab_invariants!(
        textile_end_user_group::ALL,
        textile_end_user_group::is_valid,
        "textile_end_user_group"
    );
    assert_vocab_invariants!(
        textile_contact_type::ALL,
        textile_contact_type::is_valid,
        "textile_contact_type"
    );
    assert_vocab_invariants!(
        textile_product_form::ALL,
        textile_product_form::is_valid,
        "textile_product_form"
    );
    assert_vocab_invariants!(
        textile_exemption_tag::ALL,
        textile_exemption_tag::is_valid,
        "textile_exemption_tag"
    );
    assert_vocab_invariants!(
        textile_verdict::ALL,
        textile_verdict::is_valid,
        "textile_verdict"
    );
    assert_vocab_invariants!(
        textile_item_kind::ALL,
        textile_item_kind::is_valid,
        "textile_item_kind"
    );
    assert_vocab_invariants!(
        textile_comparator::ALL,
        textile_comparator::is_valid,
        "textile_comparator"
    );
    assert_vocab_invariants!(
        textile_fastness_grade::ALL,
        textile_fastness_grade::is_valid,
        "textile_fastness_grade"
    );
    assert_vocab_invariants!(
        textile_flag_value::ALL,
        textile_flag_value::is_valid,
        "textile_flag_value"
    );
    assert_vocab_invariants!(
        submission_status::ALL,
        submission_status::is_valid,
        "submission_status"
    );
    assert_vocab_invariants!(
        report_acceptance_status::ALL,
        report_acceptance_status::is_valid,
        "report_acceptance_status"
    );
    assert_vocab_invariants!(
        report_element_code::ALL,
        report_element_code::is_valid,
        "report_element_code"
    );
    assert_vocab_invariants!(
        report_adoption_reason::ALL,
        report_adoption_reason::is_valid,
        "report_adoption_reason"
    );
    assert_vocab_invariants!(
        sampling_color_role::ALL,
        sampling_color_role::is_valid,
        "sampling_color_role"
    );
    assert_vocab_invariants!(export_market::ALL, export_market::is_valid, "export_market");
    assert_vocab_invariants!(
        oeko_tex_class::ALL,
        oeko_tex_class::is_valid,
        "oeko_tex_class"
    );
    assert_vocab_invariants!(
        export_requirement_type::ALL,
        export_requirement_type::is_valid,
        "export_requirement_type"
    );
    assert_vocab_invariants!(
        textile_check_kind::ALL,
        textile_check_kind::is_valid,
        "textile_check_kind"
    );
    assert_vocab_invariants!(
        textile_basis_standard::ALL,
        textile_basis_standard::is_valid,
        "textile_basis_standard"
    );
    assert_vocab_invariants!(
        textile_item_source::ALL,
        textile_item_source::is_valid,
        "textile_item_source"
    );
}
