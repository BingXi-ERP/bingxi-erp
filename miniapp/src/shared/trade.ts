interface DecimalParts {
  negative: boolean
  units: bigint
  scale: number
}

const DECIMAL_PATTERN = /^-?\d+(?:\.\d+)?$/

export const SALES_ORDER_STATUSES = [
  'draft',
  'pending',
  'approved',
  'partial_shipped',
  'shipped',
  'completed',
  'cancelled',
  'rejected',
] as const

export const SALES_RETURN_STATUSES = [
  'DRAFT',
  'SUBMITTED',
  'APPROVED',
  'REJECTED',
  'COMPLETED',
] as const
const PAYMENT_STATUSES = ['pending', 'confirmed', 'cancelled'] as const
const CUSTOMER_STATUSES = ['active', 'inactive', 'merged', 'blacklist'] as const
const PRINT_TASK_STATUSES = ['pending', 'queued', 'dispatched', 'succeeded', 'failed'] as const
const PRODUCT_STATUSES = ['active', 'inactive'] as const
const COLOR_CARD_STATUSES = [
  'draft',
  'issued',
  'received',
  'used',
  'expired',
  'archived',
  'lost',
] as const
export const NOTIFICATION_STATUSES = ['UNREAD', 'READ', 'PROCESSED', 'DELETED'] as const
export const OA_ANNOUNCEMENT_STATUSES = ['DRAFT', 'PUBLISHED', 'ARCHIVED'] as const
export const SALES_DELIVERY_STATUSES = ['pending', 'shipped', 'cancelled'] as const

export type SalesOrderStatus = (typeof SALES_ORDER_STATUSES)[number]
export type SalesReturnStatus = (typeof SALES_RETURN_STATUSES)[number]
export type PaymentStatus = (typeof PAYMENT_STATUSES)[number]
export type CustomerStatus = (typeof CUSTOMER_STATUSES)[number]
export type PrintTaskStatus = (typeof PRINT_TASK_STATUSES)[number]
export type ProductStatus = (typeof PRODUCT_STATUSES)[number]
export type ColorCardStatus = (typeof COLOR_CARD_STATUSES)[number]
export type NotificationStatus = (typeof NOTIFICATION_STATUSES)[number]
export type SalesDeliveryStatus = (typeof SALES_DELIVERY_STATUSES)[number]
export type OaAnnouncementStatus = (typeof OA_ANNOUNCEMENT_STATUSES)[number]

function parseDecimal(value: string): DecimalParts {
  const normalized = value.trim()
  if (!DECIMAL_PATTERN.test(normalized)) {
    throw new Error(`Invalid decimal: ${value}`)
  }

  const negative = normalized.startsWith('-')
  const unsigned = negative ? normalized.slice(1) : normalized
  const [integer = '', fraction = ''] = unsigned.split('.')
  return {
    negative,
    units: BigInt(`${integer}${fraction}`),
    scale: fraction.length,
  }
}

function formatDecimal(units: bigint, scale: number, negative: boolean): string {
  if (units === 0n) return '0'
  const digits = units.toString().padStart(scale + 1, '0')
  const integer = scale === 0 ? digits : digits.slice(0, -scale)
  const fractionDigits = scale === 0 ? '' : digits.slice(-scale).replace(/0+$/, '')
  const fraction = fractionDigits.length > 0 ? `.${fractionDigits}` : ''
  return `${negative ? '-' : ''}${integer}${fraction}`
}

export function normalizeDecimals(values: readonly string[]): string[] {
  return values.map((value) => {
    const parsed = parseDecimal(value)
    return formatDecimal(parsed.units, parsed.scale, parsed.negative)
  })
}

function alignDecimals(left: DecimalParts, right: DecimalParts) {
  const scale = Math.max(left.scale, right.scale)
  return {
    leftUnits: left.units * 10n ** BigInt(scale - left.scale),
    rightUnits: right.units * 10n ** BigInt(scale - right.scale),
    scale,
  }
}

export function calculateLineTotal(quantity: string, unitPrice: string): string {
  const left = parseDecimal(quantity)
  const right = parseDecimal(unitPrice)
  const units = left.units * right.units
  return formatDecimal(units, left.scale + right.scale, left.negative !== right.negative)
}

export function sumDecimals(values: readonly string[]): string {
  const parsed = values.map(parseDecimal)
  const scale = parsed.reduce((max, value) => Math.max(max, value.scale), 0)
  const total = parsed.reduce((sum, value) => {
    const units = value.units * 10n ** BigInt(scale - value.scale)
    return sum + (value.negative ? -units : units)
  }, 0n)
  return formatDecimal(total < 0n ? -total : total, scale, total < 0n)
}

