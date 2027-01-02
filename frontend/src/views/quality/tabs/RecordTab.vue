<!--
  RecordTab.vue - 检验记录 Tab（V2Table 迁移版）
  ----------------------------------------------------------------
  迁移说明（2026-06-16 P2-1 PR-5）：
  - 替换 el-table 为 V2Table 组件（基于 el-table-v2 的虚拟滚动通用组件）
  - 使用 useTableApi composable 接管分页/loading/重试
  - 保留原交互：page-header / 8 列表 / 结果 el-tag / 查看按钮 /
                    inject('qualityActions') openRecordDialog / openCreate /
                    handleExport (Batch 475d：改用后端 xlsx 导出) / handlePrint (新窗口) /
                    defineExpose({ fetchRecords }) / logger
  - 路径：/production/quality-inspection/records
  D05  Group B：接入 useI18n
-->
<template>
  <div class="record-tab">
    <div class="page-header">
      <h2 class="page-title">{{ t('quality.recordTab.pageTitle') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="openCreate">
          <el-icon><Plus /></el-icon>
          {{ t('quality.recordTab.createButton') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.QUALITY_INSPECTION_READ" @click="handlePrint">
          <el-icon><Printer /></el-icon>
          {{ t('quality.recordTab.printButton') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.QUALITY_INSPECTION_EXPORT" @click="handleExport">
          <el-icon><Download /></el-icon>
          {{ t('quality.recordTab.exportButton') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover">
      <el-form
        class="filter-form"
        :inline="!isPhone"
        :aria-label="t('quality.recordTab.filterAria')"
      >
        <el-form-item :label="t('quality.recordTab.colInspectionType')">
          <el-select v-model="filters.inspection_type" clearable style="width: 150px">
            <el-option
              v-for="item in inspectionTypeOptions"
              :key="item.value"
              :label="item.label"
              :value="item.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('quality.recordTab.colResult')">
          <el-select v-model="filters.inspection_result" clearable style="width: 120px">
            <el-option
              v-for="item in resultFilterOptions"
              :key="item.value"
              :label="item.label"
              :value="item.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('quality.recordTab.colProduct')">
          <el-select v-model="filters.product_id" filterable clearable style="width: 180px">
            <el-option
              v-for="item in productOptions"
              :key="item.value"
              :label="item.label"
              :value="item.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('quality.recordTab.colDyeLotNo')">
          <el-input v-model="filters.batch_no" clearable style="width: 160px" />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="applyFilters">{{ t('common.search') }}</el-button>
          <el-button @click="resetFilters">{{ t('common.reset') }}</el-button>
        </el-form-item>
      </el-form>

      <!-- 手机端：质检记录单列卡片，标签/名称与桌面 columns 同源 -->
      <section v-if="isPhone" v-loading="loading" class="record-mobile">
        <ul class="card-list" :aria-label="t('quality.recordTab.filterAria')">
          <li v-for="(row, index) in data" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('quality.recordTab.colRecordNo') }}</dt>
                <dd>{{ row.inspection_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.recordTab.colInspectionType') }}</dt>
                <dd>{{ inspectionTypeLabel(row.inspection_type) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.recordTab.colProduct') }}</dt>
                <dd>{{ productName(row.product_id) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.recordTab.colDyeLotNo') }}</dt>
                <dd>{{ row.dye_lot_no || row.batch_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.recordTab.colInspectionDate') }}</dt>
                <dd>
                  {{ row.inspection_date ? formatDateOnly(String(row.inspection_date)) : '' }}
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.recordTab.colInspector') }}</dt>
                <dd>{{ formatInspectorName(row) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.recordTab.colResult') }}</dt>
                <dd>
                  <el-tag :type="resultTagType(row.inspection_result)" size="small">
                    {{ resultLabel(row.inspection_result) }}
                  </el-tag>
                </dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="handleView(row)">
                {{ t('quality.recordTab.buttonView') }}
              </el-button>
              <el-button
                v-permission="PERMISSIONS.QUALITY_INSPECTION_DELETE"
                type="danger"
                plain
                :loading="deletingId === row.id"
                :disabled="deletingId !== null"
                @click="handleDelete(row)"
              >
                {{ t('quality.recordTab.buttonDelete') }}
              </el-button>
            </div>
          </li>
        </ul>
        <el-empty
          v-if="!loading && data.length === 0"
          :description="
            loadError
              ? t('quality.recordTab.messageFetchFailed')
              : t('quality.recordTab.messageEmptyRecords')
          "
        >
          <el-button v-if="loadError" type="primary" @click="retryRecords">{{
            t('quality.recordTab.buttonRetry')
          }}</el-button>
        </el-empty>
        <ElPagination
          v-if="!loading && !loadError"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, next"
          @current-change="handlePageChange"
          @size-change="handleSizeChange"
        />
      </section>

      <el-empty
        v-if="!isPhone && loadError"
        :description="t('quality.recordTab.messageFetchFailed')"
      >
        <el-button type="primary" @click="retryRecords">{{
          t('quality.recordTab.buttonRetry')
        }}</el-button>
      </el-empty>
      <V2Table
        v-if="!isPhone && !loadError"
        :columns="columns"
        :data="data"
        :loading="loading"
        :page="page"
        :page-size="pageSize"
        :total="total"
        :height="600"
        @page-change="handlePageChange"
        @size-change="handleSizeChange"
      />
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { formatDateOnly } from '@/utils';
/**
 * 检验记录 Tab（V2Table 迁移版）
 * - V2Table：基于 el-table-v2 的虚拟滚动通用组件
 * - useTableApi：通用数据 composable（分页/loading/重试）
 * 保留原交互：page-header / 8 列表 / 结果 el-tag / 查看按钮 /
 *           inject('qualityActions') openRecordDialog / openCreate /
 *           handleExport (Batch 475d：改用后端 xlsx 导出) / handlePrint (新窗口) /
 *           defineExpose({ fetchRecords }) / logger
 */
import { computed, h, inject, onMounted, reactive, watch } from 'vue';
import { PERMISSIONS } from '@/constants/permissions';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElTag, ElButton, ElPagination } from 'element-plus';
import { Plus, Download, Printer } from '@element-plus/icons-vue';
import { useTableApi } from '@/composables/useTableApi';
import { useBreakpoint } from '@/composables/useBreakpoint';
import V2Table from '@/components/V2Table/index.vue';
import type { ColumnDef } from '@/components/V2Table/types';
import { deleteQualityRecord, type QualityRecord, type QualityRecordView } from '@/api/quality';
import { ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { isDialogDismissal } from '@/utils/monitor';
import { withDirectives, ref } from 'vue';
import { permission } from '@/directives/permission';
import { useQualityLookups } from '../composables/useQualityLookups';
import {
  QUALITY_INSPECTION_TYPE_LABEL_KEY,
  QUALITY_INSPECTION_TYPE_VALUES,
} from '@/constants/quality-inspection-type';
import {
  QUALITY_INSPECTION_SOURCE_LABEL_KEY,
  QUALITY_RECORD_RESULT_LABEL_KEY,
  QUALITY_RECORD_RESULT_TAG_TYPE,
  QUALITY_RECORD_RESULT_VALUES,
  isQualityRecordResult,
  type QualityRecordResultValue,
} from '@/constants/quality-inspection-record';
import { logger } from '@/utils/logger';
import { escapeHtml } from '@/utils/print';
// V15  修复（Batch 475d）：导出改用后端带水印 xlsx 接口
// 后端 GET /production/quality-inspection/records/export 已就绪（含异步审计日志 + 水印）
import { exportFromBackend } from '@/utils/export';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// 父组件注入：openRecordDialog(row | null)
const actions = inject<{
  openRecordDialog: (row: QualityRecord | null) => void;
}>('qualityActions');

// 检验记录列表（由 useTableApi 接管分页/loading/重试）
const loadError = ref(false);
const { data, loading, page, pageSize, total, refresh, setQueryParam } =
  useTableApi<QualityRecordView>({
    url: '/production/quality-inspection/records',
    onError: () => {
      loadError.value = true;
    },
  });
// 任一次成功取数即清除失败标记；终态失败由 onError 置位并呈现可重试空态
watch(data, () => {
  loadError.value = false;
});

// 记录表只存产品 id，产品名称按主数据翻（与父页面共用同一份缓存）；
// 检验人姓名使用后端富化的 inspector_name，未指派显示占位。
const { load: loadLookups, productName, productOptions } = useQualityLookups();

const formatInspectorName = (row: QualityRecordView): string => row.inspector_name ?? '-';

// 筛选条件与后端 RecordQuery 一一对应；下拉取值全部来自 constants 词表
const filters = reactive({
  inspection_type: '',
  inspection_result: '',
  product_id: undefined as number | undefined,
  batch_no: '',
});

// 可选的检验类型 = 四个稳定码 + 委外回仓自动写入的来源标识（库里确有这类记录，必须能筛出来）
const inspectionTypeOptions = computed(() => [
  ...QUALITY_INSPECTION_TYPE_VALUES.map(value => ({
    value,
    label: t(QUALITY_INSPECTION_TYPE_LABEL_KEY[value]),
  })),
  ...Object.entries(QUALITY_INSPECTION_SOURCE_LABEL_KEY).map(([value, key]) => ({
    value,
    label: t(key),
  })),
]);

const resultFilterOptions = computed(() =>
  QUALITY_RECORD_RESULT_VALUES.map(value => ({
    value,
    label: t(QUALITY_RECORD_RESULT_LABEL_KEY[value]),
  }))
);

function syncFilters() {
  setQueryParam('inspection_type', filters.inspection_type || undefined);
  setQueryParam('inspection_result', filters.inspection_result || undefined);
  setQueryParam('product_id', filters.product_id ?? undefined);
  setQueryParam('batch_no', filters.batch_no.trim() || undefined);
  page.value = 1;
  refresh();
}

const applyFilters = () => syncFilters();

const resetFilters = () => {
  filters.inspection_type = '';
  filters.inspection_result = '';
  filters.product_id = undefined;
  filters.batch_no = '';
  syncFilters();
};

// 检验类型：四个稳定码 + 委外回仓自动记录的来源标识，词表外原样展示
const inspectionTypeLabel = (value: string): string => {
  const typeKey = (QUALITY_INSPECTION_TYPE_VALUES as string[]).includes(value)
    ? QUALITY_INSPECTION_TYPE_LABEL_KEY[value as keyof typeof QUALITY_INSPECTION_TYPE_LABEL_KEY]
    : QUALITY_INSPECTION_SOURCE_LABEL_KEY[value];
  return typeKey ? t(typeKey) : value;
};

// 检验结论：取值词表见 constants/quality-inspection-record（库里落的是中文稳定值）
const resultLabel = (value: string): string => {
  if (isQualityRecordResult(value)) return t(QUALITY_RECORD_RESULT_LABEL_KEY[value]);
  logger.warn(t('quality.qualityLog.recordResultOffVocab'), {
    inspection_result: value,
  });
  return value;
};

const resultTagType = (value: string): 'success' | 'danger' | 'warning' =>
  isQualityRecordResult(value)
    ? QUALITY_RECORD_RESULT_TAG_TYPE[value as QualityRecordResultValue]
    : 'warning';

/**
 * 列定义
 * - 列名与后端出参字段一致：单号是 inspection_no，产品与检验人按主数据翻名称
 * - 结果列：el-tag 三色映射（合格→success, 不合格→danger, 待检/越界→warning）
 * - 操作列：查看按钮（fixed right）
 */
const columns: ColumnDef<QualityRecordView>[] = [
  { key: 'inspection_no', title: t('quality.recordTab.colRecordNo'), width: 180, fixed: 'left' },
  {
    key: 'inspection_type',
    title: t('quality.recordTab.colInspectionType'),
    width: 120,
    formatter: (row: QualityRecordView) => inspectionTypeLabel(row.inspection_type),
  },
  {
    key: 'product_id',
    title: t('quality.recordTab.colProduct'),
    minWidth: 150,
    flexGrow: 1,
    formatter: (row: QualityRecordView) => productName(row.product_id),
  },
  {
    key: 'dye_lot_no',
    title: t('quality.recordTab.colDyeLotNo'),
    width: 140,
    formatter: (row: QualityRecordView) => row.dye_lot_no ?? row.batch_no ?? '',
  },
  { key: 'inspection_date', title: t('quality.recordTab.colInspectionDate'), width: 120 },
  {
    key: 'inspector_id',
    title: t('quality.recordTab.colInspector'),
    width: 100,
    formatter: (row: QualityRecordView) => formatInspectorName(row),
  },
  {
    key: 'inspection_result',
    title: t('quality.recordTab.colResult'),
    width: 100,
    align: 'center',
    renderCell: (row: QualityRecordView) => {
      const type = resultTagType(row.inspection_result);
      const text = resultLabel(row.inspection_result);
      return h(ElTag, { type, size: 'small' }, () => text);
    },
  },
  {
    key: '__actions__',
    title: t('quality.recordTab.colActions'),
    width: 220,
    fixed: 'right',
    renderCell: (row: QualityRecordView) =>
      h('div', [
        h(
          ElButton,
          { type: 'primary', link: true, size: 'small', onClick: () => handleView(row) },
          () => t('quality.recordTab.buttonView')
        ),
        withDirectives(
          h(
            ElButton,
            {
              type: 'danger',
              link: true,
              size: 'small',
              loading: deletingId.value === row.id,
              disabled: deletingId.value !== null,
              onClick: () => handleDelete(row),
            },
            () => t('quality.recordTab.buttonDelete')
          ),
          [[permission, PERMISSIONS.QUALITY_INSPECTION_DELETE]]
        ),
      ]),
  },
];

// 分页变化
const handlePageChange = (newPage: number) => {
  page.value = newPage;
};

const handleSizeChange = (newSize: number) => {
  pageSize.value = newSize;
};

// 打开新建对话框
const openCreate = () => {
  actions?.openRecordDialog(null);
};

// 查看检验记录（  P1-1 修复：接入 openRecordDialog 显示详情，替代占位 ElMessage.info）
const handleView = (row: QualityRecord) => {
  actions?.openRecordDialog(row);
};

const deletingId = ref<number | null>(null);
const handleDelete = async (row: QualityRecord) => {
  if (deletingId.value !== null) return;
  deletingId.value = row.id;
  try {
    await ElMessageBox.confirm(
      t('quality.recordTab.confirmDelete', { no: row.inspection_no }),
      t('quality.recordTab.buttonDelete'),
      { type: 'warning' }
    );
    await deleteQualityRecord(row.id);
    logger.info(t('quality.recordTab.logDeleted'), { id: row.id });
    msg.deleteOk();
    if (data.value.length === 1 && page.value > 1) {
      page.value -= 1;
    }
    await refresh();
  } catch (error) {
    if (isDialogDismissal(error)) return;
    logger.error(t('quality.recordTab.logDeleteFailed'), error);
    msg.deleteFail();
  } finally {
    deletingId.value = null;
  }
};

// 导出 Excel（V15  修复 Batch 475d）
// 规则 3：导出统一使用 xlsx 格式（禁止 CSV 作为最终交付格式）
// 改为调用后端 GET /production/quality-inspection/records/export，后端注入水印 + 异步审计日志
// 当前页面无筛选条件（前端未暴露 queryParams），导出全量数据
const handleExport = async () => {
  await exportFromBackend(
    '/production/quality-inspection/records/export',
    {},
    'quality_inspection_records_export'
  );
  logger.info(t('quality.recordTab.messageExported'));
};

// 构造打印表格行 HTML（与列表同口径：单号/类型文案/产品名称/检验人名称/结论文案）
const buildPrintRows = (): string => {
  return data.value
    .map(
      item => `
    <tr>
      <td>${escapeHtml(item.inspection_no)}</td><td>${escapeHtml(inspectionTypeLabel(item.inspection_type))}</td>
      <td>${escapeHtml(productName(item.product_id))}</td><td>${escapeHtml(item.dye_lot_no ?? item.batch_no ?? '')}</td>
      <td>${escapeHtml(item.inspection_date)}</td><td>${escapeHtml(formatInspectorName(item))}</td>
      <td>${escapeHtml(resultLabel(item.inspection_result))}</td>
    </tr>
  `
    )
    .join('');
};

// 打印
const handlePrint = () => {
  const printWindow = window.open('', '_blank');
  if (!printWindow) {
    ElMessage.error(t('quality.recordTab.messageCannotOpenPrintWindow'));
    return;
  }
  const rows = buildPrintRows();
  const printDate = new Date().toISOString().split('T')[0];
  const totalCount = data.value.length;
  printWindow.document
    .write(`<html><head><meta charset="utf-8"><title>${t('quality.recordTab.print.title')}</title>
    <style>@media print{@page{size:landscape;}}body{font-family:"Microsoft YaHei",sans-serif;font-size:12px;}h1{text-align:center;}table{width:100%;border-collapse:collapse;margin-top:12px;}th,td{border:1px solid var(--bx-text-primary);padding:6px 8px;}th{background:var(--bx-bg-subtle);}.meta{text-align:center;color:var(--bx-text-regular);font-size:12px;}</style></head><body>
    <h1>${t('quality.recordTab.print.headerTitle')}</h1><div class="meta">${t('quality.recordTab.print.dateLabel')}: ${printDate} | ${t('quality.recordTab.print.totalLabel')} ${totalCount} ${t('quality.recordTab.print.totalUnit')}</div>
    <table><thead><tr><th>${t('quality.recordTab.print.colRecordNo')}</th><th>${t('quality.recordTab.print.colInspectionType')}</th><th>${t('quality.recordTab.print.colProduct')}</th><th>${t('quality.recordTab.print.colDyeLotNo')}</th><th>${t('quality.recordTab.print.colInspectionDate')}</th><th>${t('quality.recordTab.print.colInspector')}</th><th>${t('quality.recordTab.print.colResult')}</th></tr></thead><tbody>${rows}</tbody></table></body></html>`);
  printWindow.document.close();
  printWindow.onload = () => printWindow.print();
  logger.info(t('quality.recordTab.messagePrintGenerated'));
};

const retryRecords = (): void => {
  loadError.value = false;
  refresh().catch(() => {
    // 终态失败已由 onError 记日志并置位失败态，这里只防未捕获的 Promise 拒绝
  });
};

// 组件挂载时获取数据（主数据名称先取齐，否则产品/检验人两列只能显示 ID）
onMounted(() => {
  void loadLookups();
  refresh();
});

// 暴露给父组件调用（兼容外部刷新接口）
defineExpose({ fetchRecords: refresh });
</script>

<style scoped>
.record-tab {
  padding: 0;
}
.page-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 16px;
}
.page-title {
  margin: 0;
  font-size: 20px;
  font-weight: 600;
  color: var(--bx-text-primary);
}
.header-actions {
  display: flex;
  gap: 8px;
}

.record-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.record-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.record-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.record-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.record-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.record-mobile .field-emphasis dd {
  font-weight: 500;
}

.record-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.record-mobile .card-actions .el-button {
  margin: 0;
}
</style>
