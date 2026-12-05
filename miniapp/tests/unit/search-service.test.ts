import { beforeEach, describe, expect, it, vi } from 'vitest'

const { get, listOrders } = vi.hoisted(() => ({ get: vi.fn(), listOrders: vi.fn() }))
vi.mock('../../src/shared/api/client', () => ({ apiClient: { get } }))
vi.mock('../../src/features/orders', () => ({ orderService: { list: listOrders } }))

import { searchService } from '../../src/features/search/services/search'
import { searchQuerySchema } from '../../src/features/search/types'

// Field-for-field DTO fixtures from backend/src/search/elastic.rs, not runtime data.
const product = {
  id: 1,
  code: 'P-1',
  name: 'Cotton',
  category: null,
  spec: '40S',
  unit: 'm',
  color_no: null,
  pantone_code: null,
  price: 12.5,
}
const customer = {
  id: 2,
  code: 'C-2',
  name: 'Customer',
  contact_person: null,
  phone: null,
  email: null,
  address: null,
  tier: 'wholesale',
}
const order = {
  order_no: 'SO-3',
  customer_id: 2,
  customer_name: 'Customer',
  total_amount: 25,
  status: 'draft',
  created_at: '2026-12-01T00:00:00Z',
  items: [
    {
      product_id: 1,
      product_name: 'Cotton',
      quantity: 2,
      unit_price: 12.5,
      color_no: null,
      pantone_code: null,
    },
  ],
}
const query = { keyword: 'Cotton', from: 20, size: 20 }

beforeEach(() => {
  vi.resetAllMocks()
})

