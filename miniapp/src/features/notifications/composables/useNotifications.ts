import { computed, reactive, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { mergeUniqueById, normalizePageQuery } from '../../../shared/trade'
import { notificationService } from '../services/notifications'
import type { Notification, NotificationListQuery } from '../types'

export type FeedStatus = 'loading' | 'empty' | 'error' | 'success'

/**
 * 通知列表状态源（Task 4 页面消费）。
 * 失败处置口径：错误只置 status/message，不清空已加载 items——
 * 把失败洗成空列表就是"假空态"，页面必须能在 error 态下保留旧数据并重试。
 */
export function useNotifications() {
  const items = ref<Notification[]>([])
  const total = ref(0)
  const page = ref(1)
  const pageSize = ref(10)
  const status = ref<FeedStatus>('loading')
  const message = ref('')
  const filters = reactive<Omit<NotificationListQuery, 'page' | 'page_size'>>({})
  let requestVersion = 0
  const loading = computed(() => status.value === 'loading')
  const hasMore = computed(() => page.value * pageSize.value < total.value)

  async function load() {
    const version = ++requestVersion
    status.value = 'loading'
    message.value = ''
    try {
      const query = normalizePageQuery({ page: 1, page_size: pageSize.value })
      const result = await notificationService.list({ ...filters, ...query })
      if (version !== requestVersion) return
      items.value = result.items
      total.value = result.total
      page.value = result.page
      pageSize.value = result.page_size
      status.value = result.items.length === 0 ? 'empty' : 'success'
      logger.info('notifications.loaded', { total: result.total, page: result.page })
    } catch (error) {
      logger.error('notifications.load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      if (version !== requestVersion) return
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('notifications.loadFailed')
    }
  }

  async function loadMore() {
    if (loading.value || !hasMore.value) return
    const version = ++requestVersion
    status.value = 'loading'
    message.value = ''
    try {
      const query = normalizePageQuery({ page: page.value + 1, page_size: pageSize.value })
      const result = await notificationService.list({ ...filters, ...query })
      if (version !== requestVersion) return
      items.value = mergeUniqueById(items.value, result.items)
      total.value = result.total
      page.value = result.page
      pageSize.value = result.page_size
      status.value = 'success'
      logger.info('notifications.page_appended', { page: result.page, total: result.total })
    } catch (error) {
      logger.error('notifications.load_more_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      if (version !== requestVersion) return
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('notifications.loadFailed')
    }
  }

  async function markRead(id: number): Promise<boolean> {
    try {
      await notificationService.markRead(id)
      requestVersion += 1
      // 仅 UNREAD 正向推进为 READ，PROCESSED/DELETED 不得降级；时间戳以服务端回读为准。
      const leavesFeed =
        filters.status === 'UNREAD' &&
        items.value.some((item) => item.id === id && item.status === 'UNREAD')
      items.value = items.value.map((item) =>
        item.id === id && item.status === 'UNREAD' ? { ...item, status: 'READ' as const } : item,
      )
      if (leavesFeed) {
        items.value = items.value.filter((item) => item.id !== id)
        total.value -= 1
      }
      status.value = items.value.length === 0 ? 'empty' : 'success'
      message.value = ''
      logger.info('notifications.read_marked', { id })
      // 筛选集缩短会使 offset 位移，重新从第一页读取，避免下一页跳过移入本页的行。
      if (leavesFeed && items.value.length < total.value) await load()
      return true
    } catch (error) {
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('notifications.failed')
      logger.error('notifications.mark_read_failed', {
        id,
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      return false
    }
  }

  async function remove(id: number): Promise<boolean> {
    try {
      await notificationService.delete(id)
      requestVersion += 1
      // 后端删除为软删（status→DELETED，列表过滤恒排除），total 统计口径随之减一
      const existed = items.value.some((item) => item.id === id)
      items.value = items.value.filter((item) => item.id !== id)
      total.value = Math.max(0, total.value - (existed ? 1 : 0))
      status.value = items.value.length === 0 ? 'empty' : 'success'
      message.value = ''
      logger.info('notifications.removed', { id })
      if (existed && items.value.length < total.value) await load()
      return true
    } catch (error) {
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('notifications.failed')
      logger.error('notifications.remove_failed', {
        id,
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      return false
    }
  }

  return {
    items,
    total,
    page,
    pageSize,
    status,
    message,
    filters,
    loading,
    hasMore,
    load,
    loadMore,
    markRead,
    remove,
  }
}
