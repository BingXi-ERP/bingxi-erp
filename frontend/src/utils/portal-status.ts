import { logger } from '@/utils/logger';

/**
 * 客户门户各列表的状态词表。订单状态复用 `utils/sales-status.ts`（同一 sales_order 写入方），
 * 本模块只补门户专属的三套：退货 / 收款 / 对账状态。
 *
 * 取值与写入方逐字符一致：
 * - 退货：models/status/sales.rs 的 sales_return 模块，**全大写**
 *   （DRAFT/SUBMITTED/APPROVED/REJECTED/COMPLETED），门户 handler 经
 *   SalesReturnService.list_returns 用 sales_return::Column::Status.eq 精确匹配。
 * - 收款：models/status/finance.rs 的 ar::COLLECTION_*，**全小写**
 *   （pending/confirmed/cancelled），门户 handler 用 ar_collection::Column::Status.eq。
 * - 对账：ar_reconciliations.reconciliation_status 是可空列且 AR 域无写入点，
 *   因此这里只做「已出现取值」的展示映射，不提供筛选取值（见 api/customer-portal.ts 说明）。
 *
 * 大小写混用是后端刻意形态，不得英文化、不得归一大小写。
 */

export const PORTAL_RETURN_STATUS = {
  DRAFT: 'DRAFT',
  SUBMITTED: 'SUBMITTED',
  APPROVED: 'APPROVED',
  REJECTED: 'REJECTED',
  COMPLETED: 'COMPLETED',
} as const;

export type PortalReturnStatus = (typeof PORTAL_RETURN_STATUS)[keyof typeof PORTAL_RETURN_STATUS];

export const PORTAL_RETURN_STATUSES: PortalReturnStatus[] = Object.values(PORTAL_RETURN_STATUS);

export const PORTAL_PAYMENT_STATUS = {
  PENDING: 'pending',
  CONFIRMED: 'confirmed',
  CANCELLED: 'cancelled',
} as const;

export type PortalPaymentStatus =
  (typeof PORTAL_PAYMENT_STATUS)[keyof typeof PORTAL_PAYMENT_STATUS];

export const PORTAL_PAYMENT_STATUSES: PortalPaymentStatus[] = Object.values(PORTAL_PAYMENT_STATUS);

/** 对账状态仅用于展示：库里该列可为 NULL，出现词表外值时按原值回显而非抛错 */
export const PORTAL_RECONCILIATION_STATUS = {
  DRAFT: 'draft',
  SENT: 'sent',
  CONFIRMED: 'confirmed',
  DISPUTED: 'disputed',
  CLOSED: 'closed',
  CANCELLED: 'cancelled',
} as const;

export type PortalReconciliationStatus =
  (typeof PORTAL_RECONCILIATION_STATUS)[keyof typeof PORTAL_RECONCILIATION_STATUS];

export type PortalTagType = '' | 'success' | 'warning' | 'info' | 'primary' | 'danger';

export const PORTAL_RETURN_STATUS_LABEL_KEYS: Record<PortalReturnStatus, string> = {
  DRAFT: 'portal.returnStatus.DRAFT',
  SUBMITTED: 'portal.returnStatus.SUBMITTED',
  APPROVED: 'portal.returnStatus.APPROVED',
  REJECTED: 'portal.returnStatus.REJECTED',
  COMPLETED: 'portal.returnStatus.COMPLETED',
};

export const PORTAL_RETURN_STATUS_TAG_TYPES: Record<PortalReturnStatus, PortalTagType> = {
  DRAFT: 'info',
  SUBMITTED: 'warning',
  APPROVED: 'primary',
  REJECTED: 'danger',
  COMPLETED: 'success',
};

export const PORTAL_PAYMENT_STATUS_LABEL_KEYS: Record<PortalPaymentStatus, string> = {
  pending: 'portal.paymentStatus.pending',
  confirmed: 'portal.paymentStatus.confirmed',
  cancelled: 'portal.paymentStatus.cancelled',
};

