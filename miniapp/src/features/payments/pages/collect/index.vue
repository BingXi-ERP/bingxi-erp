<template>
  <FormPageTemplate>
    <view class="payments__form">
      <CustomerPicker
        v-model="form.customerId.value"
        :customer="selectedCustomer"
        :label="t('payments.customer')"
        :disabled="loadingOutstanding"
        @change="selectCustomer"
      />
      <view v-if="selectedCustomer" class="payments__outstanding">
        <text>{{ t('payments.outstanding') }}</text>
        <MoneyText v-if="form.outstanding.value" :value="form.outstanding.value" currency />
        <text v-else-if="loadingOutstanding">{{ t('payments.loadingOutstanding') }}</text>
      </view>
      <WInput v-model="form.amount.value" :label="t('payments.amount')" type="digit" />
      <WSelect v-model="form.method.value" :label="t('payments.method')" :options="methodOptions" />
      <WInput v-model="form.paymentDate.value" :label="t('payments.date')" />
      <WInput v-model="form.remark.value" :label="t('payments.remark')" />
      <view v-if="form.error.value" class="payments__error">{{ form.error.value }}</view>
    </view>

    <template #footer>
      <WButton block :loading="form.submitting.value" :disabled="!canSubmit" @click="submit">
        {{ t('payments.save') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import type { Customer } from '../../../customers'
import { customerService } from '../../../customers'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../../shared/ui/wot/WSelect.vue'
import { usePaymentForm } from '../../composables/usePaymentForm'
import { paymentService } from '../../services/payments'

const form = usePaymentForm()
const selectedCustomer = ref<Customer | null>(null)
const loadingOutstanding = ref(false)
let customerRequest = 0
const canSubmit = computed(
  () =>
    form.customerId.value > 0 && form.outstanding.value.trim() !== '' && !loadingOutstanding.value,
)
const methodOptions = [
  { value: 'wechat', label: t('payments.methodWechat') },
  { value: 'alipay', label: t('payments.methodAlipay') },
  { value: 'cash', label: t('payments.methodCash') },
  { value: 'card', label: t('payments.methodCard') },
  { value: 'bank_transfer', label: t('payments.methodBankTransfer') },
]

onLoad((query) => {
  const customerId = Number(query?.customer_id)
  if (Number.isInteger(customerId) && customerId > 0) void loadCustomer(customerId)
})

async function loadCustomer(customerId: number) {
  try {
    const customer = await customerService.detail(customerId)
    await selectCustomer(customer)
  } catch (error) {
    form.error.value = isAppError(error) ? error.message : t('payments.loadFailed')
    logger.error('payments.customer_load_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

async function selectCustomer(customer: Customer) {
  const request = ++customerRequest
  selectedCustomer.value = customer
  form.setCustomer(customer.id, '')
  form.error.value = ''
  loadingOutstanding.value = true
  try {
    const outstanding = await paymentService.customerOutstanding(customer.id)
    if (request !== customerRequest) return
    form.setCustomer(customer.id, outstanding)
  } catch (error) {
    if (request !== customerRequest) return
    form.error.value = isAppError(error) ? error.message : t('payments.outstandingFailed')
    logger.error('payments.outstanding_load_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    if (request === customerRequest) loadingOutstanding.value = false
  }
}

async function submit() {
  const payment = await form.submit()
  if (payment) uni.navigateBack()
}
</script>

<style scoped>
.payments__form {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}

.payments__outstanding {
  align-items: center;
  color: var(--color-text-secondary);
  display: flex;
  justify-content: space-between;
}

.payments__error {
  color: var(--color-danger);
  margin-top: var(--space-3);
}
</style>
