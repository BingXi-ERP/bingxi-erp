import automator from 'miniprogram-automator'
import { randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { openLoginPage, readWorkspaceUsername, requiredEnv, withMiniProgram } from './automator'

const repoRoot = resolve(import.meta.dirname, '../../..')

type MiniProgram = Awaited<ReturnType<typeof automator.connect>>
type Page = NonNullable<Awaited<ReturnType<MiniProgram['currentPage']>>>
type Element = NonNullable<Awaited<ReturnType<Page['$']>>>

const currentPhase4Pages = [
  '/pages/login/index',
  '/features/workspace/pages/index/index',
  '/features/customers/pages/list/index',
  '/features/customers/pages/detail/index',
  '/features/customers/pages/form/index',
  '/features/catalog/pages/products/index',
  '/features/catalog/pages/products/detail',
  '/features/catalog/pages/products/form',
  '/features/catalog/pages/color-cards/index',
  '/features/catalog/pages/color-cards/detail',
  '/features/catalog/pages/color-cards/form',
  '/features/orders/pages/list/index',
  '/features/orders/pages/detail/index',
  '/features/orders/pages/create/index',
  '/features/printing/pages/task/index',
  '/features/payments/pages/list/index',
  '/features/payments/pages/detail/index',
  '/features/payments/pages/collect/index',
  '/features/sales-returns/pages/list/index',
  '/features/sales-returns/pages/detail/index',
  '/features/sales-returns/pages/create/index',
  '/features/search/pages/index/index',
  '/features/search/pages/result/index',
  '/features/search/pages/records/index',
  '/features/search/pages/image/index',
  '/features/data-center/pages/index/index',
  '/features/data-center/pages/ranking/index',
]

interface Fixture {
  suffix: string
  customerName: string
  customerCode: string
  customerId: number
  productName: string
  productCode: string
  productId: number
  orderNo: string
  orderId: number
  paymentNo: string
  paymentId: number
}

class CookieJar {
  private readonly cookies = new Map<string, string>()

  capture(response: Response): void {
    for (const setCookie of response.headers.getSetCookie()) {
      const nameValue = setCookie.split(';', 1)[0]
      if (!nameValue) continue
      const separator = nameValue.indexOf('=')
      if (separator <= 0) continue
      const name = nameValue.slice(0, separator).trim()
      const value = nameValue.slice(separator + 1).trim()
      if (name && value) this.cookies.set(name, value)
    }
  }

  header(): string {
    return [...this.cookies.entries()].map(([name, value]) => `${name}=${value}`).join('; ')
  }

  csrfToken(): string {
    const token = this.cookies.get('csrf_token')
    if (!token) throw new Error('登录响应未下发 csrf_token Cookie')
    return token
  }
}

interface ApiClient {
  baseUrl: string
  jar: CookieJar
}

function asRecord(value: unknown, label: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new Error(`${label} 不是 JSON 对象`)
  }
  return value as Record<string, unknown>
}

function requireString(record: Record<string, unknown>, key: string, label: string): string {
  const value = record[key]
  if (typeof value !== 'string' || value.trim().length === 0) {
    throw new Error(`${label}.${key} 缺失或不是有效字符串`)
  }
  return value
}

function requireNumber(record: Record<string, unknown>, key: string, label: string): number {
  const value = record[key]
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value <= 0) {
    throw new Error(`${label}.${key} 缺失或不是有效正整数`)
  }
  return value
}

async function requestData(
  client: ApiClient,
  method: 'GET' | 'POST',
  path: string,
  body?: unknown,
  authenticated = true,
): Promise<unknown> {
  const headers: Record<string, string> = { 'X-Requested-With': 'XMLHttpRequest' }
  if (body !== undefined) headers['Content-Type'] = 'application/json'
  if (authenticated) {
    headers.Cookie = client.jar.header()
    if (method === 'POST') headers['x-csrf-token'] = client.jar.csrfToken()
  }

  console.info('PHASE4_E2E_HTTP_REQUEST', { method, path, authenticated })
  const response = await fetch(new URL(path, `${client.baseUrl}/`), {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: AbortSignal.timeout(30_000),
  })
  client.jar.capture(response)

  const text = await response.text()
  let payload: unknown
  try {
    payload = text ? (JSON.parse(text) as unknown) : undefined
  } catch (error) {
    throw new Error(`${method} ${path} 返回非 JSON 响应：HTTP ${response.status}`, {
      cause: error,
    })
  }

  console.info('PHASE4_E2E_HTTP_RESPONSE', { method, path, status: response.status })
  if (!response.ok) {
    console.error('PHASE4_E2E_HTTP_FAILURE', { method, path, status: response.status, payload })
    throw new Error(`${method} ${path} 失败：HTTP ${response.status}`)
  }

  const envelope = asRecord(payload, `${method} ${path} 响应信封`)
  if (envelope.code !== 200) {
    throw new Error(`${method} ${path} 成功 HTTP 响应中的 code 不是 200`)
  }
  if (!('data' in envelope)) throw new Error(`${method} ${path} 响应缺少 data`)
  return envelope.data
}

