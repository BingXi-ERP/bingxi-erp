import { readFileSync } from 'node:fs'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from 'vitest'
import { apiClient } from '../../src/shared/api/client'
import { AppError } from '../../src/shared/api/response'
import { createTranslator, dictionaries, type MessageKey } from '../../src/shared/i18n'
import DataCenterPage from '../../src/features/data-center/pages/index/index.vue'
import RankingPage from '../../src/features/data-center/pages/ranking/index.vue'
import { canReadDataCenter } from '../../src/features/data-center/types'

const { permissions, route, navigateTo, setNavigationBarTitle } = vi.hoisted(() => ({
  permissions: new Set<string>(),
  route: { query: {} as Record<string, string> },
  navigateTo: vi.fn(),
  setNavigationBarTitle: vi.fn(),
}))
vi.mock('@dcloudio/uni-app', () => ({
  onLoad: (fn: (query: Record<string, string>) => void) => fn(route.query),
}))
vi.mock('../../src/features/auth', () => ({
  useSessionStore: () => ({
    can: (p: string | string[]) => (Array.isArray(p) ? p : [p]).some((key) => permissions.has(key)),
  }),
}))

const dashboard = {
  daily_sales: [{ date: '2026-12-01', amount: '9007199254740993.2500' }],
  weekly_sales: [],
  monthly_sales: [],
  by_customer: [],
  by_product: [],
  by_salesperson: [],
}
const point = {
  period: '2026-12-01',
  total_amount: '1234.500',
  order_count: 2,
  quantity: 5,
  profit_amount: '12.50',
}
const kpi = {
  total_sales: '1234.50',
  avg_order_value: '617.25',
  order_count: 2,
  customer_count: 1,
  yoy_growth: null,
  mom_growth: null,
}
const customer = {
  customer_id: 2,
  customer_name: 'Customer A',
  total_amount: '987.650',
  order_count: 3,
  percentage: 50,
}
const product = {
  product_id: 3,
  product_name: 'Cotton',
  product_code: 'P-3',
  category: 'Fabric',
  total_amount: '456.780',
  quantity: 2,
  order_count: 1,
}
const daily = {
  date: '2026-12-01',
  total_issued: 0,
  total_received: 0,
  total_used: 0,
  total_expired: 0,
  total_cancelled: 0,
}
const bi = (data: unknown) => ({ code: 0, message: 'success', data })
const global = {
  stubs: {
    WButton: {
      props: ['disabled', 'loading'],
      emits: ['click'],
      template:
        '<button :disabled="disabled || loading" @click="$emit(\'click\')"><slot /></button>',
    },
    WInput: {
      props: ['modelValue'],
      emits: ['update:modelValue'],
      template:
        '<input :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    },
    WSelect: {
      props: ['modelValue', 'options'],
      emits: ['update:modelValue'],
      template:
        '<select :value="modelValue" @change="$emit(\'update:modelValue\', $event.target.value)"><option v-for="o in options" :key="o.value" :value="o.value">{{ o.label }}</option></select>',
    },
  },
}
let get: MockInstance<typeof apiClient.get>
const wrappers: Array<{ unmount: () => void }> = []
function render(component: Parameters<typeof mount>[0]) {
  const wrapper = mount(component, { global })
  wrappers.push(wrapper)
  return wrapper
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.stubGlobal('uni', { navigateTo, setNavigationBarTitle })
  vi.spyOn(console, 'info').mockImplementation(() => undefined)
  vi.spyOn(console, 'warn').mockImplementation(() => undefined)
  vi.spyOn(console, 'error').mockImplementation(() => undefined)
  permissions.clear()
  for (const p of [
    'dashboard:read',
    'bi-analysis:read',
    'page-view:read',
    'statistics:read',
    'color-cards:read',
  ])
    permissions.add(p)
  route.query = {}
  get = vi.spyOn(apiClient, 'get').mockImplementation(async (path, query) => {
    if (path.endsWith('/dashboard/sales-stats')) return dashboard
    if (path.endsWith('/sales/kpi')) return bi(kpi)
    if (path.endsWith('/sales/by-time')) return bi([point])
    if (path.endsWith('/sales/by-customer')) return bi([customer])
    if (path.endsWith('/sales/by-product')) return bi([product])
    if (path.endsWith('/stats/by-day'))
      return [{ stat_date: '2026-12-01', total_views: 7, unique_sessions: 2 }]
    if (path.endsWith('/statistics/daily')) return { ...daily, date: query?.date }
    throw new Error(`Unexpected test request: ${path}`)
  })
})
afterEach(() => {
  wrappers.splice(0).forEach((w) => w.unmount())
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('data center read-only pages through real schemas', () => {
  it.each([
    { granted: [], expected: false },
    { granted: ['orders:read', 'data-center:read'], expected: false },
    { granted: ['statistics:read'], expected: false },
    { granted: ['color-cards:read'], expected: false },
    { granted: ['dashboard:read'], expected: true },
    { granted: ['bi-analysis:read'], expected: true },
    { granted: ['page-view:read'], expected: true },
    { granted: ['statistics:read', 'color-cards:read'], expected: true },
  ])('gates the workspace entry for $granted without requests', ({ granted, expected }) => {
    const can = (permission: string | string[]) =>
      (Array.isArray(permission) ? permission : [permission]).some((key) => granted.includes(key))
    expect(canReadDataCenter(can)).toBe(expected)
    expect(get).not.toHaveBeenCalled()
  })

  it('shows loading until the read completes', async () => {
    let resolve!: (value: unknown) => void
    get.mockReturnValueOnce(
      new Promise((done) => {
        resolve = done
      }),
    )
    const wrapper = render(DataCenterPage)
    expect(wrapper.text()).toContain('加载中')
    expect(wrapper.findComponent({ name: 'ChartPanel' }).exists()).toBe(false)
    resolve(dashboard)
    await flushPromises()
    expect(wrapper.findComponent({ name: 'ChartPanel' }).exists()).toBe(true)
  })

  it('reuses ChartPanel and FieldGroup and formats large money without floating-point conversion', async () => {
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(get).toHaveBeenCalledExactlyOnceWith('/api/v1/erp/dashboard/sales-stats')
    expect(wrapper.findComponent({ name: 'FieldGroup' }).exists()).toBe(true)
    expect(wrapper.findAllComponents({ name: 'ChartPanel' })).toHaveLength(6)
    expect(wrapper.text()).toContain('¥9007199254740993.25')
    expect(wrapper.text()).toContain('暂无图表数据')
    expect(wrapper.findComponent({ name: 'PaginationBar' }).exists()).toBe(false)
  })

  it('shows genuine empty sales as chart no-data, not a request failure', async () => {
    route.query = { section: 'sales' }
    get.mockResolvedValueOnce(bi([]))
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(wrapper.text()).toContain('暂无图表数据')
    expect(wrapper.find('.state-view__retry').exists()).toBe(false)
    expect(wrapper.findComponent({ name: 'PaginationBar' }).exists()).toBe(false)
  })

  it('shows a missing-field contract failure and retries against the same real endpoint', async () => {
    route.query = { section: 'overview' }
    get.mockResolvedValueOnce(bi({ total_sales: '12' }))
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(wrapper.text()).toContain('INVALID_RESPONSE')
    expect(wrapper.findComponent({ name: 'ChartPanel' }).exists()).toBe(false)
    await wrapper.get('.state-view__retry').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('¥1234.5')
    expect(get).toHaveBeenCalledTimes(2)
  })

  it('does not turn the actual numeric BI response into fake empty data or string money', async () => {
    route.query = { section: 'sales' }
    get.mockResolvedValueOnce(bi([{ ...point, total_amount: 1234.5, profit_amount: 12.5 }]))
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(wrapper.text()).toContain('INVALID_RESPONSE')
    expect(wrapper.text()).not.toContain('暂无图表数据')
    expect(wrapper.findComponent({ name: 'ChartPanel' }).exists()).toBe(false)
  })

  it.each(['FORBIDDEN', 'CSRF_TOKEN_INVALID', 'NETWORK_ERROR'])(
    'keeps %s failures explicit and recoverable',
    async (code) => {
      get.mockRejectedValueOnce(
        new AppError({
          code,
          message: 'Request rejected',
          httpStatus: code === 'NETWORK_ERROR' ? undefined : 403,
        }),
      )
      const wrapper = render(DataCenterPage)
      await flushPromises()
      expect(wrapper.text()).toContain(code)
      await wrapper.get('.state-view__retry').trigger('click')
      await flushPromises()
      expect(wrapper.text()).toContain('¥9007199254740993.25')
    },
  )

  it('renders null KPI growth as incomparable rather than zero percent', async () => {
    route.query = { section: 'overview' }
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(wrapper.text()).toContain('无可比数据')
    expect(wrapper.text()).not.toContain('0%')
  })

  it('sends inclusive date range and chosen granularity only to the sales aggregate', async () => {
    route.query = { section: 'sales' }
    const wrapper = render(DataCenterPage)
    await flushPromises()
    await wrapper.get('[data-test="start-date"]').setValue('2026-11-01')
    await wrapper.get('[data-test="end-date"]').setValue('2026-11-30')
    await wrapper.get('[data-test="granularity"]').setValue('month')
    await wrapper.get('[data-test="data-center-load"]').trigger('click')
    await flushPromises()
    expect(get).toHaveBeenLastCalledWith('/api/v1/erp/bi/sales/by-time', {
      start_date: '2026-11-01',
      end_date: '2026-11-30',
      granularity: 'month',
    })
    expect(wrapper.text()).toContain('¥1234.5')
  })

  it('converts inclusive page-view end date to the next exclusive UTC date, including year rollover', async () => {
    route.query = { section: 'pageViews' }
    const wrapper = render(DataCenterPage)
    await flushPromises()
    await wrapper.get('[data-test="start-date"]').setValue('2026-12-01')
    await wrapper.get('[data-test="end-date"]').setValue('2026-12-31')
    await wrapper.get('[data-test="data-center-load"]').trigger('click')
    await flushPromises()
    expect(get).toHaveBeenLastCalledWith('/api/v1/erp/page-view/stats/by-day', {
      date_from: '2026-12-01',
      date_to: '2027-01-01',
    })
    expect(wrapper.text()).toContain('2026-12-01')
    expect(wrapper.text()).toContain('7')
  })

  it('rejects impossible or reversed dates before requesting and preserves error state', async () => {
    route.query = { section: 'sales' }
    const wrapper = render(DataCenterPage)
    await flushPromises()
    get.mockClear()
    await wrapper.get('[data-test="start-date"]').setValue('2026-02-30')
    await wrapper.get('[data-test="data-center-load"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('VALIDATION_ERROR')
    expect(get).not.toHaveBeenCalled()
  })

  it('rejects an end date whose exclusive upper bound overflows the calendar', async () => {
    route.query = { section: 'pageViews' }
    const wrapper = render(DataCenterPage)
    await flushPromises()
    get.mockClear()
    await wrapper.get('[data-test="start-date"]').setValue('2026-12-01')
    await wrapper.get('[data-test="end-date"]').setValue('9999-12-31')
    await wrapper.get('[data-test="data-center-load"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('VALIDATION_ERROR')
    expect(get).not.toHaveBeenCalled()
    // The derived bound is rejected by the service's date schema, so nothing is sent and
    // the rejection is traced as a validation error rather than a silently truncated range.
    expect(console.warn).toHaveBeenCalledWith(
      '[miniapp] data_center.contract_rejected',
      expect.objectContaining({ code: 'VALIDATION_ERROR' }),
    )
  })

  it('shows zero color-card counters as real values with issued-date cohort semantics', async () => {
    route.query = { section: 'colorCards' }
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(wrapper.text()).toContain('按发放日期')
    expect(wrapper.findAll('[data-test^="chart-row-"]')).toHaveLength(5)
    expect(wrapper.text()).not.toContain('暂无图表数据')
  })

  it('hides every unavailable permission entry and performs no unauthorized request', async () => {
    permissions.clear()
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(get).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('没有数据中心读取权限')
    expect(wrapper.find('select').exists()).toBe(false)
    expect(wrapper.find('[data-test="data-center-ranking"]').exists()).toBe(false)
  })

  it('requires both the derived statistics permission and handler color-cards permission', async () => {
    permissions.delete('statistics:read')
    const wrapper = render(DataCenterPage)
    await flushPromises()
    expect(wrapper.findAll('option').map((o) => o.attributes('value'))).not.toContain('colorCards')
    route.query = { section: 'colorCards' }
    get.mockClear()
    const direct = render(DataCenterPage)
    await flushPromises()
    expect(direct.text()).toContain('FORBIDDEN')
    expect(get).not.toHaveBeenCalled()
  })

  it('opens only the registered ranking page and visibly reports navigation failure', async () => {
    navigateTo.mockImplementationOnce((options) => options.fail({ errMsg: 'failed' }))
    const wrapper = render(DataCenterPage)
    await flushPromises()
    await wrapper.get('[data-test="data-center-ranking"]').trigger('click')
    expect(navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/features/data-center/pages/ranking/index' }),
    )
    expect(wrapper.text()).toContain('页面跳转失败')
  })

  it('loads TOP N customer and product rankings without pagination or fake detail links', async () => {
    const wrapper = render(RankingPage)
    await flushPromises()
    expect(wrapper.text()).toContain('Customer A')
    expect(wrapper.text()).toContain('¥987.65')
    expect(wrapper.text()).toContain('累计销售额')
    await wrapper.get('[data-test="ranking-type"]').setValue('products')
    await wrapper.get('[data-test="ranking-limit"]').setValue('20')
    await wrapper.get('[data-test="ranking-load"]').trigger('click')
    await flushPromises()
    expect(get).toHaveBeenLastCalledWith('/api/v1/erp/bi/sales/by-product', { limit: 20 })
    expect(wrapper.text()).toContain('Cotton')
    expect(wrapper.text()).toContain('¥456.78')
    expect(wrapper.findComponent({ name: 'PaginationBar' }).exists()).toBe(false)
    expect(navigateTo).not.toHaveBeenCalled()
  })

  it('shows a genuine empty ranking with the shared chart empty hint', async () => {
    get.mockResolvedValueOnce(bi([]))
    const wrapper = render(RankingPage)
    await flushPromises()
    expect(wrapper.text()).toContain('暂无图表数据')
  })

  it('keeps numeric ranking money as an explicit contract error', async () => {
    get.mockResolvedValueOnce(bi([{ ...customer, total_amount: 987.65 }]))
    const wrapper = render(RankingPage)
    await flushPromises()
    expect(wrapper.text()).toContain('INVALID_RESPONSE')
    expect(wrapper.findComponent({ name: 'ChartPanel' }).exists()).toBe(false)
  })

  it('rejects direct unauthorized ranking routes and invalid types', async () => {
    permissions.delete('bi-analysis:read')
    const denied = render(RankingPage)
    await flushPromises()
    // Fail-closed: the page renders the denial itself and never sends an unauthorized read.
    expect(denied.text()).toContain('没有数据中心读取权限')
    expect(denied.find('[data-test="ranking-load"]').exists()).toBe(false)
    expect(get).not.toHaveBeenCalled()
    permissions.add('bi-analysis:read')
    route.query = { type: 'invalid' }
    const invalid = render(RankingPage)
    await flushPromises()
    expect(invalid.text()).toContain('VALIDATION_ERROR')
    expect(get).not.toHaveBeenCalled()
  })

  it('ignores an older response after a new filter read completes', async () => {
    let resolve!: (value: unknown) => void
    get.mockReturnValueOnce(
      new Promise((done) => {
        resolve = done
      }),
    )
    const wrapper = render(DataCenterPage)
    await wrapper.get('[data-test="metric"]').setValue('overview')
    await wrapper.get('[data-test="data-center-load"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('¥1234.5')
    resolve(dashboard)
    await flushPromises()
    expect(wrapper.text()).not.toContain('9007199254740993')
  })

  it('does not update an unmounted report or log stale errors', async () => {
    let reject!: (cause: unknown) => void
    get.mockReturnValueOnce(
      new Promise((_done, fail) => {
        reject = fail
      }),
    )
    const wrapper = render(DataCenterPage)
    wrapper.unmount()
    reject(new Error('late'))
    await flushPromises()
    expect(console.error).not.toHaveBeenCalled()
  })

  it('registers both pages and provides matching non-empty Chinese/English labels', () => {
    const pages = JSON.parse(readFileSync('src/pages.json', 'utf8')).pages as Array<{
      path: string
    }>
    for (const name of ['index', 'ranking'])
      expect(pages.some((p) => p.path === `features/data-center/pages/${name}/index`)).toBe(true)
    expect(Object.keys(dictionaries['en-US'].dataCenter).sort()).toEqual(
      Object.keys(dictionaries['zh-CN'].dataCenter).sort(),
    )
    const keys: MessageKey[] = [
      'workspace.dataCenter',
      ...Object.keys(dictionaries['zh-CN'].dataCenter).map(
        (leaf) => `dataCenter.${leaf}` as MessageKey,
      ),
    ]
    for (const key of keys) {
      expect(createTranslator('zh-CN')(key).trim().length).toBeGreaterThan(0)
      expect(createTranslator('en-US')(key).trim().length).toBeGreaterThan(0)
    }
  })
})
