<!--
  quality-standards/index.vue - 质量标准管理
  D05 ：接入 useI18n，所有硬编码中文迁移到 locales/zh-CN.ts + en-US.ts
-->
<template>
  <div class="quality-standards-page">
    <div class="page-header">
      <h2 class="page-title">{{ $t('qualityStandards.title') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="openDialog()">
          <el-icon><Plus /></el-icon>
          {{ $t('qualityStandards.create') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.QUALITY_STANDARD_EXPORT" @click="handleExport">
          <el-icon><Download /></el-icon>
          {{ $t('qualityStandards.export') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover">
      <div class="filter-container">
        <el-input
          v-model="listQuery.keyword"
          :placeholder="$t('qualityStandards.filter.keywordPlaceholder')"
          style="width: 200px"
          clearable
          @clear="handleSearch"
          @keyup.enter="handleSearch"
        />
        <!-- 状态筛选词表与后端权威集合同源（详见 api/quality.ts::QualityStandard.status 注释）：
             draft/approved/rejected/active/archived。发布态落 master_data::ACTIVE="active"
             （quality_standard_service.rs），published 为后端从不产出的幽灵值，
             文案复用 status.published（"已发布"，语义即发布动作后的状态）。
             rejected 用本命名空间的 status.rejected 键（中英双侧已登记）。 -->
        <el-select
          v-model="listQuery.status"
          :placeholder="$t('qualityStandards.filter.statusPlaceholder')"
          clearable
          style="width: 120px"
        >
          <el-option :label="$t('qualityStandards.status.draft')" value="draft" />
          <el-option :label="$t('qualityStandards.status.approved')" value="approved" />
          <el-option :label="$t('qualityStandards.status.rejected')" value="rejected" />
          <el-option :label="$t('qualityStandards.status.published')" value="active" />
          <el-option :label="$t('qualityStandards.status.archived')" value="archived" />
        </el-select>
        <!-- 类型筛选词表对齐后端写入方文档口径 product/process（quality_standard_handler.rs）；
             safety/environmental 为后端词表外自造值（DDL 无 CHECK、服务层仅缺省 general，
             quality_standard_service.rs），选了只会筛出空列表，已移除。 -->
        <el-select
          v-model="listQuery.standard_type"
          :placeholder="$t('qualityStandards.filter.typePlaceholder')"
          clearable
          style="width: 120px"
        >
          <el-option :label="$t('qualityStandards.type.product')" value="product" />
          <el-option :label="$t('qualityStandards.type.process')" value="process" />
        </el-select>
        <el-button type="primary" @click="handleSearch">
          <el-icon><Search /></el-icon>
          {{ $t('qualityStandards.filter.search') }}
        </el-button>
      </div>

      <el-table
        v-loading="loading"
        :data="list"
        stripe
        :aria-label="$t('qualityStandards.table.ariaLabel')"
      >
        <el-table-column
          prop="standard_code"
          :label="$t('qualityStandards.table.standardCode')"
          width="140"
        />
        <el-table-column
          prop="standard_name"
          :label="$t('qualityStandards.table.standardName')"
          min-width="220"
        />
        <el-table-column prop="standard_type" :label="$t('qualityStandards.table.type')" width="90">
          <template #default="{ row }">
            {{ getTypeLabel(row.standard_type) }}
          </template>
        </el-table-column>
        <el-table-column prop="version" :label="$t('qualityStandards.table.version')" width="70" />
        <el-table-column
          prop="status"
          :label="$t('qualityStandards.table.status')"
          width="90"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="statusTypeMap[row.status]" size="small">
              {{ getStatusLabel(row.status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="created_by"
          :label="$t('qualityStandards.table.createdBy')"
          width="105"
        />
        <el-table-column
          prop="approved_by"
          :label="$t('qualityStandards.table.approvedBy')"
          width="105"
        />
        <el-table-column
          prop="created_at"
          :label="$t('qualityStandards.table.createdAt')"
          width="178"
        >
          <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
        </el-table-column>
        <el-table-column
          :label="$t('qualityStandards.table.operation')"
          width="260"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="openDialog(row)">{{
              $t('qualityStandards.table.edit')
            }}</el-button>
            <el-button
              v-if="row.status === 'draft'"
              type="success"
              link
              size="small"
              @click="handleApprove(row)"
              >{{ $t('qualityStandards.table.approve') }}</el-button
            >
            <el-button
              v-if="row.status === 'approved'"
              type="warning"
              link
              size="small"
              @click="handlePublish(row)"
              >{{ $t('qualityStandards.table.publish') }}</el-button
            >
            <!-- 发布行后端落值为 active（quality_standard_service.rs），
                 原判定 'published' 永不命中致归档按钮从不渲染；归档端点守卫即
                 approved/active 两态（service:377），与此处条件一致 -->
            <el-button
              v-if="row.status === 'active'"
              type="info"
              link
              size="small"
              @click="handleArchive(row)"
              >{{ $t('qualityStandards.table.archive') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft'"
              type="danger"
              link
              size="small"
              @click="handleDelete(row)"
              >{{ $t('qualityStandards.table.delete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-container">
        <el-pagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="$t('qualityStandards.table.paginationAriaLabel')"
          @size-change="handleSizeChange"
          @current-change="handlePageChange"
        />
      </div>
    </el-card>

    <el-dialog
      v-model="dialogVisible"
      :title="
        form.id
          ? $t('qualityStandards.dialog.editTitle')
          : $t('qualityStandards.dialog.createTitle')
      "
      :width="isPhone ? '95%' : '700px'"
      :aria-label="
        form.id
          ? $t('qualityStandards.dialog.editAriaLabel')
          : $t('qualityStandards.dialog.createAriaLabel')
      "
    >
      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="$t('qualityStandards.dialog.formAriaLabel')"
      >
        <el-form-item :label="$t('qualityStandards.dialog.standardCode')" prop="standard_code">
          <el-input
            v-model="form.standard_code"
            :disabled="!!form.id"
            :placeholder="$t('qualityStandards.dialog.standardCodePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('qualityStandards.dialog.standardName')" prop="standard_name">
          <el-input
            v-model="form.standard_name"
            :placeholder="$t('qualityStandards.dialog.standardNamePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('qualityStandards.dialog.type')" prop="standard_type">
          <!-- 可提交取值仅后端文档口径 product/process（quality_standard_handler.rs）；
               safety/environmental 为自造词表已移除，存量 general 行原样展示不猜（见 getTypeLabel） -->
          <el-select
            v-model="form.standard_type"
            :placeholder="$t('qualityStandards.dialog.typePlaceholder')"
            style="width: 100%"
          >
            <el-option :label="$t('qualityStandards.type.product')" value="product" />
            <el-option :label="$t('qualityStandards.type.process')" value="process" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('qualityStandards.dialog.version')" prop="version">
          <el-input
            v-model="form.version"
            :placeholder="$t('qualityStandards.dialog.versionPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('qualityStandards.dialog.content')" prop="content">
          <el-input
            v-model="form.content"
            type="textarea"
            :rows="6"
            :placeholder="$t('qualityStandards.dialog.contentPlaceholder')"
          />
        </el-form-item>
        <el-form-item
          :label="$t('qualityStandards.dialog.toleranceSource')"
          prop="tolerance_source"
        >
          <el-select
            v-model="form.tolerance_source"
            clearable
            :placeholder="$t('qualityStandards.dialog.toleranceSourcePlaceholder')"
            style="width: 100%"
          >
            <el-option
              v-for="option in QUALITY_TOLERANCE_SOURCES"
              :key="option.value"
              :label="$t(option.labelKey)"
              :value="option.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item
          :label="$t('qualityStandards.dialog.detectionMethod')"
          prop="detection_method"
        >
          <el-input
            v-model="form.detection_method"
            :placeholder="$t('qualityStandards.dialog.detectionMethodPlaceholder')"
          />
        </el-form-item>
        <el-form-item
          :label="$t('qualityStandards.dialog.deltaETolerance')"
          prop="delta_e_tolerance"
        >
          <NumericInput
            v-model="toleranceForm.delta_e_tolerance"
            :min="0"
            :precision="2"
            :clear-value="null"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item
          :label="$t('qualityStandards.dialog.weightTolerance')"
          prop="weight_tolerance"
        >
          <NumericInput
            v-model="toleranceForm.weight_tolerance"
            :min="0"
            :precision="2"
            :clear-value="null"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="$t('qualityStandards.dialog.widthTolerance')" prop="width_tolerance">
          <NumericInput
            v-model="toleranceForm.width_tolerance"
            :min="0"
            :precision="2"
            :clear-value="null"
            style="width: 100%"
          />
        </el-form-item>
        <!-- 附件录入项已整体移除：后端实体无 attachments 列、create/update DTO 均不接收
             （models/quality_standard.rs；quality_standard_handler.rs/57-68），
             原录入读取恒空、提交即被 serde 丢弃，属纯假字段，不再提供入口。 -->
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{
          $t('qualityStandards.dialog.cancel')
        }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="handleSubmit">{{
          $t('qualityStandards.dialog.confirm')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { PERMISSIONS } from '@/constants/permissions';
import { QUALITY_TOLERANCE_SOURCES } from '@/constants/quality-tolerance';
import { computed, ref, reactive } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import { Plus, Download, Search } from '@element-plus/icons-vue';
import NumericInput from '@/components/NumericInput.vue';
import {
  createQualityStandard,
  updateQualityStandard,
  deleteQualityStandard,
  approveQualityStandard,
  publishQualityStandard,
  archiveQualityStandard,
  type QualityStandard,
} from '@/api/quality-standards';
// V15  修复（Batch 475d）：导出改用后端带水印 xlsx 接口
// 后端 GET /quality-standards/export 已就绪（含异步审计日志 + 水印）
import { exportFromBackend } from '@/utils/export';
import { formatDateTime } from '@/utils';
import { useTableApi } from '@/composables/useTableApi';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// ：listQuery 仅保留筛选字段，page/page_size 交给 useTableApi 管理
const listQuery = reactive({
  keyword: '',
  status: '',
  standard_type: '',
});

// ：接入 useTableApi，消除手写 list/total/listLoading/fetchData 重复
// useTableApi 自动管理分页状态、数据加载，自动 watch page/pageSize 变化触发重载
// getQualityStandardList 返回 ApiResponse<QualityStandard[]>（{ data: T[], total: number }），
// useTableApi detectList 支持 data 字段、detectTotal 支持 res 外层 total，已兼容
const {
  data: list,
  total,
  loading,
  page,
  pageSize,
  refresh: fetchData,
  setQueryParam,
} = useTableApi<QualityStandard>({
  url: '/quality-standards',
  onError: (err: unknown) => {
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(
        (err instanceof Error ? err.message : String(err)) ||
          t('qualityStandards.message.loadFailed')
      );
    }
  },
});

// ：同步 listQuery 筛选条件到 useTableApi.queryParams
const syncQueryParams = () => {
  setQueryParam('keyword', listQuery.keyword || undefined);
  setQueryParam('status', listQuery.status || undefined);
  setQueryParam('standard_type', listQuery.standard_type || undefined);
};

// ：搜索/重置统一入口：同步筛选条件 + 回到首页 + 拉取
const handleSearch = () => {
  syncQueryParams();
  page.value = 1;
  fetchData();
};

// ：分页（useTableApi 自动 watch page/pageSize 变化触发重载）
const handlePageChange = (p: number) => {
  page.value = p;
};

const handleSizeChange = (s: number) => {
  pageSize.value = s;
  page.value = 1;
};

// D05 ：typeMap/statusMap 改为函数，使 t() 在每次渲染时响应式求值
// 类型词表 = 后端文档口径 product/process（quality_standard_handler.rs）；
// 存量行可能为服务层缺省 general（quality_standard_service.rs），
// 词表外值原样展示、不猜默认（safety/environmental 自造项已移除）。
const getTypeLabel = (type: string) => {
  const labels: Record<string, string> = {
    product: t('qualityStandards.type.product'),
    process: t('qualityStandards.type.process'),
  };
  return labels[type] || type;
};

// 状态词表 = 后端流转端点实际落值集合：
// draft/approved/rejected（models/status/quality_dyeing.rs，
// service:128/314/351）、active（发布落 master_data::ACTIVE，
// general.rs，service:417）、archived（归档落 master_data::ARCHIVED，
// general.rs，service:384）。published 为后端从不写入的幽灵值已剔除；
// 词表外存量值原样展示、不兜底成默认状态。
const getStatusLabel = (status: string) => {
  const labels: Record<string, string> = {
    draft: t('qualityStandards.status.draft'),
    approved: t('qualityStandards.status.approved'),
    rejected: t('qualityStandards.status.rejected'),
    // 发布态文案「已发布」，对应后端落值 active（locales 键名沿用 published 语义一致）
    active: t('qualityStandards.status.published'),
    archived: t('qualityStandards.status.archived'),
  };
  return labels[status] || status;
};

const statusTypeMap: Record<string, string> = {
  draft: 'info',
  approved: 'warning',
  rejected: 'danger',
  active: 'success',
  archived: 'info',
};

const dialogVisible = ref(false);
const formRef = ref<FormInstance>();
const submitLoading = ref(false);
const form = reactive<Partial<QualityStandard>>({
  id: undefined,
  standard_code: '',
  standard_name: '',
  version: '1.0',
  standard_type: 'product',
  content: '',
  tolerance_source: null,
  detection_method: null,
});

const toleranceForm = reactive({
  delta_e_tolerance: null as number | null,
  weight_tolerance: null as number | null,
  width_tolerance: null as number | null,
});

const toDecimalNumber = (value: string | null | undefined): number | null => {
  if (value === null || value === undefined || value === '') return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
};

const resetToleranceForm = () => {
  toleranceForm.delta_e_tolerance = null;
  toleranceForm.weight_tolerance = null;
  toleranceForm.width_tolerance = null;
};

const rules: FormRules = {
  standard_code: [
    {
      required: true,
      message: t('qualityStandards.validation.standardCodeRequired'),
      trigger: 'blur',
    },
  ],
  standard_name: [
    {
      required: true,
      message: t('qualityStandards.validation.standardNameRequired'),
      trigger: 'blur',
    },
  ],
  standard_type: [
    {
      required: true,
      message: t('qualityStandards.validation.typeRequired'),
      trigger: 'change',
    },
  ],
  version: [
    { required: true, message: t('qualityStandards.validation.versionRequired'), trigger: 'blur' },
  ],
  content: [
    { required: true, message: t('qualityStandards.validation.contentRequired'), trigger: 'blur' },
  ],
};

const openDialog = (row?: QualityStandard) => {
  if (row) {
    Object.assign(form, row);
    toleranceForm.delta_e_tolerance = toDecimalNumber(row.delta_e_tolerance);
    toleranceForm.weight_tolerance = toDecimalNumber(row.weight_tolerance);
    toleranceForm.width_tolerance = toDecimalNumber(row.width_tolerance);
  } else {
    Object.assign(form, {
      id: undefined,
      standard_code: '',
      standard_name: '',
      version: '1.0',
      standard_type: 'product',
      content: '',
      tolerance_source: null,
      detection_method: null,
    });
    resetToleranceForm();
  }
  dialogVisible.value = true;
};

const handleSubmit = async () => {
  if (!formRef.value) return;
  await formRef.value.validate(async valid => {
    if (!valid) return;

    submitLoading.value = true;
    try {
      if (form.id) {
        // 后端 UpdateQualityStandardRequest 只认 standard_name/standard_type/content/status/remark
        // 与五键允差三态字段；standard_code/version 等键直传会被 serde 静默丢弃。
        await updateQualityStandard(form.id, {
          standard_name: form.standard_name,
          standard_type: form.standard_type,
          content: form.content,
          tolerance_source: form.tolerance_source || null,
          detection_method: form.detection_method || null,
          delta_e_tolerance: toleranceForm.delta_e_tolerance,
          weight_tolerance: toleranceForm.weight_tolerance,
          width_tolerance: toleranceForm.width_tolerance,
        });
      } else {
        // 创建载荷按 CreateQualityStandardPayload 逐键构造（类型键为 standard_type，
        // quality_standard_handler.rs；实体上不存在的 type/status 等键提交即被丢弃）。
        // standard_code 空串必须省略键：服务层按 is_none() 区分自动生成/手工码
        // （quality_standard_service.rs），空串会落手工分支存成空码。
        const standardName = form.standard_name;
        if (standardName === undefined) {
          // validate() 已拦下必填缺失；这里只让类型收敛到后端要求的非空值
          return;
        }
        await createQualityStandard({
          standard_code: form.standard_code || undefined,
          standard_name: standardName,
          standard_type: form.standard_type,
          version: form.version,
          content: form.content,
          tolerance_source: form.tolerance_source || undefined,
          detection_method: form.detection_method || undefined,
          delta_e_tolerance: toleranceForm.delta_e_tolerance ?? undefined,
          weight_tolerance: toleranceForm.weight_tolerance ?? undefined,
          width_tolerance: toleranceForm.width_tolerance ?? undefined,
        });
      }
      ElMessage.success(t('qualityStandards.message.operationSuccess'));
      dialogVisible.value = false;
      fetchData();
    } catch (error: unknown) {
      //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('qualityStandards.message.operationFailed')
        );
      }
    } finally {
      submitLoading.value = false;
    }
  });
};

const handleDelete = async (row: QualityStandard) => {
  try {
    await ElMessageBox.confirm(
      t('qualityStandards.message.deleteConfirm'),
      t('qualityStandards.message.deleteConfirmTitle'),
      { type: 'warning' }
    );
    await deleteQualityStandard(row.id);
    ElMessage.success(t('qualityStandards.message.deleteSuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(error))
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('qualityStandards.message.deleteFailed')
        );
      }
  }
};

const handleApprove = async (row: QualityStandard) => {
  try {
    await ElMessageBox.confirm(
      t('qualityStandards.message.approveConfirm'),
      t('qualityStandards.message.approveConfirmTitle'),
      { type: 'warning' }
    );
    await approveQualityStandard(row.id);
    ElMessage.success(t('qualityStandards.message.approveSuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(error))
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('qualityStandards.message.approveFailed')
        );
      }
  }
};

const handlePublish = async (row: QualityStandard) => {
  try {
    await ElMessageBox.confirm(
      t('qualityStandards.message.publishConfirm'),
      t('qualityStandards.message.publishConfirmTitle'),
      {
        type: 'warning',
      }
    );
    await publishQualityStandard(row.id);
    ElMessage.success(t('qualityStandards.message.publishSuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(error))
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('qualityStandards.message.publishFailed')
        );
      }
  }
};

const handleArchive = async (row: QualityStandard) => {
  try {
    await ElMessageBox.confirm(
      t('qualityStandards.message.archiveConfirm'),
      t('qualityStandards.message.archiveConfirmTitle'),
      { type: 'warning' }
    );
    await archiveQualityStandard(row.id);
    ElMessage.success(t('qualityStandards.message.archiveSuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(error))
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('qualityStandards.message.archiveFailed')
        );
      }
  }
};

// 导出 Excel（V15  修复 Batch 475d）
// 规则 3：导出统一使用 xlsx 格式（禁止 CSV 作为最终交付格式）
// 改为调用后端 GET /quality-standards/export，后端注入水印 + 异步审计日志
// 传入当前筛选条件：standard_type / status 与后端 QualityStandardQuery 同名（quality_standard_handler.rs）
const handleExport = async () => {
  await exportFromBackend(
    '/quality-standards/export',
    {
      standard_type: listQuery.standard_type || undefined,
      status: listQuery.status || undefined,
    },
    'quality_standards_export'
  );
};
</script>

<style scoped>
.quality-standards-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}
.page-title {
  font-size: 20px;
  font-weight: 600;
  color: var(--bx-text-primary);
  margin: 0;
}
.filter-container {
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
}
.pagination-container {
  display: flex;
  justify-content: flex-end;
  margin-top: 16px;
}

@media (max-width: 767px) {
  .quality-standards-page {
    padding: 12px;
  }
}
</style>
