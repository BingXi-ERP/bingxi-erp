//! 数据范围行级门不变量：读/写两侧归属判定的穷举证明。
//!
//! 历史缺陷族：数据范围越权批量修复——"列表能看、详情 403"、"self/dept
//! 点一次导出拿全库"、"读路径漏注入 scope"等，全部源于行级门判定与声明语义分叉。
//!
//! 把两个纯函数门收敛为可穷举的性质（输入空间有限：3 种 scope × owner 关系 ×
//! 成员集合状态 × 交叉维度）：
//!
//! 读门 `check_resource_owner_by_member_scope`：
//! - All 恒真（读侧与列表同宽）
//! - Dept：本人行恒可见；他人行仅当归属人 ∈ 成员集合；无主行恒拒
//! - Self_：仅本人行
//! - 单调性：Self_ 可见 ⇒ Dept 可见 ⇒ All 可见（可见集逐级放大）
//!
//! 写门 `check_resource_write_owner`（用户 2026-10-02 方案 A：读可 All、写须 owner
//! 或显式代操作键）：
//! - 本人行恒可写（三种 scope 一致）
//! - 跨 owner 写：All 需 behalf_granted；Dept 需资源部门 ∈ 可见部门；Self_ 恒拒
//! - 严格性：写门可见集 ⊆ 读门可见集（写不能比读宽）

use bingxi_backend::utils::data_scope::{
    DataScope, DataScopeContext, check_resource_owner_by_member_scope, check_resource_write_owner,
};

fn ctx(scope: DataScope, user_id: i32, dept_ids: Vec<i32>, members: Vec<i32>) -> DataScopeContext {
    DataScopeContext {
        scope,
        user_id,
        department_id: None,
        dept_ids,
        dept_member_user_ids: members,
    }
}

/// 全部 3 scope × {本人行, 同部门他人行, 跨部门他人行, 无主行} 的读门穷举，
/// 断言与白盒语义逐点等价。
#[test]
fn read_gate_matches_declared_semantics_exhaustively() {
    let user = 100;
    let mate = 101; // 同部门（成员集合内）他人
    let outsider = 200; // 跨部门他人

    let cases = [
        // (scope, dept_ids, members, owner, expected)
        (DataScope::All, vec![1], vec![user, mate], Some(user), true),
        (
            DataScope::All,
            vec![1],
            vec![user, mate],
            Some(outsider),
            true,
        ),
        (DataScope::All, vec![1], vec![user, mate], None, true),
        (DataScope::Dept, vec![1], vec![user, mate], Some(user), true),
        (DataScope::Dept, vec![1], vec![user, mate], Some(mate), true),
        (
            DataScope::Dept,
            vec![1],
            vec![user, mate],
            Some(outsider),
            false,
        ),
        (DataScope::Dept, vec![1], vec![user, mate], None, false),
        // 成员集合为空：退化为仅本人（与列表侧守卫同款）
        (DataScope::Dept, vec![1], vec![], Some(user), true),
        (DataScope::Dept, vec![1], vec![], Some(mate), false),
        (
            DataScope::Self_,
            vec![1],
            vec![user, mate],
            Some(user),
            true,
        ),
        (
            DataScope::Self_,
            vec![1],
            vec![user, mate],
            Some(mate),
            false,
        ),
        (
            DataScope::Self_,
            vec![1],
            vec![user, mate],
            Some(outsider),
            false,
        ),
        (DataScope::Self_, vec![1], vec![user, mate], None, false),
    ];
    for (i, (scope, dept_ids, members, owner, expected)) in cases.iter().enumerate() {
        let c = ctx(scope.clone(), user, dept_ids.clone(), members.clone());
        assert_eq!(
            check_resource_owner_by_member_scope(&c, *owner),
            *expected,
            "case #{i}: scope={scope:?} owner={owner:?} members={members:?}"
        );
    }
}

