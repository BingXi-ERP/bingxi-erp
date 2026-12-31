<template>
  <div class="page">
    <el-tabs v-model="activeTab" type="border-card">
      <!-- 出口商检 -->
      <el-tab-pane :label="t('exportCompliance.tabInspection')" name="inspection">
        <el-table v-loading="loading" :data="inspections" border>
          <el-table-column prop="id" label="ID" width="70" />
          <el-table-column
            v-for="[key, label] in INSPECTION_COLUMNS"
            :key="key"
            :prop="key"
            :label="label"
            min-width="140"
            show-overflow-tooltip
          />
          <el-table-column
            :label="t('exportCompliance.colActions')"
            width="220"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" @click="onViewCertificates(row)">{{
                t('exportCompliance.certificates')
              }}</el-button>
              <el-button size="small" type="primary" plain @click="onPrintDoc(row)">{{
                t('exportCompliance.printInspection')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
        <el-dialog
          v-model="certVisible"
          :title="t('exportCompliance.certificateListTitle')"
          width="680"
        >
          <el-table :data="certificates" border max-height="380">
            <el-table-column
              v-for="col in certCols"
              :key="col"
              :prop="col"
              :label="col.replace(/_/g, ' ')"
              min-width="130"
              show-overflow-tooltip
            />
          </el-table>
        </el-dialog>
      </el-tab-pane>

      <!-- 出口退税 -->
      <el-tab-pane :label="t('exportCompliance.tabRefund')" name="refund">
        <el-card shadow="never" class="mb">
          <div class="toolbar">
            <el-button type="primary" @click="declDialogVisible = true">{{
              t('exportCompliance.createDeclaration')
            }}</el-button>
            <el-input
              v-model="verifyOrderField.text"
              :placeholder="t('exportCompliance.orderIdPlaceholder')"
              style="width: 130px"
              @blur="verifyOrderField.normalize()"
            />
            <el-button @click="onVerifyDocs">{{ t('exportCompliance.verifyDocuments') }}</el-button>
            <el-button plain @click="onCalcRefund">{{
              t('exportCompliance.calcRefund')
            }}</el-button>
          </div>
        </el-card>

        <pre v-if="refundResult" class="result-box">{{ refundResult }}</pre>
      </el-tab-pane>

      <!-- 贸易术语 -->
      <el-tab-pane :label="t('exportCompliance.tabIncoterms')" name="incoterms">
        <el-form inline label-width="110px" :label-position="isPhone ? 'top' : 'right'">
          <el-form-item :label="t('exportCompliance.quoteIdLabel')"
            ><el-input v-model="quotationIdField.text" @blur="quotationIdField.normalize()"
          /></el-form-item>
          <el-form-item
            ><el-button type="primary" @click="onLoadPriceComposition">{{
              t('exportCompliance.queryPriceComposition')
            }}</el-button></el-form-item
          >
          <el-form-item
            ><el-button plain @click="onLoadUsageReport">{{
              t('exportCompliance.incotermUsageReport')
            }}</el-button></el-form-item
          >
        </el-form>
        <pre v-if="incotermResult" class="result-box">{{ incotermResult }}</pre>
      </el-tab-pane>

      <!-- 环保税 -->
      <el-tab-pane :label="t('exportCompliance.tabEnvTax')" name="env-tax">
        <el-card shadow="never" class="mb">
          <div class="toolbar">
            <!-- 申报期间：后端 list/declaration 端点 period_year/period_month 为必填查询参数
                 （environmental_tax_handler.rs PeriodQuery），环保税按月申报，默认取当前年月 -->
            <span class="period-label">{{ t('exportCompliance.declarationPeriod') }}</span>
            <el-date-picker
              v-model="envPeriod"
              type="month"
              value-format="YYYY-MM"
              :clearable="false"
              @change="loadDischarge"
            />
            <el-button type="primary" @click="openDischargeDialog">{{
              t('exportCompliance.createDischarge')
            }}</el-button>
            <el-button plain :loading="generating" @click="onGenDeclaration">{{
              t('exportCompliance.generateTaxDeclaration')
            }}</el-button>
          </div>
        </el-card>
        <el-table v-loading="loadingDischarge" :data="dischargeRecords" border>
          <el-table-column prop="id" label="ID" width="70" />
          <template v-for="[key, label] in DISCHARGE_COLUMNS" :key="key">
            <el-table-column :prop="key" :label="label" min-width="140" show-overflow-tooltip />
          </template>
        </el-table>
        <pre v-if="declarationResult" class="result-box">{{ declarationResult }}</pre>

        <el-dialog
          v-model="dischargeDialogVisible"
          :title="t('exportCompliance.dischargeDialogTitle')"
          width="520"
        >
          <el-form
            :model="dischargeForm"
            label-width="110px"
            :label-position="isPhone ? 'top' : 'right'"
          >
            <el-form-item :label="t('environmentalTax.dischargeColumns.dischargeType')" required>
              <el-select v-model="dischargeForm.discharge_type" class="w-full">
                <el-option
                  v-for="type in DISCHARGE_TYPES"
                  :key="type"
                  :label="t(`environmentalTax.dischargeType.${type}`)"
                  :value="type"
                />
              </el-select>
            </el-form-item>
            <el-form-item :label="t('environmentalTax.dischargeColumns.pollutantName')" required
              ><el-input v-model="dischargeForm.pollutant_name"
            /></el-form-item>
            <el-form-item :label="t('environmentalTax.dischargeColumns.dischargeAmount')" required
              ><el-input
                v-model="dischargeAmountField.text"
                class="w-full"
                @blur="dischargeAmountField.normalize()"
            /></el-form-item>
            <el-form-item :label="t('exportCompliance.dischargeUnit')"
              ><el-input v-model="dischargeForm.discharge_unit"
            /></el-form-item>
            <el-form-item :label="t('exportCompliance.periodLabel')" required
              ><el-date-picker
                v-model="dischargeForm.period"
                type="month"
                value-format="YYYY-MM"
                :clearable="false"
                class="w-full"
            /></el-form-item>
            <el-form-item :label="t('environmentalTax.dischargeColumns.concentration')"
              ><el-input
                v-model="concentrationField.text"
                class="w-full"
                @blur="concentrationField.normalize()"
            /></el-form-item>
            <el-form-item :label="t('exportCompliance.concentrationUnit')"
              ><el-input v-model="dischargeForm.concentration_unit"
            /></el-form-item>
            <el-form-item :label="t('environmentalTax.dischargeColumns.monitoringPoint')"
              ><el-input v-model="dischargeForm.monitoring_point"
            /></el-form-item>
            <el-form-item :label="t('environmentalTax.dischargeColumns.remarks')"
              ><el-input v-model="dischargeForm.remarks" type="textarea" :rows="2"
            /></el-form-item>
          </el-form>
          <template #footer>
            <el-button @click="dischargeDialogVisible = false">{{ t('common.cancel') }}</el-button>
            <el-button type="primary" :loading="savingDischarge" @click="onCreateDischarge">{{
              t('common.confirm')
            }}</el-button>
          </template>
        </el-dialog>
      </el-tab-pane>
    </el-tabs>

    <el-dialog
      v-model="declDialogVisible"
      :title="t('exportCompliance.declarationDialogTitle')"
      width="480"
    >
      <el-form :model="declForm" label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('exportCompliance.salesOrderId')" required
          ><el-input
            v-model="declSalesOrderField.text"
            class="w-full"
            @blur="declSalesOrderField.normalize()"
        /></el-form-item>
        <el-form-item :label="t('exportCompliance.declarationNo')" required
          ><el-input v-model="declForm.declaration_no"
        /></el-form-item>
        <el-form-item :label="t('exportCompliance.exportDate')" required
          ><el-date-picker v-model="declForm.export_date" type="date" value-format="YYYY-MM-DD"
        /></el-form-item>
        <el-form-item :label="t('exportCompliance.totalAmount')" required
          ><el-input v-model="declTotalAmountField.text" @blur="declTotalAmountField.normalize()"
        /></el-form-item>
        <el-form-item :label="t('exportCompliance.exchangeRate')"
          ><el-input v-model="declExchangeField.text" @blur="declExchangeField.normalize()"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="declDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" @click="onCreateDeclaration">{{ t('common.confirm') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { computed, onMounted, reactive, ref, toRef } from 'vue';
import { msg } from '@/utils/message';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { useNumberField, validateNumberValue } from '@/composables/useNumberField';
import {
  createDischargeRecord,
  getDischargeRecords,
  getIncotermUsageReport,
  getPriceComposition,
  getTaxDeclaration,
} from '@/api/export-compliance';
import {
  getExportCertificates,
  getExportInspectionList,
  getExportInspectionPrintUrl,
} from '@/api/export-inspection';
import {
  calculateRefund,
  createCustomsDeclaration,
  verifyDocumentsCompleteness,
} from '@/api/tax-rebate';
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const activeTab = ref('inspection');
const { t } = useI18n();

const unwrapList = <T,>(p: unknown): T[] =>
  Array.isArray(p) ? p : ((p as { items?: T[] })?.items ?? []);

const objKeys = (rows: Array<Record<string, unknown>>, skip: string[], n: number) =>
  rows.length
    ? Object.keys(rows[0])
        .filter(k => !skip.includes(k) && typeof rows[0][k] !== 'object')
        .slice(0, n)
    : [];

// 商检
const inspections = ref<Array<Record<string, unknown>>>([]);
const certificates = ref<Array<Record<string, unknown>>>([]);
const loading = ref(false);
const certVisible = ref(false);
// 列清单固定（与 backend/models/src/export_inspection.rs 的 Model 字段对齐）：
// 原实现按数据行 objKeys 推导，空数据时列清单为空，表格只剩 ID 与操作两列，
// 空数据时列集为空，用户看不出这张表是干什么的。
const INSPECTION_COLUMNS: ReadonlyArray<[string, string]> = [
  ['inspection_no', t('exportCompliance.colInspectionNo')],
  ['sales_order_id', t('exportCompliance.colSalesOrder')],
  ['product_name', t('exportCompliance.colProduct')],
  ['hs_code', t('exportCompliance.colHsCode')],
  ['inspection_type', t('exportCompliance.colInspectionType')],
  ['inspection_agency', t('exportCompliance.colInspectionAgency')],
  ['inspection_date', t('exportCompliance.colInspectionDate')],
  ['result', t('exportCompliance.colResult')],
  ['certificate_no', t('exportCompliance.colCertificateNo')],
];
const certCols = ref<string[]>([]);

async function loadInspections() {
  loading.value = true;
  try {
    inspections.value = unwrapList(await getExportInspectionList());
  } catch (e: unknown) {
    logAuxLoadFailure(t('exportCompliance.logInspectionsFailed'), e);
  } finally {
    loading.value = false;
  }
}

async function onViewCertificates(row: Record<string, unknown>) {
  certificates.value = unwrapList(await getExportCertificates(row.id as number));
  certCols.value = objKeys(certificates.value, ['id'], 7);
  certVisible.value = true;
}

function onPrintDoc(row: Record<string, unknown>) {
  window.open(getExportInspectionPrintUrl(row.id as number), '_blank');
}

// 退税（后端仅提供创建/核验/试算/申报写端点，无报关单列表查询）
const refundResult = ref('');
const declDialogVisible = ref(false);
const declForm = reactive({
  sales_order_id: undefined as number | undefined,
  declaration_no: '',
  export_date: '',
  total_amount: undefined as number | undefined,
  exchange_rate: 1,
});
const verifyOrderId = ref<number | undefined>();

// 数值手输桥 范围与精度由单源校验器裁决（全项目禁步进控件）
const verifyOrderField = useNumberField(
  verifyOrderId,
  { label: t('exportCompliance.salesOrderId'), min: 1, precision: 0 },
  'undefined'
);
const declSalesOrderSpec = {
  label: t('exportCompliance.salesOrderId'),
  required: true,
  min: 1,
  precision: 0,
} as const;
const declTotalAmountSpec = {
  label: t('exportCompliance.totalAmount'),
  min: 0,
  precision: 2,
} as const;
const declExchangeSpec = {
  label: t('exportCompliance.exchangeRate'),
  min: 0,
  precision: 4,
} as const;
const declSalesOrderField = useNumberField(
  toRef(declForm, 'sales_order_id'),
  declSalesOrderSpec,
  'undefined'
);
const declTotalAmountField = useNumberField(
  toRef(declForm, 'total_amount'),
  declTotalAmountSpec,
  'undefined'
);
const declExchangeField = useNumberField(toRef(declForm, 'exchange_rate'), declExchangeSpec);
const calcForm = reactive({
  export_sales_amount: undefined as number | undefined,
  refund_rate: undefined as number | undefined,
  input_vat_amount: undefined as number | undefined,
  carryforward_from_prev: 0,
});

async function onCreateDeclaration() {
  if (!declForm.sales_order_id) {
    msg.warning('legacyNotice119');
    return;
  }
  if (!declForm.declaration_no || !declForm.export_date) {
    msg.warning('legacyNotice104');
    return;
  }
  const declInvalid =
    validateNumberValue(declForm.sales_order_id, declSalesOrderSpec) ??
    validateNumberValue(declForm.total_amount, declTotalAmountSpec) ??
    validateNumberValue(declForm.exchange_rate, declExchangeSpec);
  if (declInvalid) {
    ElMessage.warning(declInvalid);
    return;
  }
  await createCustomsDeclaration({
    declaration_no: declForm.declaration_no,
    sales_order_id: declForm.sales_order_id,
    export_date: declForm.export_date,
    total_amount: Number(declForm.total_amount ?? 0),
    exchange_rate: Number(declForm.exchange_rate ?? 1),
  });
  msg.success('legacyNotice73');
  declDialogVisible.value = false;
}

async function onVerifyDocs() {
  if (!verifyOrderId.value) {
    msg.warning('legacyNotice119');
    return;
  }
  const res = await verifyDocumentsCompleteness(verifyOrderId.value);
  refundResult.value = JSON.stringify(res, null, 2);
}

async function onCalcRefund() {
  if (!calcForm.export_sales_amount || !calcForm.refund_rate) {
    msg.warning('legacyNotice97');
    return;
  }
  const res = await calculateRefund({
    export_sales_amount: Number(calcForm.export_sales_amount ?? 0),
    refund_rate: Number(calcForm.refund_rate ?? 0),
    input_vat_amount: Number(calcForm.input_vat_amount ?? 0),
    carryforward_from_prev: Number(calcForm.carryforward_from_prev ?? 0),
  });
  refundResult.value = JSON.stringify(res, null, 2);
}

// 术语
const quotationId = ref<number | undefined>();
const incotermResult = ref('');
const quotationIdField = useNumberField(
  quotationId,
  { label: t('exportCompliance.quoteIdLabel'), min: 1, precision: 0 },
  'undefined'
);

async function onLoadPriceComposition() {
  if (!quotationId.value) {
    msg.warning('legacyNotice103');
    return;
  }
  incotermResult.value = JSON.stringify(await getPriceComposition(quotationId.value), null, 2);
}

async function onLoadUsageReport() {
  incotermResult.value = JSON.stringify(await getIncotermUsageReport(), null, 2);
}

// 环保税
/**
 * 排放类型受控词表以后端校验为唯一来源：
 * validate_discharge_type（backend/src/services/environmental_tax_service.rs）
 * → wastewater / exhaust / solid_waste
 */
const DISCHARGE_TYPES = ['wastewater', 'exhaust', 'solid_waste'];

/** 后端可外显文案优先（AppError 失败信封 message），缺失时用 i18n 通用失败兜底键 */
function envErrorText(error: unknown, fallbackKey: string): string {
  const m = (error as { response?: { data?: { message?: string } } })?.response?.data?.message;
  return m && m.trim() !== '' ? m : t(fallbackKey);
}

/** 'YYYY-MM' → 后端 PeriodQuery 必填两键（environmental_tax_handler.rs） */
function periodQuery(period: string): { period_year: number; period_month: number } {
  const [year, month] = period.split('-');
  return { period_year: Number(year), period_month: Number(month) };
}

const now = new Date();
// 默认当前年月：环保税按自然月申报（《环境保护税法》按月计算、按季申报），当前月即真实默认期间
const envPeriod = ref(`${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`);

const dischargeRecords = ref<Array<Record<string, unknown>>>([]);
// 列清单固定（与 backend/models/src/pollutant_discharge_record.rs 的 Model 字段对齐）：
// 列名固定而不按数据行推导：空数据时动态推导列集为空，表格只剩 ID 列。
const DISCHARGE_COLUMNS = computed<ReadonlyArray<[string, string]>>(() => [
  ['discharge_type', t('environmentalTax.dischargeColumns.dischargeType')],
  ['pollutant_name', t('environmentalTax.dischargeColumns.pollutantName')],
  ['discharge_amount', t('environmentalTax.dischargeColumns.dischargeAmount')],
  ['discharge_unit', t('environmentalTax.dischargeColumns.dischargeUnit')],
  ['concentration', t('environmentalTax.dischargeColumns.concentration')],
  ['tax_unit_equivalent', t('environmentalTax.dischargeColumns.taxUnitEquivalent')],
  ['tax_amount', t('environmentalTax.dischargeColumns.taxAmount')],
  ['period_year', t('environmentalTax.dischargeColumns.periodYear')],
  ['period_month', t('environmentalTax.dischargeColumns.periodMonth')],
  ['monitoring_point', t('environmentalTax.dischargeColumns.monitoringPoint')],
  ['remarks', t('environmentalTax.dischargeColumns.remarks')],
]);
const loadingDischarge = ref(false);
const generating = ref(false);
const declarationResult = ref('');
const dischargeDialogVisible = ref(false);
const savingDischarge = ref(false);
const dischargeForm = reactive({
  discharge_type: '',
  pollutant_name: '',
  discharge_amount: undefined as number | undefined,
  discharge_unit: '',
  period: envPeriod.value,
  concentration: undefined as number | undefined,
  concentration_unit: '',
  monitoring_point: '',
  remarks: '',
});

const dischargeAmountSpec = {
  label: t('environmentalTax.dischargeColumns.dischargeAmount'),
  required: true,
  min: 0,
  precision: 2,
} as const;
const concentrationSpec = {
  label: t('environmentalTax.dischargeColumns.concentration'),
  min: 0,
  precision: 2,
} as const;
const dischargeAmountField = useNumberField(
  toRef(dischargeForm, 'discharge_amount'),
  dischargeAmountSpec,
  'undefined'
);
const concentrationField = useNumberField(
  toRef(dischargeForm, 'concentration'),
  concentrationSpec,
  'undefined'
);

async function loadDischarge() {
  loadingDischarge.value = true;
  try {
    const res = await getDischargeRecords(periodQuery(envPeriod.value));
    // data 为裸数组 Vec<pollutant_discharge_record::Model>（handler :42-46），非分页信封
    dischargeRecords.value = res.data;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(envErrorText(error, 'environmentalTax.message.loadFailed'));
    }
  } finally {
    loadingDischarge.value = false;
  }
}

function openDischargeDialog() {
  // 新建记录默认归属当前列表所选期间，用户可在弹窗内改
  dischargeForm.period = envPeriod.value;
  dischargeDialogVisible.value = true;
}

async function onCreateDischarge() {
  if (
    !dischargeForm.discharge_type ||
    !dischargeForm.pollutant_name ||
    dischargeForm.discharge_amount === undefined ||
    !dischargeForm.period
  ) {
    ElMessage.warning(t('environmentalTax.message.required'));
    return;
  }
  const dischargeInvalid =
    validateNumberValue(dischargeForm.discharge_amount, dischargeAmountSpec) ??
    validateNumberValue(dischargeForm.concentration, concentrationSpec);
  if (dischargeInvalid) {
    ElMessage.warning(dischargeInvalid);
    return;
  }
  savingDischarge.value = true;
  try {
    await createDischargeRecord({
      discharge_type: dischargeForm.discharge_type,
      pollutant_name: dischargeForm.pollutant_name,
      discharge_amount: dischargeForm.discharge_amount,
      // 可选键留空时省略（不发空串/null 覆盖后端默认，如 discharge_unit 缺省由后端落 'kg'）
      discharge_unit: dischargeForm.discharge_unit || undefined,
      concentration: dischargeForm.concentration ?? undefined,
      concentration_unit: dischargeForm.concentration_unit || undefined,
      ...periodQuery(dischargeForm.period),
      monitoring_point: dischargeForm.monitoring_point || undefined,
      remarks: dischargeForm.remarks || undefined,
    });
    ElMessage.success(t('environmentalTax.message.created'));
    dischargeDialogVisible.value = false;
    // 新建记录归属所选申报期间之外的月份时，列表按当前期间过滤可能不呈现，属真实过滤语义
    await loadDischarge();
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(envErrorText(error, 'environmentalTax.message.createFailed'));
    }
  } finally {
    savingDischarge.value = false;
  }
}

async function onGenDeclaration() {
  generating.value = true;
  try {
    // 后端 DTO 无 'period' 键，必填 period_year/period_month（Query<PeriodQuery>）；
    // data 为裸数组 Vec<EnvironmentalTaxResult>（handler :50-60），如实展示汇总本体
    const res = await getTaxDeclaration(periodQuery(envPeriod.value));
    declarationResult.value = JSON.stringify(res.data, null, 2);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(envErrorText(error, 'environmentalTax.message.declarationFailed'));
    }
  } finally {
    generating.value = false;
  }
}

onMounted(() => {
  loadInspections();
  loadDischarge();
});
</script>

<style scoped>
.mb {
  margin-bottom: 12px;
}
.mt {
  margin-top: 12px;
}
.toolbar {
  display: flex;
  gap: 8px;
}
.period-label {
  align-self: center;
  font-size: 14px;
}
.w-full {
  width: 100%;
}
.result-box {
  background: var(--el-fill-color-light);
  border-radius: 4px;
  padding: 12px;
  font-size: 12px;
  max-height: 320px;
  overflow: auto;
  white-space: pre-wrap;
}
</style>