export const PORTAL_PAYMENT_STATUS_TAG_TYPES: Record<PortalPaymentStatus, PortalTagType> = {
  pending: 'warning',
  confirmed: 'success',
  cancelled: 'info',
};

export const PORTAL_RECONCILIATION_STATUS_LABEL_KEYS: Record<PortalReconciliationStatus, string> = {
  draft: 'portal.reconciliationStatus.draft',
  sent: 'portal.reconciliationStatus.sent',
  confirmed: 'portal.reconciliationStatus.confirmed',
  disputed: 'portal.reconciliationStatus.disputed',
  closed: 'portal.reconciliationStatus.closed',
  cancelled: 'portal.reconciliationStatus.cancelled',
};

function normalize<T extends string>(
  value: string | null | undefined,
  legal: readonly T[],
  field: string
): T | undefined {
  if (value == null || value === '') return undefined;
  if ((legal as readonly string[]).includes(value)) return value as T;
  const message = `未识别的门户 ${field}「${value}」，合法取值见后端 models/status 对应模块`;
  logger.error(message, { value });
  throw new Error(message);
}

export function normalizePortalReturnStatus(
  status: string | null | undefined
): PortalReturnStatus | undefined {
  return normalize(status, PORTAL_RETURN_STATUSES, 'sales_return status');
}

export function normalizePortalPaymentStatus(
  status: string | null | undefined
): PortalPaymentStatus | undefined {
  return normalize(status, PORTAL_PAYMENT_STATUSES, 'ar_collection status');
}

export function portalReturnStatusLabelKey(status: string | null | undefined): string {
  const normalized = normalizePortalReturnStatus(status);
  return normalized ? PORTAL_RETURN_STATUS_LABEL_KEYS[normalized] : 'common.statusUnknown';
}

export function portalReturnStatusTagType(status: string | null | undefined): PortalTagType {
  const normalized = normalizePortalReturnStatus(status);
  return normalized ? PORTAL_RETURN_STATUS_TAG_TYPES[normalized] : 'info';
}

export function portalPaymentStatusLabelKey(status: string | null | undefined): string {
  const normalized = normalizePortalPaymentStatus(status);
  return normalized ? PORTAL_PAYMENT_STATUS_LABEL_KEYS[normalized] : 'common.statusUnknown';
}

export function portalPaymentStatusTagType(status: string | null | undefined): PortalTagType {
  const normalized = normalizePortalPaymentStatus(status);
  return normalized ? PORTAL_PAYMENT_STATUS_TAG_TYPES[normalized] : 'info';
}

/**
 * 对账状态文案：该列可为 NULL 且可能出现历史自由值，因此不抛错，
 * 词表外取值回显原值（列表仍可读），null/空回 unknown 键。
 */
export function portalReconciliationStatusLabelKey(
  status: string | null | undefined
): string | undefined {
  if (status == null || status === '') return undefined;
  const legal: readonly string[] = Object.values(PORTAL_RECONCILIATION_STATUS);
  if (!legal.includes(status)) return undefined;
  return PORTAL_RECONCILIATION_STATUS_LABEL_KEYS[status as PortalReconciliationStatus];
}

/** 状态色 key（StatusTag 的 bx-state-* class，每状态独立色） */
export type portalStateColor =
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
export const PORTAL_STATUS_COLORS: Record<string, portalStateColor> = {
  DRAFT: 'draft',
  SUBMITTED: 'active',
  APPROVED: 'approved',
  REJECTED: 'danger',
  COMPLETED: 'success',
};
export function portalStatusColor(status: string | undefined): portalStateColor {
  const key = status ?? '';
  return (
    PORTAL_STATUS_COLORS[key] ??
    PORTAL_STATUS_COLORS[key.toUpperCase()] ??
    PORTAL_STATUS_COLORS[key.toLowerCase()] ??
    'draft'
  );
}
