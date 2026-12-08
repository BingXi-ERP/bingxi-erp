import { beforeEach, describe, expect, it, vi } from 'vitest'

const {
  get,
  post,
  delete: deleteRequest,
} = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  delete: vi.fn(),
}))
vi.mock('../../src/shared/api/client', () => ({
  apiClient: { get, post, delete: deleteRequest },
}))

import {
  NOTIFICATION_BATCH_READ_PATH,
  NOTIFICATION_DETAIL_PATH,
  NOTIFICATION_READ_ALL_PATH,
  NOTIFICATION_UNREAD_COUNT_PATH,
  NOTIFICATIONS_PATH,
} from '../../src/shared/api/contracts'
import { notificationService } from '../../src/features/notifications/services/notifications'

const notification = {
  id: 1,
  user_id: 2,
  notification_type: 'SYSTEM',
  title: 'title',
  content: 'content',
  priority: 'NORMAL',
  status: 'UNREAD',
  business_type: null,
  business_id: null,
  action_url: null,
  sender_id: null,
  sender_name: null,
  read_at: null,
  processed_at: null,
  created_at: '2026-11-30T00:00:00Z',
  updated_at: '2026-11-30T00:00:00Z',
  dedup_key: null,
}

describe('notificationService', () => {
  beforeEach(() => vi.clearAllMocks())

  it('parses the unified items pagination envelope', async () => {
    get.mockResolvedValue({
      items: [notification],
      total: 1,
      page: 1,
      page_size: 20,
    })
    await expect(notificationService.list({ page: 1, page_size: 20 })).resolves.toEqual({
      items: [notification],
      total: 1,
      page: 1,
      page_size: 20,
    })
    expect(get).toHaveBeenCalledWith(NOTIFICATIONS_PATH, {
      page: 1,
      page_size: 20,
    })
  })

  it('accepts the real payload carrying the dedup_key column', async () => {
    get.mockResolvedValue({ ...notification, dedup_key: null })
    await expect(notificationService.detail(1)).resolves.toMatchObject({ id: 1 })
  })

  it('rejects lowercase status tokens', async () => {
    get.mockResolvedValue({ ...notification, status: 'unread' })
    await expect(notificationService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects unknown extra keys (strict contract)', async () => {
    get.mockResolvedValue({ ...notification, evil_field: 'x' })
    await expect(notificationService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('rejects business_id beyond the safe integer range', async () => {
    get.mockResolvedValue({ ...notification, business_id: Math.pow(2, 53) })
    await expect(notificationService.detail(1)).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('uses the nested read endpoint', async () => {
    post.mockResolvedValue(null)
    await notificationService.markRead(1)
    expect(post).toHaveBeenCalledWith(`${NOTIFICATION_DETAIL_PATH}/read`, undefined, {
      pathParams: { id: 1 },
    })
  })

  it('reads the unread count as a nonnegative integer', async () => {
    get.mockResolvedValue(3)
    await expect(notificationService.unreadCount()).resolves.toBe(3)
    expect(get).toHaveBeenCalledWith(NOTIFICATION_UNREAD_COUNT_PATH)
    get.mockResolvedValue(-1)
    await expect(notificationService.unreadCount()).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it('short-circuits batch read on an empty id list without a request', async () => {
    await expect(notificationService.batchMarkRead([])).resolves.toBe(0)
    expect(post).not.toHaveBeenCalled()
  })

  it('posts the ids array and parses the read count', async () => {
    post.mockResolvedValue(2)
    await expect(notificationService.batchMarkRead([1, 2])).resolves.toBe(2)
    expect(post).toHaveBeenCalledWith(NOTIFICATION_BATCH_READ_PATH, { ids: [1, 2] })
  })

  it('parses the mark-all-read count', async () => {
    post.mockResolvedValue(5)
    await expect(notificationService.markAllRead()).resolves.toBe(5)
    expect(post).toHaveBeenCalledWith(NOTIFICATION_READ_ALL_PATH)
  })

  it('deletes through the detail endpoint with path params', async () => {
    deleteRequest.mockResolvedValue(null)
    await notificationService.delete(7)
    expect(deleteRequest).toHaveBeenCalledWith(NOTIFICATION_DETAIL_PATH, undefined, {
      pathParams: { id: 7 },
    })
  })

  it('rejects the retired list envelope instead of silently returning an empty notification page', async () => {
    get.mockResolvedValue({ list: [notification], total: 1, page: 1, page_size: 20 })
    await expect(notificationService.list({})).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it('rejects missing entity columns including the nullable dedup key', async () => {
    const missingColumn = { ...notification } as Record<string, unknown>
    delete missingColumn.dedup_key
    get.mockResolvedValue(missingColumn)
    await expect(notificationService.detail(1)).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it.each(['https://external.example/path', '/sales/orders/1', 'javascript:alert(1)'])(
    'preserves action_url as a string without making a navigation decision: %s',
    async (actionUrl) => {
      get.mockResolvedValue({ ...notification, action_url: actionUrl })
      await expect(notificationService.detail(1)).resolves.toMatchObject({ action_url: actionUrl })
    },
  )

  it('rejects non-string action_url', async () => {
    get.mockResolvedValue({ ...notification, action_url: 123 })
    await expect(notificationService.detail(1)).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })

  it.each([undefined, {}, 1, 'ok'])(
    'rejects malformed mark-read and delete responses: %s',
    async (payload) => {
      post.mockResolvedValue(payload)
      deleteRequest.mockResolvedValue(payload)
      await expect(notificationService.markRead(1)).rejects.toMatchObject({
        code: 'INVALID_RESPONSE',
      })
      await expect(notificationService.delete(1)).rejects.toMatchObject({
        code: 'INVALID_RESPONSE',
      })
    },
  )

  it.each([-1, 1.5, '2', { count: 2 }])('rejects invalid count payloads: %s', async (payload) => {
    get.mockResolvedValue(payload)
    post.mockResolvedValue(payload)
    await expect(notificationService.unreadCount()).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
    await expect(notificationService.batchMarkRead([1])).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
    await expect(notificationService.markAllRead()).rejects.toMatchObject({
      code: 'INVALID_RESPONSE',
    })
  })

  it.each([0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, Number.MAX_SAFE_INTEGER + 1])(
    'validates every batch id before sending: %s',
    async (id) => {
      await expect(notificationService.batchMarkRead([1, id])).rejects.toThrow()
      expect(post).not.toHaveBeenCalled()
    },
  )

  it('propagates transport failures instead of returning default data', async () => {
    const error = new Error('offline')
    get.mockRejectedValue(error)
    await expect(notificationService.list({})).rejects.toBe(error)
  })

  it('refuses non positive ids before touching the network', async () => {
    await expect(notificationService.detail(0)).rejects.toThrow()
    await expect(notificationService.markRead(-3)).rejects.toThrow()
    expect(get).not.toHaveBeenCalled()
    expect(post).not.toHaveBeenCalled()
  })
})