describe('search service real DTO boundary', () => {
  it('sends q/from/size and explicitly maps hits without pretending the response echoes pagination', async () => {
    get.mockResolvedValue({ hits: [product], total: 21, took_ms: 4 })
    await expect(searchService.products(query)).resolves.toEqual({
      items: [product],
      total: 21,
      from: 20,
      size: 20,
      took_ms: 4,
    })
    expect(get).toHaveBeenCalledExactlyOnceWith('/api/v1/erp/search/products', {
      q: 'Cotton',
      from: 20,
      size: 20,
    })
  })

  it('parses customers using CustomerDoc, not the CRM entity', async () => {
    get.mockResolvedValue({ hits: [customer], total: 1, took_ms: 0 })
    await expect(searchService.customers({ ...query, from: 0 })).resolves.toEqual({
      items: [customer],
      total: 1,
      from: 0,
      size: 20,
      took_ms: 0,
    })
    expect(get).toHaveBeenCalledWith('/api/v1/erp/search/customers', {
      q: 'Cotton',
      from: 0,
      size: 20,
    })
  })

  it('preserves numeric search-document amounts and the real order_no identity', async () => {
    get.mockResolvedValue({ hits: [order], total: 1, took_ms: 3 })
    const result = await searchService.salesOrders({ ...query, from: 0 })
    expect(result.items).toEqual([order])
    expect(result.items[0]).not.toHaveProperty('id')
    expect(get).toHaveBeenCalledWith('/api/v1/erp/search/sales-orders', {
      q: 'Cotton',
      from: 0,
      size: 20,
    })
  })

  it('accepts a genuine empty search response', async () => {
    get.mockResolvedValue({ hits: [], total: 0, took_ms: 0 })
    await expect(searchService.products({ ...query, from: 0 })).resolves.toEqual({
      items: [],
      total: 0,
      from: 0,
      size: 20,
      took_ms: 0,
    })
  })

  it.each([
    null,
    { items: [product], total: 1, from: 0, size: 20 },
    { items: [], total: 0, page: 1, page_size: 20 },
    { hits: [], total: '0', took_ms: 0 },
    { hits: [], total: -1, took_ms: 0 },
    { hits: [], total: 0 },
    { hits: [], total: 0, took_ms: 0, extra: true },
    { hits: [{ ...product, price: '12.50' }], total: 1, took_ms: 0 },
    { hits: [{ id: 1, name: 'Cotton' }], total: 1, took_ms: 0 },
  ])('rejects response drift instead of probing alternate envelopes: %j', async (payload) => {
    get.mockResolvedValue(payload)
    await expect(searchService.products(query)).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it('rejects unknown order statuses and missing nullable DTO keys', async () => {
    get.mockResolvedValue({ hits: [{ ...order, status: 'DRAFT' }], total: 1, took_ms: 0 })
    await expect(searchService.salesOrders(query)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
    const missingPhone: Record<string, unknown> = { ...customer }
    delete missingPhone.phone
    get.mockResolvedValue({ hits: [missingPhone], total: 1, took_ms: 0 })
    await expect(searchService.customers(query)).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it.each([
    { keyword: '', from: 0, size: 20 },
    { keyword: '   ', from: 0, size: 20 },
    { keyword: 'a', from: -1, size: 20 },
    { keyword: 'a', from: 0.5, size: 20 },
    { keyword: 'a', from: 0, size: 0 },
    { keyword: 'a', page: 1, page_size: 20 },
    { keyword: 'a', from: 0, size: 20, page: 1 },
  ])('rejects invalid queries before requesting: %j', async (input) => {
    await expect(searchService.products(input as never)).rejects.toMatchObject({
      code: 'VALIDATION_ERROR',
    })
    expect(get).not.toHaveBeenCalled()
  })

  it('strictly validates the normalized from/size result schema', () => {
    expect(searchQuerySchema.parse({ ...query, keyword: ' Cotton ' })).toEqual(query)
    expect(
      searchQuerySchema.safeParse({ ...query, from: Number.MAX_SAFE_INTEGER + 1 }).success,
    ).toBe(false)
  })

  it('loads only registered and recognized document types', async () => {
    const types = [
      { type: 'Product', index: 'products', desc_zh: 'Products', doc_count: 3 },
      { type: 'Customer', index: 'customers', desc_zh: 'Customers', doc_count: 2 },
      { type: 'SalesOrder', index: 'sales_orders', desc_zh: 'Orders', doc_count: 1 },
    ]
    get.mockResolvedValue(types)
    await expect(searchService.docTypes()).resolves.toEqual(types)
    expect(get).toHaveBeenCalledWith('/api/v1/erp/search/doc-types')
    for (const payload of [
      [{ ...types[0], type: 'Supplier' }],
      [{ ...types[0], index: 'suppliers' }],
      [{ ...types[0], doc_count: '3' }],
      [{ type: 'Product', index: 'products', doc_count: 3 }],
      { items: types },
    ]) {
      get.mockResolvedValue(payload)
      await expect(searchService.docTypes()).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
    }
  })

  it('propagates permission, CSRF and network errors unchanged', async () => {
    const cause = new Error('denied')
    get.mockRejectedValue(cause)
    await expect(searchService.products(query)).rejects.toBe(cause)
  })

  it('resolves an order number to its actual id, including later lookup pages', async () => {
    listOrders.mockResolvedValueOnce({
      items: [{ id: 4, order_no: 'SO-30' }],
      total: 2,
      page: 1,
      page_size: 1,
    })
    listOrders.mockResolvedValueOnce({
      items: [{ id: 9, order_no: 'SO-3' }],
      total: 2,
      page: 2,
      page_size: 1,
    })
    await expect(searchService.salesOrderId('SO-3')).resolves.toBe(9)
    expect(listOrders).toHaveBeenNthCalledWith(1, { order_no: 'SO-3', page: 1, page_size: 100 })
    expect(listOrders).toHaveBeenNthCalledWith(2, { order_no: 'SO-3', page: 2, page_size: 1 })
  })

  it('never invents an order id or silently accepts an incomplete lookup', async () => {
    listOrders.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 100 })
    await expect(searchService.salesOrderId('SO-3')).rejects.toMatchObject({ code: 'NOT_FOUND' })
    listOrders.mockResolvedValue({ items: [], total: 1, page: 1, page_size: 100 })
    await expect(searchService.salesOrderId('SO-3')).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })
})
