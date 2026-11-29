import automator from 'miniprogram-automator'
import { randomUUID } from 'node:crypto'
import { describe, expect, it } from 'vitest'
import { openLoginPage, readWorkspaceUsername, requiredEnv, withMiniProgram } from './automator'

type MiniProgram = Awaited<ReturnType<typeof automator.connect>>
type Page = NonNullable<Awaited<ReturnType<MiniProgram['currentPage']>>>
type Element = NonNullable<Awaited<ReturnType<Page['$']>>>

interface SalesReturnFixture {
  suffix: string
  customerId: number
  productId: number
  productName: string
  warehouseId: number
  warehouseCode: string
  warehouseName: string
  batchNo: string
  orderId: number
  orderNo: string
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

function requireArray(value: unknown, label: string): unknown[] {
  if (!Array.isArray(value)) throw new Error(`${label} 不是数组`)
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

  console.info('SALES_RETURN_E2E_HTTP_REQUEST', { method, path, authenticated })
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

  console.info('SALES_RETURN_E2E_HTTP_RESPONSE', { method, path, status: response.status })
  if (!response.ok) {
    console.error('SALES_RETURN_E2E_HTTP_FAILURE', {
      method,
      path,
      status: response.status,
      payload,
    })
    throw new Error(`${method} ${path} 失败：HTTP ${response.status}`)
  }

  const envelope = asRecord(payload, `${method} ${path} 响应信封`)
  if (envelope.code !== 200) {
    throw new Error(`${method} ${path} 成功 HTTP 响应中的 code 不是 200`)
  }
  if (!('data' in envelope)) throw new Error(`${method} ${path} 响应缺少 data`)
  return envelope.data
}

async function loginApi(client: ApiClient, username: string, password: string): Promise<void> {
  const data = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/auth/login', { username, password }, false),
    '登录响应 data',
  )
  const user = asRecord(data.user, '登录响应 user')
  expect(requireString(user, 'username', '登录用户')).toBe(username)
  console.info('SALES_RETURN_E2E_API_LOGIN_OK', { username })
}

async function prepareFixture(): Promise<SalesReturnFixture> {
  const baseUrl = requiredEnv('E2E_BASE_URL').replace(/\/+$/, '')
  const parsedBaseUrl = new URL(baseUrl)
  if (!['http:', 'https:'].includes(parsedBaseUrl.protocol)) {
    throw new Error('E2E_BASE_URL 必须是 http(s) 地址')
  }

  const client: ApiClient = { baseUrl, jar: new CookieJar() }
  await loginApi(client, requiredEnv('E2E_USERNAME'), requiredEnv('E2E_PASSWORD'))

  const suffix = `${Date.now()}-${randomUUID().slice(0, 8).toUpperCase()}`
  const testPurpose = `[E2E销售退货] ${suffix}`

  const customer = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/crm/customers', {
      customer_code: `E2E-SR-C-${suffix}`,
      customer_name: `${testPurpose} 客户`,
      customer_type: 'other',
      status: 'active',
      credit_limit: '100000.00',
      payment_terms: 30,
      notes: testPurpose,
    }),
    '创建客户响应',
  )
  const customerId = requireNumber(customer, 'id', '客户')

  const productName = `${testPurpose} 全棉白坯布`
  const product = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/products', {
      name: productName,
      code: `E2E-SR-P-${suffix}`,
      unit: '米',
      product_type: '坯布',
      fabric_composition: '100% 棉',
      width: '150.00',
      gram_weight: '180.00',
      standard_price: '25.00',
      status: 'active',
      description: testPurpose,
    }),
    '创建产品响应',
  )
  const productId = requireNumber(product, 'id', '产品')

  const warehouseName = `${testPurpose} 退货仓`
  const warehouseCode = `E2E-SR-W-${suffix}`
  const warehouse = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/warehouses', {
      warehouse_name: warehouseName,
      warehouse_code: warehouseCode,
      warehouse_type: 'greige',
      is_default: false,
      description: testPurpose,
    }),
    '创建仓库响应',
  )
  const warehouseId = requireNumber(warehouse, 'id', '仓库')

  const batchNo = `E2E-SR-B-${suffix}`
  const stock = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/inventory/stock', {
      warehouse_id: warehouseId,
      product_id: productId,
      batch_no: batchNo,
      color_no: '',
      grade: '一等品',
      quantity_meters: '20.00',
      quantity_kg: '0.00',
      gram_weight: '180.00',
      width: '150.00',
    }),
    '创建库存响应',
  )
  requireNumber(stock, 'id', '库存')

  const order = asRecord(
    await requestData(client, 'POST', '/api/v1/erp/sales/orders', {
      customer_id: customerId,
      notes: testPurpose,
      items: [
        {
          product_id: productId,
          quantity: '10.00',
          unit_price: '25.00',
          tax_percent: '13.00',
          color_no: '',
          batch_requirement: batchNo,
          fulfillment_source: 'stock',
        },
      ],
    }),
    '创建销售订单响应',
  )
  const orderId = requireNumber(order, 'id', '销售订单')
  const orderNo = requireString(order, 'order_no', '销售订单')

  await requestData(client, 'POST', `/api/v1/erp/sales/orders/${orderId}/submit`)
  await requestData(client, 'POST', `/api/v1/erp/sales/orders/${orderId}/approve`, {
    approval_reason: testPurpose,
  })
  await requestData(client, 'POST', `/api/v1/erp/sales/orders/${orderId}/ship`, {
    order_id: orderId,
    warehouse_code: warehouseCode,
    items: [
      {
        product_id: productId,
        quantity: '10.00',
        batch_no: batchNo,
        color_no: '',
      },
    ],
    remarks: testPurpose,
  })

  const shippedOrder = asRecord(
    await requestData(client, 'GET', `/api/v1/erp/sales/orders/${orderId}`),
    '已发货订单详情',
  )
  expect(requireString(shippedOrder, 'status', '已发货订单')).toBe('shipped')
  const shippedItems = requireArray(shippedOrder.items, '已发货订单明细')
  const shippedItem = asRecord(shippedItems[0], '已发货订单明细首行')
  expect(Number(requireString(shippedItem, 'shipped_quantity', '已发货订单明细'))).toBe(10)
  expect(Number(requireString(shippedItem, 'tax_percent', '已发货订单明细'))).toBe(13)

  const fixture: SalesReturnFixture = {
    suffix,
    customerId,
    productId,
    productName,
    warehouseId,
    warehouseCode,
    warehouseName,
    batchNo,
    orderId,
    orderNo,
  }
  console.info('SALES_RETURN_E2E_FIXTURE_READY', fixture)
  return fixture
}

