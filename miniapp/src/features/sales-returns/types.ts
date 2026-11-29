import { z } from 'zod'
import { compareDecimals, SALES_RETURN_STATUSES } from '../../shared/trade'

const decimalString = z
  .string()
  .trim()
  .refine((value) => {
    try {
      compareDecimals(value, '0')
      return true
    } catch {
      return false
    }
  }, 'Invalid decimal')

const positiveDecimalString = decimalString.refine(
  (value) => compareDecimals(value, '0') > 0,
  'Must be greater than zero',
)

const nonNegativeDecimalString = decimalString.refine(
  (value) => compareDecimals(value, '0') >= 0,
  'Must not be negative',
)

const percentageString = decimalString.refine((value) => {
  try {
    return compareDecimals(value, '0') >= 0 && compareDecimals(value, '100') <= 0
  } catch {
    return false
  }
}, 'Percentage must be between 0 and 100')

export const salesReturnStatusSchema = z.enum(SALES_RETURN_STATUSES)

export const salesReturnEntitySchema = z.strictObject({
  id: z.number().int(),
  return_no: z.string(),
  sales_order_id: z.number().int().nullable(),
  customer_id: z.number().int(),
  return_date: z.string(),
  warehouse_id: z.number().int(),
  reason: z.string(),
  status: salesReturnStatusSchema,
  total_amount: decimalString,
  remarks: z.string().nullable(),
  approved_by: z.number().int().nullable(),
  approved_at: z.string().nullable(),
  rejected_reason: z.string().nullable(),
  created_by: z.number().int(),
  created_at: z.string(),
  updated_at: z.string(),
})

export const salesReturnSchema = salesReturnEntitySchema.extend({
  customer_name: z.string().nullable().optional(),
  sales_order_no: z.string().nullable().optional(),
})

export const salesReturnItemEntitySchema = z.strictObject({
  id: z.number().int(),
  return_id: z.number().int(),
  line_no: z.number().int(),
  product_id: z.number().int(),
  quantity: decimalString,
  quantity_alt: decimalString,
  unit_price: decimalString,
  unit_price_foreign: decimalString,
  discount_percent: decimalString,
  tax_percent: decimalString,
  subtotal: decimalString,
  tax_amount: decimalString,
  discount_amount: decimalString,
  total_amount: decimalString,
  notes: z.string().nullable(),
  created_at: z.string(),
  updated_at: z.string(),
  color_no: z.string(),
  dye_lot_no: z.string(),
  batch_no: z.string(),
})

export const salesReturnItemSchema = salesReturnItemEntitySchema.extend({
  product_name: z.string().nullable().optional(),
  product_code: z.string().nullable().optional(),
})

export type SalesReturn = z.infer<typeof salesReturnSchema>
export type SalesReturnItem = z.infer<typeof salesReturnItemSchema>

export const createSalesReturnHeaderSchema = z.strictObject({
  order_id: z.number().int().positive().optional(),
  customer_id: z.number().int().positive(),
  return_date: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
  warehouse_id: z.number().int().positive(),
  reason_type: z.string().trim().min(1).max(100),
  reason_detail: z.string().trim().max(500).optional(),
  notes: z.string().trim().max(500).optional(),
})

export const createSalesReturnItemSchema = z.strictObject({
  line_no: z.number().int().positive().optional(),
  product_id: z.number().int().positive(),
  quantity: positiveDecimalString,
  unit_price: positiveDecimalString,
  tax_percent: percentageString.optional(),
  discount_percent: percentageString.optional(),
  quantity_alt: nonNegativeDecimalString.optional(),
  reason: z.string().trim().max(500).optional(),
})

export type CreateSalesReturnHeader = z.infer<typeof createSalesReturnHeaderSchema>
export type CreateSalesReturnItem = z.infer<typeof createSalesReturnItemSchema>
