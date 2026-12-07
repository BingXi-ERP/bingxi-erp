<template>
  <ListPageTemplate>
    <template #filter>
      <view class="compare__filter">
        <WInput
          v-model="keyword"
          data-test="compare-keyword"
          :placeholder="t('productCompare.searchPlaceholder')"
          clearable
          @confirm="search"
        />
        <WButton size="small" data-test="compare-search" @click="search">
          {{ t('catalog.search') }}
        </WButton>
      </view>
    </template>

    <StateView :status="status" :message="message" :retry="search">
      <view class="compare__candidates">
        <view
          v-for="product in candidates"
          :key="product.id"
          class="compare__candidate"
          data-test="compare-candidate"
          @click="toggle(product)"
        >
          <view class="compare__candidate-main">
            <text class="compare__candidate-name">{{ product.name }}</text>
            <text class="compare__candidate-code">{{ product.code }}</text>
          </view>
          <text :class="['compare__mark', isSelected(product.id) ? 'compare__mark--on' : '']">
            {{ isSelected(product.id) ? '✓' : '+' }}
          </text>
        </view>
      </view>
    </StateView>

    <view v-if="selected.length > 0" class="compare__selected">
      <view class="compare__selected-head">
        <text>{{ t('productCompare.selected') }} ({{ selected.length }}/{{ maxCompare }})</text>
      </view>
      <scroll-view scroll-x class="compare__table">
        <view class="compare__row compare__row--head">
          <view class="compare__cell compare__cell--label">{{ t('productCompare.field') }}</view>
          <view v-for="item in selected" :key="item.id" class="compare__cell compare__cell--value">
            <text class="compare__cell-name">{{ item.name }}</text>
            <text class="compare__cell-remove" @click="remove(item.id)">×</text>
          </view>
        </view>
        <view
          v-for="row in compareRows"
          :key="row.key"
          class="compare__row"
          data-test="compare-row"
        >
          <view class="compare__cell compare__cell--label">{{ t(row.labelKey) }}</view>
          <view v-for="item in selected" :key="item.id" class="compare__cell compare__cell--value">
            {{ row.value(item) }}
          </view>
        </view>
      </scroll-view>
    </view>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { t, type MessageKey } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import type { Product } from '../../../catalog/types'
import { useProductCompare } from '../../composables/useProductCompare'

const {
  keyword,
  candidates,
  selected,
  status,
  message,
  maxCompare,
  search,
  toggle,
  isSelected,
  remove,
} = useProductCompare()

interface CompareRow {
  key: string
  labelKey: MessageKey
  value: (product: Product) => string
}

const compareRows = computed<CompareRow[]>(() => [
  { key: 'code', labelKey: 'productCompare.code', value: (p) => p.code },
  { key: 'spec', labelKey: 'productCompare.specification', value: (p) => p.specification ?? '-' },
  { key: 'unit', labelKey: 'productCompare.unit', value: (p) => p.unit },
  { key: 'price', labelKey: 'productCompare.price', value: (p) => p.standard_price ?? '-' },
  {
    key: 'composition',
    labelKey: 'productCompare.composition',
    value: (p) => p.fabric_composition ?? '-',
  },
  { key: 'width', labelKey: 'productCompare.width', value: (p) => p.width ?? '-' },
  { key: 'gram', labelKey: 'productCompare.gramWeight', value: (p) => p.gram_weight ?? '-' },
  { key: 'moq', labelKey: 'productCompare.moq', value: (p) => p.min_order_quantity ?? '-' },
  {
    key: 'lead',
    labelKey: 'productCompare.leadTime',
    value: (p) => (p.lead_time === null || p.lead_time === undefined ? '-' : String(p.lead_time)),
  },
])
</script>

<style scoped>
.compare__filter {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}

.compare__candidates {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.compare__candidate {
  align-items: center;
  background: var(--color-surface);
  border-radius: var(--radius-sm);
  display: flex;
  justify-content: space-between;
  padding: var(--space-2) var(--space-3);
}

.compare__candidate-main {
  display: flex;
  flex-direction: column;
  gap: 2rpx;
}

.compare__candidate-name {
  color: var(--color-text);
  font-size: var(--font-md);
}

.compare__candidate-code {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.compare__mark {
  color: var(--color-text-secondary);
  font-size: var(--font-lg);
}

.compare__mark--on {
  color: var(--color-primary);
}

.compare__selected {
  margin-top: var(--space-3);
}

.compare__selected-head {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding-bottom: var(--space-2);
}

.compare__table {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  white-space: nowrap;
}

.compare__row {
  border-bottom: var(--hairline) solid var(--color-border);
  display: flex;
}

.compare__row--head {
  font-weight: 600;
}

.compare__cell {
  flex: 0 0 220rpx;
  font-size: var(--font-sm);
  padding: var(--space-2);
}

.compare__cell--label {
  background: var(--color-primary-light);
  color: var(--color-text);
  flex: 0 0 160rpx;
}

.compare__cell--value {
  color: var(--color-text);
}

.compare__cell-name {
  display: block;
  font-weight: 600;
}

.compare__cell-remove {
  color: var(--color-danger);
  font-size: var(--font-md);
}
</style>
