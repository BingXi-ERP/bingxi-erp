<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { reactive, ref, computed } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import NumericInput from '@/components/NumericInput.vue';
import { logger } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import {
  createQualityPrediction,
  acknowledgeQualityPrediction,
  deleteQualityPrediction,
  getQualityPrediction,
  getQualityPredictionListByProduct,
  batchCreateQualityPredictions,
  RISK_LEVEL_LABELS,
  RISK_LEVEL_COLORS,
  TREND_LABELS,
  SOURCE_LABELS,
  INSPECTION_TYPE_LABELS,
  type AiQualityPrediction,
  type QualityPredRequest,
} from '@/api/ai-extend';
import AiPredictionChart from '@/components/ai/AiPredictionChart.vue';
import { getProductList, type Product } from '@/api/product';
import { useTableApi } from '@/composables/useTableApi';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
const phoneDialogWidth =
  'calc(100vw - 24px - env(safe-area-inset-left, 0px) - env(safe-area-inset-right, 0px))';

const queryFilter = reactive({
  product_id: undefined as number | undefined,
  inspection_type: undefined as string | undefined,
  risk_level: undefined as string | undefined,
  is_acknowledged: undefined as boolean | undefined,
});
// 后端 ai_extend_handler::list_quality_predictions 以 json!({items,total,page,page_size}) 返回，
// 显式钉 listKey='items'，不依赖 detectList 的顺序探测。
const {
  data: items,
  loading,
  page,
  pageSize,
  total,
  refresh: load,
  setQueryParam,
} = useTableApi<AiQualityPrediction>({
  url: '/ai/quality-predictions',
  listKey: 'items',
  onError: (err: unknown) => {
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(t('aiExtend.qualityPrediction.loadListFailed'));
    }
  },
});

// 派生下拉选项（从 LABEL 字典生成 OPTIONS 数组，供 el-select 使用）
const INSPECTION_TYPE_OPTIONS = (Object.entries(INSPECTION_TYPE_LABELS) as [string, string][])
  .filter(([k]) => k !== 'all')
  .map(([value, label]) => ({ value, label }));
const RISK_LEVEL_OPTIONS = (Object.entries(RISK_LEVEL_LABELS) as [string, string][]).map(
  ([value, label]) => ({ value, label })
);

const dialogVisible = ref(false);
const form = reactive<QualityPredRequest>({
  product_id: undefined,
  inspection_type: 'all',
  window_days: 90,
});
const submitting = ref(false);

// 详情抽屉
const detailVisible = ref(false);
const detailModel = ref<AiQualityPrediction | null>(null);
function syncQueryParams() {
  setQueryParam('product_id', queryFilter.product_id);
  setQueryParam('inspection_type', queryFilter.inspection_type);
  setQueryParam('risk_level', queryFilter.risk_level);
  setQueryParam('is_acknowledged', queryFilter.is_acknowledged);
}

function handleSearch() {
  syncQueryParams();
  page.value = 1;
  load();
}

const productOptions = ref<Product[]>([]);

async function loadProductOptions() {
  try {
    const res = await getProductList({ page: 1, page_size: 100, status: 'active' });
    productOptions.value = res.data.items;
    logger.info('[quality-prediction] 物料选项加载成功', { count: res.data.items.length });
  } catch (e: unknown) {
    logger.error('[quality-prediction] 物料选项加载失败', e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('aiExtend.qualityPrediction.loadListFailed'));
    }
  }
}

function openCreate() {
  form.product_id = undefined;
  form.inspection_type = 'all';
  form.window_days = 90;
  dialogVisible.value = true;
  void loadProductOptions();
}

async function submitCreate() {
  if (form.product_id == null || form.product_id <= 0) {
    ElMessage.warning(t('aiExtend.qualityPrediction.productIdRequired'));
    return;
  }
  submitting.value = true;
  try {
    // 创建结果从 ApiResponse.data 读取。
    const resp = await createQualityPrediction({ ...form });
    const created = resp.data;
    ElMessage.success(
      t('aiExtend.qualityPrediction.predictSuccess', {
        risk: RISK_LEVEL_LABELS[created.response.risk_level],
        score: created.response.risk_score,
        trend:
          TREND_LABELS[created.response.trend as keyof typeof TREND_LABELS] ??
          created.response.trend,
      })
    );
    dialogVisible.value = false;
    page.value = 1;
    await load();
    showDetail(items.value[0]);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('message.createFailed'));
    }
  } finally {
    submitting.value = false;
  }
}

async function handleAck(row: AiQualityPrediction) {
  try {
    await acknowledgeQualityPrediction(row.id);
    ElMessage.success(t('aiExtend.qualityPrediction.ackSuccess'));
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('aiExtend.qualityPrediction.ackFailed'));
    }
  }
}

