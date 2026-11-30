import { beforeEach, describe, expect, it, vi } from 'vitest'

const { get, post, put, del } = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  put: vi.fn(),
  del: vi.fn(),
}))
vi.mock('../../src/shared/api/client', () => ({ apiClient: { get, post, put, delete: del } }))

import {
  COLOR_CARD_DETAIL_PATH,
  COLOR_CARD_ITEM_DETAIL_PATH,
  COLOR_CARD_ITEMS_PATH,
  COLOR_CARDS_PATH,
  PRODUCT_COLOR_DETAIL_PATH,
  PRODUCT_COLORS_PATH,
  PRODUCT_DETAIL_PATH,
  PRODUCT_SELECT_PATH,
  PRODUCTS_PATH,
} from '../../src/shared/api/contracts'
import { colorCardService } from '../../src/features/catalog/services/colorCards'
import { productService } from '../../src/features/catalog/services/products'
import {
  productColorInputSchema,
  productSchema,
  updateProductColorInputSchema,
} from '../../src/features/catalog/types'

const product = {
  id: 3,
  name: '全棉坯布',
  code: 'P-0003',
  barcode: null,
  category_id: 1,
  specification: '40S',
  unit: '米',
  standard_price: '25.50',
  cost_price: null,
  description: null,
  status: 'active',
  is_deleted: false,
  created_at: '2026-11-28T00:00:00Z',
  updated_at: '2026-11-28T00:00:00Z',
  product_type: '坯布',
  fabric_composition: '100%棉',
  yarn_count: '40S',
  density: '133x72',
  width: '160.00',
  gram_weight: '180.00',
  structure: '平纹',
  finish: null,
  width_needle_included_cm: null,
  weight_tolerance: null,
  spandex_percent: null,
  usage: '服装面料',
  min_order_quantity: '100.00',
  lead_time: 7,
  meters_per_piece: '50.0000',
  supplier_product_code: null,
  supplier_id: null,
  is_batch_managed: true,
  batch_level: 'four_level',
  execution_standard: null,
  factory_name: null,
  factory_address: null,
  product_grade: null,
  safety_category: null,
  product_name: '全棉坯布',
  product_code: 'P-0003',
  price: '25.50',
  is_active: true,
  meters_per_kg: '8.88',
  category_name: '坯布',
}

const color = {
  id: 5,
  product_id: 3,
  color_no: '黑色',
  color_name: '黑色',
  pantone_code: null,
  color_type: '常规色',
  dye_formula: null,
  extra_cost: '0.00',
  color_fastness_grade: null,
  is_active: true,
  created_at: '2026-11-28T00:00:00Z',
  updated_at: '2026-11-28T00:00:00Z',
}

const colorCard = {
  id: 9,
  card_no: 'CC-9',
  card_name: '秋季色卡',
  card_type: '样品',
  season: '秋季',
  brand: null,
  total_colors: 1,
  status: 'draft',
  cover_image_url: null,
  stock_quantity: 10,
  issued_quantity: 2,
  created_at: '2026-11-28T00:00:00Z',
}

const colorCardItem = {
  id: 12,
  color_card_id: 9,
  color_code: 'RED-01',
  color_name: '红色',
  rgb_r: 255,
  rgb_g: 0,
  rgb_b: 0,
  cmyk_c: '0.00',
  cmyk_m: '100.00',
  cmyk_y: '100.00',
  cmyk_k: '0.00',
  lab_l: '53.24',
  lab_a: '80.09',
  lab_b: '67.20',
  pantone_code: null,
  cncs_code: null,
  custom_code: null,
  hex_value: '#FF0000',
  dye_recipe_id: null,
  product_color_price_id: null,
  swatch_image_url: null,
  sequence: 1,
  created_at: '2026-11-28T00:00:00Z',
  updated_at: '2026-11-28T00:00:00Z',
  product_name: '全棉坯布',
  product_code: 'P-0003',
}

