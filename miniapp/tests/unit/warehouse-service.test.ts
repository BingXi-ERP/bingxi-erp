import { beforeEach, describe, expect, it, vi } from 'vitest'

const { get } = vi.hoisted(() => ({ get: vi.fn() }))
vi.mock('../../src/shared/api/client', () => ({ apiClient: { get } }))

import { WAREHOUSE_SELECT_PATH } from '../../src/shared/api/contracts'
import { warehouseService } from '../../src/features/catalog/services/warehouses'

const warehouse = {
  id: 1,
  warehouse_code: 'WH-01',
  warehouse_name: '成品仓',
  address: null,
  city: null,
  province: null,
  country: null,
  postal_code: null,
  phone: null,
  contact_person: null,
  is_default: true,
  email: null,
  manager_id: null,
  is_active: true,
  notes: null,
  warehouse_type: 'finished',
  capacity: null,
  created_at: '2026-11-29T00:00:00Z',
  updated_at: '2026-11-29T00:00:00Z',
}

describe('warehouseService', () => {
  beforeEach(() => get.mockReset())

  it('loads active warehouses from the real selection endpoint', async () => {
    get.mockResolvedValue({
      items: [warehouse, { ...warehouse, id: 2, warehouse_code: 'WH-02', is_active: false }],
      total: 2,
      page: 1,
      page_size: 500,
    })

    await expect(warehouseService.select()).resolves.toEqual([warehouse])
    expect(get).toHaveBeenCalledWith(WAREHOUSE_SELECT_PATH, {
      page: 1,
      page_size: 500,
      status: 'active',
    })
  })

  it('rejects a drifted warehouse response', async () => {
    get.mockResolvedValue({
      items: [{ ...warehouse, warehouse_code: undefined }],
      total: 1,
      page: 1,
      page_size: 500,
    })

    await expect(warehouseService.select()).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })
})
