<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="salesReturn" class="sales-returns__detail" data-test="sales-return-detail">
        <view class="sales-returns__detail-title">
          <text class="sales-returns__no">{{ salesReturn.return_no }}</text>
          <StatusTag domain="sales-return" :value="salesReturn.status" />
        </view>
        <view class="sales-returns__detail-row">
          <text>{{ t('salesReturns.customer') }}</text>
          <text>{{ salesReturn.customer_name ?? salesReturn.customer_id }}</text>
        </view>
        <view v-if="salesReturn.sales_order_no" class="sales-returns__detail-row">
          <text>{{ t('salesReturns.sourceOrder') }}</text>
          <text>{{ salesReturn.sales_order_no }}</text>
        </view>
        <view class="sales-returns__detail-row">
          <text>{{ t('salesReturns.returnDate') }}</text>
          <text>{{ salesReturn.return_date }}</text>
        </view>
        <view class="sales-returns__detail-row">
          <text>{{ t('salesReturns.warehouse') }}</text>
          <text>{{ salesReturn.warehouse_id }}</text>
        </view>
        <view class="sales-returns__detail-row">
          <text>{{ t('salesReturns.reason') }}</text>
          <text>{{ salesReturn.reason }}</text>
        </view>
        <view class="sales-returns__detail-row">
          <text>{{ t('salesReturns.amount') }}</text>
          <MoneyText :value="salesReturn.total_amount" currency />
        </view>
        <view v-if="salesReturn.remarks" class="sales-returns__detail-row">
          <text>{{ t('salesReturns.notes') }}</text>
          <text>{{ salesReturn.remarks }}</text>
        </view>
        <view v-if="salesReturn.rejected_reason" class="sales-returns__detail-row">
          <text>{{ t('salesReturns.rejectedReason') }}</text>
          <text>{{ salesReturn.rejected_reason }}</text>
        </view>
        <view class="sales-returns__items">
          <view
            v-for="item in returnItems"
            :key="item.id"
            class="sales-returns__item"
            data-test="sales-return-item"
          >
            <view>
              <text>{{ item.product_name ?? item.product_code ?? item.product_id }}</text>
              <text v-if="item.color_no"> {{ item.color_no }}</text>
              <text v-if="item.dye_lot_no"> {{ item.dye_lot_no }}</text>
              <text v-if="item.batch_no"> {{ item.batch_no }}</text>
            </view>
            <view>
              <text>{{ item.quantity }} × {{ item.unit_price }}</text>
              <MoneyText :value="item.total_amount" currency />
            </view>
          </view>
        </view>
        <ReturnActionEditor
          v-if="action"
          :sales-return="salesReturn"
          :action="action"
          @saved="onActionSaved"
          @cancel="action = null"
        />
      </view>
    </StateView>

    <template #footer>
      <view v-if="salesReturn" class="sales-returns__actions">
        <PrintTaskSubmitButton
          doc-type="sales_return"
          :doc-id="salesReturn.id"
          :target-name="salesReturn.return_no"
          permission="print-tasks:create"
          :can="session.can"
        />
        <PermissionButton
          permission="sales-returns:print"
          :can="session.can"
          :loading="printing"
          data-test="sales-return-print"
          @click="printReturn"
        >
          {{ t('salesReturns.print') }}
        </PermissionButton>
        <PermissionButton
          v-if="salesReturn.status === 'DRAFT'"
          permission="sales-returns:submit"
          :can="session.can"
          data-test="sales-return-submit"
          @click="action = 'submit'"
        >
          {{ t('salesReturns.submit') }}
        </PermissionButton>
        <PermissionButton
          v-if="salesReturn.status === 'SUBMITTED'"
          permission="sales-returns:approve"
          :can="session.can"
          data-test="sales-return-approve"
          @click="action = 'approve'"
        >
          {{ t('salesReturns.approve') }}
        </PermissionButton>
        <PermissionButton
          v-if="salesReturn.status === 'SUBMITTED'"
          permission="sales-returns:reject"
          :can="session.can"
          data-test="sales-return-reject"
          @click="action = 'reject'"
        >
          {{ t('salesReturns.reject') }}
        </PermissionButton>
        <PermissionButton
          v-if="salesReturn.status === 'APPROVED'"
          permission="sales-returns:create"
          :can="session.can"
          data-test="sales-return-execute"
          @click="action = 'execute'"
        >
          {{ t('salesReturns.execute') }}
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
import { SALES_RETURN_PRINT_PATH } from '../../../../shared/api/contracts'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import { downloadDocument, previewDocument, PrintTaskSubmitButton } from '../../../printing'
import ReturnActionEditor from '../../components/ReturnActionEditor.vue'
import { salesReturnService } from '../../services/salesReturns'
import type { SalesReturn, SalesReturnItem } from '../../types'

const session = useSessionStore()
const salesReturn = ref<SalesReturn | null>(null)
const returnItems = ref<SalesReturnItem[]>([])
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const printing = ref(false)
const action = ref<'submit' | 'approve' | 'reject' | 'execute' | null>(null)
const returnId = ref(0)

onLoad((query) => {
  returnId.value = Number(query?.id)
  void load()
})

async function load() {
  status.value = 'loading'
  message.value = ''
  try {
    const [detail, items] = await Promise.all([
      salesReturnService.detail(returnId.value),
      salesReturnService.items(returnId.value),
    ])
    salesReturn.value = detail
    returnItems.value = items
    status.value = 'success'
  } catch (error) {
    salesReturn.value = null
    returnItems.value = []
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('salesReturns.loadFailed')
    logger.error('sales_returns.detail_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

async function printReturn() {
  if (!salesReturn.value || printing.value) return
  printing.value = true
  try {
    const document = await downloadDocument(
      SALES_RETURN_PRINT_PATH,
      { id: salesReturn.value.id },
      salesReturn.value.return_no,
    )
    await previewDocument(document)
    logger.info('sales_returns.print_previewed', {
      returnId: salesReturn.value.id,
      file: document.fileName,
    })
  } catch (error) {
    message.value = isAppError(error) ? error.message : t('salesReturns.printFailed')
    logger.error('sales_returns.print_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    printing.value = false
  }
}

function onActionSaved() {
  action.value = null
  void load()
}
</script>

<style scoped>
.sales-returns__detail {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.sales-returns__detail-title,
.sales-returns__detail-row,
.sales-returns__item {
  display: flex;
  gap: var(--space-3);
  justify-content: space-between;
}

.sales-returns__detail-title,
.sales-returns__item {
  align-items: center;
}

.sales-returns__detail-row,
.sales-returns__item {
  border-top: var(--hairline) solid var(--color-border);
  color: var(--color-text-secondary);
  padding: var(--space-3) 0;
}

.sales-returns__items {
  margin-top: var(--space-3);
}

.sales-returns__no {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.sales-returns__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
