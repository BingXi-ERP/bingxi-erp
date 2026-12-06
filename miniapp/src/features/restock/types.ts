import { z } from 'zod'
import { compareDecimals } from '../../../shared/trade'

const decimalString = z.string().refine((value) => {
  try {
    compareDecimals(value, '0')
    return true
  } catch {
    return false
  }
}, 'Invalid decimal')

/**
 * GET /api/v1/erp/material-shortage/replenishment 出参逐字段对齐
 * （backend ReplenishmentSuggestion）；缺量/建议量为 Decimal 序列化为字符串。
 */
export const replenishmentSuggestionSchema = z.strictObject({
  material_id: z.number().int(),
  material_name: z.string(),
  material_code: z.string(),
  shortage_quantity: decimalString,
  suggested_quantity: decimalString,
  unit: z.string().nullable(),
  priority: z.string(),
  affected_orders_count: z.number().int(),
})

export type ReplenishmentSuggestion = z.infer<typeof replenishmentSuggestionSchema>

export interface ReplenishmentQuery {
  product_ids?: string
  date_from?: string
  date_to?: string
}

export interface ReplenishmentResult {
  suggestions: ReplenishmentSuggestion[]
  total: number
}
