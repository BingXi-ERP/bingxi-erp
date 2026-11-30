<template>
  <FormPageTemplate>
    <StateView :status="status" :message="message" :retry="retryLoad">
      <view v-if="sourceOrder" class="sales-returns__form">
        <view class="sales-returns__source">
          <text class="sales-returns__label">{{ t('salesReturns.sourceOrder') }}</text>
          <text>{{ sourceOrder.order_no }}</text>
        </view>
        <view class="sales-returns__source">
          <text class="sales-returns__label">{{ t('salesReturns.customer') }}</text>
          <text>{{ sourceOrder.customer_name }}</text>
        </view>
        <CustomerPicker
          :model-value="sourceOrder.customer_id"
          :label="t('salesReturns.customer')"
          disabled
        />
        <WInput
          v-model="returnDate"
          :label="t('salesReturns.returnDate')"
          data-test="return-date"
        />
        <WSelect
          v-model="warehouseId"
          :label="t('salesReturns.warehouse')"
          :options="warehouseOptions"
          :loading="loadingWarehouses"
          :placeholder="t('salesReturns.warehouseRequired')"
          required
          data-test="return-warehouse"
        />
        <WInput
          v-model="reasonType"
          :label="t('salesReturns.reasonType')"
          required
          data-test="return-reason-type"
        />
        <WInput
          v-model="reasonDetail"
          :label="t('salesReturns.reasonDetail')"
          data-test="return-reason-detail"
        />
        <WInput v-model="notes" :label="t('salesReturns.notes')" data-test="return-notes" />

        <view class="sales-returns__items">
          <ReturnItemEditor
            v-for="entry in editorItems"
            :key="entry.index"
            :item="entry.item"
            :order-item="entry.orderItem"
            @update="updateItem(entry.index, $event)"
            @remove="removeItem(entry.index)"
          />
        </view>
        <text v-if="draft.submitError.value" class="sales-returns__error">
          {{ draft.submitError.value }}
        </text>
      </view>
    </StateView>

    <template #footer>
      <WButton
        block
        :loading="draft.submitting.value"
        :disabled="!canSubmit"
        data-test="sales-return-submit"
        @click="submit"
      >
        {{ t('salesReturns.submit') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { computed, ref, watch } from 'vue'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import { compareDecimals } from '../../../../shared/trade'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../../shared/ui/wot/WSelect.vue'
import { warehouseService, type Warehouse } from '../../../catalog'
import { CustomerPicker } from '../../../customers'
import { orderService, type SalesOrder, type SalesOrderItem } from '../../../orders'
import ReturnItemEditor, { type ReturnItemEditorItem } from '../../components/ReturnItemEditor.vue'
import { useReturnDraft } from '../../composables/useReturnDraft'
import type { CreateSalesReturnHeader } from '../../types'

const draft = useReturnDraft()
const sourceOrder = ref<SalesOrder | null>(null)
const sourceItems = ref<SalesOrderItem[]>([])
const warehouses = ref<Warehouse[]>([])
const orderId = ref<number | null>(null)
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const loadingWarehouses = ref(false)
const returnDate = ref(today())
const warehouseId = ref<number | ''>('')
const reasonType = ref('')
const reasonDetail = ref('')
const notes = ref('')

const warehouseOptions = computed(() =>
  warehouses.value.map((warehouse) => ({
    value: warehouse.id,
    label: `${warehouse.warehouse_name} (${warehouse.warehouse_code})`,
  })),
)
const editorItems = computed(() =>
  draft.items.value.map((item, index) => {
    const orderItem = sourceItems.value[index]
    if (!orderItem) throw new Error('RETURN_SOURCE_ITEM_MISSING')
    return { item, orderItem, index }
  }),
)
const canSubmit = computed(
  () =>
    status.value === 'success' &&
    sourceOrder.value !== null &&
    typeof warehouseId.value === 'number' &&
    returnDate.value.trim().length > 0 &&
    reasonType.value.trim().length > 0 &&
    draft.canSubmit.value,
)

onLoad((query) => {
  const id = parseOrderId(query?.order_id)
  if (id === null) {
    status.value = 'error'
    message.value = t(
      query?.order_id === undefined
        ? 'salesReturns.sourceOrderRequired'
        : 'salesReturns.sourceOrderInvalid',
    )
    logger.error('sales_returns.source_order_required')
    return
  }
  orderId.value = id
  void load()
})

watch([warehouseId, reasonType, reasonDetail, notes, returnDate], syncHeader)

function today() {
  const now = new Date()
  const month = String(now.getMonth() + 1).padStart(2, '0')
  const day = String(now.getDate()).padStart(2, '0')
  return `${now.getFullYear()}-${month}-${day}`
}

function parseOrderId(value: unknown) {
  if (typeof value !== 'string' || !/^[1-9]\d*$/.test(value)) return null
  const id = Number(value)
  return Number.isSafeInteger(id) ? id : null
}

async function load() {
  if (orderId.value === null) return
  status.value = 'loading'
  message.value = ''
  loadingWarehouses.value = true
  try {
    const [order, warehouseList] = await Promise.all([
      orderService.detail(orderId.value),
      warehouseService.select(),
    ])
    const returnableItems = order.items.filter(
      (item) => compareDecimals(item.shipped_quantity, '0') > 0,
    )
    if (returnableItems.some((item) => item.tax_percent === undefined)) {
      throw new Error('SOURCE_ORDER_ITEM_TAX_REQUIRED')
    }
    sourceOrder.value = order
    sourceItems.value = returnableItems
    warehouses.value = warehouseList
    returnableItems.forEach((item, index) => {
      if (item.tax_percent === undefined) throw new Error('SOURCE_ORDER_ITEM_TAX_REQUIRED')
      draft.addItem({
        line_no: index + 1,
        product_id: item.product_id,
        quantity: '',
        unit_price: item.unit_price,
        tax_percent: item.tax_percent,
        reason: '',
        maxQuantity: item.shipped_quantity,
      })
    })
    status.value = returnableItems.length === 0 ? 'empty' : 'success'
    if (returnableItems.length === 0) message.value = t('salesReturns.noReturnableItems')
    syncHeader()
    logger.info('sales_returns.source_order_loaded', {
      orderId: order.id,
      itemCount: returnableItems.length,
      warehouseCount: warehouseList.length,
    })
  } catch (error) {
    sourceOrder.value = null
    sourceItems.value = []
    status.value = 'error'
    message.value =
      error instanceof Error && error.message === 'SOURCE_ORDER_ITEM_TAX_REQUIRED'
        ? t('salesReturns.sourceOrderLoadFailed')
        : isAppError(error)
          ? error.message
          : t('salesReturns.sourceOrderLoadFailed')
    logger.error('sales_returns.source_order_load_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    loadingWarehouses.value = false
  }
}

function retryLoad() {
  if (orderId.value !== null) void load()
}

function syncHeader() {
  if (!sourceOrder.value || typeof warehouseId.value !== 'number') return
  const header: CreateSalesReturnHeader = {
    order_id: sourceOrder.value.id,
    customer_id: sourceOrder.value.customer_id,
    return_date: returnDate.value,
    warehouse_id: warehouseId.value,
    reason_type: reasonType.value.trim(),
  }
  const detail = reasonDetail.value.trim()
  const remark = notes.value.trim()
  if (detail) header.reason_detail = detail
  if (remark) header.notes = remark
  draft.setHeader(header)
}

function updateItem(index: number, item: ReturnItemEditorItem) {
  draft.items.value[index] = item
}

function removeItem(index: number) {
  draft.removeItem(index)
  sourceItems.value.splice(index, 1)
}

async function submit() {
  if (!canSubmit.value) return
  syncHeader()
  const created = await draft.submit()
  if (!created) return
  logger.info('sales_returns.created_from_order', { orderId: orderId.value, returnId: created.id })
  uni.redirectTo({ url: `/features/sales-returns/pages/detail/index?id=${created.id}` })
}
</script>

<style scoped>
.sales-returns__form {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}

.sales-returns__source,
.sales-returns__items {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.sales-returns__source {
  margin-bottom: var(--space-2);
}

.sales-returns__label,
.sales-returns__error {
  color: var(--color-text-secondary);
}

.sales-returns__error {
  margin-top: var(--space-3);
}
</style>
