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

  async function refreshUnreadCount(): Promise<boolean> {
    try {
      unreadCount.value = await notificationService.unreadCount()
      logger.info('notifications.unread_count_refreshed', { count: unreadCount.value })
      return true
    } catch (error) {
      message.value = isAppError(error) ? error.message : t('notifications.loadFailed')
      logger.error('notifications.unread_count_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      return false
    }
  }

  async function refresh() {
    status.value = 'loading'
    message.value = ''
    // 三个读取并行发起；load()/refreshUnreadCount() 内部自捕获并置位状态，不会 reject
    const [countOk] = await Promise.all([
      refreshUnreadCount(),
      notifications.load(),
      announcements.load(),
    ])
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
    message.value = ''
    const ok = await refreshUnreadCount()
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