async function handleDelete(row: AiQualityPrediction) {
  await ElMessageBox.confirm(
    t('aiExtend.qualityPrediction.confirmDelete', {
      name: row.product_id ?? t('aiExtend.qualityPrediction.global'),
    }),
    t('message.confirmTitle'),
    { type: 'warning' }
  );
  try {
    await deleteQualityPrediction(row.id);
    ElMessage.success(t('aiExtend.qualityPrediction.deleted'));
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('message.deleteFailed'));
    }
  }
}

function showDetail(row: AiQualityPrediction) {
  detailModel.value = row;
  detailVisible.value = true;
  void refreshDetail(row.id);
}

// 详情回源（getQualityPrediction）
async function refreshDetail(id: number) {
  try {
    const res = await getQualityPrediction(id);
    if (res) detailModel.value = res;
  } catch (error) {
    logger.error(t('aiExtend.qualityPrediction.detailFailed'), error);
  }
}

// ===== 批量预测 =====
const batchCreateVisible = ref(false);
const batchSaving = ref(false);

const MAX_BATCH_ROWS = 20;

interface QualityBatchRow {
  product_id: number | undefined;
  inspection_type: string;
  window_days: number;
  errors: { product_id?: string; inspection_type?: string };
}

const createQualityBatchRow = (): QualityBatchRow => ({
  product_id: undefined,
  inspection_type: '',
  window_days: 90,
  errors: {},
});

const qualityBatchRows = ref<QualityBatchRow[]>([
  createQualityBatchRow(),
  createQualityBatchRow(),
  createQualityBatchRow(),
]);
const qualityBatchGeneralError = ref('');

const openBatchCreate = () => {
  qualityBatchRows.value = [
    createQualityBatchRow(),
    createQualityBatchRow(),
    createQualityBatchRow(),
  ];
  qualityBatchGeneralError.value = '';
  if (!productOptions.value.length) void loadProductOptions();
  batchCreateVisible.value = true;
};

const addQualityBatchRow = () => {
  qualityBatchGeneralError.value = '';
  qualityBatchRows.value = [...qualityBatchRows.value, createQualityBatchRow()];
};

const copyQualityBatchRow = () => {
  qualityBatchGeneralError.value = '';
  const last = qualityBatchRows.value[qualityBatchRows.value.length - 1] ?? createQualityBatchRow();
  qualityBatchRows.value = [
    ...qualityBatchRows.value,
    {
      product_id: last.product_id,
      inspection_type: last.inspection_type,
      window_days: last.window_days,
      errors: {},
    },
  ];
};

const removeQualityBatchRow = (index: number) => {
  qualityBatchGeneralError.value = '';
  const next = qualityBatchRows.value.filter((_, i) => i !== index);
  qualityBatchRows.value = next.length ? next : [createQualityBatchRow()];
};

const validateQualityBatchRows = (): boolean => {
  qualityBatchGeneralError.value = '';
  if (!qualityBatchRows.value.length) {
    qualityBatchGeneralError.value = t('aiExtend.qualityPrediction.batchAtLeastOneRow');
    return false;
  }
  if (qualityBatchRows.value.length > MAX_BATCH_ROWS) {
    qualityBatchGeneralError.value = t('aiExtend.qualityPrediction.batchMaxRows', {
      count: MAX_BATCH_ROWS,
    });
    return false;
  }
  let valid = true;
  qualityBatchRows.value.forEach((row, index) => {
    row.errors = {};
    if (!row.product_id || row.product_id <= 0) {
      row.errors.product_id = t('aiExtend.qualityPrediction.batchRowRequired', {
        row: index + 1,
        field: t('aiExtend.qualityPrediction.batchProductId'),
      });
      valid = false;
    }
    if (!row.inspection_type) {
      row.errors.inspection_type = t('aiExtend.qualityPrediction.batchRowRequired', {
        row: index + 1,
        field: t('aiExtend.qualityPrediction.batchInspectionType'),
      });
      valid = false;
    }
  });
  return valid;
};

const mapQualityBatchRows = (): QualityPredRequest[] =>
  qualityBatchRows.value.map(row => {
    const request: QualityPredRequest = {
      product_id: row.product_id ?? undefined,
      inspection_type: row.inspection_type as QualityPredRequest['inspection_type'],
      window_days: row.window_days,
    };
    return request;
  });

async function handleBatchCreate() {
  if (!validateQualityBatchRows()) return;
  const requests = mapQualityBatchRows();
  batchSaving.value = true;
  try {
    const res = await batchCreateQualityPredictions(requests);
    ElMessage.success(
      t('aiExtend.qualityPrediction.batchDone', {
        succeeded: res.succeeded,
        failed: res.failed,
        total: res.total,
      })
    );
    batchCreateVisible.value = false;
    qualityBatchRows.value = [
      createQualityBatchRow(),
      createQualityBatchRow(),
      createQualityBatchRow(),
    ];
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('aiExtend.qualityPrediction.batchPredictFailed'));
    }
  } finally {
    batchSaving.value = false;
  }
}