/// 读门单调性：Self_ 可见 ⇒ Dept 可见 ⇒ All 可见（可见集逐级放大，对任意 owner 成立）。
#[test]
fn read_gate_visibility_is_monotonic() {
    let owners = [Some(100), Some(101), Some(200), None];
    for &owner in &owners {
        let self_c = ctx(DataScope::Self_, 100, vec![1], vec![100]);
        let dept_c = ctx(DataScope::Dept, 100, vec![1], vec![100, 101]);
        let all_c = ctx(DataScope::All, 100, vec![1], vec![100, 101]);

        let s = check_resource_owner_by_member_scope(&self_c, owner);
        let d = check_resource_owner_by_member_scope(&dept_c, owner);
        let a = check_resource_owner_by_member_scope(&all_c, owner);
        assert!(
            s <= d && d <= a,
            "可见集必须单调放大 owner={owner:?}: self={s} dept={d} all={a}"
        );
    }
}

/// 写门穷举：本人行恒可写；跨 owner 写按方案 A——All 需代操作键、Dept 需部门可见、Self_ 恒拒。
#[test]
fn write_gate_matches_plan_a_exhaustively() {
    let user = 100;
    let outsider = 200;

    let cases = [
        // 本人行：三种 scope 恒可写（behalf 无论授予与否）
        (DataScope::All, Some(100), Some(1), false, true),
        (DataScope::Dept, Some(100), Some(1), false, true),
        (DataScope::Self_, Some(100), Some(1), false, true),
        // 跨 owner：All 需 behalf_granted
        (DataScope::All, Some(outsider), Some(1), false, false),
        (DataScope::All, Some(outsider), Some(1), true, true),
        // 跨 owner：Dept 需资源部门 ∈ 可见部门集合
        (DataScope::Dept, Some(outsider), Some(1), false, true),
        (DataScope::Dept, Some(outsider), Some(9), false, false),
        // 跨 owner：Self_ 恒拒
        (DataScope::Self_, Some(outsider), Some(1), false, false),
        (DataScope::Self_, Some(outsider), Some(1), true, false),
        // 无主行：读门已拒，写门同样拒（除 All+behalf）
        (DataScope::Dept, None, Some(1), false, false),
        (DataScope::Self_, None, Some(1), false, false),
    ];
    for (i, (scope, owner, dept, behalf, expected)) in cases.iter().enumerate() {
        let c = ctx(scope.clone(), user, vec![1], vec![user, 101]);
        assert_eq!(
            check_resource_write_owner(&c, *owner, *dept, *behalf),
            *expected,
            "case #{i}: scope={scope:?} owner={owner:?} dept={dept:?} behalf={behalf}"
        );
    }
}

/// 写门严格性：对同一资源，写门放行 ⇒ 读门放行（写不能比读宽）。
/// 对 (scope, owner, dept, behalf) 的全组合穷举。
#[test]
fn write_gate_is_never_wider_than_read_gate() {
    let scopes = [DataScope::All, DataScope::Dept, DataScope::Self_];
    let owners = [Some(100), Some(101), Some(200), None];
    let depts = [Some(1), Some(9), None];

    for scope in &scopes {
        for &owner in &owners {
            for &dept in &depts {
                for &behalf in &[true, false] {
                    // dept 用户视角：可见成员集合 {100,101}，可见部门 {1}
                    let read_c = ctx(scope.clone(), 100, vec![1], vec![100, 101]);
                    let write_c = ctx(scope.clone(), 100, vec![1], vec![100, 101]);
                    let can_read = check_resource_owner_by_member_scope(&read_c, owner);
                    let can_write = check_resource_write_owner(&write_c, owner, dept, behalf);
                    if can_write {
                        assert!(
                            can_read,
                            "写门不得比读门宽: scope={scope:?} owner={owner:?} dept={dept:?} behalf={behalf}"
                        );
                    }
                }
            }
        }
    }
}

