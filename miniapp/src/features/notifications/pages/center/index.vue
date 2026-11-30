<template>
  <ListPageTemplate>
    <template #filter>
      <view class="notifications__header">
        <text>{{ t('notifications.title') }}</text>
        <text
          v-if="unreadCount !== null && unreadCount > 0"
          data-test="unread-badge"
          class="notifications__badge"
        >
          {{ unreadCount }}
        </text>
      </view>
      <view class="notifications__tabs">
        <view
          class="notifications__tab"
          :class="{ active: activeTab === 'notification' }"
          data-test="notification-tab"
          @click="activeTab = 'notification'"
        >
          {{ t('notifications.tab') }}
        </view>
        <view
          v-if="canReadAnnouncements"
          class="notifications__tab"
          :class="{ active: activeTab === 'announcement' }"
          data-test="announcement-tab"
          @click="activeTab = 'announcement'"
        >
          {{ t('announcements.tab') }}
        </view>
      </view>
    </template>

    <StateView :status="status" :message="message" :retry="refresh">
      <view v-if="activeTab === 'notification'" class="notifications__list">
        <NotificationCard
          v-for="item in notificationItems"
          :key="item.id"
          :item="item"
          @open="openNotification"
          @mark-read="onMarkRead"
          @remove="onRemove"
        />
      </view>
      <view v-else-if="session.can('oa-announcements:read')" class="notifications__list">
        <AnnouncementCard
          v-for="item in announcementItems"
          :key="item.id"
          :item="item"
          @open="openAnnouncement"
        />
      </view>
    </StateView>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad, onPullDownRefresh, onShow, onUnload } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import AnnouncementCard from '../../components/AnnouncementCard.vue'
import NotificationCard from '../../components/NotificationCard.vue'
import { useNotificationCenter } from '../../composables/useNotificationCenter'
import type { FeedStatus } from '../../composables/useNotifications'
import { notificationService } from '../../services/notifications'

const DETAIL_PATH = '/features/notifications/pages/detail/index'
const CHANGED_EVENT = 'notifications:changed'
const ANNOUNCEMENT_PERMISSION = 'oa-announcements:read'

const session = useSessionStore()
const center = useNotificationCenter()
const { items: notificationItems, markRead, remove: removeNotification } = center.notifications
const { items: announcementItems } = center.announcements
const canReadAnnouncements = computed(() => session.can(ANNOUNCEMENT_PERMISSION))
// 无公告权限时不能触发 center.refresh()：那会请求后端必然 403 的公告列表并拖垮整页。
const localUnreadCount = ref<number | null>(null)
const localStatus = ref<FeedStatus>('loading')
const localMessage = ref('')
const unreadCount = computed(() =>
  canReadAnnouncements.value ? center.unreadCount.value : localUnreadCount.value,
)
const status = computed(() =>
  canReadAnnouncements.value ? center.status.value : localStatus.value,
)
const message = computed(() =>
  canReadAnnouncements.value ? center.message.value : localMessage.value,
)
const activeTab = ref<'notification' | 'announcement'>('notification')
let shown = false

function countFailed(error: unknown): void {
  localUnreadCount.value = null
  localStatus.value = 'error'
  localMessage.value = isAppError(error) ? error.message : t('notifications.loadFailed')
  logger.error('notification_center.unread_count_failed', {
    code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
  })
}

async function refresh() {
  if (canReadAnnouncements.value) {
    await center.refresh()
    return
  }
  localStatus.value = 'loading'
  localMessage.value = ''
  try {
    const [count] = await Promise.all([
      notificationService.unreadCount(),
      center.notifications.load(),
    ])
    localUnreadCount.value = count
  } catch (error) {
    countFailed(error)
    return
  }
  const feed = center.notifications
  if (feed.status.value === 'error') {
    localStatus.value = 'error'
    localMessage.value = feed.message.value
    return
  }
  localStatus.value = feed.items.value.length > 0 ? 'success' : 'empty'
}