// ===== 按产品查询 =====
const byProductVisible = ref(false);
const byProductLoading = ref(false);
const byProductId = ref(1);
const byProductItems = ref<AiQualityPrediction[]>([]);

function openByProduct() {
  byProductVisible.value = true;
  if (byProductItems.value.length === 0) void loadByProduct();
}

async function loadByProduct() {
  byProductLoading.value = true;
  try {
    const res = await getQualityPredictionListByProduct({
      product_id: byProductId.value,
      limit: 20,
    });
    byProductItems.value = res.items ?? [];
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('aiExtend.qualityPrediction.queryFailed'));
    }
  } finally {
    byProductLoading.value = false;
  }
}

function resetFilter() {
  queryFilter.product_id = undefined;
  queryFilter.inspection_type = undefined;
  queryFilter.risk_level = undefined;
  queryFilter.is_acknowledged = undefined;
  syncQueryParams();
  page.value = 1;
  load();
}

const ackOptions = computed(() => [
  { value: undefined, label: t('aiExtend.qualityPrediction.ackAll') },
  { value: false, label: t('aiExtend.qualityPrediction.ackPending') },
  { value: true, label: t('aiExtend.qualityPrediction.acknowledged') },
]);

const detailPeriods = computed(() => {
  if (!detailModel.value)
    return [] as { period: string; inspections: number; avg_qualification_rate: number }[];
  const json = detailModel.value.period_breakdown_json;
  if (Array.isArray(json))
    return json as { period: string; inspections: number; avg_qualification_rate: number }[];
  return [];
});

const detailIssues = computed(() => {
  if (!detailModel.value) return [] as { issue: string; count: number; percentage: number }[];
  const json = detailModel.value.top_issues_json;
  if (Array.isArray(json)) return json as { issue: string; count: number; percentage: number }[];
  return [];
});

const detailRecommendations = computed(() => {
  if (!detailModel.value) return [] as string[];
  const json = detailModel.value.recommendations_json;
  if (Array.isArray(json)) return json as string[];
  return [];
});
</script>

