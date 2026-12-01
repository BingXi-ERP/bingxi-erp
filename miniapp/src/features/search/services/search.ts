import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  SEARCH_CUSTOMERS_PATH,
  SEARCH_DOC_TYPES_PATH,
  SEARCH_PRODUCTS_PATH,
  SEARCH_SALES_ORDERS_PATH,
} from '../../../shared/api/contracts'
import { logger } from '../../../shared/api/logger'
import { AppError } from '../../../shared/api/response'
import { orderService } from '../../orders'
import {
  customerSearchSchema,
  productSearchSchema,
  salesOrderSearchSchema,
  searchDocTypeSchema,
  searchQuerySchema,
  searchResponseSchema,
  searchResultSchema,
  type SearchQuery,
  type SearchResult,
} from '../types'

function parse<T>(
  schema: z.ZodType<T>,
  value: unknown,
  path: string,
  code = 'INVALID_RESPONSE',
): T {
  const parsed = schema.safeParse(value)
  if (!parsed.success) {
    logger.warn('search.contract_rejected', { path, code })
    const fields = parsed.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({ code, message: `Invalid search contract at ${path}: ${fields}` })
  }
  return parsed.data
}

function parseResult<T>(
  schema: z.ZodType<T>,
  value: unknown,
  query: SearchQuery,
  path: string,
): SearchResult<T> {
  const response = parse(searchResponseSchema(schema), value, path)
  const result = parse(
    searchResultSchema(schema),
    {
      items: response.hits,
      total: response.total,
      took_ms: response.took_ms,
      from: query.from,
      size: query.size,
    },
    path,
  )
  logger.info('search.response_parsed', {
    path,
    total: result.total,
    from: result.from,
    size: result.size,
  })
  return result
}

export const searchService = {
  async products(input: SearchQuery) {
    const query = parse(searchQuerySchema, input, SEARCH_PRODUCTS_PATH, 'VALIDATION_ERROR')
    const raw = await apiClient.get<unknown>(SEARCH_PRODUCTS_PATH, {
      q: query.keyword,
      from: query.from,
      size: query.size,
    })
    return parseResult(productSearchSchema, raw, query, SEARCH_PRODUCTS_PATH)
  },
  async customers(input: SearchQuery) {
    const query = parse(searchQuerySchema, input, SEARCH_CUSTOMERS_PATH, 'VALIDATION_ERROR')
    const raw = await apiClient.get<unknown>(SEARCH_CUSTOMERS_PATH, {
      q: query.keyword,
      from: query.from,
      size: query.size,
    })
    return parseResult(customerSearchSchema, raw, query, SEARCH_CUSTOMERS_PATH)
  },
  async salesOrders(input: SearchQuery) {
    const query = parse(searchQuerySchema, input, SEARCH_SALES_ORDERS_PATH, 'VALIDATION_ERROR')
    const raw = await apiClient.get<unknown>(SEARCH_SALES_ORDERS_PATH, {
      q: query.keyword,
      from: query.from,
      size: query.size,
    })
    return parseResult(salesOrderSearchSchema, raw, query, SEARCH_SALES_ORDERS_PATH)
  },
  async docTypes() {
    const raw = await apiClient.get<unknown>(SEARCH_DOC_TYPES_PATH)
    const types = parse(z.array(searchDocTypeSchema), raw, SEARCH_DOC_TYPES_PATH)
    logger.info('search.doc_types_loaded', { count: types.length })
    return types
  },
  /** SalesOrderDoc has no id. Resolve its unique order_no through the existing, scoped orders service.
   * That independent REST lookup uses its own page/page_size DTO; search requests never do.
   */
  async salesOrderId(orderNo: string): Promise<number> {
    if (typeof orderNo !== 'string' || orderNo.trim() === '') {
      throw new AppError({ code: 'VALIDATION_ERROR', message: 'Order number is required' })
    }
    let page = 1
    let size = 100
    for (;;) {
      const result = await orderService.list({ order_no: orderNo, page, page_size: size })
      if (
        result.page !== page ||
        !Number.isSafeInteger(result.page_size) ||
        result.page_size < 1 ||
        (page > 1 && result.page_size !== size) ||
        (result.items.length === 0 && (page - 1) * result.page_size < result.total)
      ) {
        throw new AppError({
          code: 'INVALID_RESPONSE',
          message: 'Order lookup returned an inconsistent page',
        })
      }
      const matches = result.items.filter((order) => order.order_no === orderNo)
      if (matches.length > 1)
        throw new AppError({ code: 'INVALID_RESPONSE', message: 'Order number is not unique' })
      const match = matches[0]
      if (match) {
        if (!Number.isSafeInteger(match.id) || match.id < 1)
          throw new AppError({
            code: 'INVALID_RESPONSE',
            message: 'Order lookup is missing a valid id',
          })
        logger.info('search.order_resolved')
        return match.id
      }
      if (result.page * result.page_size >= result.total) break
      size = result.page_size
      page += 1
      logger.info('search.order_lookup_next_page', { page })
    }
    throw new AppError({
      code: 'NOT_FOUND',
      message: 'The searched order is no longer available in the readable orders',
    })
  },
}
