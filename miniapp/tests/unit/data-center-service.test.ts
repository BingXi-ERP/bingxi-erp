import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from 'vitest'
import { apiClient } from '../../src/shared/api/client'
import { AppError, normalizeSuccess } from '../../src/shared/api/response'
import { dataCenterService } from '../../src/features/data-center/services/dataCenter'
import * as schemas from '../../src/features/data-center/types'

// Boundary specimens, not runtime data: keys mirror the named Rust DTOs.
// Current BI f64 specimens are deliberately rejected, not coerced into money strings.
const point = {
  period: '2026-12-01',
  total_amount: '9007199254740993.25',
  order_count: 2,
  quantity: 3.5,
  profit_amount: '123.45',
}
const kpi = {
  total_sales: '1234.50',
  order_count: 2,
  customer_count: 1,
  avg_order_value: '617.25',
  yoy_growth: null,
  mom_growth: 2.5,
}
const customer = {
  customer_id: 1,
  customer_name: 'Customer',
  total_amount: '1234.50',
  order_count: 2,
  percentage: 100,
}
const product = {
  product_id: 1,
  product_name: 'Cotton',
  product_code: 'P-1',
  category: 'Fabric',
  total_amount: '1234.50',
  quantity: 3.5,
  order_count: 2,
}
const dashboard = {
  daily_sales: [{ date: '2026-12-01', amount: '1234.50' }],
  weekly_sales: [{ date: '2026-49', amount: '1234.50' }],
  monthly_sales: [{ date: '2026-12', amount: '1234.50' }],
  by_customer: [{ name: 'Customer', amount: '1234.50', count: 2 }],
  by_product: [{ name: 'Cotton', amount: '1234.50', count: 2 }],
  by_salesperson: [{ name: 'Sales', amount: '1234.50', count: 2 }],
}
const daily = {
  date: '2026-12-01',
  total_issued: 5,
  total_received: 1,
  total_used: 1,
  total_expired: 1,
  total_cancelled: 1,
}
const query = { start_date: '2026-12-01', end_date: '2026-12-02', granularity: 'day' as const }
const bi = (data: unknown) => ({ code: 0, message: 'success', data })
let get: MockInstance<typeof apiClient.get>

beforeEach(() => {
  get = vi.spyOn(apiClient, 'get')
  vi.spyOn(console, 'info').mockImplementation(() => undefined)
  vi.spyOn(console, 'warn').mockImplementation(() => undefined)
})
afterEach(() => vi.restoreAllMocks())

