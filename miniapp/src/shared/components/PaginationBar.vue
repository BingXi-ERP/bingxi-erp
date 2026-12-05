<template>
  <view class="pagination-bar" data-test="pagination-bar">
    <button data-test="previous" :disabled="current.page <= 1" @click="previous">
      {{ t('paginationBar.previous') }}
    </button>
    <text class="pagination-bar__summary" data-test="summary">
      {{ t('paginationBar.page') }} {{ current.page }} / {{ totalPages }} ·
      {{ t('paginationBar.total') }} {{ total }}
    </text>
    <button data-test="next" :disabled="current.page >= totalPages" @click="next">
      {{ t('paginationBar.next') }}
    </button>
    <view class="pagination-bar__sizes">
      <text>{{ t('paginationBar.pageSize') }}</text>
      <button
        v-for="size in pageSizes"
        :key="size"
        :data-test="`page-size-${size}`"
        :disabled="size === current.page_size"
        @click="changeSize(size)"
      >
        {{ size }}
      </button>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 分页控件：只消费后端同名的 page / page_size 与 total，不猜页码、不探测旧分页键。
 * 页码变化由父级回写，控件自身不保存分页状态、不发请求。
 */
import { computed } from 'vue'
import { t } from '../i18n'
import { normalizePageQuery } from '../trade'

const props = withDefaults(
  defineProps<{
    page: number
    page_size: number
    total: number
    pageSizes?: number[]
  }>(),
  {
    pageSizes: () => [10, 20, 50],
  },
)

const emit = defineEmits<{ 'update:page': [page: number]; 'update:page_size': [size: number] }>()

const current = computed(() => normalizePageQuery({ page: props.page, page_size: props.page_size }))

const totalPages = computed(() => {
  if (!Number.isInteger(props.total) || props.total < 0) {
    throw new Error('total must be a non-negative integer')
  }
  // 空列表没有数据行，但仍停在第 1 页；下限 1 是展示语义，不是对缺失 total 的兜底。
  return Math.max(1, Math.ceil(props.total / current.value.page_size))
})

function previous(): void {
  if (current.value.page > 1) emit('update:page', current.value.page - 1)
}

function next(): void {
  if (current.value.page < totalPages.value) emit('update:page', current.value.page + 1)
}

function changeSize(size: number): void {
  if (!Number.isInteger(size) || size < 1) {
    throw new Error('page size option must be a positive integer')
  }
  emit('update:page_size', size)
  emit('update:page', 1)
}
</script>

<style scoped>
.pagination-bar {
  align-items: center;
  display: flex;
  flex-wrap: wrap;
  font-size: var(--font-sm);
  gap: var(--space-2);
  justify-content: space-between;
}

.pagination-bar__summary {
  color: var(--color-text-secondary);
}

.pagination-bar__sizes {
  align-items: center;
  display: flex;
  gap: var(--space-1);
}
</style>
