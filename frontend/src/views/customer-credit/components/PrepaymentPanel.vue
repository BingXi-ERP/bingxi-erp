<template>
  <el-dialog
    :model-value="visible"
    :title="t('customerCredit.prepayment.title')"
    width="760px"
    @update:model-value="(v: boolean) => emit('update:visible', v)"
  >
    <el-form :model="form" label-width="96px" class="prepayment-form">
      <el-form-item :label="t('customerCredit.prepayment.customer')" required>
        <el-select
          v-model="form.customer_id"
          filterable
          style="width: 100%"
          :placeholder="t('customerCredit.prepayment.customer')"
        >
          <el-option v-for="c in customers" :key="c.id" :label="c.customer_name" :value="c.id" />
        </el-select>
      </el-form-item>
      <el-form-item :label="t('customerCredit.prepayment.method')" required>
        <el-select v-model="form.payment_method" style="width: 100%">
          <el-option :label="t('customerCredit.prepayment.cash')" value="cash" />
          <el-option :label="t('customerCredit.prepayment.bankTransfer')" value="bank_transfer" />
        </el-select>
      </el-form-item>
      <el-form-item :label="t('customerCredit.prepayment.amount')" required>
        <el-input v-model="form.amount" inputmode="decimal" />
      </el-form-item>
      <el-form-item :label="t('customerCredit.prepayment.reference')">
        <el-input v-model="form.bank_reference" />
      </el-form-item>
      <el-form-item>
        <el-button type="primary" :loading="submitting" @click="submit">
          {{ t('customerCredit.prepayment.submit') }}
        </el-button>
      </el-form-item>
    </el-form>

    <el-table v-loading="loading" :data="rows" border size="small">
      <el-table-column
        prop="customer_id"
        :label="t('customerCredit.prepayment.customer')"
        width="90"
      />
      <el-table-column prop="amount" :label="t('customerCredit.prepayment.amount')" width="120" />
      <el-table-column
        prop="payment_method"
        :label="t('customerCredit.prepayment.method')"
        width="120"
      >
        <template #default="{ row }">
          {{
            t(
              row.payment_method === 'cash'
                ? 'customerCredit.prepayment.cash'
                : 'customerCredit.prepayment.bankTransfer'
            )
          }}
        </template>
      </el-table-column>
      <el-table-column
        prop="bank_reference"
        :label="t('customerCredit.prepayment.reference')"
        min-width="140"
        show-overflow-tooltip
      />
      <el-table-column
        prop="received_at"
        :label="t('customerCredit.prepayment.receivedAt')"
        width="160"
      />
      <el-table-column prop="status" :label="t('customerCredit.prepayment.status')" width="90" />
      <el-table-column :label="t('customerCredit.prepayment.action')" width="100" fixed="right">
        <template #default="{ row }">
          <el-button
            v-if="row.status === 'active'"
            type="danger"
            link
            size="small"
            @click="voidRow(row.id)"
          >
            {{ t('customerCredit.prepayment.void') }}
          </el-button>
        </template>
      </el-table-column>
    </el-table>
    <template #footer>
      <el-button @click="emit('update:visible', false)">
        {{ t('customerCredit.prepayment.close') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { ref, reactive, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import type { Customer } from '@/api/customer';
import {
  getCustomerPrepayments,
  createCustomerPrepayment,
  voidCustomerPrepayment,
  type CustomerPrepayment,
} from '@/api/customer-prepayment';

const props = defineProps<{ visible: boolean; customers: Customer[] }>();
const emit = defineEmits<{ 'update:visible': [v: boolean] }>();
const { t } = useI18n({ useScope: 'global' });

const loading = ref(false);
const submitting = ref(false);
const rows = ref<CustomerPrepayment[]>([]);
const form = reactive({
  customer_id: undefined as number | undefined,
  payment_method: 'bank_transfer' as 'cash' | 'bank_transfer',
  amount: '',
  bank_reference: '',
});

const load = async () => {
  loading.value = true;
  try {
    const res = await getCustomerPrepayments();
    rows.value = res.data ?? [];
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) ElMessage.error(t('customerCredit.prepayment.loadFailed'));
  } finally {
    loading.value = false;
  }
};

watch(
  () => props.visible,
  visible => {
    if (visible) void load();
  }
);

const submit = async () => {
  if (form.customer_id == null || !form.amount.trim()) {
    ElMessage.warning(t('customerCredit.prepayment.fieldsRequired'));
    return;
  }
  const value = Number(form.amount);
  if (!Number.isFinite(value) || value <= 0) {
    ElMessage.warning(t('customerCredit.prepayment.invalidAmount'));
    return;
  }
  submitting.value = true;
  try {
    await createCustomerPrepayment({
      customer_id: form.customer_id,
      amount: value.toFixed(2),
      payment_method: form.payment_method,
      ...(form.bank_reference.trim() ? { bank_reference: form.bank_reference.trim() } : {}),
    });
    ElMessage.success(t('customerCredit.prepayment.created'));
    form.amount = '';
    form.bank_reference = '';
    await load();
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) ElMessage.error(t('customerCredit.prepayment.failed'));
  } finally {
    submitting.value = false;
  }
};

const voidRow = async (id: number) => {
  try {
    await voidCustomerPrepayment(id);
    ElMessage.success(t('customerCredit.prepayment.voided'));
    await load();
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    if (!isGlobalErrorShown(error)) ElMessage.error(t('customerCredit.prepayment.failed'));
  }
};
</script>

<style scoped>
.prepayment-form {
  margin-bottom: 16px;
}
</style>