describe('catalog services', () => {
  beforeEach(() => {
    get.mockReset()
    post.mockReset()
    put.mockReset()
    del.mockReset()
  })

  it('loads a standard product page', async () => {
    get.mockResolvedValue({ items: [product], total: 1, page: 1, page_size: 10 })

    await expect(productService.list({ page: 1, page_size: 10, search: '棉' })).resolves.toEqual({
      items: [product],
      total: 1,
      page: 1,
      page_size: 10,
    })
    expect(get).toHaveBeenCalledWith(PRODUCTS_PATH, { page: 1, page_size: 10, search: '棉' })
  })

  it('loads product colors through resolved path parameters', async () => {
    get.mockResolvedValue([color])

    await expect(productService.colors(3)).resolves.toEqual([color])
    expect(get).toHaveBeenCalledWith(PRODUCT_COLORS_PATH, undefined, { pathParams: { id: 3 } })
  })

  it('loads product detail and selection results', async () => {
    get
      .mockResolvedValueOnce(product)
      .mockResolvedValueOnce({ items: [product], total: 1, page: 1, page_size: 10 })

    await expect(productService.detail(3)).resolves.toEqual(product)
    await expect(productService.select('棉')).resolves.toEqual([product])
    expect(get).toHaveBeenNthCalledWith(1, PRODUCT_DETAIL_PATH, undefined, {
      pathParams: { id: 3 },
    })
    expect(get).toHaveBeenNthCalledWith(2, PRODUCT_SELECT_PATH, { search: '棉' })
  })

  it('loads color cards and detail', async () => {
    get
      .mockResolvedValueOnce({ items: [colorCard], total: 1, page: 1, page_size: 20 })
      .mockResolvedValueOnce({
        ...colorCard,
        description: null,
        items: [],
        updated_at: colorCard.created_at,
      })

    await expect(colorCardService.list({ page: 1, page_size: 20 })).resolves.toEqual({
      items: [colorCard],
      total: 1,
      page: 1,
      page_size: 20,
    })
    await expect(colorCardService.detail(9)).resolves.toMatchObject({ id: 9, items: [] })
    expect(get).toHaveBeenNthCalledWith(1, COLOR_CARDS_PATH, { page: 1, page_size: 20 })
    expect(get).toHaveBeenNthCalledWith(2, COLOR_CARD_DETAIL_PATH, undefined, {
      pathParams: { id: 9 },
    })
  })

  it('creates and updates color cards through their registered routes', async () => {
    post.mockResolvedValue(colorCard)
    put.mockResolvedValue(colorCard)
    const createPayload = {
      card_no: 'CC-9',
      card_name: '秋季色卡',
      card_type: '样品',
    }
    const updatePayload = { card_name: '秋季色卡', stock_quantity: 10 }

    await expect(colorCardService.create(createPayload)).resolves.toEqual(colorCard)
    await expect(colorCardService.update(9, updatePayload)).resolves.toEqual(colorCard)
    expect(post).toHaveBeenCalledWith(COLOR_CARDS_PATH, createPayload)
    expect(put).toHaveBeenCalledWith(COLOR_CARD_DETAIL_PATH, updatePayload, {
      pathParams: { id: 9 },
    })
  })

  it('creates, updates and deletes color items with both path parameters', async () => {
    post.mockResolvedValue(colorCardItem)
    put.mockResolvedValue(colorCardItem)
    del.mockResolvedValue(undefined)
    const payload = {
      color_code: 'RED-01',
      color_name: '红色',
      rgb_r: 255,
      rgb_g: 0,
      rgb_b: 0,
      hex_value: '#FF0000',
      sequence: 1,
    }

    await expect(colorCardService.createItem(9, payload)).resolves.toEqual(colorCardItem)
    await expect(colorCardService.updateItem(9, 12, payload)).resolves.toEqual(colorCardItem)
    await colorCardService.deleteItem(9, 12)
    expect(post).toHaveBeenCalledWith(COLOR_CARD_ITEMS_PATH, payload, { pathParams: { id: 9 } })
    expect(put).toHaveBeenCalledWith(COLOR_CARD_ITEM_DETAIL_PATH, payload, {
      pathParams: { id: 9, item_id: 12 },
    })
    expect(del).toHaveBeenCalledWith(COLOR_CARD_ITEM_DETAIL_PATH, {
      pathParams: { id: 9, item_id: 12 },
    })
  })

  it('rejects legacy active color-card status', async () => {
    get.mockResolvedValue({ ...colorCard, status: 'active' })

    await expect(colorCardService.detail(9)).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it('creates products through POST /products with strict response parsing', async () => {
    post.mockResolvedValue(product)

    const payload = { name: '全棉坯布', standard_price: '25.50', width: null }
    await expect(productService.create(payload)).resolves.toEqual(product)
    expect(post).toHaveBeenCalledWith(PRODUCTS_PATH, payload)
  })

  it('creates, updates and deletes product colors through resolved paths', async () => {
    post.mockResolvedValue(color)
    put.mockResolvedValue(color)
    del.mockResolvedValue(undefined)
    const payload = {
      color_no: '黑色',
      color_name: '黑色',
      color_type: '常规色',
      extra_cost: '12.34',
    }

    await expect(productService.createColor(3, payload)).resolves.toEqual(color)
    await expect(productService.updateColor(3, 5, payload)).resolves.toEqual(color)
    await productService.deleteColor(3, 5)
    expect(post).toHaveBeenCalledWith(PRODUCT_COLORS_PATH, payload, { pathParams: { id: 3 } })
    expect(put).toHaveBeenCalledWith(PRODUCT_COLOR_DETAIL_PATH, payload, {
      pathParams: { id: 3, color_id: 5 },
    })
    expect(del).toHaveBeenCalledWith(PRODUCT_COLOR_DETAIL_PATH, {
      pathParams: { id: 3, color_id: 5 },
    })
  })

  it('preserves explicit empty strings when clearing optional product color fields', async () => {
    post.mockResolvedValue(color)
    put.mockResolvedValue(color)
    const payload = {
      pantone_code: '',
      dye_formula: '',
      color_fastness_grade: '',
    }

    expect(updateProductColorInputSchema.parse(payload)).toEqual(payload)
    await productService.updateColor(3, 5, payload)
    expect(put).toHaveBeenCalledWith(PRODUCT_COLOR_DETAIL_PATH, payload, {
      pathParams: { id: 3, color_id: 5 },
    })
  })

  it('enforces product color cost and nullable field contracts at the input boundary', () => {
    expect(
      productColorInputSchema.safeParse({
        color_no: 'BLACK',
        color_name: '黑色',
        color_type: '常规色',
        extra_cost: '99999999.99',
      }).success,
    ).toBe(true)
    for (const extra_cost of ['100000000.00', '1.234', '-0.01']) {
      expect(
        productColorInputSchema.safeParse({
          color_no: 'BLACK',
          color_name: '黑色',
          color_type: '常规色',
          extra_cost,
        }).success,
      ).toBe(false)
    }
    expect(updateProductColorInputSchema.safeParse({ pantone_code: null }).success).toBe(false)
  })

  it('rejects drifted create responses instead of trusting them', async () => {
    post.mockResolvedValue({ ...product, unexpected_key: 1 })

    await expect(productService.create({ name: 'x' })).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it.each(['unit', 'is_deleted', 'created_at', 'updated_at', 'product_type'])(
    'rejects product responses missing the NOT NULL entity key %s',
    (key) => {
      const missing: Record<string, unknown> = { ...product }
      delete missing[key]

      expect(productSchema.safeParse(missing).success).toBe(false)
    },
  )

  it('updates products through PUT /products/{id} with path params', async () => {
    put.mockResolvedValue(product)

    const payload = {
      name: '全棉坯布',
      status: 'active' as const,
      standard_price: '25.50',
      width: '160.00',
      gram_weight: '180.00',
      width_needle_included_cm: null,
      weight_tolerance: null,
      spandex_percent: null,
      min_order_quantity: '100.00',
      lead_time: 7,
    }
    await expect(productService.update(3, payload)).resolves.toEqual(product)
    expect(put).toHaveBeenCalledWith(PRODUCT_DETAIL_PATH, payload, { pathParams: { id: 3 } })
  })

  it('refuses malformed product ids before touching the wire', async () => {
    await expect(productService.update(0, { name: 'x' } as never)).rejects.toThrow()
    expect(put).not.toHaveBeenCalled()
  })
})
