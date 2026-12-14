//! 状态机不变量：有限状态空间**穷举证明**（非采样）。
//!
//! 对两个历史缺陷高发区把状态转移收敛为可证明的性质：
//! - 销售订单编辑口 `edit_transition_allowed`：幂等写放行、其余一律拒（白名单当前为空）
//! - 定制订单工艺状态机 `can_transition` / `next_status`：终态封闭、取消为一 phase 汇点、
//!   正向链唯一、词表外 token 一律拒绝
//!
//! 状态空间是有限的（8 与 10 个状态），因此这里是对**全部组合**的断言，
//! 等价于对「转移只发生在声明边集内」这一不变量的小场景形式化证明；
//! 任何一处白名单误放行或终态漏封都会在具体状态对上失败并给出可读反例。

use bingxi_backend::models::status::sales::sales_order;
use bingxi_backend::utils::process_state_machine::{can_transition, next_status};
use std::str::FromStr;

// ===========================================================================
// 一、销售订单编辑口：8×8 全组合
// ===========================================================================

/// 销售订单状态词表自身的不变量：8 个、互不重复、非空。
#[test]
fn sales_order_status_all_is_a_strict_unique_set() {
    assert_eq!(sales_order::ALL.len(), 8, "销售订单状态词表应为 8 个");
    let mut seen = std::collections::HashSet::new();
    for s in sales_order::ALL {
        assert!(!s.is_empty(), "状态 token 不得为空串");
        assert!(seen.insert(*s), "状态 token 不得重复: {}", s);
    }
}

/// 编辑口转移判定穷举：对全部 8×8 状态对断言
/// `allowed == (current == target || 白名单包含 (current,target))`。
/// 当前白名单为空 ⇒ 仅对角线（幂等写）放行，任何真实跳转都被拒。
#[test]
fn sales_edit_transition_is_exactly_idempotent_plus_declared_edges() {
    for &current in sales_order::ALL {
        for &target in sales_order::ALL {
            let expected = target == current
                || sales_order::EDIT_OUT_EDGES
                    .iter()
                    .find(|(from, _)| *from == current)
                    .is_some_and(|(_, targets)| targets.contains(&target));
            assert_eq!(
                sales_order::edit_transition_allowed(current, target),
                expected,
                "编辑口判定与声明语义不符: {} -> {}",
                current,
                target
            );
        }
    }
    // 白名单为空时显式锁定「非对角一律拒绝」这一当期事实
    assert!(
        sales_order::EDIT_OUT_EDGES.is_empty(),
        "本用例期望编辑口白名单为空；若业务新增合法出边须同步更新本断言与权威操作清单"
    );
    for &current in sales_order::ALL {
        for &target in sales_order::ALL {
            if current != target {
                assert!(
                    !sales_order::edit_transition_allowed(current, target),
                    "空白名单下不得放行跳转: {} -> {}",
                    current,
                    target
                );
            }
        }
    }
}

/// 编辑口判定的确定性与词表外输入安全：任意 (current,target) 重复调用结果一致，
/// 且未知 token 只能得到 false（不 panic、不放行）。
#[test]
fn sales_edit_transition_is_deterministic_and_fails_closed_on_unknown_tokens() {
    let samples = ["", "bogus", "change_pending", "DRAFT", "Draft"];
    for &current in sales_order::ALL {
        for &target in sales_order::ALL {
            let once = sales_order::edit_transition_allowed(current, target);
            let twice = sales_order::edit_transition_allowed(current, target);
            assert_eq!(once, twice, "判定必须确定性");
        }
        for unknown in samples {
            assert!(
                !sales_order::edit_transition_allowed(current, unknown),
                "词表外目标态必须拒绝: {} -> {}",
                current,
                unknown
            );
            assert!(
                !sales_order::edit_transition_allowed(unknown, current),
                "词表外当前态必须拒绝: {} -> {}",
                unknown,
                current
            );
        }
    }
}

// ===========================================================================
// 二、定制订单工艺状态机：10×10 全组合
// ===========================================================================