async function loginApi(client: ApiClient): Promise<void> {
  const data = asRecord(
    await requestData(
      client,
      'POST',
      '/api/v1/erp/auth/login',
      {
        username: requiredEnv('E2E_USERNAME'),
        password: requiredEnv('E2E_PASSWORD'),
      },
      false,
    ),
    '登录响应 data',
  )
  const user = asRecord(data.user, '登录响应 user')
  expect(requireString(user, 'username', '登录用户')).toBe(requiredEnv('E2E_USERNAME'))
  console.info('PHASE4_E2E_API_LOGIN_OK')
}

async function prepareFixture(): Promise<Fixture> {
  const baseUrl = requiredEnv('E2E_BASE_URL').replace(/\/+$/, '')
  const parsedBaseUrl = new URL(baseUrl)
  if (!['http:', 'https:'].includes(parsedBaseUrl.protocol)) {
    throw new Error('E2E_BASE_URL 必须是 http(s) 地址')
  }

  const client: ApiClient = { baseUrl, jar: new CookieJar() }
  await loginApi(client)
  const suffix = `${Date.now()}-${randomUUID().slice(0, 8).toUpperCase()}`
  const purpose = `[E2E阶段4] ${suffix}`

  const customer = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/crm/customers', {
      customer_code: `PHASE4-C-${suffix}`,
      customer_name: `${purpose} 客户`,
      customer_type: 'other',
      status: 'active',
      credit_limit: '100000.00',
      payment_terms: 30,
      notes: purpose,
    }),
    '创建客户响应',
  )
  const customerId = requireNumber(customer, 'id', '客户')

  const product = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/products', {
      name: `${purpose} 全棉白坯布`,
      code: `PHASE4-P-${suffix}`,
      unit: '米',
      product_type: '坯布',
      fabric_composition: '100% 棉',
      width: '150.00',
      gram_weight: '180.00',
      standard_price: '25.00',
      status: 'active',
      description: purpose,
    }),
    '创建产品响应',
  )
  const productId = requireNumber(product, 'id', '产品')

  const order = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/sales/orders', {
      customer_id: customerId,
      notes: purpose,
      items: [
        {
          product_id: productId,
          quantity: '10.00',
          unit_price: '25.00',
          tax_percent: '13.00',
          color_no: '',
        },
      ],
    }),
    '创建销售订单响应',
  )
  const orderId = requireNumber(order, 'id', '销售订单')
  const orderNo = requireString(order, 'order_no', '销售订单')

  const payment = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/finance/payments', {
      amount: '1280.00',
      payment_date: new Date().toISOString().slice(0, 10),
      payment_method: 'bank',
      notes: purpose,
    }),
    '创建付款响应',
  )
  const paymentId = requireNumber(payment, 'id', '付款')
  const paymentNo = requireString(payment, 'payment_no', '付款')

  const fixture: Fixture = {
    suffix,
    customerName: `${purpose} 客户`,
    customerCode: `PHASE4-C-${suffix}`,
    customerId,
    productName: `${purpose} 全棉白坯布`,
    productCode: `PHASE4-P-${suffix}`,
    productId,
    orderNo,
    orderId,
    paymentNo,
    paymentId,
  }
  console.info('PHASE4_E2E_FIXTURE_READY', {
    customerId,
    productId,
    orderId,
    paymentId,
    orderNo,
    paymentNo,
  })
  return fixture
}

function delay(milliseconds: number): Promise<void> {
  return new Promise((resolvePromise) => setTimeout(resolvePromise, milliseconds))
}

async function waitForRoute(miniProgram: MiniProgram, route: string): Promise<Page> {
  const deadline = Date.now() + 30_000
  while (Date.now() < deadline) {
    const page = await miniProgram.currentPage()
    if (page?.path === route) return page
    await delay(200)
  }
  const current = await miniProgram.currentPage()
  throw new Error(`等待页面 ${route} 超时，当前页面：${current?.path ?? '<none>'}`)
}

async function requireElement(page: Page, selector: string): Promise<Element> {
  const element = await page.$(selector)
  if (!element) throw new Error(`页面元素不存在：${selector}`)
  return element
}

