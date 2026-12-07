<template>
  <ListPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view class="deliveries__list">
        <view
          v-for="item in items"
          :key="item.id"
          class="deliveries__card"
          data-test="delivery-card"
        >
          <view class="deliveries__card-main">
            <text class="deliveries__no">{{ item.delivery_no }}</text>
            <StatusTag domain="sales-delivery" :value="item.status" />
          </view>
          <view class="deliveries__meta">
            <text>{{ t('deliveries.date') }}: {{ item.delivery_date }}</text>
            <text>{{ t('deliveries.quantity') }}: {{ item.total_quantity }}</text>
          </view>
          <view v-if="item.status === 'pending'" class="deliveries__actions">
            <WButton size="small" data-test="delivery-sign" :disabled="busy" @click="sign(item)">
              {{ t('deliveries.sign') }}
            </WButton>
            <WButton
              size="small"
              type="error"
              data-test="delivery-cancel"
              :disabled="busy"
              @click="cancel(item)"
            >
              {{ t('deliveries.cancel') }}
            </WButton>
          </view>
        </view>
      </view>
    </StateView>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad, onShow } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { useDeliveries } from '../../composables/useDeliveries'
import { deliveryService } from '../../deliveries/deliveries'
import type { Delivery } from '../../deliveries/types'

const orderId = ref(0)
const { items, status, message, busy, load, run } = useDeliveries(() => orderId.value)

onLoad((query) => {
  orderId.value = Number(query?.id)
  load()
})

onShow(() => {
  if (orderId.value > 0) void load()
})

function sign(item: Delivery) {
  void run(() => deliveryService.sign(orderId.value, item.id), 'deliveries.signSuccess')
}

function cancel(item: Delivery) {
  uni.showModal({
    title: t('deliveries.cancel'),
    editable: true,
    placeholderText: t('deliveries.cancelReason'),
    success: (res) => {
      if (!res.confirm) return
      const reason = (res.content ?? '').trim()
      if (reason.length === 0) {
        uni.showToast({ title: t('deliveries.cancelReasonRequired'), icon: 'none' })
        return
      }
      void run(
        () => deliveryService.cancel(orderId.value, item.id, reason),
        'deliveries.cancelSuccess',
      )
    },
  })
}
</script>

<style scoped>
.deliveries__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.deliveries__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
}

.deliveries__card-main {
  align-items: center;
  display: flex;
  justify-content: space-between;
}

.deliveries__no {
  color: var(--color-text);
  font-size: var(--font-md);
  font-weight: 600;
}

.deliveries__meta {
  color: var(--color-text-secondary);
  display: flex;
  flex-direction: column;
  font-size: var(--font-sm);
  gap: var(--space-1);
}

.deliveries__actions {
  display: flex;
  gap: var(--space-2);
  justify-content: flex-end;
}
</style>
