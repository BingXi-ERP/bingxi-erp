<!--
  StandardTab.vue - 质量标准 Tab
  来源：原 quality/index.vue 中 质量标准 tab 内容
  拆分日期：2026-06-15 B3-4
  D05  Group B：接入 useI18n
-->
<template>
  <div class="standard-tab">
    <div class="page-header">
      <h2 class="page-title">{{ t('quality.standardTab.pageTitle') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="openCreate">
          <el-icon><Plus /></el-icon>
          {{ t('quality.standardTab.createButton') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.QUALITY_STANDARD_READ" @click="handlePrint">
          <el-icon><Printer /></el-icon>
          {{ t('quality.standardTab.printButton') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.QUALITY_STANDARD_EXPORT" @click="handleExport">
          <el-icon><Download /></el-icon>
          {{ t('quality.standardTab.exportButton') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover">
      <!-- 手机端：单列卡片，字段与动作与桌面表格等价 -->
      <section v-if="isPhone" v-loading="loading" class="standard-mobile">
        <ul class="card-list" :aria-label="t('quality.standardTab.tableAriaLabel')">
          <li v-for="(row, index) in standards" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('quality.standardTab.colStandardCode') }}</dt>
                <dd>{{ row.standard_code }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colStandardName') }}</dt>
                <dd>{{ row.standard_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colType') }}</dt>
                <dd>{{ getTypeLabel(row.standard_type) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colVersion') }}</dt>
                <dd>{{ row.version }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colStatus') }}</dt>
                <dd>
                  <el-tag :type="getStatusType(row.status)" size="small">
                    {{ getStatusLabel(row.status) }}
                  </el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colCreatedBy') }}</dt>
                <dd>{{ row.created_by }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colApprovedBy') }}</dt>
                <dd>{{ row.approved_by }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quality.standardTab.colApprovedAt') }}</dt>
                <dd>{{ row.approved_at || '-' }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="handleView(row)">
                {{ t('quality.standardTab.buttonView') }}
              </el-button>
              <el-button v-if="row.status !== 'draft'" @click="emit('openHistory', row)">
                {{ t('quality.standardTab.buttonVersionHistory') }}
              </el-button>
              <el-button
                v-if="row.status === 'draft'"
                v-permission="PERMISSIONS.QUALITY_STANDARD_UPDATE"
                @click="openEdit(row)"
              >
                {{ t('quality.standardTab.buttonEdit') }}
              </el-button>
              <el-button
                v-if="row.status === 'draft'"
                type="success"
                @click="emit('openApprove', row)"
              >
                {{ t('quality.standardTab.buttonApprove') }}
              </el-button>
              <el-button
                v-if="row.status === 'approved'"
                type="warning"
                @click="handlePublish(row)"
              >
                {{ t('quality.standardTab.buttonPublish') }}
              </el-button>
              <el-button
                v-if="row.status === 'draft'"
                v-permission="PERMISSIONS.QUALITY_STANDARD_DELETE"
                type="danger"
                plain
                @click="handleDelete(row)"
              >
                {{ t('quality.standardTab.buttonDelete') }}
              </el-button>
            </div>
          </li>
        </ul>
        <el-empty
          v-if="!loading && standards.length === 0"
          :description="
            loadError
              ? t('quality.standardTab.messageFetchFailed')
              : t('quality.standardTab.messageEmptyStandards')
          "
        >
          <el-button v-if="loadError" type="primary" @click="fetchStandards">{{
            t('quality.standardTab.buttonRetry')
          }}</el-button>
        </el-empty>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="loading"
        :data="standards"
        stripe
        :aria-label="t('quality.standardTab.tableAriaLabel')"
      >
        <el-table-column
          prop="standard_code"
          :label="t('quality.standardTab.colStandardCode')"
          width="140"
        />
        <el-table-column
          prop="standard_name"
          :label="t('quality.standardTab.colStandardName')"
          min-width="220"
        />
        <el-table-column prop="standard_type" :label="t('quality.standardTab.colType')" width="90">
          <template #default="{ row }">
            {{ getTypeLabel(row.standard_type) }}
          </template>
        </el-table-column>
        <el-table-column prop="version" :label="t('quality.standardTab.colVersion')" width="70" />
        <el-table-column
          prop="status"
          :label="t('quality.standardTab.colStatus')"
          width="90"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="getStatusType(row.status)" size="small">
              {{ getStatusLabel(row.status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="created_by"
          :label="t('quality.standardTab.colCreatedBy')"
          width="105"
        />
        <el-table-column
          prop="approved_by"
          :label="t('quality.standardTab.colApprovedBy')"
          width="105"
        />
        <el-table-column
          prop="approved_at"
          :label="t('quality.standardTab.colApprovedAt')"
          width="178"
        >
          <template #default="{ row }">
            {{ formatDateTime(row.approved_at) }}
          </template>
        </el-table-column>
        <el-table-column :label="t('quality.standardTab.colActions')" width="240" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="handleView(row)">{{
              t('quality.standardTab.buttonView')
            }}</el-button>
            <el-button
              v-if="row.status !== 'draft'"
              type="primary"
              link
              size="small"
              @click="emit('openHistory', row)"
              >{{ t('quality.standardTab.buttonVersionHistory') }}</el-button
            >
            <!-- P2-17 修复（ v2 复审）：编辑按钮补齐 v-permission -->
            <el-button
              v-if="row.status === 'draft'"
              v-permission="PERMISSIONS.QUALITY_STANDARD_UPDATE"
              type="primary"
              link
              size="small"
              @click="openEdit(row)"
              >{{ t('quality.standardTab.buttonEdit') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft'"
              type="success"
              link
              size="small"
              @click="emit('openApprove', row)"
              >{{ t('quality.standardTab.buttonApprove') }}</el-button
            >
            <el-button
              v-if="row.status === 'approved'"
              type="warning"
              link
              size="small"
              @click="handlePublish(row)"
              >{{ t('quality.standardTab.buttonPublish') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft'"
              v-permission="PERMISSIONS.QUALITY_STANDARD_DELETE"
              type="danger"
              link
              size="small"
              @click="handleDelete(row)"
              >{{ t('quality.standardTab.buttonDelete') }}</el-button
            >
          </template>
        </el-table-column>
        <!-- 显式空态/失败态：加载失败不再伪装成"暂无数据"，与列表页 C12 口径一致 -->
        <template #empty>
          <el-empty v-if="loadError" :description="t('quality.standardTab.messageFetchFailed')">
            <el-button type="primary" @click="fetchStandards">{{
              t('quality.standardTab.buttonRetry')
            }}</el-button>
          </el-empty>
          <el-empty v-else :description="t('quality.standardTab.messageEmptyStandards')" />
        </template>
      </el-table>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { PERMISSIONS } from '@/constants/permissions';
import { ref, computed, onMounted, defineEmits, inject } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus, Download, Printer } from '@element-plus/icons-vue';
import {
  deleteQualityStandard,
  getQualityStandard,
  publishQualityStandard,
  type QualityStandard,
} from '@/api/quality';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { escapeHtml } from '@/utils/print';
// V15  修复（Batch 475d）：导出改用后端带水印 xlsx 接口
// 后端 GET /quality-standards/export 已就绪（含异步审计日志 + 水印）
// 本 Tab 复用主质量标准页面的后端端点（getQualityStandardList 调用同一 /quality-standards 路由）
import { exportFromBackend } from '@/utils/export';
import { formatDateTime } from '@/utils';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const emit = defineEmits<{
  openApprove: [row: QualityStandard];
  openHistory: [row: QualityStandard];
}>();

const standards = ref<QualityStandard[]>([]);
const loading = ref(false);
const loadError = ref(false);

const actions = inject<{
  openStandardDialog: (row: QualityStandard | null) => void;
}>('qualityActions');

// 取值集合＝后端实际写入值（quality_standard_service.rs：draft:128 / approved:314 /
// rejected:351 / archived:384 / active:417，active 走 master_data::ACTIVE，general.rs）。
// 后端从不写 'published'（handler 文档注释过时），故不含它；词表外存量值原样直出不猜。
const getStatusLabel = (status: string) => {
  const map: Record<string, string> = {
    draft: t('quality.standardTab.statusDraft'),
    approved: t('quality.standardTab.statusApproved'),
    active: t('quality.standardTab.statusActive'),
    archived: t('quality.standardTab.statusArchived'),
    rejected: t('quality.standardTab.statusRejected'),
  };
  return map[status] || status;
};

// 取值词表（api/quality.ts::QualityStandard.standard_type）：product/process 为写入方文档口径
// （quality_standard_handler.rs），存量另有服务层缺省 general（service:122-125）；
// 列无 CHECK 约束，词表外值原样展示，不并入「工艺标准」。
const getTypeLabel = (type: string) => {
  if (type === 'product') return t('quality.standardTab.typeProduct');
  if (type === 'process') return t('quality.standardTab.typeProcess');
  return type;
};

const getStatusType = (status: string) => {
  const map: Record<string, string> = {
    draft: 'info',
    approved: 'warning',
    active: 'success',
    archived: 'info',
    rejected: 'danger',
  };
  return map[status] || 'info';
};

const fetchStandards = async () => {
  loading.value = true;
  try {
    const { getQualityStandardList } = await import('@/api/quality');
    const res = await getQualityStandardList();
    standards.value = res.data;
    loadError.value = false;
  } catch (error) {
    loadError.value = true;
    logAuxLoadFailure(t('quality.standardTab.messageFetchFailed'), error);
  } finally {
    loading.value = false;
  }
};

const openCreate = () => {
  actions?.openStandardDialog(null);
};

const openEdit = (row: QualityStandard) => {
  actions?.openStandardDialog(row);
};

const handleView = async (row: QualityStandard) => {
  try {
    const res = await getQualityStandard(row.id);
    actions?.openStandardDialog(res.data);
  } catch (error) {
    const err = error as Error;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(err.message || t('quality.standardTab.messageFetchDetailFailed'));
    }
  }
};

const handleDelete = async (row: QualityStandard) => {
  try {
    await ElMessageBox.confirm(
      t('quality.standardTab.messageDeleteConfirm'),
      t('quality.standardTab.messageDeleteConfirmTitle'),
      { type: 'warning' }
    );
    await deleteQualityStandard(row.id);
    ElMessage.success(t('quality.standardTab.messageDeleteSuccess'));
    await fetchStandards();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('quality.standardTab.messageDeleteFailed')
        );
      }
    }
  }
};

const handlePublish = async (row: QualityStandard) => {
  try {
    await ElMessageBox.confirm(
      t('quality.standardTab.messagePublishConfirm'),
      t('quality.standardTab.messagePublishTitle'),
      {
        type: 'warning',
      }
    );
    await publishQualityStandard(row.id);
    ElMessage.success(t('quality.standardTab.messagePublishSuccess'));
    fetchStandards();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      const err = error as Error;
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || t('quality.standardTab.messageOperationFailed'));
      }
    }
  }
};

// 导出 Excel（V15  修复 Batch 475d）
// 规则 3：导出统一使用 xlsx 格式（禁止 CSV 作为最终交付格式）
// 改为调用后端 GET /quality-standards/export，后端注入水印 + 异步审计日志
// 本 Tab 无独立筛选条件，导出全量数据
const handleExport = async () => {
  await exportFromBackend('/quality-standards/export', {}, 'quality_standards_export');
  logger.info(t('quality.standardTab.messageExported'));
};

// 构造打印表格行 HTML
const buildPrintRows = (): string => {
  return standards.value
    .map(
      item => `
    <tr>
      <td>${escapeHtml(item.standard_code)}</td><td>${escapeHtml(item.standard_name)}</td>
      <td>${escapeHtml(getTypeLabel(item.standard_type))}</td>
      <td>${escapeHtml(item.version)}</td><td>${escapeHtml(getStatusLabel(item.status))}</td>
      <td>${escapeHtml(item.created_by)}</td>
    </tr>
  `
    )
    .join('');
};

const handlePrint = () => {
  const printWindow = window.open('', '_blank');
  if (!printWindow) {
    ElMessage.error(t('quality.standardTab.messageCannotOpenPrintWindow'));
    return;
  }
  const rows = buildPrintRows();
  const printDate = new Date().toISOString().split('T')[0];
  const totalCount = standards.value.length;
  printWindow.document
    .write(`<html><head><meta charset="utf-8"><title>${t('quality.standardTab.print.title')}</title>
    <style>@media print{@page{size:landscape;}}body{font-family:"Microsoft YaHei",sans-serif;font-size:12px;}h1{text-align:center;}table{width:100%;border-collapse:collapse;margin-top:12px;}th,td{border:1px solid var(--bx-text-primary);padding:6px 8px;}th{background:var(--bx-bg-subtle);}.meta{text-align:center;color:var(--bx-text-regular);font-size:12px;}</style></head><body>
    <h1>${t('quality.standardTab.print.headerTitle')}</h1><div class="meta">${t('quality.standardTab.print.dateLabel')}: ${printDate} | ${t('quality.standardTab.print.totalLabel')} ${totalCount} ${t('quality.standardTab.print.totalUnit')}</div>
    <table><thead><tr><th>${t('quality.standardTab.print.colStandardCode')}</th><th>${t('quality.standardTab.print.colStandardName')}</th><th>${t('quality.standardTab.print.colType')}</th><th>${t('quality.standardTab.print.colVersion')}</th><th>${t('quality.standardTab.print.colStatus')}</th><th>${t('quality.standardTab.print.colCreatedBy')}</th></tr></thead><tbody>${rows}</tbody></table></body></html>`);
  printWindow.document.close();
  printWindow.onload = () => printWindow.print();
  logger.info(t('quality.standardTab.messagePrintGenerated'));
};

onMounted(() => {
  fetchStandards();
});

defineExpose({ fetchStandards });
</script>

<style scoped>
.standard-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.standard-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.standard-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.standard-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.standard-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.standard-mobile .field-emphasis dd {
  font-weight: 500;
}

.standard-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.standard-mobile .card-actions .el-button {
  margin: 0;
}
</style>
