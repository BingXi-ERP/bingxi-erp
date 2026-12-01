import { z } from 'zod'
import type { MessageKey } from '../../shared/i18n'

/** Money must be received as decimal text, never reconstructed from JSON floating point. */
export const moneySchema = z.string().regex(/^-?\d+(?:\.\d+)?$/)
const count = z.number().int().nonnegative().max(Number.MAX_SAFE_INTEGER)
export const dateSchema = z.iso.date()
export const dateRangeSchema = z
  .strictObject({ start_date: dateSchema, end_date: dateSchema })
  .refine((query) => query.end_date >= query.start_date, { path: ['end_date'] })
export const salesQuerySchema = dateRangeSchema.safeExtend({
  granularity: z.enum(['day', 'week', 'month', 'quarter', 'year']),
})
export const pageViewsQuerySchema = z
  .strictObject({
    date_from: dateSchema,
    // TrackingService uses viewed_at < date_to (exclusive), unlike BI's inclusive end_date.
    date_to: dateSchema,
  })
  .refine((query) => query.date_to > query.date_from, { path: ['date_to'] })
export const colorCardQuerySchema = z.strictObject({ date: dateSchema })
export const rankingQuerySchema = z.strictObject({
  type: z.enum(['customers', 'products']),
  limit: z.number().int().min(1).max(100),
})

export function biResponseSchema<T extends z.ZodType>(data: T) {
  return z.strictObject({ code: z.literal(0), message: z.string(), data })
}

/** Keys match bi_analysis_ops/types.rs. Numeric money is explicitly incompatible and rejected.
 * quantity/percentage/growth are non-money f64 metrics; counts remain integer metrics.
 */
export const timeSeriesSchema = z.strictObject({
  period: z.string().min(1),
  total_amount: moneySchema,
  order_count: count,
  quantity: z.number(),
  profit_amount: moneySchema,
})
export const kpiSchema = z.strictObject({
  total_sales: moneySchema,
  order_count: count,
  customer_count: count,
  avg_order_value: moneySchema,
  yoy_growth: z.number().nullable(),
  mom_growth: z.number().nullable(),
})
export const customerRankSchema = z.strictObject({
  customer_id: z.number().int().positive(),
  customer_name: z.string(),
  total_amount: moneySchema,
  order_count: count,
  percentage: z.number(),
})
export const productRankSchema = z.strictObject({
  product_id: z.number().int().positive(),
  product_name: z.string(),
  product_code: z.string(),
  category: z.string(),
  total_amount: moneySchema,
  quantity: z.number(),
  order_count: count,
})

/** Bare payloads after the shared client removes ApiResponse; not BI envelopes or pages. */
export const pageViewDaySchema = z.strictObject({
  stat_date: dateSchema,
  total_views: count,
  unique_sessions: count,
})
export const colorCardDailySchema = z.strictObject({
  date: dateSchema,
  total_issued: count,
  total_received: count,
  total_used: count,
  total_expired: count,
  total_cancelled: count,
})
const salesPoint = z.strictObject({ date: z.string().min(1), amount: moneySchema })
const salesDimension = z.strictObject({ name: z.string(), amount: moneySchema, count })
export const dashboardSalesSchema = z.strictObject({
  daily_sales: z.array(salesPoint),
  weekly_sales: z.array(salesPoint),
  monthly_sales: z.array(salesPoint),
  by_customer: z.array(salesDimension),
  by_product: z.array(salesDimension),
  by_salesperson: z.array(salesDimension),
})

export type SalesQuery = z.infer<typeof salesQuerySchema>
export type PageViewsQuery = z.infer<typeof pageViewsQuerySchema>
export type ColorCardQuery = z.infer<typeof colorCardQuerySchema>
export type RankingQuery = z.infer<typeof rankingQuerySchema>
export type TimeSeriesPoint = z.infer<typeof timeSeriesSchema>
export type KpiSummary = z.infer<typeof kpiSchema>
export type CustomerRank = z.infer<typeof customerRankSchema>
export type ProductRank = z.infer<typeof productRankSchema>
export type DashboardSales = z.infer<typeof dashboardSalesSchema>
export type PageViewDay = z.infer<typeof pageViewDaySchema>
export type ColorCardDaily = z.infer<typeof colorCardDailySchema>
export type RankingResult =
  { type: 'customers'; items: CustomerRank[] } | { type: 'products'; items: ProductRank[] }

export type CanRead = (permission: string | string[]) => boolean
export const sectionSchema = z.enum(['dashboard', 'overview', 'sales', 'pageViews', 'colorCards'])
export type DataCenterSection = z.infer<typeof sectionSchema>

/** URL-derived permission keys; color-card statistics also has a handler-level read gate.
 * Do not substitute color-cards:read for statistics:read, or bi-analysis:read for page-view:read.
 */
export const DATA_CENTER_SECTIONS = [
  { value: 'dashboard', labelKey: 'dataCenter.dashboard', permissions: ['dashboard:read'] },
  { value: 'overview', labelKey: 'dataCenter.overview', permissions: ['bi-analysis:read'] },
  { value: 'sales', labelKey: 'dataCenter.sales', permissions: ['bi-analysis:read'] },
  { value: 'pageViews', labelKey: 'dataCenter.pageViews', permissions: ['page-view:read'] },
  {
    value: 'colorCards',
    labelKey: 'dataCenter.colorCards',
    permissions: ['statistics:read', 'color-cards:read'],
  },
] as const satisfies ReadonlyArray<{
  value: DataCenterSection
  labelKey: MessageKey
  permissions: readonly string[]
}>
export function canReadSection(section: DataCenterSection, can: CanRead): boolean {
  const definition = DATA_CENTER_SECTIONS.find((item) => item.value === section)
  return definition !== undefined && definition.permissions.every((permission) => can(permission))
}
export function canReadDataCenter(can: CanRead): boolean {
  return DATA_CENTER_SECTIONS.some((section) => canReadSection(section.value, can))
}
export interface ChartGroup {
  key: string
  titleKey: MessageKey
  rows: Array<{ label: string; value: string }>
}
