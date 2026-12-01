<template>
  <view class="chart-panel" data-test="chart-panel">
    <view v-if="titleKey" class="chart-panel__title">{{ t(titleKey) }}</view>
    <view v-if="verifiedRows.length === 0" class="chart-panel__empty" data-test="empty">
      {{ t('chartPanel.empty') }}
    </view>
    <view v-else class="chart-panel__rows">
      <view
        v-for="(row, index) in verifiedRows"
        :key="`${row.label}-${index}`"
        class="chart-panel__row"
        :data-test="`chart-row-${index}`"
      >
        <text class="chart-panel__label">{{ row.label }}</text>
        <text class="chart-panel__value">{{ row.value }}</text>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 只读数据面板：调用方负责解析后端信封并把金额保持为 Decimal 字符串，
 * 这里只做结构校验与表格化展示，不请求 BI 接口、不把字符串转成浮点数。
 */
import { computed } from 'vue'
import { t, type MessageKey } from '../i18n'

interface ChartRow {
  label: string
  value: string
}

const props = withDefaults(
  defineProps<{
    rows: ChartRow[]
    titleKey?: MessageKey
  }>(),
  {
    titleKey: undefined,
  },
)

const verifiedRows = computed<ChartRow[]>(() =>
  props.rows.map((row, index) => {
    if (typeof row.label !== 'string' || typeof row.value !== 'string') {
      throw new Error(`ChartPanel row ${index} must contain string label and value`)
    }
    return row
  }),
)
</script>

<style scoped>
.chart-panel {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  padding: var(--space-3);
}

.chart-panel__title {
  font-size: var(--font-lg);
  margin-bottom: var(--space-2);
}

.chart-panel__empty {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding: var(--space-3);
}

.chart-panel__row {
  border-bottom: var(--hairline) solid var(--color-border);
  display: flex;
  font-size: var(--font-md);
  justify-content: space-between;
  padding: var(--space-2) 0;
}

.chart-panel__value {
  color: var(--color-primary);
}
</style>
