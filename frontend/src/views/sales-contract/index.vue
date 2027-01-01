<!--
  sales-contract/index.vue - 销售合同管理（拆分重构版）
  任务编号: P14 批 2 I-3 
  拆分：717 行 → ~150 行 + 4 子组件 + 2 composable + 1 工具
  ：SalesContractFilter/SalesContractTable 接入 useTableApi（v-model:page/page-size + @fetch + @update:queryParams）
-->
<template>
  <div class="sales-contract-page">
    <div class="page-header">
      <h2 class="page-title">{{ t('salesContract.index.pageTitle') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="onCreate">
          <el-icon><Plus /></el-icon>
          {{ t('salesContract.index.buttonCreate') }}
        </el-button>
        <el-button
          v-permission="PERMISSIONS.SALES_CONTRACT_READ"
          @click="scProc.handlePrint(sc.contractList)"
        >
          <el-icon><Printer /></el-icon>
          {{ t('salesContract.index.buttonPrint') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.SALES_CONTRACT_EXPORT" @click="scProc.handleExport()">
          <el-icon><Download /></el-icon>
          {{ t('salesContract.index.buttonExport') }}
        </el-button>
      </div>
    </div>

    <SalesContractFilter
      :query-params="sc.queryParams"
      :customers="sc.customers"
      :date-range="sc.dateRange"
      @fetch="sc.handleQuery"
      @update:query-params="v => Object.assign(sc.queryParams, v)"
      @date-change="onDateChange"
    />

    <SalesContractTable
      v-model:page="sc.page"
      v-model:page-size="sc.pageSize"
      :contract-list="sc.contractList"
      :loading="sc.loading"
      :total="sc.total"
      @view="scProc.handleView"
      @print-stamped="scProc.handlePrintStamped"
      @edit="onEdit"
      @submit-approval="scProc.handleSubmitForApproval"
      @approve="scProc.handleApprove"
      @reject="scProc.handleReject"
      @execute="scProc.handleExecute"
      @cancel="scProc.handleCancel"
      @delete="scProc.handleDelete"
    />

    <SalesContractForm
      v-model:visible="dialogVisible"
      :title="sc.dialogTitle"
      :form-data="sc.formData"
      :customers="sc.customers"
      @update:form-data="v => Object.assign(sc.formData, v)"
      @submit="onSubmitForm"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { PERMISSIONS } from '@/constants/permissions';
import { useI18n } from 'vue-i18n';
import { Plus, Printer, Download } from '@element-plus/icons-vue';
import { getSalesContract, type SalesContract } from '@/api/sales-contract';
import { useSc } from './composables/useSc';
import { useScProc } from './composables/useScProc';
import SalesContractFilter from './components/SalesContractFilter.vue';
import SalesContractTable from './components/SalesContractTable.vue';
import SalesContractForm from './components/SalesContractForm.vue';

const { t } = useI18n({ useScope: 'global' });

const sc = useSc();
const scProc = useScProc({
  getList: sc.getList,
  // V15  修复（Batch 475d）：传入当前筛选条件，用于后端导出
  // useTableApi 的 queryParams 为 Ref<Record<string, unknown>>，需类型断言以满足回调返回类型
  getQueryParams: () => ({
    keyword: sc.queryParams.keyword as string | undefined,
    status: sc.queryParams.status as string | undefined,
    customer_id: sc.queryParams.customer_id as number | undefined,
  }),
});

// 对话框可见性本地 ref
const dialogVisible = ref(false);

/** 新建合同 */
const onCreate = () => {
  sc.prepareCreate();
  dialogVisible.value = true;
};

/** 编辑合同（P0 修复：prepareEdit 需回源拉取明细，await 后再打开对话框，避免空明细闪现） */
const onEdit = async (row: SalesContract) => {
  await sc.prepareEdit(row);
  dialogVisible.value = true;
};

/** 提交表单 */
const onSubmitForm = async () => {
  const ok = await sc.handleSubmitForm();
  if (ok) dialogVisible.value = false;
};

/** 日期范围变化 */
const onDateChange = (v: [Date, Date] | null) => {
  sc.dateRange = v;
  sc.handleDateChange();
};

// 列表由 useTableApi setup 自动加载，onMounted 仅加载辅助数据
const route = useRoute();
const router = useRouter();

/** 从订单「查看合同」跳转过来时按 contract_id 打开该合同全文，并清掉 query 防重复弹窗 */
const openFromQuery = async (rawId: unknown) => {
  const id = Number(rawId);
  if (!Number.isInteger(id) || id <= 0) return;
  await router.replace({ path: route.path, query: { ...route.query, contract_id: undefined } });
  const { data } = await getSalesContract(id);
  await scProc.handleView(data);
};

watch(
  () => route.query.contract_id,
  raw => {
    if (raw != null) void openFromQuery(raw);
  },
  { immediate: true }
);

onMounted(() => {
  sc.getCustomers();
});
</script>

<style scoped>
.sales-contract-page {
  padding: 20px;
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
.header-actions {
  display: flex;
  gap: 10px;
}

@media (max-width: 767px) {
  .sales-contract-page {
    padding: 12px;
  }
}
</style>
