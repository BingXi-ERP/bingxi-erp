<template>
  <view class="return-item-editor" data-test="return-item">
    <view class="return-item-editor__product">
      <text class="return-item-editor__name">
        {{ orderItem.product_name ?? orderItem.product_code ?? orderItem.product_id }}
      </text>
      <text v-if="orderItem.color_no" class="return-item-editor__color">{{
        orderItem.color_no
      }}</text>
    </view>
    <view class="return-item-editor__limits">
      <text>{{ t('salesReturns.shippedQuantity') }}: {{ orderItem.shipped_quantity }}</text>
      <text>{{ t('salesReturns.quantity') }}: {{ item.maxQuantity }}</text>
      <text v-if="orderItem.tax_percent !== undefined">{{ orderItem.tax_percent }}%</text>
    </view>
    <WInput
      :model-value="item.quantity"
      :label="t('salesReturns.returnQuantity')"
      type="digit"
      data-test="return-item-quantity"
      @update:model-value="updateQuantity"
    />
    <WInput
      :model-value="item.unit_price"
      :label="t('salesReturns.unitPrice')"
      type="digit"
      data-test="return-item-unit-price"
      @update:model-value="updateUnitPrice"
    />
    <WInput
      :model-value="item.reason"
      :label="t('salesReturns.itemReason')"
      data-test="return-item-reason"
      @update:model-value="updateReason"
    />
    <WButton size="small" data-test="return-item-remove" @click="emit('remove')">
      {{ t('salesReturns.remove') }}
    </WButton>
  </view>
</template>

<script setup lang="ts">
import { t } from '../../../shared/i18n'
import WButton from '../../../shared/ui/wot/WButton.vue'
import WInput from '../../../shared/ui/wot/WInput.vue'
import type { SalesOrderItem } from '../../orders'
import type { CreateSalesReturnItem } from '../types'

export interface ReturnItemEditorItem extends CreateSalesReturnItem {
  maxQuantity: string
}

const props = defineProps<{
  item: ReturnItemEditorItem
  orderItem: SalesOrderItem
}>()
const emit = defineEmits<{
  remove: []
  update: [item: ReturnItemEditorItem]
}>()

function updateItem(patch: Partial<ReturnItemEditorItem>) {
  emit('update', { ...props.item, ...patch })
}

function updateQuantity(value: string | number) {
  updateItem({ quantity: String(value) })
}

function updateUnitPrice(value: string | number) {
  updateItem({ unit_price: String(value) })
}

function updateReason(value: string | number) {
  updateItem({ reason: String(value) })
}
</script>

<style scoped>
.return-item-editor {
  border-top: var(--hairline) solid var(--color-border);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3) 0;
}

.return-item-editor__product,
.return-item-editor__limits {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  justify-content: space-between;
}

.return-item-editor__name {
  color: var(--color-text);
  font-weight: 600;
}

.return-item-editor__color,
.return-item-editor__limits {
  color: var(--color-text-secondary);
}
</style>
