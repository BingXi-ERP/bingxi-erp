import { readFileSync } from 'node:fs'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { AppError } from '../../src/shared/api/response'
import { createTranslator, dictionaries, type MessageKey } from '../../src/shared/i18n'
import { SEARCH_READ_PERMISSIONS } from '../../src/features/search/types'

const {
  products,
  customers,
  salesOrders,
  docTypes,
  salesOrderId,
  navigateTo,
  setNavigationBarTitle,
  route,
  permissions,
} = vi.hoisted(() => ({
  products: vi.fn(),
  customers: vi.fn(),
  salesOrders: vi.fn(),
  docTypes: vi.fn(),
  salesOrderId: vi.fn(),
  navigateTo: vi.fn(),
  setNavigationBarTitle: vi.fn(),
  route: { query: {} as Record<string, string> },
  permissions: new Set<string>(),
}))
vi.mock('@dcloudio/uni-app', () => ({
  onLoad: (callback: (query: Record<string, string>) => void) => callback(route.query),
}))
vi.mock('../../src/features/auth', () => ({
  useSessionStore: () => ({
    can: (permission: string | string[]) =>
      (Array.isArray(permission) ? permission : [permission]).some((p) => permissions.has(p)),
  }),
}))
vi.mock('../../src/features/search/services/search', () => ({
  searchService: { products, customers, salesOrders, docTypes, salesOrderId },
}))

import SearchPage from '../../src/features/search/pages/index/index.vue'
import ResultPage from '../../src/features/search/pages/result/index.vue'
import ImagePage from '../../src/features/search/pages/image/index.vue'
import RecordsPage from '../../src/features/search/pages/records/index.vue'

const product = {
  id: 1,
  name: 'Cotton',
  code: 'P-1',
  category: null,
  spec: null,
  unit: 'm',
  color_no: null,
  pantone_code: null,
  price: 12.5,
}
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
      emits: ['update:modelValue', 'confirm'],
      template:
        '<input :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    },
    WSelect: {
      props: ['modelValue', 'options'],
      emits: ['update:modelValue'],
      template:
        '<select :value="modelValue" @change="$emit(\'update:modelValue\', $event.target.value)"><option v-for="option in options" :key="option.value" :value="option.value">{{ option.label }}</option></select>',
    },
  },
}
const wrappers: Array<{ unmount: () => void }> = []
function render(page: Parameters<typeof mount>[0]) {
  const wrapper = mount(page, { global })
  wrappers.push(wrapper)
  return wrapper
}
let warnSpy: ReturnType<typeof vi.spyOn>
let errorSpy: ReturnType<typeof vi.spyOn>

