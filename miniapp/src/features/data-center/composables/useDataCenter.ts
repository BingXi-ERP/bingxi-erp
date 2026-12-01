import { computed, getCurrentScope, onScopeDispose, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { AppError, isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { normalizeDecimals } from '../../../shared/trade'
import { dataCenterService } from '../services/dataCenter'
import {
  DATA_CENTER_SECTIONS,
  canReadSection,
  dateRangeSchema,
  salesQuerySchema,
  colorCardQuerySchema,
  sectionSchema,
  rankingQuerySchema,
  type CanRead,
  type ChartGroup,
  type DataCenterSection,
  type RankingResult,
} from '../types'

function invalidQuery(): never {
  throw new AppError({ code: 'VALIDATION_ERROR', message: t('dataCenter.invalidQuery') })
}
function forbidden(): never {
  throw new AppError({ code: 'FORBIDDEN', httpStatus: 403, message: t('dataCenter.forbidden') })
}
function money(value: string): string {
  return `${t('money.currency')}${normalizeDecimals([value]).join('')}`
}

/** UI dates are inclusive. TrackingService's upper bound is exclusive UTC midnight.
 * A year-9999 end date rolls past the ISO calendar; the service's date schema then rejects
 * the derived bound as VALIDATION_ERROR, so no truncated upper bound is ever sent.
 */
function trackingRange(input: unknown) {
  const range = dateRangeSchema.safeParse(input)
  if (!range.success) invalidQuery()
  const end = new Date(`${range.data.end_date}T00:00:00Z`)
  end.setUTCDate(end.getUTCDate() + 1)
  return { date_from: range.data.start_date, date_to: end.toISOString().slice(0, 10) }
}

function rankingGroups(result: RankingResult): ChartGroup[] {
  const amounts: ChartGroup = { key: 'ranking-amount', titleKey: 'dataCenter.totalSales', rows: [] }
  const counts: ChartGroup = { key: 'ranking-count', titleKey: 'dataCenter.orderCount', rows: [] }
  if (result.type === 'customers') {
    amounts.rows = result.items.map((item, index) => ({
      label: `${index + 1}. ${item.customer_name}`,
      value: money(item.total_amount),
    }))
    counts.rows = result.items.map((item, index) => ({
      label: `${index + 1}. ${item.customer_name}`,
      value: String(item.order_count),
    }))
  } else {
    amounts.rows = result.items.map((item, index) => ({
      label: `${index + 1}. ${item.product_name} (${item.product_code})`,
      value: money(item.total_amount),
    }))
    counts.rows = result.items.map((item, index) => ({
      label: `${index + 1}. ${item.product_name} (${item.product_code})`,
      value: String(item.order_count),
    }))
  }
  return [amounts, counts]
}

export function useDataCenter(can: CanRead) {
  const sections = computed(() =>
    DATA_CENTER_SECTIONS.filter((item) => canReadSection(item.value, can)),
  )
  const groups = ref<ChartGroup[]>([])
  const status = ref<'loading' | 'empty' | 'error' | 'success'>('success')
  const message = ref('')
  const actionError = ref('')
  let sequence = 0
  let disposed = false
  let lastRead: (() => Promise<void>) | null = null
  if (getCurrentScope())
    onScopeDispose(() => {
      disposed = true
      sequence += 1
    })

  async function run(
    loader: () => Promise<ChartGroup[]>,
    allowed: () => boolean,
    again: () => Promise<void>,
  ) {
    const current = ++sequence
    status.value = 'loading'
    message.value = ''
    groups.value = []
    lastRead = again
    try {
      if (!allowed()) forbidden()
      const result = await loader()
      if (disposed || current !== sequence) return
      if (!allowed()) forbidden()
      groups.value = result
      // Genuine empty aggregates still render ChartPanel's own no-data hint.
      status.value = 'success'
      logger.info('data_center.loaded', { panels: result.length })
    } catch (cause) {
      if (disposed || current !== sequence) return
      status.value = 'error'
      const code = isAppError(cause) ? cause.code : 'UNKNOWN_ERROR'
      const key =
        code === 'INVALID_RESPONSE'
          ? 'dataCenter.invalidResponse'
          : code === 'FORBIDDEN'
            ? 'dataCenter.forbidden'
            : code === 'VALIDATION_ERROR'
              ? 'dataCenter.invalidQuery'
              : 'dataCenter.loadFailed'
      message.value = `${t(key)} (${code})`
      logger.error('data_center.load_failed', {
        code,
        traceId: isAppError(cause) ? cause.traceId : undefined,
      })
    }
  }

  async function read(section: DataCenterSection, input: unknown): Promise<ChartGroup[]> {
    if (section === 'dashboard') {
      const data = await dataCenterService.dashboard()
      return [
        {
          key: 'daily',
          titleKey: 'dataCenter.dailySales',
          rows: data.daily_sales.map((item) => ({ label: item.date, value: money(item.amount) })),
        },
        {
          key: 'weekly',
          titleKey: 'dataCenter.weeklySales',
          rows: data.weekly_sales.map((item) => ({ label: item.date, value: money(item.amount) })),
        },
        {
          key: 'monthly',
          titleKey: 'dataCenter.monthlySales',
          rows: data.monthly_sales.map((item) => ({ label: item.date, value: money(item.amount) })),
        },
        {
          key: 'customers',
          titleKey: 'dataCenter.byCustomer',
          rows: data.by_customer.map((item) => ({ label: item.name, value: money(item.amount) })),
        },
        {
          key: 'products',
          titleKey: 'dataCenter.byProduct',
          rows: data.by_product.map((item) => ({ label: item.name, value: money(item.amount) })),
        },
        {
          key: 'salespeople',
          titleKey: 'dataCenter.bySalesperson',
          rows: data.by_salesperson.map((item) => ({
            label: item.name,
            value: money(item.amount),
          })),
        },
      ]
    }
    if (section === 'overview') {
      const data = await dataCenterService.overview()
      return [
        {
          key: 'kpi',
          titleKey: 'dataCenter.overview',
          rows: [
            { label: t('dataCenter.totalSales'), value: money(data.total_sales) },
            { label: t('dataCenter.orderCount'), value: String(data.order_count) },
            { label: t('dataCenter.customerCount'), value: String(data.customer_count) },
            { label: t('dataCenter.averageOrder'), value: money(data.avg_order_value) },
            {
              label: t('dataCenter.yoy'),
              value:
                data.yoy_growth === null ? t('dataCenter.incomparable') : `${data.yoy_growth}%`,
            },
            {
              label: t('dataCenter.mom'),
              value:
                data.mom_growth === null ? t('dataCenter.incomparable') : `${data.mom_growth}%`,
            },
          ],
        },
      ]
    }
    if (section === 'sales') {
      const query = salesQuerySchema.safeParse(input)
      if (!query.success) invalidQuery()
      const data = await dataCenterService.sales(query.data)
      return [
        {
          key: 'sales',
          titleKey: 'dataCenter.totalSales',
          rows: data.map((item) => ({ label: item.period, value: money(item.total_amount) })),
        },
        {
          key: 'orders',
          titleKey: 'dataCenter.orderCount',
          rows: data.map((item) => ({ label: item.period, value: String(item.order_count) })),
        },
        {
          key: 'quantity',
          titleKey: 'dataCenter.quantity',
          rows: data.map((item) => ({ label: item.period, value: String(item.quantity) })),
        },
      ]
    }
    if (section === 'pageViews') {
      const data = await dataCenterService.pageViews(trackingRange(input))
      return [
        {
          key: 'views',
          titleKey: 'dataCenter.views',
          rows: data.map((item) => ({ label: item.stat_date, value: String(item.total_views) })),
        },
        {
          key: 'sessions',
          titleKey: 'dataCenter.sessions',
          rows: data.map((item) => ({
            label: item.stat_date,
            value: String(item.unique_sessions),
          })),
        },
      ]
    }
    const query = colorCardQuerySchema.safeParse(input)
    if (!query.success) invalidQuery()
    const data = await dataCenterService.colorCardDaily(query.data)
    return [
      {
        key: 'color-cards',
        titleKey: 'dataCenter.colorCards',
        rows: [
          { label: t('dataCenter.issued'), value: String(data.total_issued) },
          { label: t('dataCenter.received'), value: String(data.total_received) },
          { label: t('dataCenter.used'), value: String(data.total_used) },
          { label: t('dataCenter.expired'), value: String(data.total_expired) },
          { label: t('dataCenter.cancelled'), value: String(data.total_cancelled) },
        ],
      },
    ]
  }

  async function load(section: unknown, input: unknown = {}): Promise<void> {
    const parsed = sectionSchema.safeParse(section)
    const allowed = () => !parsed.success || canReadSection(parsed.data, can)
    await run(
      async () => {
        if (!parsed.success) invalidQuery()
        return read(parsed.data, input)
      },
      allowed,
      () => load(section, input),
    )
  }
  async function loadRanking(input: unknown): Promise<void> {
    await run(
      async () => {
        const parsed = rankingQuerySchema.safeParse(input)
        if (!parsed.success) invalidQuery()
        return rankingGroups(await dataCenterService.ranking(parsed.data))
      },
      () => can('bi-analysis:read'),
      () => loadRanking(input),
    )
  }
  async function retry(): Promise<void> {
    if (lastRead !== null) await lastRead()
  }
  function openRanking(): void {
    actionError.value = ''
    if (!can('bi-analysis:read')) {
      actionError.value = t('dataCenter.forbidden')
      logger.warn('data_center.ranking_forbidden')
      return
    }
    try {
      uni.navigateTo({
        url: '/features/data-center/pages/ranking/index',
        success: () => logger.info('data_center.navigation_succeeded'),
        fail: () => {
          if (disposed) return
          actionError.value = t('dataCenter.navigationFailed')
          logger.error('data_center.navigation_failed')
        },
      })
    } catch {
      actionError.value = t('dataCenter.navigationFailed')
      logger.error('data_center.navigation_failed')
    }
  }
  return { sections, groups, status, message, actionError, load, loadRanking, retry, openRanking }
}