function delay(milliseconds: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, milliseconds))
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

async function inputByTest(page: Page, testId: string, value: string): Promise<void> {
  const input = await page.$(`[data-test="${testId}"] input`)
  if (!(input instanceof automator.InputElement)) {
    throw new Error(`输入框不可用：${testId}`)
  }
  await input.input(value)
}

async function findOrderCard(page: Page, orderNo: string): Promise<Element> {
  const deadline = Date.now() + 30_000
  while (Date.now() < deadline) {
    const cards = (await page.$$('[data-test="order-card"]')) as Element[]
    for (const card of cards) {
      if ((await card.text()).includes(orderNo)) return card
    }
    await delay(200)
  }
  throw new Error(`订单列表未出现专用测试订单：${orderNo}`)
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

async function chooseWarehouse(
  page: Page,
  warehouseName: string,
  warehouseCode: string,
): Promise<void> {
  const expectedLabel = `${warehouseName} (${warehouseCode})`
  const pickerCell = await requireElement(page, '[data-test="return-warehouse"] .wd-picker__cell')
  await pickerCell.tap()

  const options = (await page.$$(
    '[data-test="return-warehouse"] .wd-picker-view-column__item',
  )) as Element[]
  const labels = await Promise.all(options.map((option) => option.text()))
  const selectedIndex = labels.findIndex((label) => label.trim() === expectedLabel)
  if (selectedIndex < 0) {
    throw new Error(`仓库选择器未出现专用测试仓库 ${expectedLabel}；可选值：${labels.join(' / ')}`)
  }

  const pickerView = await requireElement(page, '[data-test="return-warehouse"] picker-view')
  await pickerView.trigger('change', { value: [selectedIndex] })
  await waitForText(
    page,
    '[data-test="return-warehouse"] .wd-picker-view-column__item--active',
    warehouseName,
  )
  const confirm = await requireElement(
    page,
    '[data-test="return-warehouse"] .wd-picker__toolbar .wd-picker__action:last-child',
  )
  await confirm.tap()
  await waitForText(page, '[data-test="return-warehouse"] .wd-picker__cell', warehouseName)
}

async function verifyPersistedReturn(fixture: SalesReturnFixture, returnNo: string): Promise<void> {
  const client: ApiClient = {
    baseUrl: requiredEnv('E2E_BASE_URL').replace(/\/+$/, ''),
    jar: new CookieJar(),
  }
  await loginApi(client, requiredEnv('E2E_USERNAME'), requiredEnv('E2E_PASSWORD'))

  const query = new URLSearchParams({
    return_no: returnNo,
    page: '1',
    page_size: '10',
  })
  const page = asRecord(
    await requestData(client, 'GET', `/api/v1/erp/sales/sales-returns?${query.toString()}`),
    '退货单列表响应',
  )
  const items = requireArray(page.items, '退货单列表 items')
  const matched = items.find((item) => {
    const record = asRecord(item, '退货单列表项')
    return record.return_no === returnNo
  })
  if (!matched) throw new Error(`真实后端未查询到UI展示的退货单号：${returnNo}`)
  const persisted = asRecord(matched, '持久化退货单')
  const returnId = requireNumber(persisted, 'id', '退货单')
  expect(requireString(persisted, 'status', '退货单')).toBe('DRAFT')
  expect(persisted.sales_order_no).toBe(fixture.orderNo)
  expect(persisted.warehouse_id).toBe(fixture.warehouseId)

  const returnItems = requireArray(
    await requestData(client, 'GET', `/api/v1/erp/sales/sales-returns/${returnId}/items`),
    '退货单明细',
  )
  const persistedItem = returnItems
    .map((item) => asRecord(item, '退货单明细项'))
    .find((item) => item.product_id === fixture.productId)
  if (!persistedItem) throw new Error('真实后端退货单未包含专用测试商品')
  expect(Number(requireString(persistedItem, 'quantity', '退货单明细'))).toBe(4)
  expect(requireString(persistedItem, 'product_name', '退货单明细')).toBe(fixture.productName)
  console.info('SALES_RETURN_E2E_BACKEND_VERIFIED', {
    returnId,
    returnNo,
    orderNo: fixture.orderNo,
  })
}

describe('miniapp sales return from shipped order', () => {
  it('creates a real sales return through the miniapp UI', async () => {
    const username = requiredEnv('E2E_USERNAME')
    const password = requiredEnv('E2E_PASSWORD')
    const fixture = await prepareFixture()
    console.info('SALES_RETURN_E2E_FIXTURE_RETAINED', {
      reason: '专用测试数据保留，便于失败诊断；编码均含唯一 E2E 用途后缀',
      customerId: fixture.customerId,
      productId: fixture.productId,
      warehouseId: fixture.warehouseId,
      orderId: fixture.orderId,
      orderNo: fixture.orderNo,
    })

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
      console.info('SALES_RETURN_E2E_MINIAPP_LOGIN_INPUT', { username })
      await usernameInput.input(username)
      await passwordInput.input(password)
      await loginPage.callMethod('onSubmit')
      await waitForRoute(miniProgram, '/features/workspace/pages/index/index')
      expect(await readWorkspaceUsername(miniProgram)).toBe(username)

      const ordersPage = await miniProgram.reLaunch('/features/orders/pages/list/index')
      if (!ordersPage) throw new Error('无法打开订单列表页')
      await ordersPage.waitFor('/features/orders/pages/list/index')
      const orderFilter = await ordersPage.$('.orders__filter input')
      if (!(orderFilter instanceof automator.InputElement)) {
        throw new Error('订单号筛选输入框不可用')
      }
      await orderFilter.input(fixture.orderNo)
      await ordersPage.callMethod('load')
      const orderCard = await findOrderCard(ordersPage, fixture.orderNo)
      console.info('SALES_RETURN_E2E_SOURCE_ORDER_SELECTED', { orderNo: fixture.orderNo })
      await orderCard.tap()

      const orderDetailPage = await waitForRoute(miniProgram, '/features/orders/pages/detail/index')
      await waitForText(orderDetailPage, '.orders__no', fixture.orderNo)
      const createReturnButton = await requireElement(orderDetailPage, '[data-test="order-return"]')
      await createReturnButton.tap()

      const createPage = await waitForRoute(
        miniProgram,
        '/features/sales-returns/pages/create/index',
      )
      await createPage.waitFor('[data-test="return-item-quantity"] input')
      await waitForText(createPage, '.sales-returns__source', fixture.orderNo)
      await waitForText(createPage, '[data-test="return-item"]', fixture.productName)
      await chooseWarehouse(createPage, fixture.warehouseName, fixture.warehouseCode)
      await inputByTest(createPage, 'return-reason-type', '质量问题')
      await inputByTest(createPage, 'return-item-quantity', '4')
      await inputByTest(
        createPage,
        'return-item-reason',
        `[E2E销售退货] ${fixture.suffix} 商品破损`,
      )

      console.info('SALES_RETURN_E2E_SUBMIT', { orderNo: fixture.orderNo })
      const submit = await requireElement(createPage, '[data-test="sales-return-submit"]')
      await submit.tap()

      const detailPage = await waitForRoute(
        miniProgram,
        '/features/sales-returns/pages/detail/index',
      )
      await detailPage.waitFor('[data-test="sales-return-detail"]')
      await detailPage.waitFor('[data-test="sales-return-item"]')
      const detail = await requireElement(detailPage, '[data-test="sales-return-detail"]')
      const detailText = await detail.text()
      const returnNoElement = await requireElement(detailPage, '.sales-returns__no')
      const returnNo = (await returnNoElement.text()).trim()
      expect(returnNo).toMatch(/^SR/)
      expect(detailText).toContain(returnNo)
      expect(detailText).toContain(fixture.orderNo)
      expect(detailText).toContain(String(fixture.warehouseId))
      const returnItemText = await (
        await requireElement(detailPage, '[data-test="sales-return-item"]')
      ).text()
      expect(returnItemText).toContain(fixture.productName)
      expect(returnItemText).toMatch(/4(?:\.0+)?/)

      await verifyPersistedReturn(fixture, returnNo)
      console.info('SALES_RETURN_E2E_UI_VERIFIED', { returnNo, orderNo: fixture.orderNo })
    })
  }, 180_000)
})
