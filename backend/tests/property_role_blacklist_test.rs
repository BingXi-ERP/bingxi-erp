//! 角色黑名单不变量（运行期穷举）：print / export / dye_recipe-export 三类禁止矩阵。
//!
//! 历史缺陷族「外部角色越权」：customer/temporary 即使误配 print/export 权限码也必须被拒。
//! 此前黑名单只有静态源码扫描探针（contract_wave7），无运行期行为验证——把
//! `is_role_code_denied` 抽为纯函数后，这里对全角色 × 全动作矩阵穷举：
//!
//! 不变量：
//! - customer/temporary 对 print、export、dye_recipe-export **恒拒**（含 dye_recipe 更严清单）；
//! - dye_recipe-export 比 export 多禁的 6 个内部角色（gm/operator/sales/purchase/
//!   warehouse；角色 31→15 合并：旧 manager 已并入正主 gm，黑名单清单同步改用 gm）在普通 export 下不受影响（清单宽度单调不反超）；
//! - 允许角色（admin 之外的正常内部角色 code 不在黑名单）对 print/export 恒放行；
//! - 非敏感动作（read/create/update/delete）恒放行（黑名单只管 print/export）；
//! - 大小写变体（"Customer"/"CUSTOMER"）不得命中黑名单（role_code 逐字符精确匹配，
//!   假冒大写角色码绕过白名单属权限码层职责，不归黑名单管——但必须确认不误伤）。

use bingxi_backend::middleware::permission::is_role_code_denied;

#[test]
fn external_roles_always_denied_for_print_and_export() {
    for role in ["customer", "temporary"] {
        for action in ["print", "export"] {
            assert!(
                is_role_code_denied(role, "sales_orders", action),
                "外部角色 {role} 的 {action} 必须被拒"
            );
        }
        // dye_recipe 导出同样被拒（customer/temporary 也在更严清单）
        assert!(
            is_role_code_denied(role, "dye_recipe", "export"),
            "外部角色 {role} 的 dye_recipe 导出必须被拒"
        );
    }
}

#[test]
fn dye_recipe_export_denies_more_roles_than_plain_export() {
    // dye_recipe 更严清单独有角色：普通 export 放行、dye_recipe export 拒绝
    for role in ["gm", "operator", "sales", "purchase", "warehouse"] {
        assert!(
            !is_role_code_denied(role, "sales_orders", "export"),
            "内部角色 {role} 的普通 export 不受 dye_recipe 清单影响"
        );
        assert!(
            is_role_code_denied(role, "dye_recipe", "export"),
            "内部角色 {role} 的 dye_recipe 导出必须被拒（仅配方主管可导）"
        );
    }
}

#[test]
fn allowed_roles_pass_print_and_export() {
    // 不在黑名单内的正常内部角色 code
    for role in [
        "qc_manager",
        "dyeing_master",
        "production_manager",
        "admin_role",
    ] {
        for action in ["print", "export"] {
            assert!(
                !is_role_code_denied(role, "sales_orders", action),
                "内部角色 {role} 的 {action} 不得被黑名单误伤"
            );
        }
    }
}

#[test]
fn non_sensitive_actions_never_denied_by_role_blacklist() {
    // 黑名单只管 print/export：读/写/审批/删除等动作不在此层拒绝
    for role in ["customer", "temporary", "gm", "operator"] {
        for action in ["read", "create", "update", "delete", "approve"] {
            assert!(
                !is_role_code_denied(role, "sales_orders", action),
                "角色 {role} 的 {action} 不应被 print/export 黑名单拒绝（越权由权限码层管）"
            );
        }
    }
}

#[test]
fn role_code_matching_is_exact_not_case_insensitive() {
    // role_code 逐字符精确匹配：大写变体不命中黑名单（不误伤），但也不代表放行权限码
    for variant in ["Customer", "CUSTOMER", "Temporary"] {
        assert!(
            !is_role_code_denied(variant, "sales_orders", "print"),
            "大写变体 {variant} 不在黑名单字面量内（角色 code 写侧为小写，此变体不会出现）"
        );
    }
}