/// 定制订单 10 个状态 token（与权威词表逐字符一致；用枚举 as_str 取得，避免手写漂移）。
fn custom_order_tokens() -> Vec<&'static str> {
    use bingxi_backend::utils::process_state_machine::CustomOrderStatus;
    let variants = [
        CustomOrderStatus::Draft,
        CustomOrderStatus::LabDip,
        CustomOrderStatus::Quotation,
        CustomOrderStatus::YarnPurchasing,
        CustomOrderStatus::Dyeing,
        CustomOrderStatus::Finishing,
        CustomOrderStatus::Delivery,
        CustomOrderStatus::AfterSales,
        CustomOrderStatus::Completed,
        CustomOrderStatus::Cancelled,
    ];
    variants.iter().map(|v| v.as_str()).collect()
}

/// `can_transition` 与「声明的状态机语义」在全部 10×10 组合上逐点等价：
/// - 非法 token（任一端）→ 假
/// - 同一非终态 → 真（幂等重入）；同一终态 → 假
/// - 目标为取消且源非终态 → 真（取消是唯一跨阶段跳转）
/// - 其余仅当目标 == next_status(源) → 真
#[test]
fn custom_order_transition_matches_declared_semantics_exhaustively() {
    use bingxi_backend::utils::process_state_machine::CustomOrderStatus;

    let tokens = custom_order_tokens();
    assert_eq!(tokens.len(), 10, "定制订单状态应为 10 个");

    let terminal = |t: &str| {
        matches!(
            CustomOrderStatus::from_str(t),
            Ok(CustomOrderStatus::Completed | CustomOrderStatus::Cancelled)
        )
    };

    for &from in &tokens {
        for &to in &tokens {
            let expected = if from == to {
                !terminal(from)
            } else if to == CustomOrderStatus::Cancelled.as_str() && !terminal(from) {
                true
            } else {
                next_status(from).map(|n| n.as_str() == to).unwrap_or(false)
            };
            assert_eq!(
                can_transition(from, to),
                expected,
                "状态机判定与声明语义不符: {} -> {}",
                from,
                to
            );
        }
    }
}

/// 终态封闭：Completed/Cancelled 对任何目标（含自身）都不可转移——流程一旦收口不可复活。
#[test]
fn terminal_states_are_fully_closed() {
    use bingxi_backend::utils::process_state_machine::CustomOrderStatus;

    let tokens = custom_order_tokens();
    for terminal in [
        CustomOrderStatus::Completed.as_str(),
        CustomOrderStatus::Cancelled.as_str(),
    ] {
        for &target in &tokens {
            assert!(
                !can_transition(terminal, target),
                "终态 {} 不得再转移，命中目标 {}",
                terminal,
                target
            );
        }
    }
}

/// 正向链唯一且可达：从 Draft 出发，每一步 next_status 都存在且 can_transition 为真，
/// 恰好 8 步到达 Completed；任何跳过中间状态的「越级正向」都被拒。
#[test]
fn forward_chain_is_unique_and_no_leapfrog() {
    use bingxi_backend::utils::process_state_machine::CustomOrderStatus;

    let mut current = CustomOrderStatus::Draft;
    let mut steps = 0;
    while current != CustomOrderStatus::Completed {
        let next = next_status(current.as_str())
            .unwrap_or_else(|_| panic!("非终态 {} 必须有唯一后继", current.as_str()));
        assert!(
            can_transition(current.as_str(), next.as_str()),
            "链上相邻转移必须合法: {} -> {}",
            current.as_str(),
            next.as_str()
        );
        current = next;
        steps += 1;
        assert!(steps <= 10, "正向链步数异常，疑似环");
    }
    assert_eq!(steps, 8, "打样→报价两阶段补齐后，Draft→Completed 恰为 8 步");
}

/// 词表外输入一律拒绝且不 panic。
#[test]
fn unknown_tokens_are_rejected_not_panicking() {
    for unknown in [
        "",
        "bogus",
        "change_pending",
        "DRAFT",
        "Completed ",
        " completed",
    ] {
        assert!(
            !can_transition(unknown, "draft"),
            "非法源必须拒绝: {}",
            unknown
        );
        assert!(
            !can_transition("draft", unknown),
            "非法目标必须拒绝: {}",
            unknown
        );
        assert!(
            next_status(unknown).is_err(),
            "非法状态不得产出后继: {}",
            unknown
        );
    }
}
