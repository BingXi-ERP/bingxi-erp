<template>
  <view class="announcement-card" data-test="announcement-card" @click="open">
    <view class="announcement-card__head">
      <text class="announcement-card__title" data-test="announcement-title">{{ item.title }}</text>
      <text v-if="item.is_top" class="announcement-card__pinned" data-test="announcement-pinned">
        {{ t('announcements.pinned') }}
      </text>
    </view>
    <view class="announcement-card__meta">
      <text data-test="announcement-type"
        >{{ t('announcements.type') }}: {{ item.announcement_type }}</text
      >
      <text data-test="announcement-date">
        {{ t('announcements.publishedAt') }}: {{ item.publish_date }}
      </text>
    </view>
    <text class="announcement-card__summary" data-test="announcement-summary">{{ summary }}</text>
  </view>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { t } from '../../../shared/i18n'
import { sanitizeRichText, type RichTextNode } from '../../../shared/utils/rich-text'
import type { OaAnnouncement } from '../types'

const props = defineProps<{ item: OaAnnouncement }>()
const emit = defineEmits<{ open: [id: number] }>()

function flatten(nodes: RichTextNode[]): string {
  return nodes.map((node) => node.text ?? flatten(node.children ?? [])).join('')
}

// 摘要从净化后的正文取纯文本，不能把后端 HTML 直接当文本渲染。
const summary = computed(() => flatten(sanitizeRichText(props.item.content)).trim())

function open() {
  emit('open', props.item.id)
}
</script>

<style scoped>
.announcement-card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  padding: var(--space-4);
}

.announcement-card__head,
.announcement-card__meta {
  align-items: center;
  display: flex;
  gap: var(--space-2);
  justify-content: space-between;
}

.announcement-card__meta {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  margin-top: var(--space-2);
}

.announcement-card__title {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.announcement-card__pinned {
  color: var(--color-primary);
  font-size: var(--font-sm);
}

.announcement-card__summary {
  color: var(--color-text-secondary);
  display: block;
  font-size: var(--font-sm);
  margin-top: var(--space-2);
}
</style>