async function waitForText(page: Page, selector: string, expected: string): Promise<Element> {
  const deadline = Date.now() + 15_000
  while (Date.now() < deadline) {
    const element = await page.$(selector)
    if (element && (await element.text()).includes(expected)) return element
    await delay(200)
  }
  throw new Error(`等待元素文本超时：${selector} 应包含 ${expected}`)
}

async function waitForAnyElement(page: Page, selectors: string[]): Promise<void> {
  const deadline = Date.now() + 15_000
  while (Date.now() < deadline) {
    for (const selector of selectors) {
      if (await page.$(selector)) return
    }
    await delay(200)
  }
  throw new Error(`等待任一元素超时：${selectors.join(' / ')}`)
}

async function inputBySelector(page: Page, selector: string, value: string): Promise<void> {
  const input = await page.$(selector)
  if (!(input instanceof automator.InputElement)) {
    throw new Error(`输入框不可用：${selector}`)
  }
  await input.input(value)
}

async function searchCard(
  page: Page,
  cardSelector: string,
  filterSelector: string,
  keyword: string,
  loadMethod = 'load',
): Promise<Element> {
  await inputBySelector(page, filterSelector, keyword)
  await page.callMethod(loadMethod)
  const deadline = Date.now() + 30_000
  while (Date.now() < deadline) {
    const cards = (await page.$$(cardSelector)) as Element[]
    for (const card of cards) {
      if ((await card.text()).includes(keyword)) return card
    }
    await delay(200)
  }
  throw new Error(`列表未出现专用测试行：${cardSelector} / ${keyword}`)
}

