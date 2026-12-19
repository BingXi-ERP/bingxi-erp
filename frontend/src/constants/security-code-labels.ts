/**
 * 安全中心两张表的码值词表（登录日志的登录类型、安全告警的告警类型）。
 *
 * 为什么单独成表而不是在组件里拼 `t(\`security.logTable.loginType.${type}\`)`：
 * 拼接键在 check-i18n 里属动态前缀，新增 token 时静态扫描识别不到引用，
 * 会被判成「孤儿键」而拒绝合入。这里把 token → 完整键路径逐条写死，
 * 词条因此有字面引用；组件只做查表 + 缺词条回落到原码。
 *
 * 码值来源：后端 log_login.login_type 实取 web/mobile/api（services/enhanced_logger.rs 注释），
 * 但存量库实测还有 password（method 口径写入的历史登录类型）；安全告警下发 MULTI_IP_LOGIN，
 * 存量库另有展示串 "Multi-IP login"（带空格混合大小写）。BRUTE_FORCE 等四个是历史值，
 * 全部保留兼容存量数据——未登记的码值会回落显示原码（测试方看到英文原码即由此而来）。
 */

export interface SecurityCodeLabel {
  value: string;
  labelKey: string;
}

/** 登录日志的登录类型（值 = 后端 log_login.login_type） */
export const SECURITY_LOGIN_TYPE_LABELS: readonly SecurityCodeLabel[] = [
  { value: 'web', labelKey: 'security.logTable.loginType.web' },
  { value: 'mobile', labelKey: 'security.logTable.loginType.mobile' },
  { value: 'api', labelKey: 'security.logTable.loginType.api' },
  // 存量库实测的历史登录类型（method 口径写入），上轮词表漏登记导致回落显示原码 password
  { value: 'password', labelKey: 'security.logTable.loginType.password' },
  { value: 'LOGIN', labelKey: 'security.logTable.loginType.LOGIN' },
  { value: 'LOGOUT', labelKey: 'security.logTable.loginType.LOGOUT' },
];

/** 登录日志的状态（值 = 后端 log_login.status） */
export const SECURITY_LOGIN_STATUS_LABELS: readonly SecurityCodeLabel[] = [
  { value: 'SUCCESS', labelKey: 'security.logTable.status.SUCCESS' },
  { value: 'FAILED', labelKey: 'security.logTable.status.FAILED' },
];

/** 安全告警的告警类型（值 = 后端 alert_type） */
export const SECURITY_ALERT_TYPE_LABELS: readonly SecurityCodeLabel[] = [
  { value: 'MULTI_IP_LOGIN', labelKey: 'security.alertTable.alertType.MULTI_IP_LOGIN' },
  // 存量库实测的历史展示串（带空格混合大小写），回落显示英文原码即此值漏登记
  { value: 'Multi-IP login', labelKey: 'security.alertTable.alertType.MULTI_IP_LOGIN' },
  { value: 'BRUTE_FORCE', labelKey: 'security.alertTable.alertType.BRUTE_FORCE' },
  { value: 'SUSPICIOUS_IP', labelKey: 'security.alertTable.alertType.SUSPICIOUS_IP' },
  { value: 'MULTIPLE_FAILURES', labelKey: 'security.alertTable.alertType.MULTIPLE_FAILURES' },
  { value: 'UNUSUAL_LOCATION', labelKey: 'security.alertTable.alertType.UNUSUAL_LOCATION' },
];

/**
 * 码值 → 词条键；未登记时返回 undefined，由调用方回落显示原码。
 * 调用方：SecurityLogTable / SecurityAlertTable 的列渲染。
 */
export function labelKeyOf(
  table: readonly SecurityCodeLabel[],
  code: string | null | undefined
): string | undefined {
  if (!code) return undefined;
  return table.find(entry => entry.value === code)?.labelKey;
}
