/**
 * 通知未读数共享状态：顶栏角标与通知列表页读写同一份 ref，避免两处各拉一次后不同步。
 */
import { ref } from 'vue';
import { getUnreadCount } from '@/api/notification';
import { logger } from '@/utils/logger';
import { i18n } from '@/i18n';

const unreadCount = ref(0);

export function useNotificationUnread() {
  const refreshUnread = async (): Promise<void> => {
    try {
      const res = await getUnreadCount();
      unreadCount.value = Number(res.data ?? 0);
    } catch (error) {
      logger.error(i18n.global.t('layout.main.unreadCountFailed'), error);
    }
  };

  return { unreadCount, refreshUnread };
}
