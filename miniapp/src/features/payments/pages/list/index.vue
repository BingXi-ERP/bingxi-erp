<template>
  <ListPageTemplate>
    <template #filter>
      <view class="payments__filter">
        <WInput v-model="filters.payment_no" :placeholder="t('payments.search')" />
        <WButton size="small" @click="load">{{ t('catalog.search') }}</WButton>
      </view>
    </template>

    <StateView :status="status" :message="message" :retry="load">
      <view class="payments__list">
        <view
          v-for="payment in items"
          :key="payment.id"
          class="payments__card"
          data-test="payment-card"
          @click="openPayment(payment.id)"
        >
          <view class="payments__card-main">
            <text class="payments__no">{{ payment.payment_no }}</text>
            <StatusTag domain="payment" :value="payment.status" />
          </view>
          <view class="payments__meta">
            <text v-if="payment.customer_name">{{ payment.customer_name }}</text>
            <MoneyText :value="payment.amount" currency />
          </view>
        </view>
      </view>
      <WButton v-if="hasMore" block :loading="loading" @click="loadMore">
        {{ t('stateView.loading') }}
      </WButton>
    </StateView>

    <template #footer>
      <PermissionButton
        permission="payments:create"
        :can="session.can"
        block
        @click="createPayment"
      >
        {{ t('payments.title') }}
      </PermissionButton>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad, onReachBottom } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import { paymentService, type ArPayment, type PaymentListQuery } from '../../services/payments'

const session = useSessionStore()
const items = ref<ArPayment[]>([])
const filters = ref<PaymentListQuery>({ page: 1, page_size: 20, payment_no: '' })
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const loading = ref(false)
const total = ref(0)
const hasMore = ref(false)

onLoad(() => void load())
onReachBottom(() => void loadMore())

async function load() {
  loading.value = true
  status.value = 'loading'
  message.value = ''
  filters.value.page = 1
  try {
    const result = await paymentService.list(filters.value)
    items.value = result.items
    total.value = result.total
    hasMore.value = items.value.length < total.value
    status.value = items.value.length === 0 ? 'empty' : 'success'
    logger.info('payments.list_loaded', { total: total.value })
  } catch (error) {
    items.value = []
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('payments.loadFailed')
    logger.error('payments.list_failed', { code: isAppError(error) ? error.code : 'UNKNOWN_ERROR' })
  } finally {
    loading.value = false
  }
}

async function loadMore() {
  if (loading.value || !hasMore.value) return
  loading.value = true
  try {
    const result = await paymentService.list({
      ...filters.value,
      page: (filters.value.page ?? 1) + 1,
    })
    items.value.push(...result.items)
    filters.value.page = result.page
    total.value = result.total
    hasMore.value = items.value.length < total.value
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('payments.loadFailed')
    logger.error('payments.list_more_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    loading.value = false
  }
}

function openPayment(id: number) {
  uni.navigateTo({ url: `/features/payments/pages/detail/index?id=${id}` })
}

function createPayment() {
  uni.navigateTo({ url: '/features/payments/pages/collect/index' })
}
</script>

<style scoped>
.payments__filter,
.payments__card-main,
.payments__meta {
  display: flex;
  gap: var(--space-2);
  justify-content: space-between;
}

.payments__card-main,
.payments__meta {
  align-items: center;
}

.payments__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.payments__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  padding: var(--space-4);
}

.payments__no {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.payments__meta {
  color: var(--color-text-secondary);
  margin-top: var(--space-2);
}
</style>
