import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  SALES_RETURN_APPROVE_PATH,
  SALES_RETURN_DETAIL_PATH,
  SALES_RETURN_EXECUTE_PATH,
  SALES_RETURN_ITEMS_PATH,
  SALES_RETURN_REJECT_PATH,
  SALES_RETURN_SUBMIT_PATH,
  SALES_RETURNS_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import {
  createSalesReturnHeaderSchema,
  createSalesReturnItemSchema,
  salesReturnEntitySchema,
  salesReturnItemEntitySchema,
  salesReturnItemSchema,
  salesReturnSchema,
  type CreateSalesReturnHeader,
  type CreateSalesReturnItem,
  type SalesReturn,
} from '../types'

const salesReturnPageSchema = z.strictObject({
  items: z.array(salesReturnSchema),
  total: z.number().int(),
  page: z.number().int(),
  page_size: z.number().int(),
})

export interface SalesReturnListQuery {
  page?: number
  page_size?: number
  return_no?: string
  status?: SalesReturn['status']
  customer_id?: number
}

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid sales return response from ${path}: ${fields}`,
    })
  }
  return result.data
}

function requireReturnId(id: number) {
  if (!Number.isInteger(id) || id < 1) throw new Error('Sales return id must be a positive integer')
}

function validateInput<T>(schema: z.ZodType<T>, value: unknown, label: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'VALIDATION_ERROR',
      message: `Invalid ${label} payload: ${fields}`,
    })
  }
  return result.data
}

export const salesReturnService = {
  async list(query: SalesReturnListQuery) {
    const value = await apiClient.get<unknown>(SALES_RETURNS_PATH, { ...query })
    return parse(salesReturnPageSchema, value, SALES_RETURNS_PATH)
  },

  async detail(id: number): Promise<SalesReturn> {
    requireReturnId(id)
    const value = await apiClient.get<unknown>(SALES_RETURN_DETAIL_PATH, undefined, {
      pathParams: { id },
    })
    return parse(salesReturnSchema, value, SALES_RETURN_DETAIL_PATH)
  },

  async items(id: number) {
    requireReturnId(id)
    const value = await apiClient.get<unknown>(SALES_RETURN_ITEMS_PATH, undefined, {
      pathParams: { id },
    })
    return parse(z.array(salesReturnItemSchema), value, SALES_RETURN_ITEMS_PATH)
  },

  async createHeader(payload: CreateSalesReturnHeader) {
    const validated = validateInput(createSalesReturnHeaderSchema, payload, 'sales return header')
    const value = await apiClient.post<unknown>(SALES_RETURNS_PATH, validated)
    return parse(salesReturnEntitySchema, value, SALES_RETURNS_PATH)
  },

  async createItem(id: number, payload: CreateSalesReturnItem) {
    requireReturnId(id)
    const validated = validateInput(createSalesReturnItemSchema, payload, 'sales return item')
    const value = await apiClient.post<unknown>(SALES_RETURN_ITEMS_PATH, validated, {
      pathParams: { id },
    })
    return parse(salesReturnItemEntitySchema, value, SALES_RETURN_ITEMS_PATH)
  },

  async submit(id: number): Promise<SalesReturn> {
    requireReturnId(id)
    const value = await apiClient.post<unknown>(SALES_RETURN_SUBMIT_PATH, undefined, {
      pathParams: { id },
    })
    parse(salesReturnEntitySchema, value, SALES_RETURN_SUBMIT_PATH)
    return salesReturnService.detail(id)
  },

  async approve(id: number): Promise<SalesReturn> {
    requireReturnId(id)
    const value = await apiClient.post<unknown>(SALES_RETURN_APPROVE_PATH, undefined, {
      pathParams: { id },
    })
    parse(salesReturnEntitySchema, value, SALES_RETURN_APPROVE_PATH)
    return salesReturnService.detail(id)
  },

  async reject(id: number, reason: string): Promise<SalesReturn> {
    requireReturnId(id)
    const rejectedReason = reason.trim()
    if (!rejectedReason) throw new Error('Rejection reason is required')
    const value = await apiClient.post<unknown>(
      SALES_RETURN_REJECT_PATH,
      { reason: rejectedReason },
      { pathParams: { id } },
    )
    parse(salesReturnEntitySchema, value, SALES_RETURN_REJECT_PATH)
    return salesReturnService.detail(id)
  },

  async execute(id: number): Promise<SalesReturn> {
    requireReturnId(id)
    const value = await apiClient.post<unknown>(SALES_RETURN_EXECUTE_PATH, undefined, {
      pathParams: { id },
    })
    parse(salesReturnEntitySchema, value, SALES_RETURN_EXECUTE_PATH)
    return salesReturnService.detail(id)
  },
}