describe('miniapp phase4 full runtime coverage', () => {
  it('declared pages match the current phase4 runtime coverage set', () => {
    const config = JSON.parse(
      readFileSync(resolve(repoRoot, 'miniapp/src/pages.json'), 'utf8'),
    ) as {
      pages: Array<{ path: string }>
      subPackages?: Array<{ root: string; pages: Array<{ path: string }> }>
    }
    const declared = [
      ...config.pages.map((page) => page.path),
      ...(config.subPackages ?? []).flatMap((subPackage) =>
        subPackage.pages.map((page) => `${subPackage.root.replace(/\/$/, '')}/${page.path}`),
      ),
    ]
    expect([...declared].sort()).toEqual([...currentPhase4Pages].sort())
  })

  it('runs the implemented phase4 domains against the real backend through the miniapp UI', async () => {
    const username = requiredEnv('E2E_USERNAME')
    const fixture = await prepareFixture()

    await withMiniProgram(async (miniProgram) => {
      await openLoginPage(miniProgram)
      const loginPage = await miniProgram.currentPage()
      if (!loginPage) throw new Error('登录页不存在')
      const usernameInput = await loginPage.$('input[name="username"]')
      const passwordInput = await loginPage.$('input[name="password"]')
      if (!(usernameInput instanceof automator.InputElement)) {
        throw new Error('用户名输入框不可用')
      }
      if (!(passwordInput instanceof automator.InputElement)) {
        throw new Error('密码输入框不可用')
      }
      await usernameInput.input(username)
      await passwordInput.input(requiredEnv('E2E_PASSWORD'))
      console.info('PHASE4_E2E_MINIAPP_LOGIN_SUBMIT')
      await loginPage.callMethod('onSubmit')
      await waitForRoute(miniProgram, '/features/workspace/pages/index/index')
      expect(await readWorkspaceUsername(miniProgram)).toBe(username)

      // 客户：列表筛选 -> 详情回显真实客户。
      const customersPage = await miniProgram.reLaunch('/features/customers/pages/list/index')
      if (!customersPage) throw new Error('无法打开客户列表页')
      await customersPage.waitFor('/features/customers/pages/list/index')
      const customerCard = await searchCard(
        customersPage,
        '[data-test="customer-card"]',
        '.customers__filter input',
        fixture.customerCode,
      )
      await customerCard.tap()
      const customerDetailPage = await waitForRoute(
        miniProgram,
        '/features/customers/pages/detail/index',
      )
      await waitForText(customerDetailPage, '.customers__detail-name', fixture.customerName)
      console.info('PHASE4_E2E_CUSTOMER_OK', { customerCode: fixture.customerCode })

      // 产品：列表筛选 -> 详情回显真实产品。
      const productsPage = await miniProgram.reLaunch('/features/catalog/pages/products/index')
      if (!productsPage) throw new Error('无法打开产品列表页')
      await productsPage.waitFor('/features/catalog/pages/products/index')
      const productCard = await searchCard(
        productsPage,
        '[data-test="product-card"]',
        '.catalog__filter input',
        fixture.productCode,
      )
      await productCard.tap()
      const productDetailPage = await waitForRoute(
        miniProgram,
        '/features/catalog/pages/products/detail',
      )
      await waitForText(productDetailPage, '.catalog__name', fixture.productName)
      console.info('PHASE4_E2E_PRODUCT_OK', { productCode: fixture.productCode })

      // 订单：列表筛选 -> 详情回显真实订单号。
      const ordersPage = await miniProgram.reLaunch('/features/orders/pages/list/index')
      if (!ordersPage) throw new Error('无法打开订单列表页')
      await ordersPage.waitFor('/features/orders/pages/list/index')
      const orderCard = await searchCard(
        ordersPage,
        '[data-test="order-card"]',
        '.orders__filter input',
        fixture.orderNo,
      )
      await orderCard.tap()
      const orderDetailPage = await waitForRoute(miniProgram, '/features/orders/pages/detail/index')
      await waitForText(orderDetailPage, '.orders__no', fixture.orderNo)
      console.info('PHASE4_E2E_ORDER_OK', { orderNo: fixture.orderNo })

      // 付款：列表筛选 -> 详情回显真实付款单号。
      const paymentsPage = await miniProgram.reLaunch('/features/payments/pages/list/index')
      if (!paymentsPage) throw new Error('无法打开付款列表页')
      await paymentsPage.waitFor('/features/payments/pages/list/index')
      const paymentCard = await searchCard(
        paymentsPage,
        '[data-test="payment-card"]',
        '.payments__filter input',
        fixture.paymentNo,
      )
      await paymentCard.tap()
      const paymentDetailPage = await waitForRoute(
        miniProgram,
        '/features/payments/pages/detail/index',
      )
      await waitForText(paymentDetailPage, '.payments__no', fixture.paymentNo)
      console.info('PHASE4_E2E_PAYMENT_OK', { paymentNo: fixture.paymentNo })

      // 销售退货、色卡、打印任务入口：打开页面并等待各自列表/表单外壳，不做假数据断言。
      for (const [route, selector] of [
        ['/features/sales-returns/pages/list/index', '.sales-returns__filter input'],
        ['/features/catalog/pages/color-cards/index', '.catalog__filter input'],
        ['/features/printing/pages/task/index', '[data-test="print-task-submit"]'],
      ] as const) {
        const page = await miniProgram.reLaunch(route)
        if (!page) throw new Error(`无法打开页面：${route}`)
        await page.waitFor(route)
        await requireElement(page, selector)
        console.info('PHASE4_E2E_PAGE_OPENED', { route })
      }

      // 搜索：真实关键词进入结果页。
      const searchPage = await miniProgram.reLaunch('/features/search/pages/index/index')
      if (!searchPage) throw new Error('无法打开搜索页')
      await searchPage.waitFor('/features/search/pages/index/index')
      await requireElement(searchPage, '[data-test="search-submit"]')
      await inputBySelector(searchPage, '.search-form input', fixture.productName)
      await (await requireElement(searchPage, '[data-test="search-submit"]')).tap()
      const searchResultPage = await waitForRoute(
        miniProgram,
        '/features/search/pages/result/index',
      )
      await waitForAnyElement(searchResultPage, [
        '[data-test="search-result"]',
        '[data-test="search-result-readonly"]',
      ])
      console.info('PHASE4_E2E_SEARCH_OK', { keyword: fixture.productName })

      // 数据中心：真实聚合入口加载，ranking 页面可打开并加载。
      const dataCenterPage = await miniProgram.reLaunch('/features/data-center/pages/index/index')
      if (!dataCenterPage) throw new Error('无法打开数据中心页')
      await dataCenterPage.waitFor('/features/data-center/pages/index/index')
      await (await requireElement(dataCenterPage, '[data-test="data-center-load"]')).tap()
      await waitForAnyElement(dataCenterPage, ['.data-center__panels', '.state-view__error'])
      console.info('PHASE4_E2E_DATA_CENTER_OK')

      const rankingPage = await miniProgram.reLaunch('/features/data-center/pages/ranking/index')
      if (!rankingPage) throw new Error('无法打开数据中心排行页')
      await rankingPage.waitFor('/features/data-center/pages/ranking/index')
      await (await requireElement(rankingPage, '[data-test="ranking-load"]')).tap()
      await waitForAnyElement(rankingPage, ['.ranking__panels', '.state-view__error'])
      console.info('PHASE4_E2E_RANKING_OK')

      // 异常态：不存在的客户详情进入显式错误态，不进入成功内容。
      const missingCustomerPage = await miniProgram.reLaunch(
        '/features/customers/pages/detail/index?id=999999999',
      )
      if (!missingCustomerPage) throw new Error('无法打开不存在客户详情页')
      await waitForAnyElement(missingCustomerPage, ['.state-view__error'])
      console.info('PHASE4_E2E_ERROR_STATE_OK')
    })
  }, 300_000)
})
