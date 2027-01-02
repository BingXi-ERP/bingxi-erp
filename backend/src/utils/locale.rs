//! 请求 locale 协商与后端响应文案的轻量本地化。
//!
//! 从 `Accept-Language` 头协商 zh/en 两种 locale，
//! 文案集中在此模块，供 handler 与 middleware 直接引用，避免响应原文直出。

use axum::http::HeaderMap;

/// 中文 locale 标识
pub const LOCALE_ZH: &str = "zh";

/// 英文 locale 标识
pub const LOCALE_EN: &str = "en";

/// 从 `Accept-Language` 头解析首值（忽略 q 权重），映射为 zh/en；
/// 缺省、未知语言及中文变体一律返回 zh。
pub fn accept_language_locale(headers: &HeaderMap) -> &'static str {
    let Some(raw) = headers
        .get(axum::http::header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
    else {
        return LOCALE_ZH;
    };
    let first = raw
        .split(',')
        .next()
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if first == LOCALE_EN || first.starts_with("en-") {
        LOCALE_EN
    } else {
        LOCALE_ZH
    }
}

/// 无效密码的 401 响应文案
pub fn invalid_password_message(locale: &str) -> &'static str {
    if locale == LOCALE_EN {
        "Invalid password"
    } else {
        "无效的密码"
    }
}

/// 缺失认证信息的 401 响应文案
pub fn missing_auth_message(locale: &str) -> &'static str {
    if locale == LOCALE_EN {
        "Unauthorized: missing authentication"
    } else {
        "未授权：缺少认证信息"
    }
}

/// 24 小时内多 IP 登录的安全告警文案
pub fn multi_ip_login_message(locale: &str, unique_ip_count: usize) -> String {
    if locale == LOCALE_EN {
        format!("Logged in from {unique_ip_count} different IPs within 24 hours")
    } else {
        format!("24小时内从 {unique_ip_count} 个不同 IP 登录")
    }
}

/// 坏账核销自审拦截文案（仅涉及操作者本人的动作与权限，可外显）
pub fn bad_debt_self_approval_message(locale: &str) -> &'static str {
    if locale == LOCALE_EN {
        "You do not have bad-debt write-off approval permission and cannot approve your own request; please have another approver handle it"
    } else {
        "您暂无坏账核销审批权限，无法审批本人提交的核销申请，请交由其他审批人处理"
    }
}
