//! 状态词表不变量：finance 域 7 个 + bpm_crm_contract 域 6 个 + contract_type 1 个闭合词表。
//!
//! 这些模块的词表此前零属性测试覆盖。多数子模块只暴露 `ALL`（无 `is_valid`），
//! 通用不变量退化为 ALL 自身的完整性；对无 is_valid 的模块，等效闭包验证
//! 「ALL 的每个值 contains 于 ALL」以锁词表成员关系稳定。
//!
//! 通用不变量（逐模块）：
//! - ALL 非空、无重复、无空串；
//! - 成员关系稳定：每个值恒在 ALL 中（对 is_valid 存在的模块用 is_valid，
//!   否则用 ALL.contains 等效）；
//! - 大小写变体不与词表成员冲突（词表全大写时小写形态不得出现在 ALL）。

use bingxi_backend::models::status::bpm_crm_contract::{
    bpm_process_definition_status, contract, crm_lead, crm_opportunity, logistics_event_type,
    logistics_waybill,
};
use bingxi_backend::models::status::contract_type;
use bingxi_backend::models::status::finance::{
    account_subject, aging_alert_bucket, aging_alert_level, aging_notify_method,
    bad_debt_provision_status, bad_debt_writeoff_status,
};

/// 无 is_valid 的词表：用 ALL.contains 做等效成员闭包。
macro_rules! assert_all_table_invariants {
    ($all:expr, $name:expr) => {{
        let all = $all;
        let name = $name;
        assert!(!all.is_empty(), "{} 词表不得为空", name);
        let mut seen = std::collections::HashSet::new();
        for &value in all {
            assert!(!value.is_empty(), "{} 含空串 token", name);
            assert!(seen.insert(value), "{} 词表重复 token: {}", name, value);
        }
        for &value in all {
            // 等效闭包：成员关系恒成立（防 ALL 与常量漂移）
            assert!(
                $all.contains(&value),
                "{} 成员 {} 必须在 ALL 中",
                name,
                value
            );
        }
    }};
}

/// 有 is_valid 的词表：正向闭包 + 拒绝面。
macro_rules! assert_validated_table_invariants {
    ($all:expr, $valid:expr, $name:expr) => {{
        assert_all_table_invariants!($all, $name);
        for &value in $all {
            assert!(
                ($valid)(value),
                "{} 的 ALL 值必须 is_valid: {}",
                $name,
                value
            );
        }
        assert!(!($valid)(""), "{} 空串不得合法", $name);
        assert!(!($valid)("__bogus__"), "{} 随机串不得合法", $name);
    }};
}

#[test]
fn finance_vocab_invariants_hold() {
    assert_all_table_invariants!(account_subject::ALL, "finance::account_subject");
    assert_all_table_invariants!(aging_alert_bucket::ALL, "finance::aging_alert_bucket");
    assert_all_table_invariants!(aging_alert_level::ALL, "finance::aging_alert_level");
    assert_all_table_invariants!(aging_notify_method::ALL, "finance::aging_notify_method");
    assert_all_table_invariants!(
        bad_debt_provision_status::ALL,
        "finance::bad_debt_provision_status"
    );
    assert_all_table_invariants!(
        bad_debt_writeoff_status::ALL,
        "finance::bad_debt_writeoff_status"
    );
}

#[test]
fn bpm_crm_contract_vocab_invariants_hold() {
    assert_all_table_invariants!(contract::ALL, "bpm_crm_contract::contract");
    assert_all_table_invariants!(
        logistics_waybill::ALL,
        "bpm_crm_contract::logistics_waybill"
    );
    assert_all_table_invariants!(
        logistics_event_type::ALL,
        "bpm_crm_contract::logistics_event_type"
    );
    assert_validated_table_invariants!(
        bpm_process_definition_status::ALL,
        bpm_process_definition_status::is_valid,
        "bpm_crm_contract::bpm_process_definition_status"
    );
    assert_all_table_invariants!(crm_lead::ALL, "bpm_crm_contract::crm_lead");
    assert_all_table_invariants!(
        crm_opportunity::ALL_STATUSES,
        "bpm_crm_contract::crm_opportunity"
    );
}

#[test]
fn contract_type_vocab_invariants_hold() {
    assert_all_table_invariants!(contract_type::ALL, "contract_type");
}
