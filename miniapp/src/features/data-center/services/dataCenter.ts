import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  BI_SALES_BY_TIME_PATH,
  BI_SALES_KPI_PATH,
  BI_SALES_BY_CUSTOMER_PATH,
  BI_SALES_BY_PRODUCT_PATH,
  PAGE_VIEW_DAILY_PATH,
  COLOR_CARD_DAILY_PATH,
  DASHBOARD_SALES_STATS_PATH,
} from '../../../shared/api/contracts'
import { logger } from '../../../shared/api/logger'
import { AppError } from '../../../shared/api/response'
import {
  biResponseSchema,
  timeSeriesSchema,
  kpiSchema,
  customerRankSchema,
  productRankSchema,
  pageViewDaySchema,
  colorCardDailySchema,
  dashboardSalesSchema,
  salesQuerySchema,
  pageViewsQuerySchema,
  colorCardQuerySchema,
  rankingQuerySchema,
  type SalesQuery,
  type PageViewsQuery,
  type ColorCardQuery,
  type RankingQuery,
  type RankingResult,
} from '../types'

function parse<T>(
  schema: z.ZodType<T>,
  value: unknown,
  path: string,
  code = 'INVALID_RESPONSE',
): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    logger.warn('data_center.contract_rejected', { path, code })
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({ code, message: `Invalid data center contract at ${path}: ${fields}` })
  }
  return result.data
}
function parsed<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = parse(schema, value, path)
  logger.info('data_center.response_parsed', { path })
  return result
}

export const dataCenterService = {
  async sales(input: SalesQuery) {
    const query = parse(salesQuerySchema, input, BI_SALES_BY_TIME_PATH, 'VALIDATION_ERROR')
    const raw = await apiClient.get<unknown>(BI_SALES_BY_TIME_PATH, query)
    return parsed(biResponseSchema(z.array(timeSeriesSchema)), raw, BI_SALES_BY_TIME_PATH).data
  },
  async overview() {
    const raw = await apiClient.get<unknown>(BI_SALES_KPI_PATH)
    return parsed(biResponseSchema(kpiSchema), raw, BI_SALES_KPI_PATH).data
  },
  async pageViews(input: PageViewsQuery) {
    const query = parse(pageViewsQuerySchema, input, PAGE_VIEW_DAILY_PATH, 'VALIDATION_ERROR')
    const raw = await apiClient.get<unknown>(PAGE_VIEW_DAILY_PATH, query)
    return parsed(z.array(pageViewDaySchema), raw, PAGE_VIEW_DAILY_PATH)
  },
  async colorCardDaily(input: ColorCardQuery) {
    const query = parse(colorCardQuerySchema, input, COLOR_CARD_DAILY_PATH, 'VALIDATION_ERROR')
    const raw = await apiClient.get<unknown>(COLOR_CARD_DAILY_PATH, query)
    const result = parsed(colorCardDailySchema, raw, COLOR_CARD_DAILY_PATH)
    if (result.date !== query.date) {
      logger.warn('data_center.daily_date_mismatch', { path: COLOR_CARD_DAILY_PATH })
      throw new AppError({
        code: 'INVALID_RESPONSE',
        message: 'Daily statistics returned a different date',
      })
    }
    return result
  },
  async ranking(input: RankingQuery): Promise<RankingResult> {
    const query = parse(rankingQuerySchema, input, 'ranking', 'VALIDATION_ERROR')
    if (query.type === 'customers') {
      const raw = await apiClient.get<unknown>(BI_SALES_BY_CUSTOMER_PATH, { limit: query.limit })
      return {
        type: 'customers',
        items: parsed(biResponseSchema(z.array(customerRankSchema)), raw, BI_SALES_BY_CUSTOMER_PATH)
          .data,
      }
    }
    const raw = await apiClient.get<unknown>(BI_SALES_BY_PRODUCT_PATH, { limit: query.limit })
    return {
      type: 'products',
      items: parsed(biResponseSchema(z.array(productRankSchema)), raw, BI_SALES_BY_PRODUCT_PATH)
        .data,
    }
  },
  async dashboard() {
    const raw = await apiClient.get<unknown>(DASHBOARD_SALES_STATS_PATH)
    return parsed(dashboardSalesSchema, raw, DASHBOARD_SALES_STATS_PATH)
  },
}
