import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import {
  NOTIFICATION_BATCH_READ_PATH,
  NOTIFICATION_DETAIL_PATH,
  NOTIFICATION_READ_ALL_PATH,
  NOTIFICATION_READ_PATH,
  NOTIFICATION_UNREAD_COUNT_PATH,
  NOTIFICATIONS_PATH,
} from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import { notificationSchema, type Notification, type NotificationListQuery } from '../types'

/**
 * 通知列表分页异常：handler::list_notifications 直接 json!({"list": ...})，
 * 键名是 list 而非统一信封的 items（PaginatedResponse 的唯一旁路）。service 显式解析 list，
 * 出参归一成 items 供上层消费；缺 list 键（后端改回统一信封）会被 strict 判 INVALID_RESPONSE，
 * 而不是被 `?? []` 兜成空态。
 */
const notificationPageSchema = z.strictObject({
  list: z.array(notificationSchema),
  total: z.number().int().nonnegative(),
  page: z.number().int().positive(),
  page_size: z.number().int().positive(),
})

function parse<T>(schema: z.ZodType<T>, value: unknown, path: string): T {
  const result = schema.safeParse(value)
  if (!result.success) {
    const fields = result.error.issues
      .map((issue) => `${issue.path.join('.') || '<root>'}:${issue.code}`)
      .join(', ')
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Invalid notification response from ${path}: ${fields}`,
    })
  }
  return result.data
}

function requireId(id: number): void {
  if (!Number.isSafeInteger(id) || id < 1)
    throw new Error('Notification id must be a positive safe integer')
}

export const notificationService = {
  async list(query: NotificationListQuery) {
    const value = await apiClient.get<unknown>(NOTIFICATIONS_PATH, { ...query })
    const page = parse(notificationPageSchema, value, NOTIFICATIONS_PATH)
    return {
      items: page.list,
      total: page.total,
      page: page.page,
      page_size: page.page_size,
    }
  },

  async detail(id: number): Promise<Notification> {
    requireId(id)
    return parse(
      notificationSchema,
      await apiClient.get<unknown>(NOTIFICATION_DETAIL_PATH, undefined, { pathParams: { id } }),
      NOTIFICATION_DETAIL_PATH,
    )
  },

  async unreadCount(): Promise<number> {
    return parse(
      z.number().int().nonnegative(),
      await apiClient.get<unknown>(NOTIFICATION_UNREAD_COUNT_PATH),
      NOTIFICATION_UNREAD_COUNT_PATH,
    )
  },

  async markRead(id: number): Promise<void> {
    requireId(id)
    parse(
      z.null(),
      await apiClient.post<unknown>(NOTIFICATION_READ_PATH, undefined, { pathParams: { id } }),
      NOTIFICATION_READ_PATH,
    )
  },

  async batchMarkRead(ids: number[]): Promise<number> {
    if (ids.length === 0) return 0
    ids.forEach(requireId)
    return parse(
      z.number().int().nonnegative(),
      await apiClient.post<unknown>(NOTIFICATION_BATCH_READ_PATH, { ids }),
      NOTIFICATION_BATCH_READ_PATH,
    )
  },

  async markAllRead(): Promise<number> {
    return parse(
      z.number().int().nonnegative(),
      await apiClient.post<unknown>(NOTIFICATION_READ_ALL_PATH),
      NOTIFICATION_READ_ALL_PATH,
    )
  },

  async delete(id: number): Promise<void> {
    requireId(id)
    parse(
      z.null(),
      await apiClient.delete<unknown>(NOTIFICATION_DETAIL_PATH, undefined, { pathParams: { id } }),
      NOTIFICATION_DETAIL_PATH,
    )
  },
}
