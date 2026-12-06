<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="order" class="orders__success">
        <view class="orders__success-icon" data-test="order-success-icon">
          <text>✓</text>
        </view>
        <text class="orders__success-title">{{ t('orders.successTitle') }}</text>

        <view class="orders__success-rows">
          <view class="orders__success-row" data-test="order-success-no">
            <text class="orders__success-label">{{ t('orders.successOrderNo') }}</text>
            <text class="orders__success-value">{{ order.order_no }}</text>
          </view>
          <view
            v-if="order.total_amount !== undefined"
            class="orders__success-row"
            data-test="order-success-amount"
          >
            <text class="orders__success-label">{{ t('orders.successAmount') }}</text>
            <MoneyText :value="order.total_amount" currency />
          </view>
          <view v-if="order.customer_name" class="orders__success-row">
            <text class="orders__success-label">{{ t('orders.successCustomer') }}</text>
            <text class="orders__success-value">{{ order.customer_name }}</text>
          </view>
        </view>
      </view>
    </StateView>

    <template #footer>
      <view class="orders__success-actions">
        <WButton data-test="order-success-view" block @click="viewOrder">
          {{ t('orders.viewOrder') }}
        </WButton>
        <WButton data-test="order-success-again" block @click="createAnother">
          {{ t('orders.createAnother') }}
        </WButton>
      </view>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { orderService } from '../../services/orders'
import type { SalesOrder } from '../../types'

const order = ref<SalesOrder | null>(null)
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const orderId = ref(0)

onLoad((query) => {
  orderId.value = Number(query?.id)
  void load()
})

async function load() {
  status.value = 'loading'
  message.value = ''
  try {
    order.value = await orderService.detail(orderId.value)
    status.value = 'success'
    logger.info('orders.success_loaded', { orderId: orderId.value })
  } catch (error) {
    order.value = null
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('orders.loadFailed')
    logger.error('orders.success_load_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

function viewOrder() {
  uni.redirectTo({ url: `/features/orders/pages/detail/index?id=${orderId.value}` })
}

function createAnother() {
  uni.redirectTo({ url: '/features/orders/pages/create/index' })
}
</script>

<style scoped>
.orders__success {
  align-items: center;
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
}

.orders__success-icon {
  align-items: center;
  background: var(--color-success);
  border-radius: 50%;
  color: var(--color-surface);
  display: flex;
  font-size: var(--font-xl, 24px);
  height: 100rpx;
  justify-content: center;
  width: 100rpx;
}

.orders__success-title {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.orders__success-rows {
  width: 100%;
  display: flex;
  flex-direction: column;
}

.orders__success-row {
  align-items: center;
  border-top: var(--hairline) solid var(--color-border);
  display: flex;
  justify-content: space-between;
  padding: var(--space-3) 0;
}

.orders__success-row:last-child {
  border-bottom: var(--hairline) solid var(--color-border);
}

.orders__success-label {
  color: var(--color-text-secondary);
  font-size: var(--font-md);
}

.orders__success-value {
  color: var(--color-text);
  font-size: var(--font-md);
  font-weight: 600;
}

.orders__success-actions {
  display: flex;
  gap: var(--space-2);
  width: 100%;
}
</style>