beforeEach(() => {
  vi.resetAllMocks()
  vi.stubGlobal('uni', { navigateTo, setNavigationBarTitle })
  warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => undefined)
  errorSpy = vi.spyOn(console, 'error').mockImplementation(() => undefined)
  permissions.clear()
  for (const p of [
    'products:read',
    'customers:read',
    'sales-orders:read',
    'orders:read',
    'doc-types:read',
  ])
    permissions.add(p)
  route.query = { type: 'products', keyword: 'Cotton' }
  products.mockResolvedValue({ items: [product], total: 1, from: 0, size: 20, took_ms: 1 })
  customers.mockResolvedValue({
    items: [{ id: 2, name: 'Customer', code: 'C-2' }],
    total: 1,
    from: 0,
    size: 20,
    took_ms: 1,
  })
  salesOrders.mockResolvedValue({
    items: [{ order_no: 'SO-3', customer_name: 'Customer', status: 'draft' }],
    total: 1,
    from: 0,
    size: 20,
    took_ms: 1,
  })
  docTypes.mockResolvedValue([
    { type: 'Product', index: 'products', desc_zh: 'Products', doc_count: 1 },
  ])
  salesOrderId.mockResolvedValue(9)
})
afterEach(() => {
  for (const wrapper of wrappers.splice(0)) wrapper.unmount()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('search pages', () => {
  it('submits an encoded keyword and supported type using the shared FieldGroup form', async () => {
    const wrapper = render(SearchPage)
    await flushPromises()
    expect(wrapper.findComponent({ name: 'FieldGroup' }).exists()).toBe(true)
    await wrapper.get('input').setValue(' Cotton & silk ')
    await wrapper.get('[data-test="search-submit"]').trigger('click')
    expect(navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({
        url: '/features/search/pages/result/index?type=products&keyword=Cotton%20%26%20silk',
      }),
    )
    expect(products).not.toHaveBeenCalled()
    expect(wrapper.find('[data-test="image-search"]').exists()).toBe(false)
  })

  it('does not submit blank keywords or render types without their actual search permissions', async () => {
    permissions.delete('sales-orders:read')
    permissions.delete('customers:read')
    const wrapper = render(SearchPage)
    await flushPromises()
    await wrapper.get('input').setValue('  ')
    await wrapper.get('[data-test="search-submit"]').trigger('click')
    expect(navigateTo).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('请输入有效的搜索类型和关键词')
    expect(wrapper.findAll('option').map((o) => o.attributes('value'))).toEqual(['products'])
  })

  it('shows a permission denial without issuing any search or metadata request', async () => {
    permissions.clear()
    const wrapper = render(SearchPage)
    await flushPromises()
    expect(wrapper.find('[data-test="search-submit"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('没有此搜索类型的读取权限')
    expect(docTypes).not.toHaveBeenCalled()
    expect(products).not.toHaveBeenCalled()
  })

  it('loads document type counts only with permission and visibly retries metadata errors', async () => {
    docTypes.mockRejectedValueOnce(new Error('offline'))
    const wrapper = render(SearchPage)
    await flushPromises()
    expect(wrapper.text()).toContain('搜索类型加载失败')
    await wrapper.get('.state-view__retry').trigger('click')
    await flushPromises()
    expect(wrapper.findComponent({ name: 'ChartPanel' }).exists()).toBe(true)
    expect(wrapper.text()).toContain('商品')
    expect(docTypes).toHaveBeenCalledTimes(2)
  })

  it('does not require doc-types permission to perform permitted product searches', async () => {
    permissions.delete('doc-types:read')
    const wrapper = render(SearchPage)
    await flushPromises()
    expect(docTypes).not.toHaveBeenCalled()
    expect(wrapper.find('[data-test="search-submit"]').exists()).toBe(true)
  })

  it('opens the two unavailable-capability pages through reachable info entries only', async () => {
    const wrapper = render(SearchPage)
    await flushPromises()
    // 入口文案是"能力说明"，不是"图片搜索/搜索记录"：按钮不得暗示可搜图或可查记录。
    expect(wrapper.get('[data-test="search-image-info"]').text()).toBe('图片搜索能力说明')
    expect(wrapper.get('[data-test="search-records-info"]').text()).toBe('搜索记录能力说明')
    expect(wrapper.text()).not.toContain('上传')
    await wrapper.get('[data-test="search-image-info"]').trigger('click')
    expect(navigateTo).toHaveBeenLastCalledWith(
      expect.objectContaining({ url: '/features/search/pages/image/index' }),
    )
    await wrapper.get('[data-test="search-records-info"]').trigger('click')
    expect(navigateTo).toHaveBeenLastCalledWith(
      expect.objectContaining({ url: '/features/search/pages/records/index' }),
    )
    expect(products).not.toHaveBeenCalled()
    expect(docTypes).toHaveBeenCalledTimes(1)
  })

  it('decodes an encoded keyword before querying and shows the decoded text in the form', async () => {
    route.query = { type: 'products', keyword: 'Cotton%20%26%20silk' }
    const wrapper = render(ResultPage)
    await flushPromises()
    expect(products).toHaveBeenCalledExactlyOnceWith({
      keyword: 'Cotton & silk',
      from: 0,
      size: 20,
    })
    expect((wrapper.get('input').element as HTMLInputElement).value).toBe('Cotton & silk')
  })

  it('decodes non-ASCII keywords instead of sending the percent-encoded string', async () => {
    route.query = { type: 'products', keyword: encodeURIComponent('坯布 春亚纺') }
    const wrapper = render(ResultPage)
    await flushPromises()
    expect(products).toHaveBeenCalledExactlyOnceWith({
      keyword: '坯布 春亚纺',
      from: 0,
      size: 20,
    })
    expect(wrapper.get('[data-test="search-result"]').text()).toContain('Cotton')
  })

  it.each(['%E5%', '%', '%ZZ'])(
    'rejects a malformed encoded keyword %s without issuing a request',
    async (keyword) => {
      route.query = { type: 'products', keyword }
      const wrapper = render(ResultPage)
      await flushPromises()
      expect(wrapper.text()).toContain('请输入有效的搜索类型和关键词')
      expect(products).not.toHaveBeenCalled()
      expect(customers).not.toHaveBeenCalled()
      expect(salesOrders).not.toHaveBeenCalled()
      expect(warnSpy).toHaveBeenCalledWith('[miniapp] search.query_decode_failed', {
        code: 'VALIDATION_ERROR',
        reason: 'INVALID_ENCODING',
      })
    },
  )

  it('carries a Chinese keyword with spaces from the search page to the result page', async () => {
    const searchPage = render(SearchPage)
    await flushPromises()
    await searchPage.get('input').setValue('坯布 春亚纺')
    await searchPage.get('[data-test="search-submit"]').trigger('click')
    const target = navigateTo.mock.calls.at(-1)?.[0] as { url: string }
    // 只切分查询串、不做解码：结果页必须自己把编码串还原成用户输入的原文。
    const query = Object.fromEntries(
      target.url
        .slice(target.url.indexOf('?') + 1)
        .split('&')
        .map((pair) => {
          const index = pair.indexOf('=')
          return [pair.slice(0, index), pair.slice(index + 1)]
        }),
    )
    expect(query).toEqual({ type: 'products', keyword: encodeURIComponent('坯布 春亚纺') })

    route.query = query
    const resultPage = render(ResultPage)
    await flushPromises()
    expect(products).toHaveBeenCalledExactlyOnceWith({
      keyword: '坯布 春亚纺',
      from: 0,
      size: 20,
    })
    expect((resultPage.get('input').element as HTMLInputElement).value).toBe('坯布 春亚纺')
  })

  it('loads keywords with from/size and opens the real product detail', async () => {
    const wrapper = render(ResultPage)
    await flushPromises()
    expect(products).toHaveBeenCalledExactlyOnceWith({ keyword: 'Cotton', from: 0, size: 20 })
    expect(wrapper.get('[data-test="search-result"]').text()).toContain('Cotton')
    await wrapper.get('[data-test="search-result"]').trigger('click')
    await flushPromises()
    expect(navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/features/catalog/pages/products/detail?id=1' }),
    )
  })

  it('opens real customer details and resolves order numbers before order navigation', async () => {
    route.query = { type: 'customers', keyword: 'Customer' }
    const customerPage = render(ResultPage)
    await flushPromises()
    await customerPage.get('[data-test="search-result"]').trigger('click')
    expect(navigateTo).toHaveBeenLastCalledWith(
      expect.objectContaining({ url: '/features/customers/pages/detail/index?id=2' }),
    )
    route.query = { type: 'sales-orders', keyword: 'SO-3' }
    const orderPage = render(ResultPage)
    await flushPromises()
    await orderPage.get('[data-test="search-result"]').trigger('click')
    await flushPromises()
    expect(salesOrderId).toHaveBeenCalledWith('SO-3')
    expect(navigateTo).toHaveBeenLastCalledWith(
      expect.objectContaining({ url: '/features/orders/pages/detail/index?id=9' }),
    )
  })

  it('does not expose an order detail action without orders:read', async () => {
    permissions.delete('orders:read')
    route.query = { type: 'sales-orders', keyword: 'SO-3' }
    const wrapper = render(ResultPage)
    await flushPromises()
    expect(wrapper.text()).toContain('SO-3')
    expect(wrapper.find('[data-test="search-result"]').exists()).toBe(false)
    expect(salesOrderId).not.toHaveBeenCalled()
  })

  it.each(['unknown', '', 'Product'])(
    'explicitly rejects unsupported route types %s',
    async (type) => {
      route.query = { type, keyword: 'Cotton' }
      const wrapper = render(ResultPage)
      await flushPromises()
      expect(wrapper.text()).toContain('请输入有效的搜索类型和关键词')
      expect(products).not.toHaveBeenCalled()
      expect(customers).not.toHaveBeenCalled()
      expect(salesOrders).not.toHaveBeenCalled()
    },
  )

  it('rejects direct access to a forbidden type without a request', async () => {
    permissions.delete('products:read')
    const wrapper = render(ResultPage)
    await flushPromises()
    expect(wrapper.text()).toContain('没有此搜索类型的读取权限')
    expect(products).not.toHaveBeenCalled()
  })

  it('distinguishes genuine empty results from request failures', async () => {
    products.mockResolvedValue({ items: [], total: 0, from: 0, size: 20, took_ms: 0 })
    const wrapper = render(ResultPage)
    await flushPromises()
    expect(wrapper.text()).toContain('没有匹配的搜索结果')
    expect(wrapper.find('.state-view__retry').exists()).toBe(false)
    expect(wrapper.find('[data-test="search-result"]').exists()).toBe(false)
  })

  it('retries the identical failed offset using shared PaginationBar without sending page keys', async () => {
    products.mockResolvedValueOnce({ items: [product], total: 41, from: 0, size: 20, took_ms: 1 })
    const wrapper = render(ResultPage)
    await flushPromises()
    products.mockRejectedValueOnce(new AppError({ code: 'NETWORK_ERROR', message: 'Offline' }))
    await wrapper.get('[data-test="next"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('Offline')
    expect(wrapper.find('[data-test="search-result"]').exists()).toBe(false)
    products.mockResolvedValueOnce({ items: [product], total: 41, from: 20, size: 20, took_ms: 1 })
    await wrapper.get('.state-view__retry').trigger('click')
    await flushPromises()
    expect(products.mock.calls).toEqual([
      [{ keyword: 'Cotton', from: 0, size: 20 }],
      [{ keyword: 'Cotton', from: 20, size: 20 }],
      [{ keyword: 'Cotton', from: 20, size: 20 }],
    ])
    expect(wrapper.findComponent({ name: 'PaginationBar' }).exists()).toBe(true)
  })

  it('resets the offset once when changing the shared pager size', async () => {
    products.mockResolvedValueOnce({ items: [product], total: 50, from: 0, size: 20, took_ms: 1 })
    const wrapper = render(ResultPage)
    await flushPromises()
    products.mockResolvedValueOnce({ items: [product], total: 50, from: 0, size: 10, took_ms: 1 })
    await wrapper.get('[data-test="page-size-10"]').trigger('click')
    await flushPromises()
    expect(products).toHaveBeenCalledTimes(2)
    expect(products).toHaveBeenLastCalledWith({ keyword: 'Cotton', from: 0, size: 10 })
  })

  it('does not let stale responses overwrite a newer keyword search', async () => {
    let resolveOld!: (value: unknown) => void
    products.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveOld = resolve
        }),
    )
    const wrapper = render(ResultPage)
    await wrapper.get('input').setValue('Silk')
    products.mockResolvedValueOnce({
      items: [{ ...product, name: 'Silk' }],
      total: 1,
      from: 0,
      size: 20,
      took_ms: 1,
    })
    await wrapper.get('[data-test="search-submit"]').trigger('click')
    await flushPromises()
    resolveOld({ items: [product], total: 100, from: 0, size: 20, took_ms: 1 })
    await flushPromises()
    expect(wrapper.get('[data-test="search-result"]').text()).toContain('Silk')
    expect(wrapper.get('[data-test="search-result"]').text()).not.toContain('Cotton')
  })

  it('surfaces order-resolution and navigation failures without inventing a detail', async () => {
    route.query = { type: 'sales-orders', keyword: 'SO-3' }
    salesOrderId.mockRejectedValueOnce(
      new AppError({ code: 'NOT_FOUND', message: 'Order missing' }),
    )
    const wrapper = render(ResultPage)
    await flushPromises()
    await wrapper.get('[data-test="search-result"]').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('Order missing')
    expect(navigateTo).not.toHaveBeenCalled()
  })

  it('renders image-search as an explicit unavailable state without upload or fake search controls', async () => {
    const wrapper = render(ImagePage)
    await flushPromises()
    expect(wrapper.text()).toContain('后端尚未提供图片上传与识别搜索能力')
    expect(wrapper.find('button').exists()).toBe(false)
    expect(wrapper.find('input').exists()).toBe(false)
    expect(wrapper.findComponent({ name: 'UploadField' }).exists()).toBe(false)
    expect(warnSpy).toHaveBeenCalledWith('[miniapp] search.image_unavailable', {
      code: 'NOT_IMPLEMENTED',
    })
    expect(products).not.toHaveBeenCalled()
  })

  it('does not fake cloud search records with local storage or an empty success list', async () => {
    const wrapper = render(RecordsPage)
    await flushPromises()
    expect(wrapper.text()).toContain('后端尚未提供搜索记录查询能力')
    expect(wrapper.find('button').exists()).toBe(false)
    expect(wrapper.find('[data-test="search-result"]').exists()).toBe(false)
    expect(warnSpy).toHaveBeenCalledWith('[miniapp] search.records_unavailable', {
      code: 'NOT_IMPLEMENTED',
    })
    expect(errorSpy).not.toHaveBeenCalled()
  })

  it('registers all four pages and translates every new search message in both languages', () => {
    const pages = JSON.parse(readFileSync('src/pages.json', 'utf8')).pages as Array<{
      path: string
    }>
    for (const page of ['index', 'result', 'records', 'image']) {
      expect(pages.map((p) => p.path)).toContain(`features/search/pages/${page}/index`)
    }
    for (const leaf of Object.keys(dictionaries['zh-CN'].search)) {
      const key = `search.${leaf}` as MessageKey
      expect(createTranslator('zh-CN')(key).length).toBeGreaterThan(0)
      expect(createTranslator('en-US')(key).length).toBeGreaterThan(0)
    }
    const workspace = readFileSync('src/features/workspace/pages/index/index.vue', 'utf8')
    expect(workspace).toContain('/features/search/pages/index/index')
    // 入口门控必须用真实派生键集合，不得自造 search:read（后端无此键 ⇒ 入口恒不可达）。
    expect(workspace).toContain('SEARCH_READ_PERMISSIONS')
    expect(workspace).not.toContain('permission="search:read"')
    expect(SEARCH_READ_PERMISSIONS).toEqual([
      'products:read',
      'customers:read',
      'sales-orders:read',
    ])
    for (const leaf of Object.keys(dictionaries['zh-CN'].workspace)) {
      const key = `workspace.${leaf}` as MessageKey
      expect(createTranslator('zh-CN')(key).length).toBeGreaterThan(0)
      expect(createTranslator('en-US')(key).length).toBeGreaterThan(0)
    }
  })
})