<template>
  <div class="qual-page" :class="{ 'qual-page--phone': isPhone }">
    <div class="page-header">
      <h2>{{ $t('aiExtend.qualityPrediction.listTitle') }}</h2>
      <div class="header-right">
        <el-button type="primary" @click="openCreate">{{
          $t('aiExtend.qualityPrediction.newPredict')
        }}</el-button>
        <el-button plain @click="openBatchCreate">{{
          $t('aiExtend.qualityPrediction.batchCreate')
        }}</el-button>
        <el-button plain @click="openByProduct">{{
          $t('aiExtend.qualityPrediction.queryByProduct')
        }}</el-button>
      </div>
    </div>

    <el-card class="filter-card">
      <el-form
        :inline="!isPhone"
        :label-position="isPhone ? 'top' : 'right'"
        :model="queryFilter"
        :aria-label="$t('aiExtend.qualityPrediction.filterAriaLabel')"
      >
        <el-form-item :label="$t('aiExtend.qualityPrediction.colProductId')">
          <NumericInput v-model="queryFilter.product_id" style="width: 140px" :min="1" />
        </el-form-item>
        <el-form-item :label="$t('aiExtend.qualityPrediction.colInspectionType')">
          <el-select v-model="queryFilter.inspection_type" clearable style="width: 140px">
            <el-option
              v-for="o in INSPECTION_TYPE_OPTIONS"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('aiExtend.qualityPrediction.colRiskLevel')">
          <el-select v-model="queryFilter.risk_level" clearable style="width: 140px">
            <el-option
              v-for="o in RISK_LEVEL_OPTIONS"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('aiExtend.qualityPrediction.colAckStatus')">
          <el-select v-model="queryFilter.is_acknowledged" clearable style="width: 140px">
            <el-option
              v-for="o in ackOptions"
              :key="String(o.value)"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleSearch">{{
            $t('aiExtend.qualityPrediction.query')
          }}</el-button>
          <el-button @click="resetFilter">{{ $t('aiExtend.qualityPrediction.reset') }}</el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card class="quality-table-card">
      <section v-if="isPhone" v-loading="loading" class="ai-mobile quality-list-mobile">
        <ul v-if="items.length" class="card-list">
          <li v-for="(row, index) in items" :key="index" class="card-item">
            <dl class="card-fields">
              <div>
                <dt>ID</dt>
                <dd>{{ row.id }}</dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colProductId') }}</dt>
                <dd>{{ row.product_id ?? $t('aiExtend.qualityPrediction.global') }}</dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colInspectionType') }}</dt>
                <dd>{{ INSPECTION_TYPE_LABELS[row.inspection_type] ?? row.inspection_type }}</dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colTotalInspections') }}</dt>
                <dd>{{ row.total_inspections }}</dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colAvgRate') }}</dt>
                <dd>{{ Number(row.avg_qualification_rate).toFixed(1) }}%</dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colRiskLevel') }}</dt>
                <dd>
                  <el-tag
                    :style="{
                      background: RISK_LEVEL_COLORS[row.risk_level],
                      color: 'var(--bx-bg-page)',
                      border: 'none',
                    }"
                    size="small"
                  >
                    {{ RISK_LEVEL_LABELS[row.risk_level] }} · {{ row.risk_score }}
                  </el-tag>
                </dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colTrend') }}</dt>
                <dd>
                  {{ TREND_LABELS[row.trend] ?? row.trend }} ({{
                    Number(row.trend_rate).toFixed(1)
                  }}pp)
                </dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colConfidence') }}</dt>
                <dd>{{ Number(row.confidence).toFixed(2) }}</dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colSource') }}</dt>
                <dd>
                  <el-tag :type="row.source === 'degraded' ? 'danger' : 'info'" size="small">
                    {{ SOURCE_LABELS[row.source as string] ?? row.source }}
                  </el-tag>
                </dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colAck') }}</dt>
                <dd>
                  <el-tag :type="row.is_acknowledged ? 'success' : 'warning'" size="small">
                    {{
                      row.is_acknowledged
                        ? $t('aiExtend.qualityPrediction.acknowledged')
                        : $t('aiExtend.qualityPrediction.ackPending')
                    }}
                  </el-tag>
                </dd>
              </div>
              <div>
                <dt>{{ $t('aiExtend.qualityPrediction.colTime') }}</dt>
                <dd>{{ new Date(row.created_at).toLocaleString('zh-CN') }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button size="small" @click="showDetail(row)">{{
                $t('aiExtend.qualityPrediction.detail')
              }}</el-button>
              <el-button
                v-if="!row.is_acknowledged"
                v-permission="'ai-quality-pred:approve'"
                type="success"
                size="small"
                @click="handleAck(row)"
                >{{ $t('aiExtend.qualityPrediction.ack') }}</el-button
              >
              <el-button
                v-permission="'ai-quality-pred:delete'"
                type="danger"
                size="small"
                @click="handleDelete(row)"
                >{{ $t('aiExtend.qualityPrediction.delete') }}</el-button
              >
            </div>
          </li>
        </ul>
        <el-empty v-else :description="t('components.v2Table.empty')" />
      </section>
      <el-table
        v-else
        v-loading="loading"
        :data="items"
        stripe
        border
        :aria-label="$t('aiExtend.qualityPrediction.tableAriaLabel')"
      >
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column
          prop="product_id"
          :label="$t('aiExtend.qualityPrediction.colProductId')"
          width="90"
        >
          <template #default="{ row }">{{
            row.product_id ?? $t('aiExtend.qualityPrediction.global')
          }}</template>
        </el-table-column>
        <el-table-column
          prop="inspection_type"
          :label="$t('aiExtend.qualityPrediction.colInspectionType')"
          width="100"
        >
          <template #default="{ row }">{{
            INSPECTION_TYPE_LABELS[row.inspection_type] ?? row.inspection_type
          }}</template>
        </el-table-column>
        <el-table-column
          prop="total_inspections"
          :label="$t('aiExtend.qualityPrediction.colTotalInspections')"
          width="100"
          align="right"
        />
        <el-table-column
          prop="avg_qualification_rate"
          :label="$t('aiExtend.qualityPrediction.colAvgRate')"
          width="120"
        >
          <template #default="{ row }"
            >{{ Number(row.avg_qualification_rate).toFixed(1) }}%</template
          >
        </el-table-column>
        <el-table-column
          prop="risk_level"
          :label="$t('aiExtend.qualityPrediction.colRiskLevel')"
          width="100"
        >
          <template #default="{ row }">
            <el-tag
              :style="{
                background: RISK_LEVEL_COLORS[row.risk_level],
                color: 'var(--bx-bg-page)',
                border: 'none',
              }"
              size="small"
            >
              {{ RISK_LEVEL_LABELS[row.risk_level] }} · {{ row.risk_score }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="trend"
          :label="$t('aiExtend.qualityPrediction.colTrend')"
          width="100"
        >
          <template #default="{ row }"
            >{{ TREND_LABELS[row.trend] ?? row.trend }} ({{
              Number(row.trend_rate).toFixed(1)
            }}pp)</template
          >
        </el-table-column>
        <el-table-column
          prop="confidence"
          :label="$t('aiExtend.qualityPrediction.colConfidence')"
          width="100"
        >
          <template #default="{ row }">{{ Number(row.confidence).toFixed(2) }}</template>
        </el-table-column>
        <el-table-column
          prop="source"
          :label="$t('aiExtend.qualityPrediction.colSource')"
          width="110"
        >
          <template #default="{ row }">
            <el-tag :type="row.source === 'degraded' ? 'danger' : 'info'" size="small">
              {{ SOURCE_LABELS[row.source as string] ?? row.source }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="is_acknowledged"
          :label="$t('aiExtend.qualityPrediction.colAck')"
          width="80"
        >
          <template #default="{ row }">
            <el-tag :type="row.is_acknowledged ? 'success' : 'warning'" size="small">
              {{
                row.is_acknowledged
                  ? $t('aiExtend.qualityPrediction.acknowledged')
                  : $t('aiExtend.qualityPrediction.ackPending')
              }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="created_at"
          :label="$t('aiExtend.qualityPrediction.colTime')"
          min-width="160"
        >
          <template #default="{ row }">{{
            new Date(row.created_at).toLocaleString('zh-CN')
          }}</template>
        </el-table-column>
        <el-table-column
          :label="$t('aiExtend.qualityPrediction.colAction')"
          width="200"
          fixed="right"
        >
          <template #default="{ row }">
            <el-button size="small" @click="showDetail(row)">{{
              $t('aiExtend.qualityPrediction.detail')
            }}</el-button>
            <el-button
              v-if="!row.is_acknowledged"
              v-permission="'ai-quality-pred:approve'"
              type="success"
              size="small"
              @click="handleAck(row)"
              >{{ $t('aiExtend.qualityPrediction.ack') }}</el-button
            >
            <el-button
              v-permission="'ai-quality-pred:delete'"
              type="danger"
              size="small"
              @click="handleDelete(row)"
              >{{ $t('aiExtend.qualityPrediction.delete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>
      <el-pagination
        v-if="!loading"
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :total="total"
        :page-sizes="[10, 20, 50, 100]"
        layout="total, sizes, prev, pager, next, jumper"
        :aria-label="$t('aiExtend.qualityPrediction.paginationAriaLabel')"
        style="margin-top: 16px; justify-content: flex-end"
      />
    </el-card>

    <!-- 创建弹窗 -->
    <el-dialog
      v-model="dialogVisible"
      :title="$t('aiExtend.qualityPrediction.createDialogTitle')"
      class="ai-dialog"
      :class="{ 'ai-dialog--phone': isPhone }"
      :width="isPhone ? phoneDialogWidth : '540px'"
      :aria-label="$t('aiExtend.qualityPrediction.createDialogAriaLabel')"
    >
      <el-form
        :model="form"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="$t('aiExtend.qualityPrediction.formAriaLabel')"
      >
        <el-form-item :label="$t('aiExtend.qualityPrediction.colProductId')" required>
          <el-select
            v-model="form.product_id"
            filterable
            clearable
            style="width: 100%"
            :placeholder="$t('aiExtend.qualityPrediction.productSelectPlaceholder')"
          >
            <el-option
              v-for="product in productOptions"
              :key="product.id"
              :label="`${product.product_code} ${product.product_name}`"
              :value="product.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('aiExtend.qualityPrediction.colInspectionType')">
          <el-select v-model="form.inspection_type" style="width: 100%">
            <el-option :label="$t('aiExtend.qualityPrediction.typeAll')" value="all" />
            <el-option :label="$t('aiExtend.qualityPrediction.typeIncoming')" value="incoming" />
            <el-option :label="$t('aiExtend.qualityPrediction.typeInprocess')" value="inprocess" />
            <el-option :label="$t('aiExtend.qualityPrediction.typeFinal')" value="final" />
            <el-option :label="$t('aiExtend.qualityPrediction.typeOutgoing')" value="outgoing" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('aiExtend.qualityPrediction.timeWindow')">
          <NumericInput v-model="form.window_days" :min="7" :max="365" />
          <span class="hint">{{ $t('aiExtend.qualityPrediction.timeWindowHint') }}</span>
        </el-form-item>
        <el-alert
          :title="$t('aiExtend.qualityPrediction.alertText')"
          type="info"
          :closable="false"
          show-icon
        />
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{
          $t('aiExtend.qualityPrediction.cancel')
        }}</el-button>
        <el-button type="primary" :loading="submitting" @click="submitCreate">{{
          $t('aiExtend.qualityPrediction.generate')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 详情抽屉 -->
    <el-drawer
      v-model="detailVisible"
      :title="$t('aiExtend.qualityPrediction.detailTitle')"
      class="ai-drawer"
      :class="{ 'ai-drawer--phone': isPhone }"
      :size="isPhone ? phoneDialogWidth : '60%'"
    >
      <template v-if="detailModel">
        <div class="detail-section">
          <dl v-if="isPhone" class="card-fields quality-detail-fields">
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colProductId') }}</dt>
              <dd>{{ detailModel.product_id ?? $t('aiExtend.qualityPrediction.global') }}</dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colInspectionType') }}</dt>
              <dd>
                {{
                  INSPECTION_TYPE_LABELS[detailModel.inspection_type] ?? detailModel.inspection_type
                }}
              </dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.detailTimeWindow') }}</dt>
              <dd>
                {{ detailModel.window_days }} {{ $t('aiExtend.qualityPrediction.detailUnitDays') }}
              </dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colTotalInspections') }}</dt>
              <dd>{{ detailModel.total_inspections }}</dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colAvgRate') }}</dt>
              <dd>{{ Number(detailModel.avg_qualification_rate).toFixed(1) }}%</dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colConfidence') }}</dt>
              <dd>
                <el-progress
                  :percentage="Math.round(Number(detailModel.confidence) * 100)"
                  :stroke-width="10"
                />
              </dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colRiskLevel') }}</dt>
              <dd>
                <el-tag
                  :style="{
                    background: RISK_LEVEL_COLORS[detailModel.risk_level],
                    color: 'var(--bx-bg-page)',
                    border: 'none',
                  }"
                >
                  {{ RISK_LEVEL_LABELS[detailModel.risk_level] }} · {{ detailModel.risk_score }}
                </el-tag>
              </dd>
            </div>
            <div>
              <dt>{{ $t('aiExtend.qualityPrediction.colTrend') }}</dt>
              <dd>
                {{ TREND_LABELS[detailModel.trend] }} ({{
                  Number(detailModel.trend_rate).toFixed(1)
                }}pp)
              </dd>
            </div>
          </dl>
          <el-descriptions v-else :column="2" border>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colProductId')">{{
              detailModel.product_id ?? $t('aiExtend.qualityPrediction.global')
            }}</el-descriptions-item>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colInspectionType')">
              {{
                INSPECTION_TYPE_LABELS[detailModel.inspection_type] ?? detailModel.inspection_type
              }}
            </el-descriptions-item>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.detailTimeWindow')"
              >{{ detailModel.window_days }}
              {{ $t('aiExtend.qualityPrediction.detailUnitDays') }}</el-descriptions-item
            >
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colTotalInspections')">{{
              detailModel.total_inspections
            }}</el-descriptions-item>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colAvgRate')">
              {{ Number(detailModel.avg_qualification_rate).toFixed(1) }}%
            </el-descriptions-item>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colConfidence')">
              <el-progress
                :percentage="Math.round(Number(detailModel.confidence) * 100)"
                :stroke-width="10"
              />
            </el-descriptions-item>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colRiskLevel')">
              <el-tag
                :style="{
                  background: RISK_LEVEL_COLORS[detailModel.risk_level],
                  color: 'var(--bx-bg-page)',
                  border: 'none',
                }"
              >
                {{ RISK_LEVEL_LABELS[detailModel.risk_level] }} · {{ detailModel.risk_score }}
              </el-tag>
            </el-descriptions-item>
            <el-descriptions-item :label="$t('aiExtend.qualityPrediction.colTrend')">
              {{ TREND_LABELS[detailModel.trend] }} ({{
                Number(detailModel.trend_rate).toFixed(1)
              }}pp)
            </el-descriptions-item>
          </el-descriptions>
        </div>

        <div class="detail-section">
          <div class="detail-section-title">{{ $t('aiExtend.qualityPrediction.trendChart') }}</div>
          <AiPredictionChart
            :period-breakdown="detailPeriods"
            :risk-score="detailModel.risk_score"
            :risk-level="detailModel.risk_level as 'low' | 'medium' | 'high'"
            :trend="detailModel.trend as 'up' | 'flat' | 'down' | 'nodata'"
          />
        </div>

        <div v-if="detailIssues.length" class="detail-section">
          <div class="detail-section-title">{{ $t('aiExtend.qualityPrediction.topIssues') }}</div>
          <section v-if="isPhone" class="ai-mobile quality-issues-mobile">
            <ul v-if="detailIssues.length" class="card-list">
              <li v-for="(row, index) in detailIssues" :key="index" class="card-item">
                <dl class="card-fields">
                  <div>
                    <dt>{{ $t('aiExtend.qualityPrediction.colIssue') }}</dt>
                    <dd>{{ row.issue }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('aiExtend.qualityPrediction.colCount') }}</dt>
                    <dd>{{ row.count }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('aiExtend.qualityPrediction.colPercentage') }}</dt>
                    <dd><el-progress :percentage="row.percentage" :stroke-width="8" /></dd>
                  </div>
                </dl>
              </li>
            </ul>
            <el-empty v-else :description="t('components.v2Table.empty')" />
          </section>
          <el-table
            v-else
            :data="detailIssues"
            size="small"
            border
            :aria-label="$t('aiExtend.qualityPrediction.issuesTableAriaLabel')"
          >
            <el-table-column prop="issue" :label="$t('aiExtend.qualityPrediction.colIssue')" />
            <el-table-column
              prop="count"
              :label="$t('aiExtend.qualityPrediction.colCount')"
              width="100"
            />
            <el-table-column
              prop="percentage"
              :label="$t('aiExtend.qualityPrediction.colPercentage')"
              width="200"
            >
              <template #default="{ row }">
                <el-progress :percentage="row.percentage" :stroke-width="8" />
              </template>
            </el-table-column>
          </el-table>
        </div>

        <div v-if="detailRecommendations.length" class="detail-section">
          <div class="detail-section-title">
            {{ $t('aiExtend.qualityPrediction.recommendations') }}
          </div>
          <el-alert
            v-for="(rec, idx) in detailRecommendations"
            :key="idx"
            :title="rec"
            type="warning"
            :closable="false"
            show-icon
            style="margin-bottom: 8px"
          />
        </div>
      </template>
    </el-drawer>

    <!-- 批量预测（batchCreateQualityPredictions，最多 20 条） -->
    <el-dialog
      v-model="batchCreateVisible"
      :title="$t('aiExtend.qualityPrediction.batchTitle')"
      class="ai-dialog"
      :class="{ 'ai-dialog--phone': isPhone }"
      :width="isPhone ? phoneDialogWidth : '760px'"
    >
      <div class="batch-toolbar">
        <el-button size="small" @click="addQualityBatchRow">{{
          $t('aiExtend.qualityPrediction.batchAddRow')
        }}</el-button>
        <el-button size="small" @click="copyQualityBatchRow">{{
          $t('aiExtend.qualityPrediction.batchCopyRow')
        }}</el-button>
        <span class="hint">{{ $t('aiExtend.qualityPrediction.batchPasteHint') }}</span>
      </div>
      <el-table
        :data="qualityBatchRows"
        border
        size="small"
        class="batch-table"
        :aria-label="$t('aiExtend.qualityPrediction.batchAria')"
      >
        <el-table-column type="index" label="#" width="48" align="center" />
        <el-table-column :label="$t('aiExtend.qualityPrediction.batchProductId')" min-width="150">
          <template #default="{ row }">
            <el-select
              v-model="row.product_id"
              filterable
              clearable
              :class="{ 'is-invalid': row.errors.product_id }"
              style="width: 100%"
              @change="row.errors.product_id = ''"
            >
              <el-option
                v-for="product in productOptions"
                :key="product.id"
                :label="`${product.product_code} ${product.product_name}`"
                :value="product.id"
              />
            </el-select>
            <div v-if="row.errors.product_id" class="batch-row-error">
              {{ row.errors.product_id }}
            </div>
          </template>
        </el-table-column>
        <el-table-column
          :label="$t('aiExtend.qualityPrediction.batchInspectionType')"
          min-width="130"
        >
          <template #default="{ row }">
            <el-select
              v-model="row.inspection_type"
              :class="{ 'is-invalid': row.errors.inspection_type }"
              style="width: 100%"
              @change="row.errors.inspection_type = ''"
            >
              <el-option
                v-for="option in INSPECTION_TYPE_OPTIONS"
                :key="option.value"
                :label="option.label"
                :value="option.value"
              />
            </el-select>
            <div v-if="row.errors.inspection_type" class="batch-row-error">
              {{ row.errors.inspection_type }}
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="$t('aiExtend.qualityPrediction.batchWindowDays')" min-width="120">
          <template #default="{ row }">
            <NumericInput v-model="row.window_days" :min="7" :max="365" />
          </template>
        </el-table-column>
        <el-table-column
          :label="$t('aiExtend.qualityPrediction.batchOperation')"
          width="76"
          align="center"
        >
          <template #default="{ $index }">
            <el-button link type="danger" size="small" @click="removeQualityBatchRow($index)">
              {{ $t('aiExtend.qualityPrediction.batchDeleteRow') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
      <div v-if="qualityBatchGeneralError" class="batch-row-error">
        {{ qualityBatchGeneralError }}
      </div>
      <template #footer>
        <el-button @click="batchCreateVisible = false">{{ $t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="batchSaving" @click="handleBatchCreate">{{
          $t('aiExtend.qualityPrediction.batchSubmit')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 按产品查询（getQualityPredictionListByProduct） -->
    <el-dialog
      v-model="byProductVisible"
      :title="$t('aiExtend.qualityPrediction.byProductHistoryTitle')"
      class="ai-dialog"
      :class="{ 'ai-dialog--phone': isPhone }"
      :width="isPhone ? phoneDialogWidth : '680px'"
    >
      <div class="toolbar" style="margin-bottom: 8px">
        <NumericInput v-model="byProductId" placeholder="产品 ID" :min="1" />
        <el-button type="primary" plain :loading="byProductLoading" @click="loadByProduct">
          查询
        </el-button>
      </div>
      <template v-if="byProductItems.length"
        ><section v-if="isPhone" class="ai-mobile quality-product-mobile">
          <ul v-if="byProductItems.length" class="card-list">
            <li v-for="(row, index) in byProductItems" :key="index" class="card-item">
              <dl class="card-fields">
                <div>
                  <dt>ID</dt>
                  <dd>{{ row.id }}</dd>
                </div>
                <div>
                  <dt>产品 ID</dt>
                  <dd>{{ row.product_id }}</dd>
                </div>
                <div>
                  <dt>检验类型</dt>
                  <dd>{{ row.inspection_type }}</dd>
                </div>
                <div>
                  <dt>风险等级</dt>
                  <dd>{{ row.risk_level }}</dd>
                </div>
                <div>
                  <dt>创建时间</dt>
                  <dd>{{ row.created_at || '-' }}</dd>
                </div>
              </dl>
            </li>
          </ul>
          <el-empty v-else :description="t('components.v2Table.empty')" />
        </section>
        <el-table v-else :data="byProductItems" border size="small" max-height="320">
          <el-table-column prop="id" label="ID" width="70" />
          <el-table-column prop="product_id" label="产品 ID" width="90" />
          <el-table-column prop="inspection_type" label="检验类型" width="110" />
          <el-table-column prop="risk_level" label="风险等级" width="100" />
          <el-table-column prop="created_at" label="创建时间" min-width="150">
            <template #default="{ row }">{{ row.created_at || '-' }}</template>
          </el-table-column>
        </el-table></template
      >
      <template #footer>
        <el-button @click="byProductVisible = false">关闭</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.qual-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.page-header h2 {
  margin: 0;
  font-size: 20px;
}
.header-right {
  display: flex;
  gap: 8px;
}
.filter-card {
  margin-bottom: 0;
}
.hint {
  margin-left: 8px;
  font-size: 12px;
  color: var(--bx-text-secondary);
}
.detail-section {
  margin-bottom: 20px;
}
.detail-section-title {
  font-size: 14px;
  font-weight: 600;
  margin-bottom: 8px;
  color: var(--bx-text-primary);
}

.card-list {
  display: grid;
  gap: 12px;
  padding: 0;
  margin: 0;
  list-style: none;
}
.card-item {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.card-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.card-fields > div {
  min-width: 0;
}
.card-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.card-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.card-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.batch-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.batch-table {
  width: 100%;
}
.batch-row-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
.batch-table :deep(.el-input.is-invalid .el-input__wrapper),
.batch-table :deep(.el-select.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}
.ai-dialog--phone :deep(.batch-table .el-table__inner-wrapper),
.ai-dialog--phone :deep(.batch-table .el-table__body-wrapper) {
  min-width: 660px;
}

.ai-dialog--phone {
  display: flex;
  flex-direction: column;
  max-height: calc(
    100dvh - 24px - env(safe-area-inset-top, 0px) - env(safe-area-inset-bottom, 0px)
  );
  margin-top: calc(12px + env(safe-area-inset-top, 0px));
  margin-bottom: calc(12px + env(safe-area-inset-bottom, 0px));
}
.ai-dialog--phone :deep(.el-dialog__body) {
  min-height: 0;
  overflow-y: auto;
  overflow-wrap: anywhere;
}
.ai-dialog--phone :deep(.el-dialog__header),
.ai-dialog--phone :deep(.el-dialog__footer) {
  flex-shrink: 0;
}
.ai-dialog--phone :deep(.el-dialog__footer) {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.ai-dialog--phone :deep(.el-button),
.ai-drawer--phone :deep(.el-button) {
  min-width: 44px;
  min-height: 44px;
  margin-left: 0;
  white-space: normal;
}

.qual-page {
  min-width: 0;
  max-width: 100%;
}
.qual-page--phone .page-header {
  align-items: stretch;
  flex-direction: column;
  gap: 12px;
}
.qual-page--phone .header-right {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.qual-page--phone :deep(.el-button) {
  min-width: 44px;
  min-height: 44px;
  margin-left: 0;
  white-space: normal;
}
.qual-page--phone .filter-card :deep(.el-input),
.qual-page--phone .filter-card :deep(.el-select) {
  width: 100% !important;
}
.qual-page--phone :deep(.el-input__wrapper),
.qual-page--phone :deep(.el-select__wrapper) {
  min-height: 44px;
}
.qual-page--phone :deep(.el-pagination) {
  flex-wrap: wrap;
  row-gap: 12px;
  justify-content: flex-start !important;
}
.qual-page--phone :deep(.el-pagination button),
.qual-page--phone :deep(.el-pager li) {
  min-width: 44px;
  min-height: 44px;
}
.qual-page--phone .filter-card :deep(.el-form-item:last-child .el-form-item__content) {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.ai-drawer--phone {
  max-height: calc(100dvh - env(safe-area-inset-top, 0px) - env(safe-area-inset-bottom, 0px));
  margin-top: env(safe-area-inset-top, 0px);
  margin-bottom: env(safe-area-inset-bottom, 0px);
}
.ai-drawer--phone :deep(.el-drawer__body) {
  min-height: 0;
  overflow-y: auto;
  overflow-wrap: anywhere;
}
.ai-drawer--phone :deep(.el-drawer__header) {
  flex-shrink: 0;
}
.ai-dialog--phone .toolbar {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 8px;
}
</style>
