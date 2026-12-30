<!--
  supplier/index.vue - 供应商管理主页
  P9-3 批次 E 样板 2 拆分：458 行 → ~200 行
  - SupplierList.vue: 列表 + 过滤 + 分页（P1-3-Batch-6 已拆）
  - SupplierDialog.vue: 新建/编辑/查看弹窗（本次拆）
  行为完全保持一致（仅结构重构）
-->
<template>
  <div class="supplier-page">
    <div class="page-header">
      <div class="header-left">
        <h1 class="page-title">{{ t('supplier.index.title') }}</h1>
        <el-breadcrumb separator="/">
          <el-breadcrumb-item :to="{ path: '/' }">{{
            t('supplier.index.breadcrumb.home')
          }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ t('supplier.index.breadcrumb.supplier') }}</el-breadcrumb-item>
        </el-breadcrumb>
      </div>
      <div class="header-actions">
        <!-- P2-10 修复（ v1 复审）：补齐 v-permission 按钮权限 -->
        <el-button v-permission="PERMISSIONS.SUPPLIER_CREATE" type="primary" @click="handleCreate">
          <el-icon><Plus /></el-icon>
          {{ t('supplier.index.button.create') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.SUPPLIER_READ" @click="handlePrint">
          <el-icon><Printer /></el-icon>
          {{ t('supplier.index.button.print') }}
        </el-button>
        <el-button
          v-permission="EXPORT_APPROVAL_REQUEST_PERMISSION_KEY"
          :loading="exportSubmitting"
          @click="handleExport"
        >
          <el-icon><Download /></el-icon>
          {{ t('supplier.index.button.export') }}
        </el-button>
        <!-- 按需触发资质到期预警扫描：白坯/染色布资质到期需提前处置，后端扫描只读不改库 -->
        <el-button
          v-permission="PERMISSIONS.SUPPLIER_QUALIFICATION_SCAN"
          :loading="qualificationScanning"
          @click="handleScanQualification"
        >
          <el-icon><Warning /></el-icon>
          {{ t('supplier.index.button.scanQualification') }}
        </el-button>
        <!-- 就地下载本人在本资源下已批准的导出（令牌随申请落库，批准后回到本页下载） -->
        <el-button
          v-permission="EXPORT_APPROVAL_REQUEST_PERMISSION_KEY"
          :loading="approvedDownloading"
          @click="handleDownloadMine"
        >
          <el-icon><Download /></el-icon>
          {{ t('exportApprovals.downloadMine') }}
        </el-button>
      </div>
    </div>

    <SupplierList
      :suppliers="suppliers"
      :total="total"
      :loading="loading"
      :query-params="{ ...queryParams, page, page_size: pageSize }"
      :dialog-mode="dialogMode"
      @search="handleSearch"
      @reset="handleReset"
      @update:query-params="handleQueryParamsUpdate"
      @add="handleAdd"
      @view="handleView"
      @edit="handleEdit"
      @delete="handleDelete"
    />

    <!-- 新增/编辑/查看对话框（表单权威源在本父组件；SupplierDialog 打开时向下快照同步） -->
    <SupplierDialog
      v-model:visible="dialogVisible"
      :title="dialogTitle"
      :mode="dialogMode"
      :form-data="formData"
      :submit-loading="submitLoading"
      @update:form-data="v => Object.assign(formData, v)"
      @close="resetForm"
      @submit="handleSubmit"
    />
  </div>
</template>

<script setup lang="ts">
import { isDialogDismissal } from '@/utils/monitor';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import SupplierList from './SupplierList.vue';
import SupplierDialog from './SupplierDialog.vue';
// 表单模型与空白态的单一定义（与 SupplierDialog 共用，禁止父子两处各写一份默认值）
import { emptySupplierFormData, type SupplierFormData } from './supplier-form';
import { ref, reactive, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus, Download, Printer, Warning } from '@element-plus/icons-vue';
import {
  deleteSupplier,
  updateSupplier,
  createSupplier,
  getSupplierById,
  scanSupplierQualificationWarnings,
  type Supplier,
  type SupplierQueryParams,
  type SupplierWritePayload,
} from '@/api/supplier';
import { EXPORT_APPROVAL_REQUEST_PERMISSION_KEY } from '@/constants/export-approval';
import { useExportApproval } from '@/composables/useExportApproval';
import { printData } from '@/utils/print';
import { logger } from '@/utils/logger';
import { useTableApi } from '@/composables/useTableApi';
//  ：引入权限码常量，与后端 suppliers 资源对齐
import { PERMISSIONS } from '@/constants/permissions';

const { t } = useI18n({ useScope: 'global' });

const submitLoading = ref(false);
const qualificationScanning = ref(false);
const dialogVisible = ref(false);
const isEdit = ref(false);
// SupplierList 通过 dialog-mode prop 接收的当前模式（add/edit/view）
const dialogMode = ref<'add' | 'edit' | 'view'>('add');

const queryParams = reactive({
  keyword: '',
  grade: '',
  status: '',
  // batch-13 P3 加工商筛选（后端 SupplierQueryParams.is_processor 真实支持）
  is_processor: undefined as boolean | undefined,
});

// ：接入 useTableApi，消除手写 suppliers/total/loading/fetchData 重复
// useTableApi 自动管理分页状态、数据加载，自动 watch page/pageSize 变化触发重载
const {
  data: suppliers,
  loading,
  total,
  page,
  pageSize,
  refresh: fetchData,
  setQueryParam,
} = useTableApi<Supplier>({
  url: '/purchase/suppliers',
  // 钉到后端真实键（supplier_service::list_suppliers → PaginatedResponse{ items, total, page, page_size }）
  listKey: 'items',
  onError: (err: unknown) => {
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(
        (err instanceof Error ? err.message : String(err)) ||
          t('supplier.index.message.fetchListFailed')
      );
    }
  },
});

// ：同步筛选条件到 useTableApi.queryParams 并刷新（SupplierList 仍通过 props 接收 queryParams）
const syncQueryParams = () => {
  setQueryParam('keyword', queryParams.keyword || undefined);
  setQueryParam('grade', queryParams.grade || undefined);
  setQueryParam('status', queryParams.status || undefined);
  // 原视图暴露了"类型"（供应商/加工商）下拉但从未同步——接入真实后端字段 is_processor
  setQueryParam('is_processor', queryParams.is_processor);
};

// ：搜索时先同步筛选条件再刷新
const handleSearch = () => {
  syncQueryParams();
  page.value = 1;
  fetchData();
};

// ：SupplierList 子组件分页变化时同步到 useTableApi 的 page/pageSize
// SupplierList 通过 update:query-params emit 包含 page/page_size 的 queryParams
const handleQueryParamsUpdate = (v: SupplierQueryParams) => {
  Object.assign(queryParams, v);
  if (v.page) page.value = v.page;
  if (v.page_size) pageSize.value = v.page_size;
};

// 表单数据由父组件（本文件）唯一持有：打开对话框前在本组件内同步完成
// 「重置空白 → 回填列表行数据」；SupplierDialog 只在打开时刻向下快照读取 props.formData，
// 不存在子组件旧快照异步回写覆盖父数据的时间窗（编辑弹窗可选字段不回填的竞态即源于该时间窗）。
const formData = reactive<SupplierFormData>(emptySupplierFormData());

const dialogTitle = computed(() =>
  isEdit.value ? t('supplier.index.dialog.editTitle') : t('supplier.index.dialog.createTitle')
);

const handleReset = () => {
  queryParams.keyword = '';
  queryParams.grade = '';
  queryParams.status = '';
  queryParams.is_processor = undefined;
  syncQueryParams();
  page.value = 1;
  fetchData();
};

/** 重置表单数据（权威源在父组件，空白态由 supplier-form 单一定义；子组件打开时向下快照同步） */
const resetForm = () => {
  // 先清空上一行残留的后端列（grade_score/status/is_enabled 等），
  // 否则 Object.assign(formData, emptySupplierFormData()) 只覆盖表单列，
  // 旧行的评估派生列会混入下一张单据的提交 payload。
  for (const key of Object.keys(formData)) {
    delete (formData as Record<string, unknown>)[key];
  }
  Object.assign(formData, emptySupplierFormData());
};

const handleCreate = () => {
  resetForm();
  isEdit.value = false;
  dialogMode.value = 'add';
  dialogVisible.value = true;
};

const handleAdd = () => {
  handleCreate();
};

const handleView = (row: Supplier) => {
  resetForm();
  Object.assign(formData, row);
  isEdit.value = false;
  dialogMode.value = 'view';
  dialogVisible.value = true;
};

const handleEdit = (row: Supplier) => {
  resetForm();
  Object.assign(formData, row);
  isEdit.value = true;
  dialogMode.value = 'edit';
  dialogVisible.value = true;
};

const handleDelete = async (row: Supplier) => {
  try {
    await ElMessageBox.confirm(
      t('supplier.index.message.deleteConfirm', { name: row.supplier_name }),
      t('supplier.index.message.deleteTitle'),
      { type: 'warning' }
    );
    await deleteSupplier(row.id);
    // refresh 会重新取回 items 与 total；失败时向上抛错，禁止先弹成功再静默刷新。
    await fetchData();
    ElMessage.success(t('supplier.index.message.deleteSuccess'));
  } catch (error: unknown) {
    if (!isDialogDismissal(error) && !isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('supplier.index.message.deleteFailed')
      );
    }
  }
};

