<template>
  <div class="tax-rebates-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('taxRebates.title') }}</h2>
        <div class="header-actions">
          <el-input
            v-model="queryYearField.text"
            :placeholder="t('taxRebates.yearPlaceholder')"
            style="width: 110px"
            @change="onQueryYearChange"
            @blur="queryYearField.normalize()"
          />
          <el-input
            v-model="queryMonthField.text"
            :placeholder="t('taxRebates.monthPlaceholder')"
            style="width: 90px"
            @change="onQueryMonthChange"
            @blur="queryMonthField.normalize()"
          />
          <el-button type="primary" @click="createVisible = true">{{
            t('taxRebates.createDeclaration')
          }}</el-button>
          <el-button type="primary" plain @click="declarationVisible = true">{{
            t('taxRebates.newCustomsDeclaration')
          }}</el-button>
          <el-button @click="calcVisible = true">{{ t('taxRebates.calcRefund') }}</el-button>
          <el-button @click="verifyVisible = true">{{ t('taxRebates.verifyDocuments') }}</el-button>
        </div>
      </div>

      <el-table v-loading="loading" :data="declarationList" border>
        <el-table-column
          prop="declaration_no"
          :label="t('taxRebates.colDeclarationNo')"
          min-width="180"
        />
        <el-table-column :label="t('taxRebates.colPeriod')" width="120" align="center">
          <template #default="{ row }"
            >{{ row.period_year }}-{{ String(row.period_month).padStart(2, '0') }}</template
          >
        </el-table-column>
        <el-table-column
          prop="declaration_date"
          :label="t('taxRebates.colDeclarationDate')"
          width="120"
          align="center"
        />
        <el-table-column
          prop="export_sales_amount"
          :label="t('taxRebates.colExportSalesAmount')"
          width="130"
          align="right"
        />
        <el-table-column
          prop="refund_rate"
          :label="t('taxRebates.colRefundRate')"
          width="90"
          align="right"
        >
          <template #default="{ row }">{{ formatPercent(row.refund_rate) }}</template>
        </el-table-column>
        <el-table-column
          prop="refundable_vat_amount"
          :label="t('taxRebates.colRefundableVatAmount')"
          width="130"
          align="right"
        />
        <el-table-column
          prop="actual_refund_amount"
          :label="t('taxRebates.colActualRefundAmount')"
          width="130"
          align="right"
        />
        <el-table-column
          prop="documents_complete"
          :label="t('taxRebates.colDocumentsComplete')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="row.documents_complete ? 'success' : 'warning'" size="small">
              {{ row.documents_complete ? t('taxRebates.complete') : t('taxRebates.incomplete') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('taxRebates.colStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="refundDeclarationStatusTagMap[row.status] ?? 'info'">
              {{ statusTextMap[row.status] ?? t('taxRebates.unknownStatus') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :label="t('taxRebates.colActions')"
          width="110"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button size="small" link type="primary" @click="handlePrint(row)">{{
              t('taxRebates.print')
            }}</el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog
      v-model="createVisible"
      :title="t('taxRebates.createDialogTitle')"
      :width="isPhone ? '95%' : '520px'"
      @close="resetCreateForm"
    >
      <el-form
        ref="createFormRef"
        :model="createForm"
        :rules="createRules"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('taxRebates.formPeriodYear')" prop="period_year">
          <el-input
            v-model="createYearField.text"
            style="width: 100%"
            @blur="createYearField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formPeriodMonth')" prop="period_month">
          <el-input
            v-model="createMonthField.text"
            style="width: 100%"
            @blur="createMonthField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.colRefundRate')" prop="refund_rate">
          <el-input
            v-model="createRateField.text"
            style="width: 100%"
            @blur="createRateField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formInputVat')" prop="input_vat_amount">
          <el-input
            v-model="createInputVatField.text"
            style="width: 100%"
            @blur="createInputVatField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formCarryforward')" prop="carryforward_from_prev">
          <el-input
            v-model="createCarryField.text"
            style="width: 100%"
            @blur="createCarryField.normalize()"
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

    <el-dialog
      v-model="declarationVisible"
      :title="t('taxRebates.customsDialogTitle')"
      :width="isPhone ? '95%' : '560px'"
      @close="resetDeclarationForm"
    >
      <el-form
        ref="declarationFormRef"
        :model="declarationForm"
        :rules="declarationRules"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('taxRebates.formDeclarationNo')" prop="declaration_no">
          <el-input
            v-model="declarationForm.declaration_no"
            :placeholder="t('taxRebates.requiredPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formSalesOrderId')" prop="sales_order_id">
          <el-input
            v-model="declSalesOrderField.text"
            style="width: 100%"
            @blur="declSalesOrderField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formExportDate')" prop="export_date">
          <el-date-picker
            v-model="declarationForm.export_date"
            type="date"
            value-format="YYYY-MM-DD"
            :placeholder="t('taxRebates.requiredPlaceholder')"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formDestinationCountry')" prop="destination_country">
          <el-input v-model="declarationForm.destination_country" />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formCurrencyCode')" prop="currency_code">
          <el-input
            v-model="declarationForm.currency_code"
            :placeholder="t('taxRebates.currencyPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formTotalAmount')" prop="total_amount">
          <el-input
            v-model="declTotalAmountField.text"
            style="width: 100%"
            @blur="declTotalAmountField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formExchangeRate')" prop="exchange_rate">
          <el-input
            v-model="declExchangeField.text"
            style="width: 100%"
            @blur="declExchangeField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formCustomsCode')" prop="customs_code">
          <el-input v-model="declarationForm.customs_code" />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formRemarks')" prop="remarks">
          <el-input v-model="declarationForm.remarks" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="declarationVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="submitDeclaration">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="calcVisible"
      :title="t('taxRebates.calcDialogTitle')"
      :width="isPhone ? '95%' : '520px'"
    >
      <el-form :model="calcForm" label-width="120px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('taxRebates.colExportSalesAmount')">
          <el-input
            v-model="calcSalesField.text"
            style="width: 100%"
            @blur="calcSalesField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.colRefundRate')">
          <el-input
            v-model="calcRateField.text"
            style="width: 100%"
            @blur="calcRateField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formInputVat')">
          <el-input
            v-model="calcInputVatField.text"
            style="width: 100%"
            @blur="calcInputVatField.normalize()"
          />
        </el-form-item>
        <el-form-item :label="t('taxRebates.formCarryforward')">
          <el-input
            v-model="calcCarryField.text"
            style="width: 100%"
            @blur="calcCarryField.normalize()"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="submitLoading" @click="submitCalc">{{
            t('taxRebates.calc')
          }}</el-button>
        </el-form-item>
      </el-form>
      <el-descriptions v-if="calcResult" :column="isPhone ? 1 : 2" border style="margin-top: 8px">
        <el-descriptions-item :label="t('taxRebates.colRefundableVatAmount')">{{
          calcResult.refundable_vat_amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('taxRebates.colActualRefundAmount')">{{
          calcResult.actual_refund_amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('taxRebates.colExemptVatAmount')">{{
          calcResult.exempt_vat_amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('taxRebates.colCarryforwardAmount')">{{
          calcResult.carryforward_amount
        }}</el-descriptions-item>
      </el-descriptions>
      <template #footer>
        <el-button @click="calcVisible = false">{{ t('common.close') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="verifyVisible"
      :title="t('taxRebates.verifyDialogTitle')"
      :width="isPhone ? '95%' : '420px'"
    >
      <el-form label-width="120px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('taxRebates.formSalesOrderId')">
          <el-input
            v-model="verifyOrderField.text"
            style="width: 100%"
            @blur="verifyOrderField.normalize()"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="submitLoading" @click="submitVerify">{{
            t('taxRebates.verify')
          }}</el-button>
        </el-form-item>
      </el-form>
      <el-result
        v-if="verifyResult !== null"
        :icon="verifyResult ? 'success' : 'warning'"
        :title="verifyResult ? t('taxRebates.complete') : t('taxRebates.incomplete')"
        :sub-title="t('taxRebates.verifyOrderResult', { id: verifyOrderId ?? '-' })"
      />
      <template #footer>
        <el-button @click="verifyVisible = false">{{ t('common.close') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { computed, onMounted, reactive, ref, toRef } from 'vue';
import { msg } from '@/utils/message';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import type { FormInstance, FormRules } from 'element-plus';
import { useNumberField } from '@/composables/useNumberField';
import {
  getRefundDeclarationList,
  generateRefundDeclaration,
  createCustomsDeclaration,
  verifyDocumentsCompleteness,
  calculateRefund,
  getRefundDeclarationPrintUrl,
  refundDeclarationStatusTagMap,
  type ExportRefundDeclaration,
  type RefundCalculationResult,
} from '@/api/tax-rebate';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const statusTextMap: Record<string, string> = {
  draft: t('taxRebates.statusDraft'),
  pending: t('taxRebates.statusPending'),
  submitted: t('taxRebates.statusSubmitted'),
  approved: t('taxRebates.statusApproved'),
  refunded: t('taxRebates.statusRefunded'),
  rejected: t('taxRebates.statusRejected'),
};

const loading = ref(false);
const submitLoading = ref(false);
const declarationList = ref<ExportRefundDeclaration[]>([]);
const queryYear = ref<number | undefined>(undefined);
const queryMonth = ref<number | undefined>(undefined);

const createVisible = ref(false);
const declarationVisible = ref(false);
const calcVisible = ref(false);
const verifyVisible = ref(false);
const calcResult = ref<RefundCalculationResult | null>(null);
const verifyOrderId = ref<number | undefined>(undefined);
const verifyResult = ref<boolean | null>(null);

const createFormRef = ref<FormInstance>();
const declarationFormRef = ref<FormInstance>();

// 数值手输桥 范围与精度由单源校验器裁决（全项目禁步进控件）
const queryYearField = useNumberField(
  queryYear,
  { label: t('taxRebates.yearLabel'), min: 2000, max: 2100, precision: 0 },
  'undefined'
);
const queryMonthField = useNumberField(
  queryMonth,
  { label: t('taxRebates.monthLabel'), min: 1, max: 12, precision: 0 },
  'undefined'
);

const createForm = reactive<{
  period_year: number | undefined;
  period_month: number | undefined;
  refund_rate: number | undefined;
  input_vat_amount: number | undefined;
  carryforward_from_prev: number | undefined;
}>({
  period_year: new Date().getFullYear(),
  period_month: new Date().getMonth() + 1,
  refund_rate: undefined,
  input_vat_amount: undefined,
  carryforward_from_prev: 0,
});

const createYearField = useNumberField(toRef(createForm, 'period_year'), {
  label: t('taxRebates.formPeriodYear'),
  required: true,
  min: 2000,
  max: 2100,
  precision: 0,
  requiredMessage: t('taxRebates.rulePeriodYearRequired'),
});
const createMonthField = useNumberField(toRef(createForm, 'period_month'), {
  label: t('taxRebates.formPeriodMonth'),
  required: true,
  min: 1,
  max: 12,
  precision: 0,
  requiredMessage: t('taxRebates.rulePeriodMonthRequired'),
});
const createRateField = useNumberField(toRef(createForm, 'refund_rate'), {
  label: t('taxRebates.colRefundRate'),
  required: true,
  min: 0,
  max: 1,
  precision: 4,
  requiredMessage: t('taxRebates.ruleRefundRateRequired'),
});
const createInputVatField = useNumberField(toRef(createForm, 'input_vat_amount'), {
  label: t('taxRebates.formInputVat'),
  required: true,
  min: 0,
  precision: 2,
  requiredMessage: t('taxRebates.ruleInputVatRequired'),
});
const createCarryField = useNumberField(toRef(createForm, 'carryforward_from_prev'), {
  label: t('taxRebates.formCarryforward'),
  min: 0,
  precision: 2,
});

const createRules: FormRules = {
  period_year: [createYearField.rule],
  period_month: [createMonthField.rule],
  refund_rate: [createRateField.rule],
  input_vat_amount: [createInputVatField.rule],
};

const declarationForm = reactive<{
  declaration_no: string;
  sales_order_id: number | undefined;
  export_date: string;
  destination_country: string;
  currency_code: string;
  total_amount: number | undefined;
  exchange_rate: number | undefined;
  customs_code: string;
  remarks: string;
}>({
  declaration_no: '',
  sales_order_id: undefined,
  export_date: '',
  destination_country: '',
  currency_code: '',
  total_amount: undefined,
  exchange_rate: undefined,
  customs_code: '',
  remarks: '',
});

const declSalesOrderField = useNumberField(
  toRef(declarationForm, 'sales_order_id'),
  { label: t('taxRebates.formSalesOrderId'), min: 1, precision: 0 },
  'undefined'
);
const declTotalAmountField = useNumberField(toRef(declarationForm, 'total_amount'), {
  label: t('taxRebates.formTotalAmount'),
  required: true,
  min: 0,
  precision: 2,
  requiredMessage: t('taxRebates.ruleTotalAmountRequired'),
});
const declExchangeField = useNumberField(toRef(declarationForm, 'exchange_rate'), {
  label: t('taxRebates.formExchangeRate'),
  required: true,
  min: 0,
  precision: 6,
  requiredMessage: t('taxRebates.ruleExchangeRateRequired'),
});

const declarationRules: FormRules = {
  declaration_no: [
    { required: true, message: t('taxRebates.ruleDeclarationNoRequired'), trigger: 'blur' },
  ],
  export_date: [
    { required: true, message: t('taxRebates.ruleExportDateRequired'), trigger: 'change' },
  ],
  total_amount: [declTotalAmountField.rule],
  exchange_rate: [declExchangeField.rule],
};

const calcForm = reactive({
  export_sales_amount: undefined as number | undefined,
  refund_rate: undefined as number | undefined,
  input_vat_amount: undefined as number | undefined,
  carryforward_from_prev: 0,
});

const calcSalesField = useNumberField(
  toRef(calcForm, 'export_sales_amount'),
  { label: t('taxRebates.colExportSalesAmount'), min: 0, precision: 2 },
  'undefined'
);
const calcRateField = useNumberField(
  toRef(calcForm, 'refund_rate'),
  { label: t('taxRebates.colRefundRate'), min: 0, max: 1, precision: 4 },
  'undefined'
);
const calcInputVatField = useNumberField(
  toRef(calcForm, 'input_vat_amount'),
  { label: t('taxRebates.formInputVat'), min: 0, precision: 2 },
  'undefined'
);
const calcCarryField = useNumberField(toRef(calcForm, 'carryforward_from_prev'), {
  label: t('taxRebates.formCarryforward'),
  min: 0,
  precision: 2,
});

const verifyOrderField = useNumberField(
  verifyOrderId,
  { label: t('taxRebates.formSalesOrderId'), min: 1, precision: 0 },
  'undefined'
);

/** 响应解包防御：兼容数组 / { items } / { list } 分页包装，避免 el-table "r is not iterable" */
const unwrapList = (payload: unknown): ExportRefundDeclaration[] => {
  if (Array.isArray(payload)) return payload;
  const paged = payload as {
    items?: ExportRefundDeclaration[];
    list?: ExportRefundDeclaration[];
  } | null;
  return paged?.items ?? paged?.list ?? [];
};

const formatPercent = (value: string | number | null | undefined): string => {
  if (value === null || value === undefined || value === '') return '-';
  const num = Number(value);
  if (!Number.isFinite(num)) return String(value);
  return `${(num * 100).toFixed(2)}%`;
};

const loadList = async () => {
  loading.value = true;
  try {
    const res = await getRefundDeclarationList({
      period_year: queryYear.value || undefined,
      period_month: queryMonth.value || undefined,
    });
    declarationList.value = unwrapList(res.data);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice34');
    }
  } finally {
    loading.value = false;
  }
};

const handleFilter = () => {
  loadList();
};

const onQueryYearChange = () => {
  queryYearField.normalize();
  handleFilter();
};

const onQueryMonthChange = () => {
  queryMonthField.normalize();
  handleFilter();
};

const resetCreateForm = () => {
  createForm.refund_rate = undefined;
  createForm.input_vat_amount = undefined;
  createForm.carryforward_from_prev = 0;
  createFormRef.value?.resetFields();
};

const resetDeclarationForm = () => {
  declarationForm.declaration_no = '';
  declarationForm.sales_order_id = undefined;
  declarationForm.export_date = '';
  declarationForm.destination_country = '';
  declarationForm.currency_code = '';
  declarationForm.total_amount = undefined;
  declarationForm.exchange_rate = undefined;
  declarationForm.customs_code = '';
  declarationForm.remarks = '';
  declarationFormRef.value?.resetFields();
};

const submitCreate = async () => {
  if (!createFormRef.value) return;
  await createFormRef.value.validate(async valid => {
    if (!valid) return;
    if (
      !createForm.period_year ||
      !createForm.period_month ||
      createForm.refund_rate === undefined ||
      createForm.input_vat_amount === undefined
    ) {
      return;
    }
    submitLoading.value = true;
    try {
      await generateRefundDeclaration({
        period_year: createForm.period_year,
        period_month: createForm.period_month,
        refund_rate: createForm.refund_rate,
        input_vat_amount: createForm.input_vat_amount,
        carryforward_from_prev: createForm.carryforward_from_prev ?? 0,
      });
      msg.success('legacyNotice132');
      createVisible.value = false;
      await loadList();
    } catch (error: unknown) {
      if (!isGlobalErrorShown(error)) {
        msg.error('legacyNotice131');
      }
    } finally {
      submitLoading.value = false;
    }
  });
};

const submitDeclaration = async () => {
  if (!declarationFormRef.value) return;
  await declarationFormRef.value.validate(async valid => {
    if (!valid) return;
    if (
      !declarationForm.declaration_no ||
      !declarationForm.export_date ||
      declarationForm.total_amount === undefined ||
      declarationForm.exchange_rate === undefined
    ) {
      return;
    }
    submitLoading.value = true;
    try {
      await createCustomsDeclaration({
        declaration_no: declarationForm.declaration_no,
        sales_order_id: declarationForm.sales_order_id,
        export_date: declarationForm.export_date,
        destination_country: declarationForm.destination_country || undefined,
        currency_code: declarationForm.currency_code || undefined,
        total_amount: declarationForm.total_amount,
        exchange_rate: declarationForm.exchange_rate,
        customs_code: declarationForm.customs_code || undefined,
        remarks: declarationForm.remarks || undefined,
      });
      msg.success('legacyNotice72');
      declarationVisible.value = false;
    } catch (error: unknown) {
      if (!isGlobalErrorShown(error)) {
        msg.error('legacyNotice71');
      }
    } finally {
      submitLoading.value = false;
    }
  });
};

const submitCalc = async () => {
  if (
    calcForm.export_sales_amount === undefined ||
    calcForm.refund_rate === undefined ||
    calcForm.input_vat_amount === undefined
  ) {
    msg.warning('legacyNotice120');
    return;
  }
  submitLoading.value = true;
  try {
    const res = await calculateRefund({
      export_sales_amount: calcForm.export_sales_amount,
      refund_rate: calcForm.refund_rate,
      input_vat_amount: calcForm.input_vat_amount,
      carryforward_from_prev: calcForm.carryforward_from_prev ?? 0,
    });
    calcResult.value = res.data;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice9');
    }
  } finally {
    submitLoading.value = false;
  }
};

const submitVerify = async () => {
  if (!verifyOrderId.value) return;
  submitLoading.value = true;
  try {
    const res = await verifyDocumentsCompleteness(verifyOrderId.value);
    verifyResult.value = Boolean(res.data?.documents_complete);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice40');
    }
  } finally {
    submitLoading.value = false;
  }
};

const handlePrint = (row: ExportRefundDeclaration) => {
  window.open(getRefundDeclarationPrintUrl(row.id), '_blank');
};

onMounted(() => {
  loadList();
});
</script>

<style scoped>
.tax-rebates-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
  flex-wrap: wrap;
  gap: 12px;
}

.page-header h2 {
  margin: 0;
  font-size: 20px;
}

.header-actions {
  display: flex;
  gap: 12px;
  align-items: center;
  flex-wrap: wrap;
}

@media (max-width: 767px) {
  .tax-rebates-page {
    padding: 12px;
  }
}
</style>
