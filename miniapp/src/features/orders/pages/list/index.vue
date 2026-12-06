<template>
  <ListPageTemplate>
    <template #filter>
      <view class="orders__filter">
        <WInput v-model="filters.order_no" :placeholder="t('orders.search')" clearable />
        <WInput
          v-model="filters.customer_name"
          :placeholder="t('orders.customerSearch')"
          clearable
        />
        <WSelect
          v-model="statusValue"
          data-test="order-filter-status"
          :label="t('orders.statusAll')"
          :options="statusOptions"
          clearable
        />
        <view class="orders__filter-row">
          <view class="orders__date">
            <text class="orders__date-label">{{ t('orders.startDate') }}</text>
            <picker mode="date" :value="filters.start_date ?? ''" @change="onStartDate">
              <text data-test="order-filter-start" class="orders__date-value">
                {{ filters.start_date ?? '-' }}
              </text>
            </picker>
          </view>
          <view class="orders__date">
            <text class="orders__date-label">{{ t('orders.endDate') }}</text>
            <picker mode="date" :value="filters.end_date ?? ''" @change="onEndDate">
              <text data-test="order-filter-end" class="orders__date-value">
                {{ filters.end_date ?? '-' }}
              </text>
            </picker>
          </view>
        </view>
        <view class="orders__filter-actions">
          <WButton size="small" @click="load">{{ t('catalog.search') }}</WButton>
          <WButton
            v-if="hasFilter"
            size="small"
            data-test="order-filter-clear"
            @click="clearFilters"
          >
            {{ t('orders.clearFilter') }}
          </WButton>
        </view>
      </view>
    </template>

    <StateView :status="status" :message="message" :retry="load">
      <view class="orders__list">
        <view
          v-for="order in items"
          :key="order.id"
          class="orders__card"
          data-test="order-card"
          @click="openOrder(order.id)"
        >
          <view class="orders__card-main">
            <text class="orders__no">{{ order.order_no }}</text>
            <StatusTag domain="sales-order" :value="order.status" />
          </view>
          <view class="orders__meta">
            <text v-if="order.customer_name">{{ order.customer_name }}</text>
            <MoneyText v-if="order.total_amount" :value="order.total_amount" currency />
          </view>
        </view>
      </view>
      <WButton v-if="hasMore" block :loading="loading" @click="loadMore">
        {{ t('stateView.loading') }}
      </WButton>
    </StateView>

    <template #footer>
      <view class="orders__footer">
        <PermissionButton permission="orders:create" :can="session.can" block @click="createOrder">
          {{ t('orders.create') }}
        </PermissionButton>
        <AppTabBar />
      </view>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad, onReachBottom } from '@dcloudio/uni-app'
import { computed, ref, watch } from 'vue'
import { useSessionStore } from '../../../auth'
import { t } from '../../../../shared/i18n'
import { SALES_ORDER_STATUSES } from '../../../../shared/trade'
import AppTabBar from '../../../../shared/ui/AppTabBar.vue'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../../shared/ui/wot/WSelect.vue'
import type { WSelectOption } from '../../../../shared/ui/wot/types'
import { useOrders } from '../../composables/useOrders'
import type { OrderListQuery } from '../../services/orders'

const session = useSessionStore()
const selectReturnMode = ref(false)
const { items, status, message, filters, loading, hasMore, load, loadMore } = useOrders()

const statusLabelKeys = {
  draft: 'statusTag.salesOrderDraft',
  pending: 'statusTag.salesOrderPending',
  approved: 'statusTag.salesOrderApproved',
  partial_shipped: 'statusTag.salesOrderPartialShipped',
  shipped: 'statusTag.salesOrderShipped',
  completed: 'statusTag.salesOrderCompleted',
  cancelled: 'statusTag.salesOrderCancelled',
  rejected: 'statusTag.salesOrderRejected',
} as const

const statusValue = ref<string>('')

const statusOptions: WSelectOption[] = SALES_ORDER_STATUSES.map((value) => ({
  value,
  label: t(statusLabelKeys[value]),
}))

const hasFilter = computed(
  () =>
    (filters.order_no ?? '').length > 0 ||
    (filters.customer_name ?? '').length > 0 ||
    statusValue.value !== '' ||
    (filters.start_date ?? '') !== '' ||
    (filters.end_date ?? '') !== '',
)

function onStartDate(event: { detail: string }) {
  filters.start_date = event.detail
}

function onEndDate(event: { detail: string }) {
  filters.end_date = event.detail
}

watch(statusValue, (value) => {
  filters.status = value === '' ? undefined : (value as OrderListQuery['status'])
  void load()
})

function clearFilters() {
  filters.order_no = ''
  filters.customer_name = ''
  filters.status = undefined
  filters.start_date = undefined
  filters.end_date = undefined
  statusValue.value = ''
  void load()
}

onLoad((query) => {
  selectReturnMode.value = query?.mode === 'select-return'
  void load()
})
onReachBottom(() => void loadMore())

function openOrder(id: number) {
  const url = selectReturnMode.value
    ? `/features/sales-returns/pages/create/index?order_id=${id}`
    : `/features/orders/pages/detail/index?id=${id}`
  uni.navigateTo({ url })
}

function createOrder() {
  uni.navigateTo({ url: '/features/orders/pages/create/index' })
}
</script>

<style scoped>
.orders__filter {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.orders__filter-row {
  display: flex;
  gap: var(--space-3);
}

.orders__filter-actions {
  display: flex;
  gap: var(--space-2);
}

.orders__date {
  align-items: center;
  display: flex;
  gap: var(--space-2);
}

.orders__date-label {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.orders__date-value {
  color: var(--color-text);
  font-size: var(--font-sm);
}

.orders__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.orders__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  padding: var(--space-4);
}

.orders__card-main,
.orders__meta {
  display: flex;
  gap: var(--space-2);
  justify-content: space-between;
}

.orders__card-main,
.orders__meta {
  align-items: center;
}

.orders__meta {
  color: var(--color-text-secondary);
  margin-top: var(--space-2);
}

.orders__no {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.orders__footer {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
</style>