describe('data center strict read contracts', () => {
  it('shares strict inclusive date-range validation with sales queries', () => {
    expect(schemas.dateRangeSchema).toBeDefined()
    for (const range of [
      { start_date: '2026-12-01', end_date: '2026-12-01' },
      { start_date: '2024-02-29', end_date: '2026-12-01' },
    ]) {
      expect(schemas.dateRangeSchema.parse(range)).toEqual(range)
      expect(schemas.salesQuerySchema.parse({ ...range, granularity: 'day' })).toEqual({
        ...range,
        granularity: 'day',
      })
    }
    for (const range of [
      { start_date: '2026-02-30', end_date: '2026-12-01' },
      { start_date: '2026-12-02', end_date: '2026-12-01' },
      { start_date: '2026-12-01' },
      { start_date: '2026-12-01', end_date: '2026-12-02', page: 1 },
    ]) {
      expect(schemas.dateRangeSchema.safeParse(range).success).toBe(false)
      expect(schemas.salesQuerySchema.safeParse({ ...range, granularity: 'day' }).success).toBe(
        false,
      )
    }
  })

  it('parses the remaining BI envelope after the shared client removes ApiResponse', async () => {
    get.mockResolvedValue(normalizeSuccess({ code: 200, data: bi([point]) }))
    await expect(dataCenterService.sales(query)).resolves.toEqual([point])
    expect(get).toHaveBeenCalledExactlyOnceWith('/api/v1/erp/bi/sales/by-time', query)
  })

  it('keeps KPI money as strings and preserves null incomparable growth', async () => {
    get.mockResolvedValue(bi(kpi))
    await expect(dataCenterService.overview()).resolves.toEqual(kpi)
    expect(get).toHaveBeenCalledExactlyOnceWith('/api/v1/erp/bi/sales/kpi')
  })

  it.each(['total_sales', 'avg_order_value'])(
    'rejects the current numeric BI KPI field %s',
    async (field) => {
      get.mockResolvedValue(bi({ ...kpi, [field]: 1234.56 }))
      await expect(dataCenterService.overview()).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
      expect(console.warn).toHaveBeenCalledWith(
        '[miniapp] data_center.contract_rejected',
        expect.objectContaining({ code: 'INVALID_RESPONSE' }),
      )
    },
  )

  it.each(['total_amount', 'profit_amount'])(
    'rejects numeric BI series money %s without String coercion',
    async (field) => {
      get.mockResolvedValue(bi([{ ...point, [field]: 1234.56 }]))
      await expect(dataCenterService.sales(query)).rejects.toMatchObject({
        code: 'INVALID_RESPONSE',
      })
    },
  )

  it.each(['123x', '', '1e3', 'NaN', 'Infinity', ' 12.3 '])(
    'rejects malformed money %j',
    async (amount) => {
      get.mockResolvedValue(bi({ ...kpi, total_sales: amount }))
      await expect(dataCenterService.overview()).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
    },
  )

  it.each([
    { data: [point] },
    { code: 200, message: 'success', data: [point] },
    { code: 1, message: 'failed', data: [point] },
    { code: 0, data: [point] },
    { code: 0, message: 'success' },
    [point],
    { code: 0, message: 'success', data: { items: [point], total: 1, page: 1, page_size: 20 } },
  ])('rejects a missing, wrong or fabricated inner BI envelope %#', async (payload) => {
    get.mockResolvedValue(payload)
    await expect(dataCenterService.sales(query)).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it('rejects required null/missing fields and unknown keys rather than stripping drift', async () => {
    for (const payload of [
      { ...kpi, total_sales: null },
      Object.fromEntries(Object.entries(kpi).filter(([key]) => key !== 'yoy_growth')),
      { ...kpi, total: 2 },
    ]) {
      get.mockResolvedValue(bi(payload))
      await expect(dataCenterService.overview()).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
    }
  })

  it('returns real empty aggregates without adding pagination metadata', async () => {
    get.mockResolvedValue(bi([]))
    await expect(dataCenterService.sales(query)).resolves.toEqual([])
    get.mockResolvedValue([])
    await expect(
      dataCenterService.pageViews({ date_from: '2026-12-01', date_to: '2026-12-03' }),
    ).resolves.toEqual([])
    expect(get).toHaveBeenLastCalledWith('/api/v1/erp/page-view/stats/by-day', {
      date_from: '2026-12-01',
      date_to: '2026-12-03',
    })
  })

  it('parses tracking stat_date/total_views/unique_sessions as a bare aggregate array', async () => {
    const rows = [{ stat_date: '2026-12-01', total_views: 12, unique_sessions: 3 }]
    get.mockResolvedValue(rows)
    await expect(
      dataCenterService.pageViews({ date_from: '2026-12-01', date_to: '2026-12-02' }),
    ).resolves.toEqual(rows)
  })

  it('parses color-card daily counters with one mandatory date', async () => {
    get.mockResolvedValue(daily)
    await expect(dataCenterService.colorCardDaily({ date: '2026-12-01' })).resolves.toEqual(daily)
    expect(get).toHaveBeenCalledExactlyOnceWith('/api/v1/erp/color-cards/statistics/daily', {
      date: '2026-12-01',
    })
  })

  it('loads real dashboard sales-statistics with string amounts and no BI inner envelope', async () => {
    get.mockResolvedValue(dashboard)
    await expect(dataCenterService.dashboard()).resolves.toEqual(dashboard)
    expect(get).toHaveBeenCalledExactlyOnceWith('/api/v1/erp/dashboard/sales-stats')
    get.mockResolvedValue({ ...dashboard, daily_sales: [{ date: '2026-12-01', amount: 2 }] })
    await expect(dataCenterService.dashboard()).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it('models customer and product TOP N with limit, never page/page_size/total', async () => {
    get.mockResolvedValue(bi([customer]))
    await expect(dataCenterService.ranking({ type: 'customers', limit: 10 })).resolves.toEqual({
      type: 'customers',
      items: [customer],
    })
    expect(get).toHaveBeenLastCalledWith('/api/v1/erp/bi/sales/by-customer', { limit: 10 })
    get.mockResolvedValue(bi([product]))
    await expect(dataCenterService.ranking({ type: 'products', limit: 20 })).resolves.toEqual({
      type: 'products',
      items: [product],
    })
    expect(get).toHaveBeenLastCalledWith('/api/v1/erp/bi/sales/by-product', { limit: 20 })
  })

  it.each(['customers', 'products'] as const)(
    'rejects current numeric BI ranking amounts for %s',
    async (type) => {
      get.mockResolvedValue(
        bi([{ ...(type === 'customers' ? customer : product), total_amount: 12.5 }]),
      )
      await expect(dataCenterService.ranking({ type, limit: 10 })).rejects.toMatchObject({
        code: 'INVALID_RESPONSE',
      })
    },
  )

  it('rejects malformed tracking and color-card counters', async () => {
    get.mockResolvedValue([{ stat_date: '2026-12-01', total_views: '12', unique_sessions: 3 }])
    await expect(
      dataCenterService.pageViews({ date_from: '2026-12-01', date_to: '2026-12-02' }),
    ).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
    get.mockResolvedValue({ ...daily, total_issued: -1 })
    await expect(dataCenterService.colorCardDaily({ date: '2026-12-01' })).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
    get.mockResolvedValue({ ...daily, date: '2026-11-30' })
    await expect(dataCenterService.colorCardDaily({ date: '2026-12-01' })).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('validates input before sending any request, including real dates and endpoint-specific keys', async () => {
    for (const value of [
      { ...query, start_date: '2026-02-30' },
      { ...query, end_date: '2026-11-30' },
      { ...query, granularity: 'invalid' },
      { ...query, page: 1 },
    ])
      await expect(dataCenterService.sales(value as typeof query)).rejects.toMatchObject({
        code: 'VALIDATION_ERROR',
      })
    await expect(
      dataCenterService.pageViews({ date_from: '2026-12-02', date_to: '2026-12-01' }),
    ).rejects.toMatchObject({ code: 'VALIDATION_ERROR' })
    await expect(dataCenterService.colorCardDaily({ date: '' })).rejects.toMatchObject({
      code: 'VALIDATION_ERROR',
    })
    await expect(dataCenterService.ranking({ type: 'products', limit: 101 })).rejects.toMatchObject(
      { code: 'VALIDATION_ERROR' },
    )
    expect(get).not.toHaveBeenCalled()
  })

  it('preserves real HTTP error identity and trace information', async () => {
    const error = new AppError({
      code: 'FORBIDDEN',
      message: 'Denied',
      httpStatus: 403,
      traceId: 'trace',
    })
    get.mockRejectedValue(error)
    await expect(dataCenterService.overview()).rejects.toBe(error)
  })
})