const handleSubmit = async () => {
  submitLoading.value = true;
  try {
    // 按后端 CreateSupplierRequest/UpdateSupplierRequest 的字段白名单构造 payload：
    // supplier_code 由后端取号生成；grade_score 是评估派生列；二者均不写入。
    // contact_email 落库列为 contact_email，但 DTO 入参字段名为 email。
    // 空串的 Option<String> 校验字段（简称/信用代码）整体省略，避免撞 422 或写入空值。
    const payload: SupplierWritePayload = {
      supplier_name: formData.supplier_name,
      registered_address: formData.registered_address,
      legal_representative: formData.legal_representative,
      registered_capital: formData.registered_capital,
      bank_name: formData.bank_name,
      bank_account: formData.bank_account,
      contact_phone: formData.contact_phone,
      grade: formData.grade || undefined,
      status: formData.status,
      ...(formData.supplier_short_name
        ? { supplier_short_name: formData.supplier_short_name }
        : {}),
      ...(formData.credit_code ? { credit_code: formData.credit_code } : {}),
      ...(formData.supplier_type ? { supplier_type: formData.supplier_type } : {}),
      ...(formData.business_address ? { business_address: formData.business_address } : {}),
      ...(formData.taxpayer_type ? { taxpayer_type: formData.taxpayer_type } : {}),
      ...(formData.fax ? { fax: formData.fax } : {}),
      ...(formData.website ? { website: formData.website } : {}),
      ...(formData.main_business ? { main_business: formData.main_business } : {}),
      ...(formData.remarks ? { remarks: formData.remarks } : {}),
      ...(formData.contact_email ? { email: formData.contact_email } : {}),
    };
    const saved = isEdit.value
      ? await updateSupplier(formData.id!, payload)
      : await createSupplier(payload);
    const savedId = saved.data?.id;
    if (savedId === undefined) {
      throw new Error(t('supplier.index.message.gradeVerifyFailed'));
    }
    // 二次回读落库值：等级由独立列 grade 保存，写成功不等于字段已落库，
    // 只有详情回读与提交值一致才允许提示保存成功。
    if (payload.grade !== undefined) {
      const detail = await getSupplierById(savedId);
      if (detail.data?.grade !== payload.grade) {
        throw new Error(t('supplier.index.message.gradeVerifyFailed'));
      }
    }
    await fetchData();
    dialogVisible.value = false;
    ElMessage.success(
      t(
        isEdit.value
          ? 'supplier.index.message.updateSuccess'
          : 'supplier.index.message.createSuccess'
      )
    );
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('supplier.index.message.operationFailed')
      );
    }
  } finally {
    submitLoading.value = false;
  }
};

