import { z } from 'zod'
import type { MessageKey } from '../../shared/i18n'
import { SALES_ORDER_STATUSES } from '../../shared/trade'

export const searchTypeSchema = z.enum(['products', 'customers', 'sales-orders'])
export type SearchType = z.infer<typeof searchTypeSchema>

export const SEARCH_TYPES = [
  {
    value: 'products',
    labelKey: 'search.products',
    permission: 'products:read',
    detailPermission: 'products:read',
  },
  {
    value: 'customers',
    labelKey: 'search.customers',
    permission: 'customers:read',
    detailPermission: 'customers:read',
  },
  {
    value: 'sales-orders',
    labelKey: 'search.salesOrders',
    permission: 'sales-orders:read',
    detailPermission: 'orders:read',
  },
] as const satisfies ReadonlyArray<{
  value: SearchType
  labelKey: MessageKey
  permission: string
  detailPermission: string
}>

/**
 * 搜索入口可见性判据 = 任一搜索类型的读取键（`hasPermission` 对数组取"任一命中"）。
 * 键名逐条来自后端 URL 段派生（`/search/{products,customers,sales-orders}`：search 是模块前缀，
 * 资源名取第四段），不另造 `search:read` 这种后端不存在的键——那会让入口对所有人恒不可达。
 * 注意 `sales-orders:read` 目前不在后端 PERMISSION_RESOURCES，非超管拿不到它：
 * 本侧按 fail-closed 隐藏该类型，不降级成 `orders:read` 去蹭另一个端点的权限。
 */
export const SEARCH_READ_PERMISSIONS = SEARCH_TYPES.map((type) => type.permission)

export const searchRouteSchema = z.strictObject({
  type: searchTypeSchema,
  keyword: z.string().trim().min(1),
})

/** SearchParams uses q/from/size; keyword is the UI input name, mapped once in the service. */
export const searchQuerySchema = z.strictObject({
  keyword: z.string().trim().min(1),
  from: z.number().int().nonnegative(),
  size: z.number().int().positive(),
})
export type SearchQuery = z.infer<typeof searchQuerySchema>
export type SearchRoute = z.infer<typeof searchRouteSchema>

// Exact search-document DTOs, not product/customer entity schemas. Amounts are f64 here.
export const productSearchSchema = z.strictObject({
  id: z.number().int().positive(),
  code: z.string(),
  name: z.string(),
  category: z.string().nullable(),
  spec: z.string().nullable(),
  unit: z.string(),
  color_no: z.string().nullable(),
  pantone_code: z.string().nullable(),
  price: z.number(),
})

export const customerSearchSchema = z.strictObject({
  id: z.number().int().positive(),
  code: z.string(),
  name: z.string(),
  contact_person: z.string().nullable(),
  phone: z.string().nullable(),
  email: z.string().nullable(),
  address: z.string().nullable(),
  tier: z.string(),
})

export const salesOrderSearchSchema = z.strictObject({
  order_no: z.string().min(1),
  customer_id: z.number().int().positive(),
  customer_name: z.string(),
  total_amount: z.number(),
  status: z.enum(SALES_ORDER_STATUSES),
  created_at: z.iso.datetime({ offset: true }),
  items: z.array(
    z.strictObject({
      product_id: z.number().int().positive(),
      product_name: z.string(),
      quantity: z.number(),
      unit_price: z.number(),
      color_no: z.string().nullable(),
      pantone_code: z.string().nullable(),
    }),
  ),
})

/** Raw wire shape from routes/search_api.rs. Pagination is not echoed by these endpoints. */
export function searchResponseSchema<T extends z.ZodType>(item: T) {
  return z.strictObject({
    hits: z.array(item),
    total: z.number().int().nonnegative(),
    took_ms: z.number().int().nonnegative(),
  })
}

/** Explicit UI adapter, never passed to getPaginated or used as an alternate wire envelope. */
export function searchResultSchema<T extends z.ZodType>(item: T) {
  return z.strictObject({
    items: z.array(item),
    total: z.number().int().nonnegative(),
    from: searchQuerySchema.shape.from,
    size: searchQuerySchema.shape.size,
    took_ms: z.number().int().nonnegative(),
  })
}

const docCountFields = { desc_zh: z.string(), doc_count: z.number().int().nonnegative() }
export const searchDocTypeSchema = z.discriminatedUnion('type', [
  z.strictObject({ type: z.literal('Product'), index: z.literal('products'), ...docCountFields }),
  z.strictObject({ type: z.literal('Customer'), index: z.literal('customers'), ...docCountFields }),
  z.strictObject({
    type: z.literal('SalesOrder'),
    index: z.literal('sales_orders'),
    ...docCountFields,
  }),
])
export type SearchDocType = z.infer<typeof searchDocTypeSchema>
export type ProductSearchHit = z.infer<typeof productSearchSchema>
export type CustomerSearchHit = z.infer<typeof customerSearchSchema>
export type SalesOrderSearchHit = z.infer<typeof salesOrderSearchSchema>
export interface SearchResult<T> {
  items: T[]
  total: number
  from: number
  size: number
  took_ms: number
}

export type SearchReference =
  { type: 'products' | 'customers'; id: number } | { type: 'sales-orders'; order_no: string }
export interface SearchEntry {
  key: string
  title: string
  subtitle: string
  reference: SearchReference
}
