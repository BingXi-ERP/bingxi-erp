<template>
  <div class="invoice-details-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('invoiceDetails.page.title') }}</h2>
        <div class="header-actions">
          <el-button type="primary" @click="handleCreate">{{
            t('invoiceDetails.page.create')
          }}</el-button>
        </div>
      </div>

      <el-table v-loading="loading" :data="invoiceList" border>
        <el-table-column
          prop="invoice_no"
          :label="t('invoiceDetails.page.colInvoiceNo')"
          min-width="170"
        />
        <el-table-column
          prop="order_id"
          :label="t('invoiceDetails.page.colOrderId')"
          width="100"
          align="center"
        >
          <template #default="{ row }">{{ row.order_id ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="amount"
          :label="t('invoiceDetails.form.amount')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ row.amount ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="tax_amount"
          :label="t('invoiceDetails.form.taxAmount')"
          width="120"
          align="right"
        >
          <template #default="{ row }">{{ row.tax_amount ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="total_amount"
          :label="t('invoiceDetails.form.totalAmount')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ row.total_amount ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('invoiceDetails.page.colStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="statusTagMap[row.status as FinanceInvoiceStatus] ?? 'info'">
              {{
                statusTextMap[row.status as FinanceInvoiceStatus] ??
                t('invoiceDetails.page.unknownStatus')
              }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="invoice_date"
          :label="t('invoiceDetails.page.colInvoiceDate')"
          min-width="160"
        >
          <template #default="{ row }">{{ formatDate(row.invoice_date) }}</template>
        </el-table-column>
        <el-table-column
          :label="t('invoiceDetails.page.colActions')"
          width="220"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button size="small" link type="primary" @click="handleDetail(row)">{{
              t('invoiceDetails.page.detail')
            }}</el-button>
            <el-button
              v-for="action in getNextActions(row)"
              :key="action.key"
              size="small"
              link
              :type="action.danger ? 'danger' : 'primary'"
              @click="runAction(action, row)"
            >
              {{ t(`invoiceDetails.actions.${action.label}`) }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-drawer v-model="detailVisible" :title="t('invoiceDetails.page.detailTitle')" size="480px">
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 1" border>
        <el-descriptions-item :label="t('invoiceDetails.page.colInvoiceNo')">{{
          detailRow.invoice_no
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colStatus')">
          <el-tag :type="statusTagMap[detailRow.status] ?? 'info'">
            {{ statusTextMap[detailRow.status] ?? t('invoiceDetails.page.unknownStatus') }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colOrderId')">{{
          detailRow.order_id ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.form.amount')">{{
          detailRow.amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.form.taxAmount')">{{
          detailRow.tax_amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.form.totalAmount')">{{
          detailRow.total_amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colInvoiceDate')">{{
          formatDate(detailRow.invoice_date)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colPaymentDate')">
          {{ detailRow.paid_date ? formatDate(detailRow.paid_date) : '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colPaymentMethod')">{{
          detailRow.payment_method || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colRemark')">{{
          detailRow.notes || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colCreatedAt')">{{
          formatDate(detailRow.created_at)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('invoiceDetails.page.colUpdatedAt')">{{
          formatDate(detailRow.updated_at)
        }}</el-descriptions-item>
      </el-descriptions>
    </el-drawer>

    <el-dialog
      v-model="createVisible"
      class="document-large-dialog"
      :title="t('invoiceDetails.page.createDialogTitle')"
      :width="isPhone ? '95%' : '1280px'"
      @close="resetForm"
    >
      <el-form
        ref="formRef"
        :model="formData"
        :rules="formRules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('invoiceDetails.page.colInvoiceNo')" prop="invoice_no">
          <el-input v-model="formData.invoice_no" readonly />
        </el-form-item>
        <el-form-item :label="t('invoiceDetails.form.amount')" prop="amount">
          <el-input
            v-model="formData.amount"
            inputmode="decimal"
            style="width: 100%"
            :placeholder="t('invoiceDetails.page.requiredPlaceholder')"
            :min="0"
            :precision="2"
          />
        </el-form-item>
        <el-form-item :label="t('invoiceDetails.form.taxAmount')" prop="tax_amount">
          <el-input
            v-model="formData.tax_amount"
            inputmode="decimal"
            style="width: 100%"
            :placeholder="t('invoiceDetails.page.requiredPlaceholder')"
            :min="0"
            :precision="2"
          />
        </el-form-item>
        <el-form-item :label="t('invoiceDetails.form.totalAmount')" prop="total_amount">
          <el-input
            v-model="formData.total_amount"
            inputmode="decimal"
            style="width: 100%"
            :placeholder="t('invoiceDetails.page.requiredPlaceholder')"
            :min="0"
            :precision="2"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="createVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="submitCreate">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { msg } from '@/utils/message';
import { computed, onMounted, reactive, ref } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { ElMessage, ElMessageBox } from 'element-plus';
import type { FormInstance, FormRules } from 'element-plus';
import { numberInputRules } from '@/utils/number-input';
import { generateUniqueDocNo } from '@/utils/document-no';
import { useI18n } from 'vue-i18n';
import {
  getFinanceInvoiceList,
  getFinanceInvoice,
  createFinanceInvoice,
  updateFinanceInvoice,
  approveFinanceInvoice,
  verifyFinanceInvoice,
  type FinanceInvoice,
  type FinanceInvoiceStatus,
} from '@/api/invoice-detail';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const statusTextMap: Record<FinanceInvoiceStatus, string> = {
  pending: t('invoiceDetails.status.pending'),
  approved: t('invoiceDetails.status.approved'),
  verified: t('invoiceDetails.status.verified'),
  rejected: t('invoiceDetails.status.rejected'),
};

const statusTagMap: Record<
  FinanceInvoiceStatus,
  'info' | 'warning' | 'primary' | 'success' | 'danger'
> = {
  pending: 'warning',
  approved: 'primary',
  verified: 'success',
  rejected: 'danger',
};

interface StatusAction {
  key: 'approve' | 'reject' | 'verify';
  label: string;
  danger?: boolean;
}

/** 状态链：pending 审批/驳回 → approved 核销 → verified */
const nextActionMap: Record<FinanceInvoiceStatus, StatusAction[]> = {
  pending: [
    { key: 'approve', label: 'approve' },
    { key: 'reject', label: 'reject', danger: true },
  ],
  approved: [{ key: 'verify', label: 'verify' }],
  verified: [],
  rejected: [],
};

const loading = ref(false);
const submitLoading = ref(false);
const invoiceList = ref<FinanceInvoice[]>([]);
const createVisible = ref(false);
const detailVisible = ref(false);
const detailRow = ref<FinanceInvoice | null>(null);
const formRef = ref<FormInstance>();

const formData = reactive<{
  invoice_no: string;
  amount: string;
  tax_amount: string;
  total_amount: string;
}>({
  invoice_no: '',
  amount: '',
  tax_amount: '',
  total_amount: '',
});

const formRules: FormRules = {
  invoice_no: [
    { required: true, message: t('invoiceDetails.form.invoiceNoRequired'), trigger: 'blur' },
  ],
  amount: numberInputRules({
    label: t('invoiceDetails.form.amount'),
    required: true,
    min: 0,
    precision: 2,
    messages: { empty: t('invoiceDetails.form.amountEmpty') },
  }),
  tax_amount: numberInputRules({
    label: t('invoiceDetails.form.taxAmount'),
    required: true,
    min: 0,
    precision: 2,
    messages: { empty: t('invoiceDetails.form.taxAmountEmpty') },
  }),
  total_amount: numberInputRules({
    label: t('invoiceDetails.form.totalAmount'),
    required: true,
    min: 0,
    precision: 2,
    messages: { empty: t('invoiceDetails.form.totalAmountEmpty') },
  }),
};

const formatDate = (value: string | null): string => {
  if (!value) return '-';
  return value.replace('T', ' ').slice(0, 19);
};

const unwrapList = (payload: unknown): FinanceInvoice[] => {
  if (Array.isArray(payload)) return payload;
  const paged = payload as { invoices?: FinanceInvoice[]; items?: FinanceInvoice[] } | null;
  return paged?.invoices ?? paged?.items ?? [];
};

const loadList = async () => {
  loading.value = true;
  try {
    const res = await getFinanceInvoiceList();
    invoiceList.value = unwrapList(res.data);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice24');
    }
  } finally {
    loading.value = false;
  }
};

const getNextActions = (row: FinanceInvoice): StatusAction[] =>
  nextActionMap[row.status as FinanceInvoiceStatus] ?? [];

const runAction = async (action: StatusAction, row: FinanceInvoice) => {
  try {
    if (action.key === 'approve') {
      await ElMessageBox.confirm(
        t('invoiceDetails.confirm.approvePrompt', { invoiceNo: row.invoice_no }),
        t('invoiceDetails.confirm.approveTitle'),
        {
          confirmButtonText: t('invoiceDetails.confirm.confirmApprove'),
          cancelButtonText: t('common.cancel'),
          type: 'warning',
        }
      );
      await approveFinanceInvoice(row.id);
    } else if (action.key === 'reject') {
      const { value } = await ElMessageBox.prompt(
        t('invoiceDetails.confirm.rejectPrompt', { invoiceNo: row.invoice_no }),
        t('invoiceDetails.confirm.rejectTitle'),
        {
          confirmButtonText: t('invoiceDetails.confirm.confirmReject'),
          cancelButtonText: t('common.cancel'),
          inputPlaceholder: t('invoiceDetails.confirm.rejectReasonPlaceholder'),
        }
      );
      await updateFinanceInvoice(row.id, { status: 'rejected', notes: value || undefined });
    } else {
      await ElMessageBox.confirm(
        t('invoiceDetails.confirm.verifyPrompt', { invoiceNo: row.invoice_no }),
        t('invoiceDetails.confirm.verifyTitle'),
        {
          confirmButtonText: t('invoiceDetails.confirm.confirmVerify'),
          cancelButtonText: t('common.cancel'),
          type: 'warning',
        }
      );
      await verifyFinanceInvoice(row.id);
    }
    ElMessage.success(
      t('invoiceDetails.message.actionSuccess', {
        action: t(`invoiceDetails.actions.${action.label}`),
      })
    );
    await loadList();
  } catch (error) {
    if (isDialogDismissal(error)) return;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        t('invoiceDetails.message.actionFailed', {
          action: t(`invoiceDetails.actions.${action.label}`),
        })
      );
    }
  }
};

const handleCreate = async () => {
  resetForm();
  // 新建时预生成发票号（查重唯一后只读展示，防手动输入重复）
  formData.invoice_no = await generateUniqueDocNo('INV', 'finance_invoice');
  createVisible.value = true;
};

const resetForm = () => {
  formData.invoice_no = '';
  formData.amount = '';
  formData.tax_amount = '';
  formData.total_amount = '';
  formRef.value?.resetFields();
};

/** 详情抽屉：按行内数据展示，并回源 GET /finance/invoices/{id} 保证最新 */
const handleDetail = async (row: FinanceInvoice) => {
  detailRow.value = row;
  detailVisible.value = true;
  try {
    const res = await getFinanceInvoice(row.id);
    if (res.data) detailRow.value = res.data;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice25');
    }
  }
};

const submitCreate = async () => {
  if (!formRef.value) return;
  await formRef.value.validate(async valid => {
    if (!valid) return;
    if (formData.amount === '' || formData.tax_amount === '' || formData.total_amount === '') {
      return;
    }
    submitLoading.value = true;
    try {
      await createFinanceInvoice({
        invoice_no: formData.invoice_no,
        amount: Number(formData.amount),
        tax_amount: Number(formData.tax_amount),
        total_amount: Number(formData.total_amount),
      });
      msg.success('legacyNotice43');
      createVisible.value = false;
      await loadList();
    } catch (error: unknown) {
      if (!isGlobalErrorShown(error)) {
        msg.error('legacyNotice42');
      }
    } finally {
      submitLoading.value = false;
    }
  });
};

onMounted(() => {
  loadList();
});
</script>

<style scoped>
.invoice-details-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}

.page-header h2 {
  margin: 0;
  font-size: 20px;
}

.header-actions {
  display: flex;
  gap: 12px;
  align-items: center;
}

@media (max-width: 767px) {
  .invoice-details-page {
    padding: 12px;
  }
}
</style>
