<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="notification" class="notifications__detail" data-test="notification-detail">
        <view class="notifications__detail-head">
          <text class="notifications__detail-title">{{ notification.title }}</text>
          <StatusTag domain="notification" :value="notification.status" />
        </view>
        <view v-if="notification.business_type" class="notifications__detail-row">
          <text>{{ t('notifications.businessType') }}</text>
          <text>{{ notification.business_type }}</text>
        </view>
        <view class="notifications__detail-row">
          <text>{{ t('notifications.receivedAt') }}</text>
          <text>{{ notification.created_at }}</text>
        </view>
        <text class="notifications__detail-content" data-test="notification-content">
          {{ notification.content }}
        </text>
      </view>

      <view v-else-if="announcement" class="notifications__detail" data-test="announcement-detail">
        <view class="notifications__detail-head">
          <text class="notifications__detail-title">{{ announcement.title }}</text>
          <text v-if="announcement.is_top" class="notifications__pinned">
            {{ t('announcements.pinned') }}
          </text>
        </view>
        <view class="notifications__detail-row">
          <text>{{ t('announcements.type') }}</text>
          <text>{{ announcement.announcement_type }}</text>
        </view>
        <view class="notifications__detail-row">
          <text>{{ t('announcements.publishedAt') }}</text>
          <text>{{ announcement.publish_date }}</text>
        </view>
        <SafeRichText :content="announcement.content" />
      </view>
    </StateView>

    <template #footer>
      <PermissionButton
        v-if="actionUrl"
        permission="notifications:read"
        :can="session.can"
        data-test="notification-action"
        block
        @click="openAction"
      >
        {{ t('notifications.openRelated') }}
      </PermissionButton>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref, shallowRef } from 'vue'
import pagesConfig from '../../../../pages.json'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { resolveInternalRoute } from '../../../../shared/utils/internal-route'
import { t } from '../../../../shared/i18n'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import SafeRichText from '../../../../shared/ui/SafeRichText.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import { announcementService } from '../../services/announcements'
import { notificationService } from '../../services/notifications'
import type { Notification, OaAnnouncement } from '../../types'
import type { FeedStatus } from '../../composables/useNotifications'

/** 只放行 pages.json 已注册的整段路径，未知页面、外链与协议相对地址一律拒绝。 */
const ALLOWED_ROUTES: readonly string[] = pagesConfig.pages.map((page) => `/${page.path}`)

/**
 * service 只校验 action_url 是字符串，导航许可交给与富文本 href 共用的站内路由校验器裁定。
 */
function resolveActionUrl(raw: string | null): string | null {
  return raw === null ? null : resolveInternalRoute(raw, ALLOWED_ROUTES)
}

const session = useSessionStore()
const notification = shallowRef<Notification | null>(null)
const announcement = shallowRef<OaAnnouncement | null>(null)
const status = ref<FeedStatus>('loading')
const message = ref('')
const actionUrl = ref<string | null>(null)
const kind = ref<'notification' | 'announcement'>('notification')
const id = ref(0)

function parseId(value: string | undefined): number | null {
  if (value === undefined || !/^[1-9]\d*$/.test(value)) return null
  const parsed = Number(value)
  return Number.isSafeInteger(parsed) ? parsed : null
}

function openAction() {
  const target = resolveActionUrl(actionUrl.value)
  if (target === null) {
    logger.warn('notification_detail.action_url_rejected_at_click', { id: id.value })
    return
  }
  uni.navigateTo({ url: target })
}

async function load() {
  status.value = 'loading'
  message.value = ''
  actionUrl.value = null
  try {
    if (kind.value === 'announcement') {
      if (!session.can('oa-announcements:read')) {
        status.value = 'error'
        message.value = t('announcements.forbidden')
        logger.warn('notification_detail.announcement_forbidden', { id: id.value })
        return
      }
      announcement.value = await announcementService.detail(id.value)
      notification.value = null
      status.value = 'success'
      logger.info('notification_detail.announcement_loaded', { id: id.value })
      return
    }

    const detail = await notificationService.detail(id.value)
    notification.value = detail
    announcement.value = null
    const target = resolveActionUrl(detail.action_url)
    if (detail.action_url !== null && target === null) {
      logger.warn('notification_detail.action_url_rejected', { id: detail.id })
    }
    actionUrl.value = target
    status.value = 'success'
    logger.info('notification_detail.loaded', { id: detail.id })
    // GET 返回的是自动已读前快照；只发事件让消息中心/工作台回读服务端未读数。
    uni.$emit('notifications:changed')
  } catch (error) {
    notification.value = null
    announcement.value = null
    actionUrl.value = null
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('notifications.loadFailed')
    logger.error('notification_detail.load_failed', {
      id: id.value,
      kind: kind.value,
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

onLoad((query) => {
  kind.value = query?.kind === 'announcement' ? 'announcement' : 'notification'
  const parsedId = parseId(query?.id)
  if (parsedId === null) {
    status.value = 'error'
    message.value = t('notifications.invalidRoute')
    logger.warn('notification_detail.invalid_route', { kind: kind.value })
    return
  }
  id.value = parsedId
  void load()
})
</script>

<style scoped>
.notifications__detail {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.notifications__detail-head,
.notifications__detail-row {
  align-items: center;
  display: flex;
  gap: var(--space-3);
  justify-content: space-between;
}

.notifications__detail-row {
  border-top: var(--hairline) solid var(--color-border);
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding: var(--space-3) 0;
}

.notifications__detail-title {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.notifications__detail-content {
  color: var(--color-text);
  display: block;
  margin-top: var(--space-3);
}

.notifications__pinned {
  color: var(--color-primary);
  font-size: var(--font-sm);
}
</style>
