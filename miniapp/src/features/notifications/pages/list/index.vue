<template>
  <ListPageTemplate>
    <template #filter>
      <view v-if="kind === 'notification'" class="notifications__filters">
        <WSelect
          v-model="statusFilter"
          :label="t('notifications.status')"
          :options="statusOptions"
        />
        <WSelect v-model="typeFilter" :label="t('notifications.type')" :options="typeOptions" />
      </view>
    </template>

    <StateView :status="status" :message="message" :retry="retry">
      <view class="notifications__list">
        <template v-if="kind === 'notification'">
          <NotificationCard
            v-for="item in notificationCards"
            :key="item.id"
            :item="item"
            @open="openNotification"
            @mark-read="onMarkRead"
            @remove="onRemove"
          />
        </template>
        <template v-else>
          <AnnouncementCard
            v-for="item in announcementCards"
            :key="item.id"
            :item="item"
            @open="openAnnouncement"
          />
        </template>
        <WButton v-if="hasMore" block :loading="loading" @click="loadMore">
          {{ t('stateView.loading') }}
        </WButton>
      </view>
    </StateView>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad, onReachBottom } from '@dcloudio/uni-app'
import { computed, ref, watch } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import type { WSelectOption } from '../../../../shared/ui/wot/types'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WSelect from '../../../../shared/ui/wot/WSelect.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import AnnouncementCard from '../../components/AnnouncementCard.vue'
import NotificationCard from '../../components/NotificationCard.vue'
import { useAnnouncements } from '../../composables/useAnnouncements'
import { useNotifications } from '../../composables/useNotifications'
import type { NotificationQueryStatus, NotificationQueryType } from '../../types'

const DETAIL_PATH = '/features/notifications/pages/detail/index'
const CHANGED_EVENT = 'notifications:changed'

const session = useSessionStore()
const notifications = useNotifications()
const announcements = useAnnouncements()
const kind = ref<'notification' | 'announcement'>('notification')
const forbidden = ref(false)
const statusFilter = ref('')
const typeFilter = ref('')

const statusOptions: WSelectOption[] = [
  { value: '', label: t('notifications.all') },
  { value: 'UNREAD', label: t('statusTag.notificationUnread') },
  { value: 'READ', label: t('statusTag.notificationRead') },
  { value: 'PROCESSED', label: t('statusTag.notificationProcessed') },
]
const typeOptions: WSelectOption[] = [
  { value: '', label: t('notifications.all') },
  ...(['INTERNAL', 'EMAIL', 'SMS', 'SYSTEM'] as const).map((value) => ({
    value,
    label: value,
  })),
]

const feed = computed(() => (kind.value === 'announcement' ? announcements : notifications))
const notificationCards = computed(() =>
  kind.value === 'notification' ? notifications.items.value : [],
)
const announcementCards = computed(() =>
  kind.value === 'announcement' ? announcements.items.value : [],
)
const status = computed(() => (forbidden.value ? 'error' : feed.value.status.value))
const message = computed(() =>
  forbidden.value ? t('announcements.forbidden') : feed.value.message.value,
)
const loading = computed(() => feed.value.loading.value)
const hasMore = computed(() => !forbidden.value && feed.value.hasMore.value)

function normalizeKind(value: string | undefined): 'notification' | 'announcement' | null {
  if (value === 'notification' || value === 'announcement') return value
  return null
}

function openDetail(targetKind: 'notification' | 'announcement', id: number) {
  uni.navigateTo({ url: `${DETAIL_PATH}?kind=${targetKind}&id=${id}` })
}

function openNotification(id: number) {
  openDetail('notification', id)
}

function openAnnouncement(id: number) {
  openDetail('announcement', id)
}

function load() {
  if (forbidden.value) return
  void feed.value.load()
}

function retry() {
  load()
}

function loadMore() {
  if (forbidden.value) return
  void feed.value.loadMore()
}

// 筛选集变化必须从第一页重读，否则 offset 位移会跳过移入本页的行。
watch(statusFilter, (value) => {
  notifications.filters.status = value === '' ? undefined : (value as NotificationQueryStatus)
  if (kind.value === 'notification') load()
})

watch(typeFilter, (value) => {
  notifications.filters.notification_type =
    value === '' ? undefined : (value as NotificationQueryType)
  if (kind.value === 'notification') load()
})

async function onMarkRead(id: number) {
  if (!(await notifications.markRead(id))) {
    uni.showToast({ title: t('notifications.failed'), icon: 'none' })
    logger.error('notification_list.mark_read_failed', { id })
    return
  }
  uni.showToast({ title: t('notifications.markedRead'), icon: 'success' })
  // 未读数由服务端回读，列表页不据本地状态推算。
  uni.$emit(CHANGED_EVENT)
  logger.info('notification_list.read_marked', { id })
}

function onRemove(id: number) {
  uni.showModal({
    content: t('notifications.deleteConfirm'),
    success: (result) => {
      if (!result.confirm) return
      void (async () => {
        if (!(await notifications.remove(id))) {
          uni.showToast({ title: t('notifications.failed'), icon: 'none' })
          logger.error('notification_list.remove_failed', { id })
          return
        }
        uni.showToast({ title: t('notifications.deleted'), icon: 'success' })
        uni.$emit(CHANGED_EVENT)
        logger.info('notification_list.removed', { id })
      })()
    },
  })
}

onLoad((query) => {
  kind.value = normalizeKind(query?.kind) ?? 'notification'
  forbidden.value = kind.value === 'announcement' && !session.can('oa-announcements:read')
  if (forbidden.value) {
    logger.warn('notification_list.announcement_forbidden')
  }
  load()
})

onReachBottom(() => loadMore())
</script>

<style scoped>
.notifications__filters {
  display: flex;
  gap: var(--space-2);
}

.notifications__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
</style>
