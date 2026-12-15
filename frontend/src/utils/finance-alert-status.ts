import { logger } from '@/utils/logger';

/**
 * 财务预警（finance_alert）三套词表的单一映射源：status / alert_type / alert_level。
 *
 * 取值与后端写入方逐字一致（services/finance_alert_service.rs）：
 * - status：AlertStatus::as_str() 写 active（建单/扫描命中）、acknowledged（确认）、
 *   resolved（解决）、expired（过期）。list_alerts 校验白名单同为这四个。
 * - alert_type：AlertType::as_str() 写 ar_overdue / inventory_backlog /
 *   cash_flow_shortage / budget_overrun。
 * - alert_level：扫描与手工创建写 info / warning / critical。
 *
 * 后端列表用 Column::eq(原值) 精确匹配且不做大小写归一，因此「筛选提交值」
 * 「行内按钮的状态门槛」「文案映射键」三处必须共用本模块常量，任何其他形态
 * 在后端既筛不出数据也对应不上文案。
 */

export const FINANCE_ALERT_STATUS = {
  ACTIVE: 'active',
  ACKNOWLEDGED: 'acknowledged',
  RESOLVED: 'resolved',
  EXPIRED: 'expired',
} as const;

export type FinanceAlertStatus = (typeof FINANCE_ALERT_STATUS)[keyof typeof FINANCE_ALERT_STATUS];

export const FINANCE_ALERT_STATUSES: FinanceAlertStatus[] = Object.values(FINANCE_ALERT_STATUS);

export const FINANCE_ALERT_TYPE = {
  AR_OVERDUE: 'ar_overdue',
  INVENTORY_BACKLOG: 'inventory_backlog',
  CASH_FLOW_SHORTAGE: 'cash_flow_shortage',
  BUDGET_OVERRUN: 'budget_overrun',
} as const;

export type FinanceAlertType = (typeof FINANCE_ALERT_TYPE)[keyof typeof FINANCE_ALERT_TYPE];

export const FINANCE_ALERT_TYPES: FinanceAlertType[] = Object.values(FINANCE_ALERT_TYPE);

export const FINANCE_ALERT_LEVEL = {
  INFO: 'info',
  WARNING: 'warning',
  CRITICAL: 'critical',
} as const;

export type FinanceAlertLevel = (typeof FINANCE_ALERT_LEVEL)[keyof typeof FINANCE_ALERT_LEVEL];

export const FINANCE_ALERT_LEVELS: FinanceAlertLevel[] = Object.values(FINANCE_ALERT_LEVEL);

/** el-tag 配色类型（与 element-plus Tag 的 type 属性对齐，'' 为默认主题色） */
export type FinanceTagType = '' | 'success' | 'warning' | 'info' | 'danger';

export const FINANCE_ALERT_STATUS_LABEL_KEYS: Record<FinanceAlertStatus, string> = {
  active: 'finance.alertStatus.active',
  acknowledged: 'finance.alertStatus.acknowledged',
  resolved: 'finance.alertStatus.resolved',
  expired: 'finance.alertStatus.expired',
};

export const FINANCE_ALERT_STATUS_TAG_TYPES: Record<FinanceAlertStatus, FinanceTagType> = {
  active: 'danger',
  acknowledged: 'warning',
  resolved: 'success',
  expired: 'info',
};

export const FINANCE_ALERT_TYPE_LABEL_KEYS: Record<FinanceAlertType, string> = {
  ar_overdue: 'finance.alertType.ar_overdue',
  inventory_backlog: 'finance.alertType.inventory_backlog',
  cash_flow_shortage: 'finance.alertType.cash_flow_shortage',
  budget_overrun: 'finance.alertType.budget_overrun',
};

export const FINANCE_ALERT_LEVEL_LABEL_KEYS: Record<FinanceAlertLevel, string> = {
  info: 'finance.alertLevel.info',
  warning: 'finance.alertLevel.warning',
  critical: 'finance.alertLevel.critical',
};

export const FINANCE_ALERT_LEVEL_TAG_TYPES: Record<FinanceAlertLevel, FinanceTagType> = {
  info: 'info',
  warning: 'warning',
  critical: 'danger',
};

/**
 * 把后端取值归一到已知枚举。
 * - null/undefined/空串：返回 undefined，由调用方渲染中性占位；
 * - 词表外的非空取值（脏数据）：记错误日志并抛错，映射缺口必须让页面和日志同时报错。
 */
function normalize<T extends string>(
  value: string | undefined | null,
  legal: readonly T[],
  field: string
): T | undefined {
  if (value == null || value === '') return undefined;
  if ((legal as readonly string[]).includes(value)) return value as T;
  const message = `未识别的财务预警 ${field}「${value}」，合法取值见后端 services/finance_alert_service.rs`;
  logger.error(message, { value });
  throw new Error(message);
}

export function normalizeFinanceAlertStatus(
  status: string | undefined | null
): FinanceAlertStatus | undefined {
  return normalize(status, FINANCE_ALERT_STATUSES, 'status');
}

export function normalizeFinanceAlertType(
  alertType: string | undefined | null
): FinanceAlertType | undefined {
  return normalize(alertType, FINANCE_ALERT_TYPES, 'alert_type');
}

export function normalizeFinanceAlertLevel(
  level: string | undefined | null
): FinanceAlertLevel | undefined {
  return normalize(level, FINANCE_ALERT_LEVELS, 'alert_level');
}

export function financeAlertStatusLabelKey(status: string | undefined | null): string {
  const normalized = normalizeFinanceAlertStatus(status);
  return normalized ? FINANCE_ALERT_STATUS_LABEL_KEYS[normalized] : 'common.statusUnknown';
}

export function financeAlertStatusTagType(status: string | undefined | null): FinanceTagType {
  const normalized = normalizeFinanceAlertStatus(status);
  return normalized ? FINANCE_ALERT_STATUS_TAG_TYPES[normalized] : 'info';
}

export function financeAlertTypeLabelKey(alertType: string | undefined | null): string {
  const normalized = normalizeFinanceAlertType(alertType);
  return normalized ? FINANCE_ALERT_TYPE_LABEL_KEYS[normalized] : 'common.statusUnknown';
}

export function financeAlertLevelLabelKey(level: string | undefined | null): string {
  const normalized = normalizeFinanceAlertLevel(level);
  return normalized ? FINANCE_ALERT_LEVEL_LABEL_KEYS[normalized] : 'common.statusUnknown';
}

export function financeAlertLevelTagType(level: string | undefined | null): FinanceTagType {
  const normalized = normalizeFinanceAlertLevel(level);
  return normalized ? FINANCE_ALERT_LEVEL_TAG_TYPES[normalized] : 'info';
}

/** 状态色 key（StatusTag 的 bx-state-* class，每状态独立色） */
export type financeAlertStateColor =
  | 'draft'
  | 'pending'
  | 'approved'
  | 'active'
  | 'success'
  | 'shipped'
  | 'warning'
  | 'danger'
  | 'info'
  | 'violet'
  | 'pink'
  | 'neutral';
export const FINANCEALERT_STATUS_COLORS: Record<string, financeAlertStateColor> = {
  active: 'active',
  acknowledged: 'pending',
  resolved: 'success',
  expired: 'warning',
};
export function financeAlertStatusColor(status: string | undefined): financeAlertStateColor {
  const key = status ?? '';
  return (
    FINANCEALERT_STATUS_COLORS[key] ??
    FINANCEALERT_STATUS_COLORS[key.toUpperCase()] ??
    FINANCEALERT_STATUS_COLORS[key.toLowerCase()] ??
    'active'
  );
}
