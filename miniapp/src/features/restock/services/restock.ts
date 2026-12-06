import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  REPLENISHMENT_SUGGESTIONS_PATH,
  SHORTAGE_THRESHOLD_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import {
  replenishmentSuggestionSchema,
  type ReplenishmentQuery,
  type ReplenishmentResult,
} from '../types'

const replenishmentResultSchema = z.strictObject({
  suggestions: z.array(replenishmentSuggestionSchema),
  total: z.number().int(),
})

const thresholdSchema = z.strictObject({
  safety_factor: z.string(),
  critical_threshold: z.string(),
  severe_threshold: z.string(),
})

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid restock response from ${path}: ${fields}`,
    })
  }
  return result.data
}

export const restockService = {
  async suggestions(query: ReplenishmentQuery = {}): Promise<ReplenishmentResult> {
    const value = await apiClient.get<unknown>(REPLENISHMENT_SUGGESTIONS_PATH, {
      product_ids: query.product_ids,
      date_from: query.date_from,
      date_to: query.date_to,
    })
    return parse(replenishmentResultSchema, value, REPLENISHMENT_SUGGESTIONS_PATH)
  },

  async loadThreshold(): Promise<z.infer<typeof thresholdSchema>> {
    const value = await apiClient.get<unknown>(SHORTAGE_THRESHOLD_PATH)
    return parse(thresholdSchema, value, SHORTAGE_THRESHOLD_PATH)
  },

  async saveThreshold(payload: z.infer<typeof thresholdSchema>): Promise<void> {
    const value = await apiClient.post<unknown>(SHORTAGE_THRESHOLD_PATH, payload)
    parse(thresholdSchema, value, SHORTAGE_THRESHOLD_PATH)
  },
}
