<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="payment" class="payments__detail">
        <view class="payments__detail-title">
          <text class="payments__no">{{ payment.payment_no }}</text>
          <StatusTag domain="payment" :value="payment.status" />
        </view>
        <view class="payments__detail-row">
          <text>{{ t('payments.customer') }}</text>
          <text>{{ payment.customer_name ?? payment.customer_id }}</text>
        </view>
        <view class="payments__detail-row">
          <text>{{ t('payments.amount') }}</text>
          <MoneyText :value="payment.amount" currency />
        </view>
        <view class="payments__detail-row">
          <text>{{ t('payments.method') }}</text>
          <text>{{ payment.payment_method ?? payment.collection_method }}</text>
        </view>
        <view class="payments__detail-row">
          <text>{{ t('payments.date') }}</text>
          <text>{{ payment.payment_date }}</text>
        </view>
        <view v-if="payment.bank_account" class="payments__detail-row">
          <text>{{ t('payments.bankAccount') }}</text>
          <text>{{ payment.bank_account }}</text>
        </view>
        <view v-if="payment.remark" class="payments__detail-row">
          <text>{{ t('payments.remark') }}</text>
          <text>{{ payment.remark }}</text>
        </view>
      </view>
    </StateView>

    <template #footer>
      <view v-if="payment" class="payments__actions">
        <PermissionButton
          v-if="payment.status === 'pending'"
          permission="payments:confirm"
          :can="session.can"
          :loading="submitting"
          data-test="payment-confirm"
          @click="confirmPayment"
        >
          {{ t('payments.confirm') }}
        </PermissionButton>
        <PermissionButton
          v-if="payment.status === 'pending'"
          permission="payments:cancel"
          :can="session.can"
          :loading="submitting"
          data-test="payment-cancel"
          @click="cancelPayment"
        >
          {{ t('payments.cancel') }}
        </PermissionButton>
      </view>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import { paymentService, type ArPayment } from '../../services/payments'

const session = useSessionStore()
const payment = ref<ArPayment | null>(null)
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const submitting = ref(false)
const paymentId = ref(0)

onLoad((query) => {
  paymentId.value = Number(query?.id)
  void load()
})

async function load() {
  status.value = 'loading'
  message.value = ''
  try {
    payment.value = await paymentService.detail(paymentId.value)
    status.value = 'success'
  } catch (error) {
    payment.value = null
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('payments.loadFailed')
    logger.error('payments.detail_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

function confirmPayment() {
  uni.showModal({
    content: t('payments.confirmConfirm'),
    success: async (result) => {
      if (!result.confirm) return
      await runAction('confirm')
    },
  })
}

function cancelPayment() {
  uni.showModal({
    content: t('payments.cancelConfirm'),
    success: async (result) => {
      if (!result.confirm) return
      await runAction('cancel')
    },
  })
}

async function runAction(action: 'confirm' | 'cancel') {
  if (submitting.value) return
  submitting.value = true
  try {
    payment.value =
      action === 'confirm'
        ? await paymentService.confirm(paymentId.value)
        : await paymentService.cancel(paymentId.value)
    logger.info('payments.action_saved', { action, paymentId: paymentId.value })
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('payments.actionFailed')
    logger.error('payments.action_failed', {
      action,
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.payments__detail {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.payments__detail-title,
.payments__detail-row {
  display: flex;
  gap: var(--space-3);
  justify-content: space-between;
}

.payments__detail-title,
.payments__detail-row {
  align-items: center;
}

.payments__detail-row {
  border-top: var(--hairline) solid var(--color-border);
  color: var(--color-text-secondary);
  padding: var(--space-3) 0;
}

.payments__no {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.payments__actions {
  display: flex;
  gap: var(--space-2);
}
</style>