export function compareDecimals(leftValue: string, rightValue: string): -1 | 0 | 1 {
  const left = parseDecimal(leftValue)
  const right = parseDecimal(rightValue)
  const aligned = alignDecimals(left, right)
  const leftSigned = left.negative ? -aligned.leftUnits : aligned.leftUnits
  const rightSigned = right.negative ? -aligned.rightUnits : aligned.rightUnits
  if (leftSigned < rightSigned) return -1
  if (leftSigned > rightSigned) return 1
  return 0
}

export function normalizePageQuery(query: Record<string, unknown>): {
  page: number
  page_size: number
} {
  const { page, page_size: pageSize } = query
  if (!Number.isInteger(page) || (page as number) < 1) {
    throw new Error('page must be a positive integer')
  }
  if (!Number.isInteger(pageSize) || (pageSize as number) < 1) {
    throw new Error('page_size must be a positive integer')
  }
  return { page: page as number, page_size: pageSize as number }
}

export interface PaginatedEnvelope<T> {
  items: T[]
  total: number
  page: number
  page_size: number
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * 统一分页信封：后端 PaginatedResponse 只有 items/total/page/page_size 四个字段。
 * 缺键、错类型与旧工程的 content/pageNo/totalPage 一律显式失败，不探测、不兜底。
 */
export function normalizePaginatedEnvelope<T = unknown>(raw: unknown): PaginatedEnvelope<T> {
  if (!isRecord(raw)) {
    throw new Error('Paginated response must be an object')
  }
  if (!Array.isArray(raw.items)) {
    throw new Error('Paginated response is missing items array')
  }
  if (!Number.isInteger(raw.total) || (raw.total as number) < 0) {
    throw new Error('Paginated response total must be a non-negative integer')
  }
  if (!Number.isInteger(raw.page) || (raw.page as number) < 1) {
    throw new Error('Paginated response page must be a positive integer')
  }
  if (!Number.isInteger(raw.page_size) || (raw.page_size as number) < 1) {
    throw new Error('Paginated response page_size must be a positive integer')
  }
  return {
    items: raw.items as T[],
    total: raw.total as number,
    page: raw.page as number,
    page_size: raw.page_size as number,
  }
}

export function mergeUniqueById<T extends { id: number | string }>(
  current: readonly T[],
  incoming: readonly T[],
): T[] {
  const merged = new Map<number | string, T>()
  for (const item of [...current, ...incoming]) {
    merged.set(item.id, item)
  }
  return [...merged.values()]
}

export function normalizeStatusToken<T extends string>(
  vocabulary: readonly T[],
  value: string,
  domain: string,
): T {
  if (!vocabulary.includes(value as T)) {
    throw new Error(`Unknown ${domain} status: ${value}`)
  }
  return value as T
}

export function normalizeSalesOrderStatus(value: string): SalesOrderStatus {
  return normalizeStatusToken(SALES_ORDER_STATUSES, value, 'sales order')
}

export function normalizeSalesReturnStatus(value: string): SalesReturnStatus {
  return normalizeStatusToken(SALES_RETURN_STATUSES, value, 'sales return')
}
export function normalizeSalesDeliveryStatus(value: string): SalesDeliveryStatus {
  return normalizeStatusToken(SALES_DELIVERY_STATUSES, value, 'sales delivery')
}

export function normalizePaymentStatus(value: string): PaymentStatus {
  return normalizeStatusToken(PAYMENT_STATUSES, value, 'payment')
}

export function normalizeCustomerStatus(value: string): CustomerStatus {
  return normalizeStatusToken(CUSTOMER_STATUSES, value, 'customer')
}

export function normalizePrintTaskStatus(value: string): PrintTaskStatus {
  return normalizeStatusToken(PRINT_TASK_STATUSES, value, 'print task')
}

export function normalizeProductStatus(value: string): ProductStatus {
  return normalizeStatusToken(PRODUCT_STATUSES, value, 'product')
}

export function normalizeColorCardStatus(value: string): ColorCardStatus {
  return normalizeStatusToken(COLOR_CARD_STATUSES, value, 'color card')
}

export function normalizeNotificationStatus(value: string): NotificationStatus {
  if (!(NOTIFICATION_STATUSES as readonly string[]).includes(value)) {
    throw new Error(`Unknown notification status: ${value}`)
  }
  return value as NotificationStatus
}

export function normalizeOaAnnouncementStatus(value: string): OaAnnouncementStatus {
  if (!(OA_ANNOUNCEMENT_STATUSES as readonly string[]).includes(value)) {
    throw new Error(`Unknown OA announcement status: ${value}`)
  }
  return value as OaAnnouncementStatus
}
