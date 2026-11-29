import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  COLOR_CARD_DETAIL_PATH,
  COLOR_CARD_ITEM_DETAIL_PATH,
  COLOR_CARD_ITEMS_PATH,
  COLOR_CARDS_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import {
  colorCardDetailSchema,
  colorCardItemEntitySchema,
  colorCardSchema,
  createColorCardInputSchema,
  updateColorCardInputSchema,
  colorItemInputSchema,
  type ColorCard,
  type ColorCardDetail,
  type CreateColorCardInput,
  type UpdateColorCardInput,
  type ColorItemInput,
} from '../types'

const colorCardPageSchema = z.strictObject({
  items: z.array(colorCardSchema),
  total: z.number().int(),
  page: z.number().int(),
  page_size: z.number().int(),
})

export interface ColorCardListQuery {
  page?: number
  page_size?: number
  card_type?: string
  season?: string
  status?: ColorCard['status']
  keyword?: string
}

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid color card response from ${path}: ${fields}`,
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
      message: `Invalid color card payload: ${fields}`,
    })
  }
  return result.data
}

function requireColorCardId(id: number) {
  if (!Number.isInteger(id) || id < 1) throw new Error('Color card id must be a positive integer')
}

export const colorCardService = {
  async list(query: ColorCardListQuery) {
    const value = await apiClient.get<unknown>(COLOR_CARDS_PATH, { ...query })
    return parse(colorCardPageSchema, value, COLOR_CARDS_PATH)
  },

  async detail(id: number): Promise<ColorCardDetail> {
    requireColorCardId(id)
    const value = await apiClient.get<unknown>(COLOR_CARD_DETAIL_PATH, undefined, {
      pathParams: { id },
    })
    return parse(colorCardDetailSchema, value, COLOR_CARD_DETAIL_PATH)
  },

  async create(payload: CreateColorCardInput): Promise<ColorCard> {
    const validated = validateInput(createColorCardInputSchema, payload)
    const value = await apiClient.post<unknown>(COLOR_CARDS_PATH, validated)
    return parse(colorCardSchema, value, COLOR_CARDS_PATH)
  },

  async update(id: number, payload: UpdateColorCardInput): Promise<ColorCard> {
    requireColorCardId(id)
    const validated = validateInput(updateColorCardInputSchema, payload)
    const value = await apiClient.put<unknown>(COLOR_CARD_DETAIL_PATH, validated, {
      pathParams: { id },
    })
    return parse(colorCardSchema, value, COLOR_CARD_DETAIL_PATH)
  },

  async createItem(id: number, payload: ColorItemInput) {
    requireColorCardId(id)
    const validated = validateInput(colorItemInputSchema, payload)
    const value = await apiClient.post<unknown>(COLOR_CARD_ITEMS_PATH, validated, {
      pathParams: { id },
    })
    return parse(colorCardItemEntitySchema, value, COLOR_CARD_ITEMS_PATH)
  },

  async updateItem(id: number, itemId: number, payload: ColorItemInput) {
    requireColorCardId(id)
    if (!Number.isInteger(itemId) || itemId < 1)
      throw new Error('Color item id must be a positive integer')
    const validated = validateInput(colorItemInputSchema, payload)
    const value = await apiClient.put<unknown>(COLOR_CARD_ITEM_DETAIL_PATH, validated, {
      pathParams: { id, item_id: itemId },
    })
    return parse(colorCardItemEntitySchema, value, COLOR_CARD_ITEM_DETAIL_PATH)
  },

  async deleteItem(id: number, itemId: number) {
    requireColorCardId(id)
    if (!Number.isInteger(itemId) || itemId < 1)
      throw new Error('Color item id must be a positive integer')
    await apiClient.delete<unknown>(COLOR_CARD_ITEM_DETAIL_PATH, {
      pathParams: { id, item_id: itemId },
    })
  },
}
