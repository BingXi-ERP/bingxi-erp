<!--
  PortalReturns.vue - 我的退货单列表
  数据源：GET /customer-portal/sales-returns（PortalReturnView）。
  状态词表 = models/status/sales.rs 的 sales_return 模块，**全大写**，
  后端用 sales_return::Column::Status.eq 精确匹配，提交值必须逐字符相同。
-->
<template>
  <div class="portal-list">
    <h2 class="portal-page-title">{{ t('portal.returns.title') }}</h2>

    <el-card shadow="never" class="portal-filter">
      <el-form :inline="true" :model="filters">
        <el-form-item :label="t('portal.returns.filterReturnNo')">
          <el-input
            v-model="filters.return_no"
            clearable
            :placeholder="t('portal.common.exactMatch')"
            @keyup.enter="search"
          />
        </el-form-item>
        <el-form-item :label="t('portal.orders.columnStatus')">
          <el-select v-model="filters.status" clearable @change="search">
            <el-option :label="t('portal.common.all')" value="" />
            <el-option
              v-for="status in PORTAL_RETURN_STATUSES"
              :key="status"
              :label="t(portalReturnStatusLabelKey(status))"
              :value="status"
            />
          </el-select>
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
        :aria-label="t('portal.returns.title')"
      >
        <el-table-column
          prop="return_no"
          :label="t('portal.returns.columnReturnNo')"
          width="170"
          show-overflow-tooltip
        />
        <el-table-column
          prop="sales_order_no"
          :label="t('portal.returns.columnSalesOrderNo')"
          width="170"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.sales_order_no || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="return_date"
          :label="t('portal.returns.columnReturnDate')"
          width="120"
        />
        <el-table-column prop="status" :label="t('portal.orders.columnStatus')" width="120">
          <template #default="{ row }">
            <StatusTag :type="portalReturnStatusTagType(row.status)" size="small">
              {{ t(portalReturnStatusLabelKey(row.status)) }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column
          prop="total_amount"
          :label="t('portal.returns.columnTotalAmount')"
          width="140"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.total_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="reason"
          :label="t('portal.returns.columnReason')"
          min-width="200"
          show-overflow-tooltip
        />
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
import { ElMessage } from 'element-plus';
import { getPortalReturns, type PortalReturn } from '@/api/customer-portal';
import {
  PORTAL_RETURN_STATUSES,
  portalReturnStatusLabelKey,
  portalReturnStatusTagType,
} from '@/utils/portal-status';
import { formatDecimalText } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

const rows = ref<PortalReturn[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const loading = ref(false);
const filters = reactive({ return_no: '', status: '' });

const fetchRows = async () => {
  loading.value = true;
  try {
    const res = await getPortalReturns({
      return_no: filters.return_no || undefined,
      status: filters.status || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    logger.error(t('portal.returns.loadFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.returns.loadFailed'));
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
  filters.return_no = '';
  filters.status = '';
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
