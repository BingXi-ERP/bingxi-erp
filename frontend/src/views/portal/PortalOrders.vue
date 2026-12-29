<!--
  PortalOrders.vue - 我的销售订单列表
  数据源：GET /customer-portal/orders（PortalOrderView 白名单字段）。
  状态词表复用 utils/sales-status.ts（同一 sales_order 写入方），大小写逐字一致。
  金额列为后端 Decimal 出参的十进制字符串，展示走 formatDecimalText，不 Number 化。
-->
<template>
  <div class="portal-list">
    <h2 class="portal-page-title">{{ t('portal.orders.title') }}</h2>

    <el-card shadow="never" class="portal-filter">
      <el-form :inline="true" :model="filters">
        <el-form-item :label="t('portal.orders.filterOrderNo')">
          <el-input
            v-model="filters.order_no"
            clearable
            :placeholder="t('portal.common.exactMatch')"
            @keyup.enter="search"
          />
        </el-form-item>
        <el-form-item :label="t('portal.orders.filterStatus')">
          <el-select v-model="filters.status" clearable @change="search">
            <el-option :label="t('portal.common.all')" value="" />
            <el-option
              v-for="status in SALES_ORDER_STATUSES"
              :key="status"
              :label="t(salesStatusLabelKey(status) ?? 'common.statusUnknown')"
              :value="status"
            />
          </el-select>
        </el-form-item>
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
        :aria-label="t('portal.orders.title')"
      >
        <el-table-column
          prop="order_no"
          :label="t('portal.orders.columnOrderNo')"
          width="170"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            <el-button link type="primary" @click="goDetail(row)">{{ row.order_no }}</el-button>
          </template>
        </el-table-column>
        <el-table-column prop="order_date" :label="t('portal.orders.columnOrderDate')" width="120">
          <template #default="{ row }">{{ formatDate(row.order_date) }}</template>
        </el-table-column>
        <el-table-column prop="status" :label="t('portal.orders.columnStatus')" width="120">
          <template #default="{ row }">
            <StatusTag :color-key="salesStatusColor(row.status)" size="small">
              {{ t(salesStatusLabelKey(row.status) ?? 'common.statusUnknown') }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column
          prop="total_amount"
          :label="t('portal.orders.columnTotalAmount')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.total_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="paid_amount"
          :label="t('portal.orders.columnPaidAmount')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.paid_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="balance_amount"
          :label="t('portal.orders.columnBalanceAmount')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.balance_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="batch_no"
          :label="t('portal.orders.columnBatchNo')"
          min-width="140"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.batch_no || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="dye_lot_no"
          :label="t('portal.orders.columnDyeLotNo')"
          min-width="140"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.dye_lot_no || '—' }}</template>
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
import { onMounted, reactive, ref } from 'vue';
import StatusTag from '@/components/StatusTag.vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { ElMessage } from 'element-plus';
import { getPortalOrders, type PortalOrder } from '@/api/customer-portal';
import { SALES_ORDER_STATUSES, salesStatusLabelKey, salesStatusColor } from '@/utils/sales-status';
import { formatDecimalText } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });
const router = useRouter();

const rows = ref<PortalOrder[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const loading = ref(false);
const dateRange = ref<[string, string] | null>(null);

// 空串由 request.ts 的 serializeParams 与后端 normalize_empty_query_params 双侧剔除。
const filters = reactive({ order_no: '', status: '' });

const formatDate = (value: string) => value.slice(0, 10);

const fetchRows = async () => {
  loading.value = true;
  try {
    const res = await getPortalOrders({
      order_no: filters.order_no || undefined,
      status: filters.status || undefined,
      start_date: dateRange.value?.[0] || undefined,
      end_date: dateRange.value?.[1] || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    logger.error(t('portal.orders.loadFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.orders.loadFailed'));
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
  filters.order_no = '';
  filters.status = '';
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

const goDetail = (row: PortalOrder) => {
  router.push(`/portal/orders/${row.id}`);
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
