<template>
  <div class="period-adjustments-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('periodAdjustment.page.title') }}</h2>
        <div class="header-actions">
          <el-select
            v-model="queryType"
            :placeholder="t('periodAdjustment.page.filterTypePlaceholder')"
            clearable
            style="width: 140px"
            @change="handleFilter"
          >
            <el-option v-for="(label, key) in typeTextMap" :key="key" :label="label" :value="key" />
          </el-select>
          <el-select
            v-model="queryStatus"
            :placeholder="t('periodAdjustment.page.filterStatusPlaceholder')"
            clearable
            style="width: 140px"
            @change="handleFilter"
          >
            <el-option
              v-for="(label, key) in statusTextMap"
              :key="key"
              :label="label"
              :value="key"
            />
          </el-select>
          <el-input
            v-model="queryPeriod"
            :placeholder="t('periodAdjustment.page.periodPlaceholder')"
            clearable
            style="width: 180px"
            @keyup.enter="handleFilter"
            @clear="handleFilter"
          />
          <el-button type="primary" @click="handleCreate">{{
            t('periodAdjustment.page.create')
          }}</el-button>
        </div>
      </div>

      <el-table v-loading="loading" :data="adjustmentList" border>
        <el-table-column
          prop="adjustment_no"
          :label="t('periodAdjustment.page.colNo')"
          min-width="170"
        />
        <el-table-column
          prop="adjustment_type"
          :label="t('periodAdjustment.page.colType')"
          width="90"
          align="center"
        >
          <template #default="{ row }">
            {{ typeTextMap[row.adjustment_type as PeriodAdjustmentType] ?? row.adjustment_type }}
          </template>
        </el-table-column>
        <el-table-column
          prop="period"
          :label="t('periodAdjustment.page.colPeriod')"
          width="100"
          align="center"
        />
        <el-table-column
          prop="description"
          :label="t('periodAdjustment.page.colDescription')"
          min-width="160"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.description || '-' }}</template>
        </el-table-column>
        <el-table-column
          :label="t('periodAdjustment.page.colDebit')"
          min-width="150"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            {{ row.debit_subject_code }} {{ row.debit_subject_name }}
          </template>
        </el-table-column>
        <el-table-column
          :label="t('periodAdjustment.page.colCredit')"
          min-width="150"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            {{ row.credit_subject_code }} {{ row.credit_subject_name }}
          </template>
        </el-table-column>
        <el-table-column
          prop="amount"
          :label="t('periodAdjustment.page.colAmount')"
          width="120"
          align="right"
        >
          <template #default="{ row }">{{ row.amount ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('periodAdjustment.page.colStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="statusTagMap[row.status as PeriodAdjustmentStatus] ?? 'info'">
              {{
                statusTextMap[row.status as PeriodAdjustmentStatus] ??
                t('periodAdjustment.page.unknownStatus')
              }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :label="t('periodAdjustment.page.operation')"
          width="200"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button size="small" link type="primary" @click="handleDetail(row)">{{
              t('periodAdjustment.page.detail')
            }}</el-button>
            <el-button
              v-for="action in getNextActions(row)"
              :key="action.key"
              size="small"
              link
              :type="action.danger ? 'danger' : 'primary'"
              @click="runAction(action, row)"
            >
              {{ t(`periodAdjustment.actions.${action.label}`) }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :total="total"
        :page-sizes="[10, 20, 50]"
        layout="total, sizes, prev, pager, next"
        style="margin-top: 16px; justify-content: flex-end"
        @current-change="loadList"
        @size-change="handleFilter"
      />
    </el-card>

    <el-dialog
      v-model="createVisible"
      class="document-large-dialog"
      :title="t('periodAdjustment.page.createDialogTitle')"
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
        <el-form-item :label="t('periodAdjustment.page.colType')" prop="adjustment_type">
          <el-select
            v-model="formData.adjustment_type"
            :placeholder="t('periodAdjustment.page.formTypePlaceholder')"
            style="width: 100%"
          >
            <el-option v-for="(label, key) in typeTextMap" :key="key" :label="label" :value="key" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('periodAdjustment.page.colPeriod')" prop="period">
          <el-input
            v-model="formData.period"
            :placeholder="t('periodAdjustment.page.formPeriodPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('periodAdjustment.page.colDescription')" prop="description">
          <el-input
            v-model="formData.description"
            type="textarea"
            :rows="2"
            :placeholder="t('periodAdjustment.page.requiredPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('periodAdjustment.page.colDebit')" prop="debit_subject_code">
          <div class="subject-row">
            <el-input
              v-model="formData.debit_subject_code"
              :placeholder="t('periodAdjustment.page.subjectCodePlaceholder')"
            />
            <el-input
              v-model="formData.debit_subject_name"
              :placeholder="t('periodAdjustment.page.subjectNamePlaceholder')"
            />
          </div>
        </el-form-item>
        <el-form-item :label="t('periodAdjustment.page.colCredit')" prop="credit_subject_code">
          <div class="subject-row">
            <el-input
              v-model="formData.credit_subject_code"
              :placeholder="t('periodAdjustment.page.subjectCodePlaceholder')"
            />
            <el-input
              v-model="formData.credit_subject_name"
              :placeholder="t('periodAdjustment.page.subjectNamePlaceholder')"
            />
          </div>
        </el-form-item>
        <el-form-item :label="t('periodAdjustment.page.colAmount')" prop="amount">
          <NumericInput
            v-model="formData.amount"
            style="width: 100%"
            :placeholder="t('periodAdjustment.page.requiredPlaceholder')"
            :min="0.01"
            :precision="2"
          />
        </el-form-item>
        <el-form-item :label="t('periodAdjustment.page.colRemark')" prop="remarks">
          <el-input v-model="formData.remarks" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="createVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="submitCreate">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="detailVisible"
      class="document-large-dialog"
      :title="t('periodAdjustment.page.detailTitle')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item :label="t('periodAdjustment.page.colNo')">{{
          detailRow.adjustment_no
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colType')">
          {{ typeTextMap[detailRow.adjustment_type] ?? detailRow.adjustment_type }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colPeriod')">{{
          detailRow.period
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colStatus')">
          <el-tag :type="statusTagMap[detailRow.status] ?? 'info'">
            {{ statusTextMap[detailRow.status] ?? t('periodAdjustment.page.unknownStatus') }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colDebit')" :span="2">
          {{ detailRow.debit_subject_code }} {{ detailRow.debit_subject_name }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colCredit')" :span="2">
          {{ detailRow.credit_subject_code }} {{ detailRow.credit_subject_name }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colAmount')">{{
          detailRow.amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colAdjustmentVoucherId')">{{
          detailRow.voucher_id ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colReverseVoucherId')">
          {{ detailRow.reverse_voucher_id ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colSourceBill')">
          {{ detailRow.source_bill_no || detailRow.source_type || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colConfirmedAt')">{{
          detailRow.confirmed_at || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colReversedAt')">{{
          detailRow.reversed_at || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colCreatedAt')">{{
          detailRow.created_at
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colDescription')" :span="2">{{
          detailRow.description
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('periodAdjustment.page.colRemark')" :span="2">{{
          detailRow.remarks || '-'
        }}</el-descriptions-item>
      </el-descriptions>
      <template #footer>
        <el-button @click="detailVisible = false">{{ t('common.close') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { msg } from '@/utils/message';
import NumericInput from '@/components/NumericInput.vue';
import { computed, onMounted, reactive, ref } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import type { FormInstance, FormRules } from 'element-plus';
import {
  getPeriodAdjustmentList,
  createPeriodAdjustment,
  confirmPeriodAdjustment,
  reversePeriodAdjustment,
  cancelPeriodAdjustment,
  type PeriodAdjustment,
  type PeriodAdjustmentStatus,
  type PeriodAdjustmentType,
} from '@/api/period-adjustment';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const typeTextMap: Record<PeriodAdjustmentType, string> = {
  estimate: t('periodAdjustment.page.typeEstimate'),
  amortization: t('periodAdjustment.page.typeAmortization'),
  provision: t('periodAdjustment.page.typeProvision'),
};

const statusTextMap: Record<PeriodAdjustmentStatus, string> = {
  draft: t('periodAdjustment.page.statusDraft'),
  confirmed: t('periodAdjustment.page.statusConfirmed'),
  reversed: t('periodAdjustment.page.statusReversed'),
  cancelled: t('periodAdjustment.page.statusCancelled'),
};

const statusTagMap: Record<
  PeriodAdjustmentStatus,
  'info' | 'warning' | 'primary' | 'success' | 'danger'
> = {
  draft: 'info',
  confirmed: 'primary',
  reversed: 'warning',
  cancelled: 'danger',
};

interface StatusAction {
  key: 'confirm' | 'reverse' | 'cancel';
  label: string;
  danger?: boolean;
}

/** 按后端状态机生成下一步操作：draft → confirmed → reversed；draft → cancelled */
const nextActionMap: Record<PeriodAdjustmentStatus, StatusAction[]> = {
  draft: [
    { key: 'confirm', label: 'confirm' },
    { key: 'cancel', label: 'cancel', danger: true },
  ],
  confirmed: [{ key: 'reverse', label: 'reverse' }],
  reversed: [],
  cancelled: [],
};

const actionRunners: Record<string, (id: number) => Promise<unknown>> = {
  confirm: (id: number) => confirmPeriodAdjustment(id),
  reverse: (id: number) => reversePeriodAdjustment(id),
  cancel: (id: number) => cancelPeriodAdjustment(id),
};

const loading = ref(false);
const submitLoading = ref(false);
const adjustmentList = ref<PeriodAdjustment[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const queryType = ref('');
const queryStatus = ref('');
const queryPeriod = ref('');
const createVisible = ref(false);
const detailVisible = ref(false);
const detailRow = ref<PeriodAdjustment | null>(null);
const formRef = ref<FormInstance>();

const formData = reactive<{
  adjustment_type: PeriodAdjustmentType | undefined;
  period: string;
  description: string;
  debit_subject_code: string;
  debit_subject_name: string;
  credit_subject_code: string;
  credit_subject_name: string;
  amount: number | undefined;
  remarks: string;
}>({
  adjustment_type: undefined,
  period: '',
  description: '',
  debit_subject_code: '',
  debit_subject_name: '',
  credit_subject_code: '',
  credit_subject_name: '',
  amount: undefined,
  remarks: '',
});

const formRules: FormRules = {
  adjustment_type: [
    { required: true, message: t('periodAdjustment.page.ruleTypeRequired'), trigger: 'change' },
  ],
  period: [
    { required: true, message: t('periodAdjustment.page.rulePeriodRequired'), trigger: 'blur' },
  ],
  description: [
    {
      required: true,
      message: t('periodAdjustment.page.ruleDescriptionRequired'),
      trigger: 'blur',
    },
  ],
  debit_subject_code: [
    { required: true, message: t('periodAdjustment.page.ruleDebitCodeRequired'), trigger: 'blur' },
  ],
  debit_subject_name: [
    { required: true, message: t('periodAdjustment.page.ruleDebitNameRequired'), trigger: 'blur' },
  ],
  credit_subject_code: [
    { required: true, message: t('periodAdjustment.page.ruleCreditCodeRequired'), trigger: 'blur' },
  ],
  credit_subject_name: [
    { required: true, message: t('periodAdjustment.page.ruleCreditNameRequired'), trigger: 'blur' },
  ],
  amount: [
    { required: true, message: t('periodAdjustment.amountRequired'), trigger: 'blur' },
    {
      validator: (_rule: unknown, value: unknown, callback: (e?: Error) => void) => {
        if (typeof value !== 'number' || value <= 0) {
          callback(new Error(t('periodAdjustment.amountPositive')));
          return;
        }
        callback();
      },
      trigger: 'blur',
    },
  ],
};

/** 响应解包防御：兼容数组 / { items } 分页包装，避免 el-table "r is not iterable" */
const unwrapList = (payload: unknown): PeriodAdjustment[] => {
  if (Array.isArray(payload)) return payload;
  const paged = payload as { items?: PeriodAdjustment[] } | null;
  return paged?.items ?? [];
};

const loadList = async () => {
  loading.value = true;
  try {
    const res = await getPeriodAdjustmentList({
      page: page.value,
      page_size: pageSize.value,
      adjustment_type: queryType.value || undefined,
      status: queryStatus.value || undefined,
      period: queryPeriod.value || undefined,
    });
    adjustmentList.value = unwrapList(res.data);
    total.value =
      res.data && !Array.isArray(res.data) ? (res.data.total ?? 0) : adjustmentList.value.length;
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice31');
    }
  } finally {
    loading.value = false;
  }
};

const handleFilter = () => {
  page.value = 1;
  loadList();
};

const getNextActions = (row: PeriodAdjustment): StatusAction[] =>
  nextActionMap[row.status as PeriodAdjustmentStatus] ?? [];

const runAction = async (action: StatusAction, row: PeriodAdjustment) => {
  try {
    await ElMessageBox.confirm(
      t('periodAdjustment.proc.actionConfirm', {
        no: row.adjustment_no,
        action: t(`periodAdjustment.actions.${action.label}`),
      }),
      t('periodAdjustment.proc.confirmTitle'),
      {
        confirmButtonText: t('periodAdjustment.proc.confirmText'),
        cancelButtonText: t('periodAdjustment.proc.cancelText'),
        type: 'warning',
      }
    );
    await actionRunners[action.key](row.id);
    ElMessage.success(
      t('periodAdjustment.proc.success', { action: t(`periodAdjustment.actions.${action.label}`) })
    );
    await loadList();
  } catch (error) {
    if (isDialogDismissal(error)) return;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        t('periodAdjustment.proc.failed', { action: t(`periodAdjustment.actions.${action.label}`) })
      );
    }
  }
};

const handleCreate = () => {
  createVisible.value = true;
};

const resetForm = () => {
  formData.adjustment_type = undefined;
  formData.period = '';
  formData.description = '';
  formData.debit_subject_code = '';
  formData.debit_subject_name = '';
  formData.credit_subject_code = '';
  formData.credit_subject_name = '';
  formData.amount = undefined;
  formData.remarks = '';
  formRef.value?.resetFields();
};

const handleDetail = (row: PeriodAdjustment) => {
  detailRow.value = row;
  detailVisible.value = true;
};

const submitCreate = async () => {
  if (!formRef.value) return;
  await formRef.value.validate(async valid => {
    if (!valid) return;
    if (!formData.adjustment_type || formData.amount === undefined) return;
    submitLoading.value = true;
    try {
      await createPeriodAdjustment({
        adjustment_type: formData.adjustment_type,
        period: formData.period,
        description: formData.description,
        debit_subject_code: formData.debit_subject_code,
        debit_subject_name: formData.debit_subject_name,
        credit_subject_code: formData.credit_subject_code,
        credit_subject_name: formData.credit_subject_name,
        amount: formData.amount,
        remarks: formData.remarks || undefined,
      });
      msg.success('legacyNotice77');
      createVisible.value = false;
      await loadList();
    } catch (error) {
      if (!isGlobalErrorShown(error)) {
        msg.error('legacyNotice76');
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
.period-adjustments-page {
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

.subject-row {
  display: flex;
  gap: 8px;
  width: 100%;
}

@media (max-width: 767px) {
  .period-adjustments-page {
    padding: 12px;
  }
}
</style>
