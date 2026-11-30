import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { notificationService } from '../services/notifications'
import { useAnnouncements } from './useAnnouncements'
import { useNotifications, type FeedStatus } from './useNotifications'

/**
 * 消息中心聚合源：并行读取未读数、通知第一页、公告第一页。
 * 三个通道各自独立成败——任一失败整体置 error（不得静默吞成"其余通道成功即成功"），
 * message 取第一个非空的通道错误文案；全部成功的空数据才是 empty。
 */
export function useNotificationCenter() {
  const notifications = useNotifications()
  const announcements = useAnnouncements()
  const unreadCount = ref(0)
  const status = ref<FeedStatus>('loading')
  const message = ref('')
  let requestVersion = 0
  let pendingFeeds: Promise<void[]> = Promise.resolve([])

  async function refreshUnreadCount(version: number): Promise<boolean> {
    try {
      const count = await notificationService.unreadCount()
      if (version === requestVersion) {
        unreadCount.value = count
        logger.info('notifications.unread_count_refreshed', { count })
      }
      return true
    } catch (error) {
      logger.error('notifications.unread_count_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      if (version === requestVersion) {
        message.value = isAppError(error) ? error.message : t('notifications.loadFailed')
      }
      return false
    }
  }

  async function refresh() {
    const version = ++requestVersion
    status.value = 'loading'
    message.value = ''
    // 三个读取并行发起；load()/refreshUnreadCount() 内部自捕获并置位状态，不会 reject
    const count = refreshUnreadCount(version)
    pendingFeeds = Promise.all([notifications.load(), announcements.load()])
    const [countOk] = await Promise.all([count, pendingFeeds])
    if (version !== requestVersion) return
    const failed =
      !countOk || notifications.status.value === 'error' || announcements.status.value === 'error'
    if (failed) {
      status.value = 'error'
      if (countOk) {
        message.value =
          notifications.status.value === 'error'
            ? notifications.message.value
            : announcements.message.value
      }
      logger.error('notification_center.refresh_failed', {
        unreadCountOk: countOk,
        notifications: notifications.status.value,
        announcements: announcements.status.value,
      })
      return
    }
    const hasData = notifications.items.value.length > 0 || announcements.items.value.length > 0
    status.value = hasData ? 'success' : 'empty'
    logger.info('notification_center.refreshed', { unreadCount: unreadCount.value })
  }

  /**
   * 通知消费侧（列表页标记已读/删除）变更后的未读数回读。
   * 以服务端计数为唯一事实源重拉，不做本地加减猜测；失败显式置 error。
   */
  async function onNotificationChanged() {
    const version = ++requestVersion
    message.value = ''
    // 计数回读接管聚合时，仍需等待当前列表读取完成后再计算最终状态。
    const [ok] = await Promise.all([refreshUnreadCount(version), pendingFeeds])
    if (version !== requestVersion) return
    if (!ok) {
      status.value = 'error'
    } else if (notifications.status.value === 'error') {
      status.value = 'error'
      message.value = notifications.message.value
    } else if (announcements.status.value === 'error') {
      status.value = 'error'
      message.value = announcements.message.value
    } else if (notifications.loading.value || announcements.loading.value) {
      status.value = 'loading'
    } else {
      const hasData = notifications.items.value.length > 0 || announcements.items.value.length > 0
      status.value = hasData ? 'success' : 'empty'
    }
  }

  return {
    unreadCount,
    notifications,
    announcements,
    status,
    message,
    refresh,
    onNotificationChanged,
  }
}

export type NotificationCenter = ReturnType<typeof useNotificationCenter>
