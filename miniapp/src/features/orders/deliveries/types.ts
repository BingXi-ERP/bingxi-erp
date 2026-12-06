import { z } from 'zod'
import { SALES_DELIVERY_STATUSES } from '../../../shared/trade'

const decimalString = z.string()

/** GET /sales/orders/{id}/deliveries 单条（sales_delivery::Model，snake_case 直出）。 */
export const deliverySchema = z.strictObject({
  id: z.number().int(),
  delivery_no: z.string(),
  order_id: z.number().int(),
  customer_id: z.number().int(),
  delivery_date: z.string(),
  warehouse_id: z.number().int(),
  status: z.enum(SALES_DELIVERY_STATUSES),
  total_quantity: decimalString,
  total_amount: decimalString,
  remarks: z.string().nullable(),
  created_by: z.number().int(),
  created_at: z.string(),
  updated_at: z.string(),
  delivered_at: z.string().nullable(),
  signed_by: z.number().int().nullable(),
  signed_at: z.string().nullable(),
})

export type Delivery = z.infer<typeof deliverySchema>

export interface CreateDeliveryInput {
  warehouse_id: number
}
