import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  ORDER_DELIVERIES_PATH,
  ORDER_DELIVERY_CANCEL_PATH,
  ORDER_DELIVERY_SIGN_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import { deliverySchema, type CreateDeliveryInput, type Delivery } from './types'

const deliveryListSchema = z.strictObject({
  items: z.array(deliverySchema),
  total: z.number().int(),
})

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid delivery response from ${path}: ${fields}`,
    })
  }
  return result.data
}

export const deliveryService = {
  async list(orderId: number): Promise<Delivery[]> {
    const value = await apiClient.get<unknown>(ORDER_DELIVERIES_PATH, undefined, {
      pathParams: { id: orderId },
    })
    return parse(deliveryListSchema, value, ORDER_DELIVERIES_PATH).items
  },

  async create(orderId: number, input: CreateDeliveryInput): Promise<Delivery> {
    const value = await apiClient.post<unknown>(ORDER_DELIVERIES_PATH, input, {
      pathParams: { id: orderId },
    })
    return parse(deliverySchema, value, ORDER_DELIVERIES_PATH)
  },

  async cancel(orderId: number, deliveryId: number, reason: string): Promise<void> {
    await apiClient.post<unknown>(
      ORDER_DELIVERY_CANCEL_PATH,
      { reason },
      { pathParams: { id: orderId, delivery_id: deliveryId } },
    )
  },

  async sign(orderId: number, deliveryId: number): Promise<void> {
    await apiClient.post<unknown>(ORDER_DELIVERY_SIGN_PATH, undefined, {
      pathParams: { id: orderId, delivery_id: deliveryId },
    })
  },
}
