import { beforeEach, describe, expect, it, vi } from 'vitest'

const { get } = vi.hoisted(() => ({ get: vi.fn() }))
vi.mock('../../src/shared/api/client', () => ({
  apiClient: { get },
}))

import { OA_ANNOUNCEMENT_DETAIL_PATH, OA_ANNOUNCEMENTS_PATH } from '../../src/shared/api/contracts'
import { announcementService } from '../../src/features/notifications/services/announcements'

const announcement = {
  id: 1,
  title: '停线通知',
  content: 'content',
  announcement_type: 'NOTICE',
  publish_date: '2026-11-30',
  effective_date: '2026-11-30',
  expiry_date: null,
  publisher_id: 3,
  status: 'PUBLISHED',
  is_top: false,
  attachments: null,
  remarks: null,
  visibility_scope: 'ALL',
  visible_scope_config: null,
  created_at: '2026-11-30T00:00:00Z',
  updated_at: '2026-11-30T00:00:00Z',
}

describe('announcementService', () => {
  beforeEach(() => vi.clearAllMocks())

  it('uses items pagination for announcements', async () => {
    get.mockResolvedValue({
      items: [announcement],
      total: 1,
      page: 1,
      page_size: 20,
    })
    await expect(announcementService.list({ page: 1, page_size: 20 })).resolves.toEqual({
      items: [announcement],
      total: 1,
      page: 1,
      page_size: 20,
    })
    expect(get).toHaveBeenCalledWith(OA_ANNOUNCEMENTS_PATH, { page: 1, page_size: 20 })
  })

  it('rejects the notification-side list key shape (items is the only contract)', async () => {
    get.mockResolvedValue({
      list: [announcement],
      total: 1,
      page: 1,
      page_size: 20,
    })
    await expect(announcementService.list({ page: 1, page_size: 20 })).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects draft announcements for the reader model', async () => {
    get.mockResolvedValue({ ...announcement, status: 'DRAFT' })
    await expect(announcementService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects archived announcements for the reader model', async () => {
    get.mockResolvedValue({ ...announcement, status: 'ARCHIVED' })
    await expect(announcementService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
    get.mockResolvedValue({
      items: [{ ...announcement, status: 'ARCHIVED' }],
      total: 1,
      page: 1,
      page_size: 20,
    })
    await expect(announcementService.list({ page: 1, page_size: 20 })).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects lowercase status tokens', async () => {
    get.mockResolvedValue({ ...announcement, status: 'published' })
    await expect(announcementService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects unknown announcement types', async () => {
    get.mockResolvedValue({ ...announcement, announcement_type: 'PROMO' })
    await expect(announcementService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects malformed NaiveDate payloads', async () => {
    get.mockResolvedValue({ ...announcement, publish_date: '2026-11-30T00:00:00Z' })
    await expect(announcementService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('requires every entity column to be present (no missing-key fallback)', async () => {
    const missingIsTop = { ...announcement } as Record<string, unknown>
    delete missingIsTop.is_top
    get.mockResolvedValue(missingIsTop)
    await expect(announcementService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('keeps arbitrary json columns verbatim (attachments/visible_scope_config)', async () => {
    get.mockResolvedValue({
      ...announcement,
      attachments: [{ name: 'plan.pdf', url: '/files/plan.pdf' }],
      visible_scope_config: { department_ids: [4, 5] },
      visibility_scope: 'DEPT',
    })
    await expect(announcementService.detail(1)).resolves.toMatchObject({
      attachments: [{ name: 'plan.pdf', url: '/files/plan.pdf' }],
      visible_scope_config: { department_ids: [4, 5] },
    })
  })

  it('reads detail through the parameterized endpoint', async () => {
    get.mockResolvedValue({ ...announcement, id: 9 })
    await expect(announcementService.detail(9)).resolves.toMatchObject({ id: 9 })
    expect(get).toHaveBeenCalledWith(OA_ANNOUNCEMENT_DETAIL_PATH, undefined, {
      pathParams: { id: 9 },
    })
  })

  it('refuses non positive ids before touching the network', async () => {
    await expect(announcementService.detail(0)).rejects.toThrow()
    expect(get).not.toHaveBeenCalled()
  })
})
