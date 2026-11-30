<template>
  <view class="order-action-editor" data-test="order-action-editor">
    <text class="order-action-editor__title">{{ title }}</text>
    <template v-if="action === 'ship'">
      <WSelect
        v-model="warehouseCode"
        :label="t('orders.warehouse')"
        :options="warehouseOptions"
        :loading="loadingWarehouses"
        required
      />
      <view v-for="item in shipmentItems" :key="item.product_id" class="order-action-editor__item">
        <text>{{ item.product_name ?? item.product_code ?? item.product_id }}</text>
        <text>{{ t('orders.remainingQuantity') }} {{ remainingOrderQuantity(item) }}</text>
        <WInput v-model="item.quantity" :label="t('orders.shipQuantity')" type="digit" />
        <WInput v-model="item.batch_no" :label="t('orders.batchNo')" />
        <WInput v-model="item.color_no" :label="t('orders.colorNo')" />
        <WInput v-model="item.dye_lot_no" :label="t('orders.dyeLotNo')" />
        <WInput v-model="item.piece_no" :label="t('orders.pieceNo')" />
      </view>
      <WTextarea v-model="remarks" :label="t('orders.notes')" :maxlength="500" />
    </template>
    <WTextarea
      v-else
      v-model="reason"
      :label="t(action === 'reject' ? 'orders.rejectReason' : 'orders.approvalReason')"
      :required="action === 'reject'"
    />
    <text v-if="error" class="order-action-editor__error" data-test="order-action-error">
      {{ error }}
    </text>
    <view class="order-action-editor__actions">
      <WButton size="small" @click="emit('cancel')">{{ t('catalog.cancel') }}</WButton>
      <WButton
        size="small"
        type="primary"
        :loading="submitting"
        data-test="order-action-submit"
        @click="submit"
      >
        {{ title }}
      </WButton>
    </view>
  </view>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import WButton from '../../../shared/ui/wot/WButton.vue'
import WInput from '../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../shared/ui/wot/WSelect.vue'
import WTextarea from '../../../shared/ui/wot/WTextarea.vue'
import { warehouseService, type Warehouse } from '../../catalog'
import { buildShipmentItems, remainingOrderQuantity } from '../order-actions'
import { orderService } from '../services/orders'
import type { SalesOrder } from '../types'

const props = defineProps<{
  order: SalesOrder
  action: 'approve' | 'reject' | 'ship'
}>()
const emit = defineEmits<{ saved: []; cancel: [] }>()

const reason = ref('')
const remarks = ref('')
const warehouseCode = ref('')
const warehouses = ref<Warehouse[]>([])
const loadingWarehouses = ref(false)
const submitting = ref(false)
const error = ref('')
const shipmentItems = reactive(
  props.order.items.map((item) => ({
    product_id: item.product_id,
    product_name: item.product_name,
    product_code: item.product_code,
    ordered_quantity: item.quantity,
    shipped_quantity: item.shipped_quantity,
    quantity: remainingOrderQuantity(item),
    batch_no: '',
    color_no: item.color_no,
    dye_lot_no: '',
    piece_no: '',
  })),
)
const title = computed(() => {
  if (props.action === 'ship') return t('orders.ship')
  return props.action === 'reject' ? t('orders.reject') : t('orders.approve')
})
const warehouseOptions = computed(() =>
  warehouses.value.map((warehouse) => ({
    value: warehouse.warehouse_code,
    label: `${warehouse.warehouse_name} (${warehouse.warehouse_code})`,
  })),
)

onMounted(async () => {
  if (props.action !== 'ship') return
  loadingWarehouses.value = true
  try {
    warehouses.value = await warehouseService.select()
    const firstWarehouse = warehouses.value[0]
    if (warehouses.value.length === 1 && firstWarehouse) {
      warehouseCode.value = firstWarehouse.warehouse_code
    }
  } catch (loadError) {
    error.value = isAppError(loadError) ? loadError.message : t('orders.actionFailed')
    logger.error('orders.warehouse_load_failed', {
      code: isAppError(loadError) ? loadError.code : 'UNKNOWN_ERROR',
    })
  } finally {
    loadingWarehouses.value = false
  }
})

async function submit() {
  if (submitting.value) return
  error.value = ''
  if (props.action !== 'ship' && props.action === 'reject' && !reason.value.trim()) {
    error.value = t('orders.rejectReasonRequired')
    return
  }
  submitting.value = true
  try {
    if (props.action === 'ship') {
      if (!warehouseCode.value) throw new Error('WAREHOUSE_REQUIRED')
      const items = buildShipmentItems(shipmentItems)
      await orderService.ship(props.order.id, {
        warehouse_code: warehouseCode.value,
        items,
        remarks: remarks.value.trim() || undefined,
      })
    } else if (props.action === 'reject') {
      await orderService.reject(props.order.id, reason.value)
    } else {
      await orderService.approve(props.order.id, reason.value)
    }
    logger.info('orders.action_saved', { action: props.action, orderId: props.order.id })
    emit('saved')
  } catch (submitError) {
    const code = isAppError(submitError) ? submitError.code : 'UNKNOWN_ERROR'
    if (submitError instanceof Error && submitError.message === 'WAREHOUSE_REQUIRED') {
      error.value = t('orders.warehouseRequired')
    } else if (
      submitError instanceof Error &&
      ['SHIP_QUANTITY_EXCEEDED', 'SHIP_QUANTITY_REQUIRED'].includes(submitError.message)
    ) {
      error.value = t('orders.shipQuantityInvalid')
    } else {
      error.value = isAppError(submitError) ? submitError.message : t('orders.actionFailed')
    }
    logger.error('orders.action_failed', { action: props.action, code })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.order-action-editor,
.order-action-editor__item {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
}

.order-action-editor__title {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.order-action-editor__error {
  color: var(--color-danger);
}

.order-action-editor__actions {
  display: flex;
  gap: var(--space-2);
  justify-content: flex-end;
}
</style>