async function onNotificationChanged() {
  if (canReadAnnouncements.value) {
    await center.onNotificationChanged()
    return
  }
  try {
    localUnreadCount.value = await notificationService.unreadCount()
  } catch (error) {
    countFailed(error)
  }
}

function normalizeKind(value: string | undefined): 'notification' | 'announcement' | null {
  if (value === 'notification' || value === 'announcement') return value
  return null
}

function parseId(value: string | undefined): number | null {
  if (value === undefined || !/^[1-9]\d*$/.test(value)) return null
  const id = Number(value)
  return Number.isSafeInteger(id) ? id : null
}

function openDetail(kind: 'notification' | 'announcement', id: number) {
  uni.navigateTo({ url: `${DETAIL_PATH}?kind=${kind}&id=${id}` })
}

function openNotification(id: number) {
  openDetail('notification', id)
}

function openAnnouncement(id: number) {
  openDetail('announcement', id)
}

function onChanged() {
  // 详情的 GET 返回自动已读前的快照，未读数只认服务端回读。
  void onNotificationChanged()
}

function onMarkReadSuccess(id: number) {
  uni.showToast({ title: t('notifications.markedRead'), icon: 'success' })
  logger.info('notification_center.read_marked_from_card', { id })
}

function onRemoveSuccess(id: number) {
  uni.showToast({ title: t('notifications.deleted'), icon: 'success' })
  logger.info('notification_center.removed_from_card', { id })
}

function onActionFailed(action: string, id: number) {
  uni.showToast({ title: t('notifications.failed'), icon: 'none' })
  logger.error('notification_center.card_action_failed', { action, id })
}

async function onMarkRead(id: number) {
  if (await markRead(id)) {
    onMarkReadSuccess(id)
    await onNotificationChanged()
    return
  }
  onActionFailed('markRead', id)
}

function onRemove(id: number) {
  uni.showModal({
    content: t('notifications.deleteConfirm'),
    success: (result) => {
      if (!result.confirm) return
      void (async () => {
        if (await removeNotification(id)) {
          onRemoveSuccess(id)
          await onNotificationChanged()
          return
        }
        onActionFailed('delete', id)
      })()
    },
  })
}

onPullDownRefresh(() => {
  // 三个数据源由 refresh() 统一重拉；无论成功或失败都必须收起系统刷新指示器。
  void refresh()
    .catch((error) => {
      logger.error('notification_center.pull_down_refresh_unexpected', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    })
    .finally(() => {
      uni.stopPullDownRefresh()
      logger.info('notification_center.pull_down_refresh_done', { feedStatus: status.value })
    })
})

onLoad((query) => {
  void refresh()
  const kind = normalizeKind(query?.kind)
  const id = parseId(query?.id)
  if (kind !== null && id !== null) {
    openDetail(kind, id)
    logger.info('notification_center.deep_link_forwarded', { kind, id })
  }
})

onShow(() => {
  // onLoad 之后紧跟首次 onShow，这里只处理从详情页返回后的再次出现。
  if (shown) void refresh()
  shown = true
})

uni.$on(CHANGED_EVENT, onChanged)
onUnload(() => uni.$off(CHANGED_EVENT, onChanged))
</script>

<style scoped>
.notifications__header,
.notifications__tabs {
  align-items: center;
  display: flex;
  gap: var(--space-3);
}

.notifications__header {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
  justify-content: space-between;
}

.notifications__badge {
  background: var(--color-danger);
  border-radius: var(--radius-sm);
  color: var(--color-surface);
  font-size: var(--font-sm);
  padding: 0 var(--space-2);
}

.notifications__tabs {
  border-top: var(--hairline) solid var(--color-border);
  margin-top: var(--space-2);
  padding-top: var(--space-2);
}

.notifications__tab {
  color: var(--color-text-secondary);
  padding: var(--space-1) var(--space-3);
}

.notifications__tab.active {
  border-bottom: 2px solid var(--color-primary);
  color: var(--color-primary);
}

.notifications__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
</style>
