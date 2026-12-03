import { z } from 'zod'
import { NOTIFICATION_STATUSES } from '../../shared/trade'

/**
 * 通知出参词表的单一来源：与 backend/src/models/notification.rs 逐字对齐。
 * - NotificationType 的 string_value（as_str 全仓唯一出参词表）：INTERNAL/EMAIL/SMS/SYSTEM/WEBHOOK；
 * - NotificationPriority：LOW/NORMAL/HIGH/URGENT；
 * - NotificationStatus 复用 shared/trade.ts 的 NOTIFICATION_STATUSES（大写词表，禁止再抄一套）。
 * 查询侧词表另立常量：handler::list_notifications 的 status 仅接受 UNREAD/READ/PROCESSED
 * （DELETED 属存储态，查询直接 400）；notification_type 查询不开放 WEBHOOK。
 * 前端筛选只允许消费查询侧词表，避免把 400 留给线上。
 */
export const NOTIFICATION_TYPES = ['INTERNAL', 'EMAIL', 'SMS', 'SYSTEM', 'WEBHOOK'] as const
export const NOTIFICATION_PRIORITIES = ['LOW', 'NORMAL', 'HIGH', 'URGENT'] as const
export const NOTIFICATION_QUERY_STATUSES = ['UNREAD', 'READ', 'PROCESSED'] as const
export const NOTIFICATION_QUERY_TYPES = ['INTERNAL', 'EMAIL', 'SMS', 'SYSTEM'] as const

export type NotificationQueryStatus = (typeof NOTIFICATION_QUERY_STATUSES)[number]
export type NotificationQueryType = (typeof NOTIFICATION_QUERY_TYPES)[number]

export const notificationSchema = z.strictObject({
  id: z.number().int().positive(),
  user_id: z.number().int().positive(),
  notification_type: z.enum(NOTIFICATION_TYPES),
  title: z.string(),
  content: z.string(),
  priority: z.enum(NOTIFICATION_PRIORITIES),
  status: z.enum(NOTIFICATION_STATUSES),
  business_type: z.string().nullable(),
  // business_id 容纳 BIGSERIAL 主键（i64），必须限安全整数范围，越界显式判 INVALID_RESPONSE
  business_id: z.number().int().safe().nullable(),
  /**
   * 跳转链接按字符串契约校验（后端写入侧一律是 "/模块/路径" 的站内相对路径）。
   * 能否导航、目标页白名单由 Task 4 消费端裁定，本层不做提前跳转与放行判断。
   */
  action_url: z.string().nullable(),
  sender_id: z.number().int().positive().nullable(),
  sender_name: z.string().nullable(),
  read_at: z.string().nullable(),
  processed_at: z.string().nullable(),
  created_at: z.string(),
  updated_at: z.string(),
  // 实体序列化恒出 dedup_key 键，允许 null，但缺键属于违约响应。
  dedup_key: z.string().nullable(),
})

export type Notification = z.infer<typeof notificationSchema>

export interface NotificationListQuery {
  page?: number
  page_size?: number
  status?: NotificationQueryStatus
  notification_type?: NotificationQueryType
}

/**
 * OA 公告出参词表与 backend/src/models/oa_announcement.rs + services/oa_announcement_service.rs
 * 的写入校验逐字对齐：announcement_type NOTICE/ANNOUNCEMENT/NEWS，visibility_scope ALL/DEPT/ROLE/CUSTOM。
 * 读者状态面：后端 get_for_user/list_for_user 对无管理权用户强制 PUBLISHED，
 * 非 PUBLISHED（DRAFT/ARCHIVED）属管理面数据，读者模型逐字拒收。
 * 管理面模型另立，本切片不消费，不为它放宽读者 schema。
 */
export const OA_ANNOUNCEMENT_TYPES = ['NOTICE', 'ANNOUNCEMENT', 'NEWS'] as const
export const OA_VISIBILITY_SCOPES = ['ALL', 'DEPT', 'ROLE', 'CUSTOM'] as const
export const OA_READER_STATUSES = ['PUBLISHED'] as const

export type OaAnnouncementType = (typeof OA_ANNOUNCEMENT_TYPES)[number]

/** 任意 JSON 值（attachments / visible_scope_config 是 Option<serde_json::Value>，出键恒在可为 null） */
type JsonValue = null | string | number | boolean | JsonValue[] | { [key: string]: JsonValue }

const jsonValueSchema: z.ZodType<JsonValue> = z.lazy(() =>
  z.union([
    z.null(),
    z.string(),
    z.number(),
    z.boolean(),
    z.array(jsonValueSchema),
    z.record(z.string(), jsonValueSchema),
  ]),
)

const isoDateSchema = z.string().regex(/^\d{4}-\d{2}-\d{2}$/, 'Expected YYYY-MM-DD (NaiveDate)')

export const oaAnnouncementSchema = z.strictObject({
  id: z.number().int().positive(),
  title: z.string(),
  content: z.string(),
  announcement_type: z.enum(OA_ANNOUNCEMENT_TYPES),
  publish_date: isoDateSchema,
  effective_date: isoDateSchema,
  expiry_date: isoDateSchema.nullable(),
  publisher_id: z.number().int().positive(),
  status: z.enum(OA_READER_STATUSES),
  is_top: z.boolean(),
  attachments: jsonValueSchema,
  remarks: z.string().nullable(),
  visibility_scope: z.enum(OA_VISIBILITY_SCOPES),
  visible_scope_config: jsonValueSchema,
  created_at: z.string(),
  updated_at: z.string(),
})

export type OaAnnouncement = z.infer<typeof oaAnnouncementSchema>

/**
 * 公告列表查询：读者端不开放 status 筛选——非 PUBLISHED 筛选会被后端 403 拒绝，
 * 服务端本身按读者强制 PUBLISHED，前端不提供必然失败的查询维度。
 */
export interface AnnouncementListQuery {
  page?: number
  page_size?: number
  announcement_type?: OaAnnouncementType
  is_top?: boolean
}
