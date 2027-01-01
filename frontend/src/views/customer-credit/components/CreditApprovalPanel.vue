<template>
  <el-dialog
    :model-value="visible"
    :title="t('customerCredit.approval.title')"
    width="960px"
    @update:model-value="(v: boolean) => emit('update:visible', v)"
  >
    <el-form :model="form" label-width="110px" class="approval-form">
      <el-form-item :label="t('customerCredit.approval.customer')" required>
        <el-select
          v-model="form.customer_id"
          filterable
          style="width: 100%"
          :placeholder="t('customerCredit.approval.customer')"
        >
          <el-option v-for="c in customers" :key="c.id" :label="c.customer_name" :value="c.id" />
        </el-select>
      </el-form-item>
      <el-form-item :label="t('customerCredit.approval.requestedLimit')" required>
        <el-input v-model="form.requested_limit" inputmode="decimal" />
      </el-form-item>
      <el-form-item :label="t('customerCredit.approval.reason')">
        <el-input v-model="form.reason" type="textarea" :rows="2" />
      </el-form-item>
      <el-form-item>
        <el-button
          type="primary"
          :loading="submitting"
          v-permission="PERMISSIONS.CUSTOMER_CREDIT_CREATE"
          @click="submitRequest"
        >
          {{ t('customerCredit.approval.submitRequest') }}
        </el-button>
      </el-form-item>
    </el-form>

    <el-table v-loading="loading" :data="rows" border size="small">
      <el-table-column prop="id" :label="t('customerCredit.approval.id')" width="80" />
      <el-table-column :label="t('customerCredit.approval.customer')" min-width="140">
        <template #default="{ row }">{{ customerName(row.customer_id) }}</template>
      </el-table-column>
      <el-table-column
        prop="previous_limit"
        :label="t('customerCredit.approval.previousLimit')"
        width="120"
      />
      <el-table-column
        prop="requested_limit"
        :label="t('customerCredit.approval.requestedLimit')"
        width="120"
      />
      <el-table-column :label="t('customerCredit.approval.status')" width="100">
        <template #default="{ row }">{{ statusLabel(row.status) }}</template>
      </el-table-column>
      <el-table-column
        prop="approval_reason"
        :label="t('customerCredit.approval.approvalReason')"
        min-width="140"
        show-overflow-tooltip
      />
      <el-table-column
        prop="reject_reason"
        :label="t('customerCredit.approval.rejectReason')"
        min-width="140"
        show-overflow-tooltip
      />
      <el-table-column
        prop="effective_at"
        :label="t('customerCredit.approval.effectiveAt')"
        width="160"
        show-overflow-tooltip
      />
      <el-table-column
        prop="created_at"
        :label="t('customerCredit.approval.createdAt')"
        width="160"
        show-overflow-tooltip
      />
      <el-table-column :label="t('customerCredit.approval.action')" width="170" fixed="right">
        <template #default="{ row }">
          <template v-if="row.status === 'pending'">
            <el-button
              type="success"
              link
              size="small"
              v-permission="PERMISSIONS.CUSTOMER_CREDIT_APPROVE"
              @click="decide(row, true)"
            >
              {{ t('customerCredit.approval.approve') }}
            </el-button>
            <el-button
              type="danger"
              link
              size="small"
              v-permission="PERMISSIONS.CUSTOMER_CREDIT_APPROVE"
              @click="decide(row, false)"
            >
              {{ t('customerCredit.approval.reject') }}
            </el-button>
          </template>
          <span v-else>-</span>
        </template>
      </el-table-column>
    </el-table>

    <template #footer>
      <el-button @click="emit('update:visible', false)">
        {{ t('customerCredit.approval.close') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { reactive, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isGlobalErrorShown } from '@/api/request';
import {
  approveCreditApprovalRequest,
  createCreditApprovalRequest,
  rejectCreditApprovalRequest,
  getCreditApprovalRequests,
  type CreditApprovalRequest,
} from '@/api/customer-credit';
import { PERMISSIONS } from '@/constants/permissions';
import { isDialogDismissal } from '@/utils/monitor';
import { logger } from '@/utils/logger';

const props = defineProps<{
  visible: boolean;
  customers: Array<{ id: number; customer_name: string }>;
}>();
const emit = defineEmits<{ (e: 'update:visible', value: boolean): void }>();
const { t } = useI18n({ useScope: 'global' });

const rows = ref<CreditApprovalRequest[]>([]);
const loading = ref(false);
const submitting = ref(false);
const form = reactive({
  customer_id: undefined as number | undefined,
  requested_limit: '',
  reason: '',
});

const customerName = (id: number): string =>
  props.customers.find(c => c.id === id)?.customer_name ?? String(id);

const statusLabel = (status: CreditApprovalRequest['status']): string => {
  if (status === 'pending') return t('customerCredit.approval.statuses.pending');
  if (status === 'approved') return t('customerCredit.approval.statuses.approved');
  if (status === 'rejected') return t('customerCredit.approval.statuses.rejected');
  return status;
};

const load = async (): Promise<void> => {
  loading.value = true;
  try {
    const res = await getCreditApprovalRequests();
    rows.value = res.data;
    logger.info('客户信用审批历史加载成功', { count: res.data.length });
  } catch (error) {
    rows.value = [];
    logger.error('客户信用审批历史加载失败', error);
    if (!isGlobalErrorShown(error)) ElMessage.error(t('customerCredit.approval.loadFailed'));
  } finally {
    loading.value = false;
  }
};

watch(
  () => props.visible,
  value => {
    if (value) void load();
  }
);

const submitRequest = async (): Promise<void> => {
  const limit = Number(form.requested_limit);
  if (!form.customer_id || !form.requested_limit || !Number.isFinite(limit) || limit < 0) {
    ElMessage.warning(t('customerCredit.approval.fieldsRequired'));
    return;
  }
  submitting.value = true;
  try {
    await createCreditApprovalRequest({
      customer_id: form.customer_id,
      requested_limit: form.requested_limit,
      reason: form.reason || undefined,
    });
    logger.info('客户信用额度审批申请已提交', {
      customer_id: form.customer_id,
      requested_limit: form.requested_limit,
    });
    ElMessage.success(t('customerCredit.approval.requestSubmitted'));
    form.requested_limit = '';
    form.reason = '';
    await load();
  } catch (error) {
    logger.error('客户信用额度审批申请提交失败', error);
    if (!isGlobalErrorShown(error)) ElMessage.error(t('customerCredit.approval.submitFailed'));
  } finally {
    submitting.value = false;
  }
};

const decide = async (row: CreditApprovalRequest, approve: boolean): Promise<void> => {
  let reason = '';
  try {
    const result = await ElMessageBox.prompt(
      t(approve ? 'customerCredit.approval.approvePrompt' : 'customerCredit.approval.rejectPrompt'),
      t(approve ? 'customerCredit.approval.approve' : 'customerCredit.approval.reject'),
      {
        inputPattern: approve ? undefined : /\S+/,
        inputErrorMessage: t('customerCredit.approval.reasonRequired'),
      }
    );
    reason = typeof result.value === 'string' ? result.value.trim() : '';
  } catch (error) {
    if (isDialogDismissal(error)) return;
    logger.error('客户信用审批原因输入异常', error);
    return;
  }
  if (!approve && !reason) {
    ElMessage.warning(t('customerCredit.approval.reasonRequired'));
    return;
  }
  try {
    if (approve) {
      await approveCreditApprovalRequest(row.id, reason || undefined);
    } else {
      await rejectCreditApprovalRequest(row.id, reason);
    }
    logger.info('客户信用审批决定已提交', { id: row.id, approve, reason });
    ElMessage.success(
      t(approve ? 'customerCredit.approval.approved' : 'customerCredit.approval.rejected')
    );
    await load();
  } catch (error) {
    logger.error('客户信用审批决定提交失败', { id: row.id, approve, error });
    if (!isGlobalErrorShown(error)) ElMessage.error(t('customerCredit.approval.decideFailed'));
  }
};
</script>

<style scoped>
.approval-form {
  margin-bottom: 16px;
}
</style>
