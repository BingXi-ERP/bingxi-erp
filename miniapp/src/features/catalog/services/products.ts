import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  PRODUCT_COLOR_DETAIL_PATH,
  PRODUCT_COLORS_PATH,
  PRODUCT_DETAIL_PATH,
  PRODUCT_SELECT_PATH,
  PRODUCTS_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import {
  productColorInputSchema,
  productColorSchema,
  productSchema,
  updateProductColorInputSchema,
  type Product,
  type ProductColor,
  type ProductColorInput,
  type ProductCreateInput,
  type ProductUpdateInput,
  type UpdateProductColorInput,
} from '../types'

const productPageSchema = z.strictObject({
  items: z.array(productSchema),
  total: z.number().int(),
  page: z.number().int(),
  page_size: z.number().int(),
})

export interface ProductListQuery {
  page?: number
  page_size?: number
  category_id?: number
  status?: Product['status']
  search?: string
}

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid product response from ${path}: ${fields}`,
    })
  }
  return result.data
}

function validateInput<T>(schema: z.ZodType<T>, payload: unknown): T {
  const result = schema.safeParse(payload)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'VALIDATION_ERROR',
      message: `Invalid product color payload: ${fields}`,
    })
  }
  return result.data
}

function requireProductId(id: number) {
  if (!Number.isInteger(id) || id < 1) throw new Error('Product id must be a positive integer')
}

export const productService = {
  async list(query: ProductListQuery) {
    const value = await apiClient.get<unknown>(PRODUCTS_PATH, { ...query })
    return parse(productPageSchema, value, PRODUCTS_PATH)
  },

  async detail(id: number): Promise<Product> {
    requireProductId(id)
    const value = await apiClient.get<unknown>(PRODUCT_DETAIL_PATH, undefined, {
      pathParams: { id },
    })
    return parse(productSchema, value, PRODUCT_DETAIL_PATH)
  },

  async colors(id: number): Promise<ProductColor[]> {
    requireProductId(id)
    const value = await apiClient.get<unknown>(PRODUCT_COLORS_PATH, undefined, {
      pathParams: { id },
    })
    return parse(z.array(productColorSchema), value, PRODUCT_COLORS_PATH)
  },

  async createColor(id: number, payload: ProductColorInput): Promise<ProductColor> {
    requireProductId(id)
    const validated = validateInput(productColorInputSchema, payload)
    const value = await apiClient.post<unknown>(PRODUCT_COLORS_PATH, validated, {
      pathParams: { id },
    })
    return parse(productColorSchema, value, PRODUCT_COLORS_PATH)
  },

  async updateColor(id: number, colorId: number, payload: UpdateProductColorInput) {
    requireProductId(id)
    if (!Number.isInteger(colorId) || colorId < 1)
      throw new Error('Product color id must be a positive integer')
    const validated = validateInput(updateProductColorInputSchema, payload)
    const value = await apiClient.put<unknown>(PRODUCT_COLOR_DETAIL_PATH, validated, {
      pathParams: { id, color_id: colorId },
    })
    return parse(productColorSchema, value, PRODUCT_COLOR_DETAIL_PATH)
  },

  async deleteColor(id: number, colorId: number) {
    requireProductId(id)
    if (!Number.isInteger(colorId) || colorId < 1)
      throw new Error('Product color id must be a positive integer')
    await apiClient.delete<unknown>(PRODUCT_COLOR_DETAIL_PATH, {
      pathParams: { id, color_id: colorId },
    })
  },

  async select(search?: string): Promise<Product[]> {
    const value = await apiClient.get<unknown>(PRODUCT_SELECT_PATH, { search })
    return parse(productPageSchema, value, PRODUCT_SELECT_PATH).items
  },

  /**
   * 创建走 POST /products（routes/catalog.rs 的 products() 路由），载荷由表单侧
   * buildProductCreatePayload 按 CreateProductRequest 构造；响应按 productSchema 严格校验，
   * 键缺失或形态漂移直接抛 INVALID_RESPONSE，不做兜底。
   */
  async create(payload: ProductCreateInput): Promise<Product> {
    const value = await apiClient.post<unknown>(PRODUCTS_PATH, payload)
    return parse(productSchema, value, PRODUCTS_PATH)
  },

  /**
   * 更新走 PUT /products/{id}（pathParams 由 apiClient 在路径校验前替换）。
   * 载荷必须按 UpdateProductRequest 构造：不含 code / category_id，
   * 三态键的缺席 / null / 值语义由 buildProductUpdatePayload 保证。
   */
  async update(id: number, payload: ProductUpdateInput): Promise<Product> {
    requireProductId(id)
    const value = await apiClient.put<unknown>(PRODUCT_DETAIL_PATH, payload, {
      pathParams: { id },
    })
    return parse(productSchema, value, PRODUCT_DETAIL_PATH)
  },
}
