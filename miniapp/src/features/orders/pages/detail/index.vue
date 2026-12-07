<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="order" class="orders__detail">
        <view class="orders__detail-title">
          <text class="orders__no">{{ order.order_no }}</text>
          <StatusTag domain="sales-order" :value="order.status" />
        </view>
        <view v-if="order.customer_name" class="orders__detail-row">
          <text>{{ t('orders.customer') }}</text>
          <text>{{ order.customer_name }}</text>
        </view>
        <view v-if="order.total_amount" class="orders__detail-row">
          <text>{{ t('orders.amount') }}</text>
          <MoneyText :value="order.total_amount" currency />
        </view>
        <view class="orders__items">
          <view v-for="item in order.items" :key="item.id" class="orders__item">
            <view>
              <text v-if="item.product_name || item.product_code">{{
                item.product_name ?? item.product_code
              }}</text>
              <text v-if="item.color_no"> {{ item.color_no }}</text>
            </view>
            <view>
              <text>{{ item.quantity }} × {{ item.unit_price }}</text>
              <MoneyText v-if="item.total_amount" :value="item.total_amount" currency />
            </view>
          </view>
        </view>
        <OrderActionEditor
          v-if="action"
          :order="order"
          :action="action"
          @saved="onActionSaved"
          @cancel="action = null"
        />
      </view>
    </StateView>

    <template #footer>
      <view v-if="order" class="orders__actions">
        <PermissionButton
          v-if="order.status === 'draft'"
          permission="orders:submit"
          :can="session.can"
          :loading="submitting"
          @click="submitOrder"
        >
          {{ t('orders.submit') }}
        </PermissionButton>
        <PermissionButton
          v-if="order.status === 'pending'"
          permission="orders:approve"
          :can="session.can"
          :loading="submitting"
          @click="action = 'approve'"
        >
          {{ t('orders.approve') }}
        </PermissionButton>
        <PermissionButton
          v-if="order.status === 'pending'"
          permission="orders:reject"
          :can="session.can"
          :loading="submitting"
          @click="action = 'reject'"
        >
          {{ t('orders.reject') }}
        </PermissionButton>
        <PermissionButton
          v-if="order.status === 'approved' || order.status === 'partial_shipped'"
          permission="orders:ship"
          :can="session.can"
          :loading="submitting"
          @click="action = 'ship'"
        >
          {{ t('orders.ship') }}
        </PermissionButton>
        <PermissionButton
          v-if="order.status === 'shipped' || order.status === 'partial_shipped'"
          permission="orders:complete"
          :can="session.can"
          :loading="submitting"
          @click="completeOrder"
        >
          {{ t('orders.complete') }}
        </PermissionButton>
        <WButton
          v-if="
            order.status === 'approved' ||
            order.status === 'partial_shipped' ||
            order.status === 'shipped'
          "
          data-test="order-deliveries"
          @click="openDeliveries"
        >
          {{ t('deliveries.title') }}
        </WButton>
        <PermissionButton
          v-if="canCreateReturn"
          permission="sales-returns:create"
          :can="session.can"
          data-test="order-return"
          @click="createReturn"
        >
          {{ t('salesReturns.create') }}
        </PermissionButton>
        <PermissionButton
          v-if="order.balance_amount && compareDecimals(order.balance_amount, '0') > 0"
          permission="payments:create"
          :can="session.can"
          @click="collectPayment"
        >
          {{ t('payments.title') }}
        </PermissionButton>
        <PrintTaskSubmitButton
          doc-type="sales_order"
          :doc-id="order.id"
          :target-name="order.order_no"
          permission="print-tasks:create"
          :can="session.can"
        />
        <PermissionButton
          permission="orders:print"
          :can="session.can"
          :loading="printing"
          data-test="order-print"
          @click="printOrder"
        >
          {{ t('orders.print') }}
        </PermissionButton>
        <PermissionButton
          v-if="order.status === 'draft'"
          permission="orders:cancel"
          :can="session.can"
          @click="cancelOrder"
        >
          {{ t('orders.cancel') }}
        </PermissionButton>
      </view>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import OrderActionEditor from '../../components/OrderActionEditor.vue'
import { orderService } from '../../services/orders'
import { compareDecimals } from '../../../../shared/trade'
import { ORDER_PRINT_PATH } from '../../../../shared/api/contracts'
import { downloadDocument, previewDocument, PrintTaskSubmitButton } from '../../../printing'
import type { SalesOrder } from '../../types'

const session = useSessionStore()
const order = ref<SalesOrder | null>(null)
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const submitting = ref(false)
const printing = ref(false)
const action = ref<'approve' | 'reject' | 'ship' | null>(null)
const orderId = ref(0)
const canCreateReturn = computed(
  () =>
    order.value?.status === 'shipped' ||
    order.value?.status === 'partial_shipped' ||
    order.value?.status === 'completed',
)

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
  } catch (error) {
    order.value = null
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('orders.loadFailed')
    logger.error('orders.detail_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

async function submitOrder() {
  submitting.value = true
  try {
    order.value = await orderService.submit(orderId.value)
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('orders.submitFailed')
    logger.error('orders.submit_action_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}

async function printOrder() {
  if (!order.value || printing.value) return
  printing.value = true
  try {
    const document = await downloadDocument(
      ORDER_PRINT_PATH,
      { id: order.value.id },
      order.value.order_no,
    )
    await previewDocument(document)
    logger.info('orders.print_previewed', { orderId: order.value.id, file: document.fileName })
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('orders.printFailed')
    logger.error('orders.print_failed', { code: isAppError(error) ? error.code : 'UNKNOWN_ERROR' })
  } finally {
    printing.value = false
  }
}

function onActionSaved() {
  action.value = null
  void load()
}

async function completeOrder() {
  submitting.value = true
  try {
    order.value = await orderService.complete(orderId.value)
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('orders.actionFailed')
    logger.error('orders.complete_action_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}

function createReturn() {
  if (!order.value || !canCreateReturn.value) return
  uni.navigateTo({
    url: `/features/sales-returns/pages/create/index?order_id=${order.value.id}`,
  })
}

function openDeliveries() {
  if (!order.value) return
  uni.navigateTo({ url: `/features/orders/pages/deliveries/index?id=${order.value.id}` })
}

function collectPayment() {
  if (!order.value?.balance_amount) return
  uni.navigateTo({
    url: `/features/payments/pages/collect/index?customer_id=${order.value.customer_id}&outstanding=${encodeURIComponent(order.value.balance_amount)}`,
  })
}

async function cancelOrder() {
  try {
    order.value = await orderService.cancel(orderId.value)
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('orders.submitFailed')
    logger.error('orders.cancel_action_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}
</script>

<style scoped>
.orders__detail {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.orders__detail-title,
.orders__detail-row,
.orders__item {
  display: flex;
  gap: var(--space-3);
  justify-content: space-between;
}

.orders__detail-title,
.orders__item {
  align-items: center;
}

.orders__detail-row,
.orders__item {
  border-top: var(--hairline) solid var(--color-border);
  color: var(--color-text-secondary);
  padding: var(--space-3) 0;
}

.orders__no {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.orders__items {
  margin-top: var(--space-3);
}

.orders__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