/// parse_scope 的容错语义：合法三值不区分大小写；未知值回退 Self_（fail-closed，
/// 不得回退 All——否则脏数据角色静默获得全库可见）。
#[test]
fn parse_scope_falls_back_to_self_not_all() {
    use bingxi_backend::utils::data_scope::DataScope;

    assert_eq!(DataScope::parse_scope("all"), DataScope::All);
    assert_eq!(DataScope::parse_scope("dept"), DataScope::Dept);
    assert_eq!(DataScope::parse_scope("self"), DataScope::Self_);
    assert_eq!(DataScope::parse_scope("ALL"), DataScope::All);
    assert_eq!(DataScope::parse_scope("Dept"), DataScope::Dept);
    // fail-closed：脏数据回退最小可见域
    assert_eq!(DataScope::parse_scope("bogus"), DataScope::Self_);
    assert_eq!(DataScope::parse_scope(""), DataScope::Self_);
}

// ===========================================================================
// 旧读门 `check_resource_owner`（按资源部门列判定）：活跃调用点覆盖
// ar_reconciliation / ar_verification / crm_customer 等 handler 的单行归属门。
// 与 member_scope 版本的关键差异：Dept 分支看资源自身 department_id（∈ 可见部门），
// 无部门列时拒；Self_ 分支相同；无主行恒拒。
// ===========================================================================

#[test]
fn legacy_read_gate_matches_declared_semantics_exhaustively() {
    use bingxi_backend::utils::data_scope::check_resource_owner;

    let user = 100;
    let cases = [
        // (scope, owner, resource_dept, expected)
        // All 恒真
        (DataScope::All, Some(user), Some(1), true),
        (DataScope::All, Some(200), Some(9), true),
        (DataScope::All, None, None, true),
        // Dept：资源部门 ∈ 可见部门集合 {1,2}
        (DataScope::Dept, Some(user), Some(1), true), // 本部门本人行
        (DataScope::Dept, Some(200), Some(1), true),  // 本部门他人行
        (DataScope::Dept, Some(user), Some(2), true), // 兼职/子部门
        (DataScope::Dept, Some(user), Some(9), false), // 跨部门
        (DataScope::Dept, Some(user), None, false),   // 无部门列拒
        (DataScope::Dept, None, Some(1), false),      // 无主行拒
        // Self_：仅本人行，部门列不影响
        (DataScope::Self_, Some(user), Some(1), true),
        (DataScope::Self_, Some(user), Some(9), true), // 跨部门本人行仍可见
        (DataScope::Self_, Some(200), Some(1), false),
        (DataScope::Self_, None, Some(1), false),
    ];
    for (i, (scope, owner, dept, expected)) in cases.iter().enumerate() {
        let c = ctx(scope.clone(), user, vec![1, 2], vec![100, 101]);
        assert_eq!(
            check_resource_owner(&c, *owner, *dept),
            *expected,
            "case #{i}: scope={scope:?} owner={owner:?} dept={dept:?}"
        );
    }
}

/// 旧读门单调性：Self_ 可见 ⇒ Dept 可见 ⇒ All 可见（owner 与部门全组合）。
#[test]
fn legacy_read_gate_visibility_is_monotonic() {
    use bingxi_backend::utils::data_scope::check_resource_owner;

    for &owner in &[Some(100), Some(200), None] {
        for &dept in &[Some(1), None] {
            let self_c = ctx(DataScope::Self_, 100, vec![1, 2], vec![100]);
            let dept_c = ctx(DataScope::Dept, 100, vec![1, 2], vec![100]);
            let all_c = ctx(DataScope::All, 100, vec![1, 2], vec![100]);

            let s = check_resource_owner(&self_c, owner, dept);
            let d = check_resource_owner(&dept_c, owner, dept);
            let a = check_resource_owner(&all_c, owner, dept);
            assert!(
                s <= d && d <= a,
                "旧读门可见集必须单调放大 owner={owner:?} dept={dept:?}: self={s} dept={d} all={a}"
            );
        }
    }
}