// 供应商清单属敏感导出：后端 GET /purchase/suppliers/export 以 download_token 做
// fail-closed 审批令牌校验，直连必 403。导出按钮改为提交审批申请（useExportApproval
// 统一入口，参数形状由 constants/export-approval 注册表收敛），estimated_rows 传当前
// 筛选命中总数。批准后由「下载我的导出」按钮在本页就地下载（downloadApprovedExport
// 拉取本人该资源下可用令牌申请，不再集中到审批页下载）。
const { exportSubmitting, requestExport, approvedDownloading, downloadApprovedExport } =
  useExportApproval();
const handleExport = () =>
  requestExport(
    'supplier',
    {
      keyword: queryParams.keyword,
      grade: queryParams.grade,
      status: queryParams.status,
      is_processor: queryParams.is_processor,
    },
    total.value
  );
const handleDownloadMine = () => downloadApprovedExport('supplier');

/** 资质到期预警扫描：调用后端按需扫描并回显命中条数（成功失败都显式提示） */
const handleScanQualification = async () => {
  qualificationScanning.value = true;
  try {
    const res = (await scanSupplierQualificationWarnings()) as unknown as { data?: unknown[] };
    const count = Array.isArray(res?.data) ? res.data.length : 0;
    ElMessage.success(t('supplier.index.message.qualificationScanSuccess', { count }));
  } catch (error) {
    logger.error(t('supplier.index.message.qualificationScanLogFailed'), error);
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('supplier.index.message.qualificationScanFailed'));
    }
  } finally {
    qualificationScanning.value = false;
  }
};

const handlePrint = () => {
  printData({
    title: t('supplier.index.print.title'),
    resourceType: 'supplier',
    documentKey: 'supplier',
    columns: [
      {
        key: 'supplier_code',
        title: t('supplier.index.print.column.supplierCode'),
        width: '100px',
      },
      { key: 'supplier_name', title: t('supplier.index.print.column.supplierName') },
      {
        key: 'contact_phone',
        title: t('supplier.index.print.column.contactPhone'),
        width: '120px',
      },
      { key: 'grade', title: t('supplier.index.print.column.grade'), width: '60px' },
      { key: 'supplier_type', title: t('supplier.index.print.column.type'), width: '80px' },
      {
        key: 'status',
        title: t('supplier.index.print.column.status'),
        width: '60px',
        formatter: v =>
          v === 'active'
            ? t('supplier.index.print.statusActive')
            : t('supplier.index.print.statusInactive'),
      },
    ],
    data: suppliers.value as unknown as Record<string, unknown>[],
  });
};
</script>

<style scoped>
.supplier-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  margin-bottom: 24px;
}
.header-left .page-title {
  font-size: 28px;
  font-weight: 600;
  color: var(--bx-text-primary);
  margin: 0 0 12px 0;
}
.header-actions {
  display: flex;
  gap: 12px;
}
.filter-card {
  margin-bottom: 20px;
}
.table-card {
  margin-bottom: 20px;
}
.pagination-wrapper {
  margin-top: 20px;
  display: flex;
  justify-content: flex-end;
}

@media (max-width: 767px) {
  .supplier-page {
    padding: 12px;
  }
}
</style>
