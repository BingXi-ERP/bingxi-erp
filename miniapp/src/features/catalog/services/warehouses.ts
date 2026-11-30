import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import { WAREHOUSE_SELECT_PATH } from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'

const warehouseSchema = z.strictObject({
  id: z.number().int(),
  warehouse_code: z.string(),
  warehouse_name: z.string(),
  address: z.string().nullable(),
  city: z.string().nullable(),
  province: z.string().nullable(),
  country: z.string().nullable(),
  postal_code: z.string().nullable(),
  phone: z.string().nullable(),
  contact_person: z.string().nullable(),
  is_default: z.boolean(),
  email: z.string().nullable(),
  manager_id: z.number().int().nullable(),
  is_active: z.boolean(),
  notes: z.string().nullable(),
  warehouse_type: z.string().nullable(),
  capacity: z.number().int().nullable(),
  created_at: z.string(),
  updated_at: z.string(),
})

const warehousePageSchema = z.strictObject({
  items: z.array(warehouseSchema),
  total: z.number().int(),
  page: z.number().int(),
  page_size: z.number().int(),
})

export type Warehouse = z.infer<typeof warehouseSchema>

export const warehouseService = {
  async select(): Promise<Warehouse[]> {
    const value = await apiClient.get<unknown>(WAREHOUSE_SELECT_PATH, {
      page: 1,
      page_size: 500,
      status: 'active',
    })
    const result = warehousePageSchema.safeParse(value)
    if (!result.success) {
      const fields = result.error.issues
        .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
        .join(', ')
      throw new AppError({
        code: 'INVALID_RESPONSE',
        message: `Invalid warehouse response from ${WAREHOUSE_SELECT_PATH}: ${fields}`,
      })
    }
    return result.data.items.filter((warehouse) => warehouse.is_active)
  },
}
