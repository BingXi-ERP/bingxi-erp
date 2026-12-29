<!--
  PortalReconciliations.vue - 我的应收对账单列表
  数据源：GET /customer-portal/reconciliations（PortalReconciliationView）。
  不提供状态筛选：ar_reconciliations.reconciliation_status 是可空列、AR 域无写入点，
  后端该条件走 Column::ReconciliationStatus.eq，一旦选择只会命中 0 行，属假控件。
  四个金额列均为后端 Decimal 出参的十进制字符串，展示走 formatDecimalText。
-->
<template>
  <div class="portal-list">
    <h2 class="portal-page-title">{{ t('portal.reconciliations.title') }}</h2>

    <el-card shadow="never" class="portal-filter">
      <el-form :inline="true">
        <el-form-item :label="t('portal.orders.filterDateRange')">
          <el-date-picker
            v-model="dateRange"
            type="daterange"
            value-format="YYYY-MM-DD"
            :start-placeholder="t('portal.common.startDate')"
            :end-placeholder="t('portal.common.endDate')"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="search">{{ t('portal.common.search') }}</el-button>
          <el-button @click="reset">{{ t('portal.common.reset') }}</el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="never">
      <el-table
        v-loading="loading"
        :data="rows"
        border
        stripe
        :aria-label="t('portal.reconciliations.title')"
      >
        <el-table-column
          prop="reconciliation_no"
          :label="t('portal.reconciliations.columnNo')"
          width="180"
          show-overflow-tooltip
        />
        <el-table-column :label="t('portal.reconciliations.columnPeriod')" width="210">
          <template #default="{ row }">{{ row.period_start }} ~ {{ row.period_end }}</template>
        </el-table-column>
        <el-table-column
          prop="opening_balance"
          :label="t('portal.reconciliations.columnOpeningBalance')"
          width="150"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.opening_balance) }}</template>
        </el-table-column>
        <el-table-column
          prop="total_invoices"
          :label="t('portal.reconciliations.columnTotalInvoices')"
          width="150"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.total_invoices) }}</template>
        </el-table-column>
        <el-table-column
          prop="total_collections"
          :label="t('portal.reconciliations.columnTotalCollections')"
          width="150"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.total_collections) }}</template>
        </el-table-column>
        <el-table-column
          prop="closing_balance"
          :label="t('portal.reconciliations.columnClosingBalance')"
          width="150"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.closing_balance) }}</template>
        </el-table-column>
        <el-table-column
          prop="reconciliation_status"
          :label="t('portal.orders.columnStatus')"
          width="120"
        >
          <template #default="{ row }">{{ statusText(row.reconciliation_status) }}</template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        class="portal-pagination"
        layout="total, sizes, prev, pager, next"
        :total="total"
        :current-page="page"
        :page-size="pageSize"
        :page-sizes="[10, 20, 50]"
        @current-change="handlePageChange"
        @size-change="handleSizeChange"
      />
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { getPortalReconciliations, type PortalReconciliation } from '@/api/customer-portal';
import { portalReconciliationStatusLabelKey } from '@/utils/portal-status';
import { formatDecimalText } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

const rows = ref<PortalReconciliation[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const loading = ref(false);
const dateRange = ref<[string, string] | null>(null);

/** 该列可为 NULL，也可能出现历史自由值：词表内出文案，词表外回显原值，空值出占位 */
const statusText = (status: string | null) => {
  const key = portalReconciliationStatusLabelKey(status);
  if (key) return t(key);
  return status || '—';
};

const fetchRows = async () => {
  loading.value = true;
  try {
    const res = await getPortalReconciliations({
      start_date: dateRange.value?.[0] || undefined,
      end_date: dateRange.value?.[1] || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    logger.error(t('portal.reconciliations.loadFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.reconciliations.loadFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const search = () => {
  page.value = 1;
  fetchRows();
};

const reset = () => {
  dateRange.value = null;
  search();
};

const handlePageChange = (next: number) => {
  page.value = next;
  fetchRows();
};

const handleSizeChange = (next: number) => {
  pageSize.value = next;
  page.value = 1;
  fetchRows();
};

onMounted(() => {
  fetchRows();
});
</script>

<style scoped>
.portal-page-title {
  margin: 0 0 16px;
  font-size: 20px;
  color: var(--el-text-color-primary);
}

.portal-filter {
  margin-bottom: 12px;
}

.portal-pagination {
  margin-top: 12px;
  justify-content: flex-end;
}
</style>
