import { z } from 'zod'
import { apiClient } from '../../../shared/api/client'
import { OA_ANNOUNCEMENT_DETAIL_PATH, OA_ANNOUNCEMENTS_PATH } from '../../../shared/api/contracts'
import { AppError } from '../../../shared/api/response'
import { oaAnnouncementSchema, type AnnouncementListQuery, type OaAnnouncement } from '../types'

/**
 * 公告列表分页走统一信封 PaginatedResponse（utils/response.rs:40，键 items/total/page/page_size），
 * 与通知列表的旁路 list 键不同源，禁止复用同一 pageSchema。缺 items 键显式判 INVALID_RESPONSE。
 */
const announcementPageSchema = z.strictObject({
  items: z.array(oaAnnouncementSchema),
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
      message: `Invalid announcement response from ${path}: ${fields}`,
    })
  }
  return result.data
}

function requireId(id: number): void {
  if (!Number.isInteger(id) || id < 1) {
    throw new Error('Announcement id must be a positive integer')
  }
}

export const announcementService = {
  async list(query: AnnouncementListQuery) {
    const value = await apiClient.get<unknown>(OA_ANNOUNCEMENTS_PATH, { ...query })
    return parse(announcementPageSchema, value, OA_ANNOUNCEMENTS_PATH)
  },

  async detail(id: number): Promise<OaAnnouncement> {
    requireId(id)
    return parse(
      oaAnnouncementSchema,
      await apiClient.get<unknown>(OA_ANNOUNCEMENT_DETAIL_PATH, undefined, { pathParams: { id } }),
      OA_ANNOUNCEMENT_DETAIL_PATH,
    )
  },
}
