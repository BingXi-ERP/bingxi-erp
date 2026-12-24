//! 属性测试：五维追溯单据号检索的类型校验不变量。
//!
//! 背景：by-bill 端点支持 10 种单据类型（销售/出货/运单/客户编码/采购/生产/
//! 质检/退货/应收/凭证），类型集合是单一事实来源；不在集合内的类型必须被拒
//! （否则派生出任何角色都授予不了的死键或全表扫）。本锁枚举输入空间断言合法集
//! 恰好 10 个且闭合。

use bingxi_backend::services::business_trace_service::{
    TRACE_BILL_KINDS, is_valid_trace_bill_kind,
};

#[test]
fn bill_kind_set_is_exactly_ten_named_values() {
    assert_eq!(TRACE_BILL_KINDS.len(), 10, "单据类型必须恰好 10 种");
    for kind in TRACE_BILL_KINDS {
        assert!(
            is_valid_trace_bill_kind(kind),
            "注册表内类型 {kind} 应判合法"
        );
        assert!(!kind.is_empty(), "类型名不得为空");
        assert!(
            kind.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "类型名 {kind} 应只含小写字母与下划线"
        );
    }
    // 去重
    let mut seen = std::collections::BTreeSet::new();
    for k in TRACE_BILL_KINDS {
        assert!(seen.insert(*k), "重复的单据类型：{k}");
    }
}

#[test]
fn arbitrary_unknown_kinds_are_rejected() {
    let mut rng: u64 = 0x5eed_1555;
    let alphabet: Vec<char> = "abcdefghijklmnopqrstuvwxyz_-0123456789".chars().collect();
    let mut rejected = 0;
    for _ in 0..1000 {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let len = (rng % 40) as usize + 1;
        let mut s = String::new();
        for _ in 0..len {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            s.push(alphabet[(rng as usize) % alphabet.len()]);
        }
        // 随机串要么恰好等于某个合法类型（概率极低但需承认），要么判非法
        let expected = TRACE_BILL_KINDS.contains(&s.as_str());
        assert_eq!(
            is_valid_trace_bill_kind(&s),
            expected,
            "判定应与注册表一致：{s}"
        );
        if !expected {
            rejected += 1;
        }
    }
    assert!(
        rejected > 900,
        "随机输入绝大多数应被拒绝（实际 {rejected}/1000）"
    );
}

#[test]
fn near_miss_variants_are_rejected() {
    for kind in TRACE_BILL_KINDS {
        let upper = kind.to_uppercase();
        assert!(
            !is_valid_trace_bill_kind(&upper),
            "大小写变体 {upper} 不应判合法（避免派生键漂移）"
        );
        let spaced = format!(" {kind} ");
        assert!(
            !is_valid_trace_bill_kind(&spaced),
            "带空格变体 {spaced:?} 不应判合法"
        );
        let prefixed = format!("{kind}_v2");
        assert!(
            !is_valid_trace_bill_kind(&prefixed),
            "未注册后缀变体 {prefixed} 不应判合法"
        );
    }
}
