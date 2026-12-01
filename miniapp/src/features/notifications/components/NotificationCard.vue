<template>
  <view class="notification-card" data-test="notification-card" @click="open">
    <view class="notification-card__head">
      <text class="notification-card__title" data-test="notification-title">{{ item.title }}</text>
      <StatusTag domain="notification" :value="item.status" />
    </view>
    <view class="notification-card__meta">
      <text v-if="item.business_type" data-test="notification-business-type">
        {{ t('notifications.businessType') }}: {{ item.business_type }}
      </text>
      <text data-test="notification-time">{{ item.created_at }}</text>
    </view>
    <view class="notification-card__actions">
      <PermissionButton
        v-if="item.status === 'UNREAD'"
        permission="notifications:read"
        :can="session.can"
        size="small"
        data-test="notification-mark-read"
        @click.stop="markRead"
      >
        {{ t('notifications.markRead') }}
      </PermissionButton>
      <PermissionButton
        permission="notifications:delete"
        :can="session.can"
        size="small"
        data-test="notification-delete"
        @click.stop="remove"
      >
        {{ t('notifications.delete') }}
      </PermissionButton>
    </view>
  </view>
</template>

<script setup lang="ts">
import { useSessionStore } from '../../auth'
import { t } from '../../../shared/i18n'
import PermissionButton from '../../../shared/ui/PermissionButton.vue'
import StatusTag from '../../../shared/ui/StatusTag.vue'
import type { Notification } from '../types'

const props = defineProps<{ item: Notification }>()
const emit = defineEmits<{
  open: [id: number]
  markRead: [id: number]
  remove: [id: number]
}>()
const session = useSessionStore()

function open() {
  emit('open', props.item.id)
}

function markRead() {
  emit('markRead', props.item.id)
}

function remove() {
  emit('remove', props.item.id)
}
</script>

<style scoped>
.notification-card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  padding: var(--space-4);
}

.notification-card__head,
.notification-card__meta,
.notification-card__actions {
  align-items: center;
  display: flex;
  gap: var(--space-2);
  justify-content: space-between;
}

.notification-card__meta {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  margin-top: var(--space-2);
}

.notification-card__title {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.notification-card__actions {
  justify-content: flex-end;
  margin-top: var(--space-3);
}
</style>
