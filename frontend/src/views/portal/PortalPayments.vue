<!--
  PortalPayments.vue - 我的收款记录列表
  数据源：GET /customer-portal/payments（PortalPaymentView，实体 ar_collection）。
  筛选键名沿用后端查询字段 payment_no，但其匹配列是 ar_collection.collection_no
  （handlers/customer_portal.rs 的 Column::CollectionNo.eq），故文案写「收款单号」而非「付款单号」。
  状态词表 = models/status/finance.rs 的 ar::COLLECTION_*（全小写）。
-->
<template>
  <div class="portal-list">
    <h2 class="portal-page-title">{{ t('portal.payments.title') }}</h2>

    <el-card shadow="never" class="portal-filter">
      <el-form :inline="true" :model="filters">
        <el-form-item :label="t('portal.payments.filterCollectionNo')">
          <el-input
            v-model="filters.payment_no"
            clearable
            :placeholder="t('portal.common.exactMatch')"
            @keyup.enter="search"
          />
        </el-form-item>
        <el-form-item :label="t('portal.orders.columnStatus')">
          <el-select v-model="filters.status" clearable @change="search">
            <el-option :label="t('portal.common.all')" value="" />
            <el-option
              v-for="status in PORTAL_PAYMENT_STATUSES"
              :key="status"
              :label="t(portalPaymentStatusLabelKey(status))"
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
        :aria-label="t('portal.payments.title')"
      >
        <el-table-column
          prop="collection_no"
          :label="t('portal.payments.columnCollectionNo')"
          width="180"
          show-overflow-tooltip
        />
        <el-table-column
          prop="collection_date"
          :label="t('portal.payments.columnCollectionDate')"
          width="130"
        />
        <el-table-column
          prop="collection_amount"
          :label="t('portal.payments.columnCollectionAmount')"
          width="150"
          align="right"
        >
          <template #default="{ row }">{{ formatDecimalText(row.collection_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="collection_method"
          :label="t('portal.payments.columnCollectionMethod')"
          width="140"
        >
          <template #default="{ row }">{{ row.collection_method || '—' }}</template>
        </el-table-column>
        <el-table-column prop="status" :label="t('portal.orders.columnStatus')" width="120">
          <template #default="{ row }">
            <StatusTag :type="portalPaymentStatusTagType(row.status)" size="small">
              {{ t(portalPaymentStatusLabelKey(row.status)) }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column
          prop="created_at"
          :label="t('portal.payments.columnCreatedAt')"
          min-width="180"
        >
          <template #default="{ row }">{{ formatDateTime(String(row.created_at ?? '')) }}</template>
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
import { formatDateTime } from '@/utils';
import { onMounted, reactive, ref } from 'vue';
import StatusTag from '@/components/StatusTag.vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { getPortalPayments, type PortalPayment } from '@/api/customer-portal';
import {
  PORTAL_PAYMENT_STATUSES,
  portalPaymentStatusLabelKey,
  portalPaymentStatusTagType,
} from '@/utils/portal-status';
import { formatDecimalText } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

const rows = ref<PortalPayment[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const loading = ref(false);
const filters = reactive({ payment_no: '', status: '' });

const fetchRows = async () => {
  loading.value = true;
  try {
    const res = await getPortalPayments({
      payment_no: filters.payment_no || undefined,
      status: filters.status || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    logger.error(t('portal.payments.loadFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.payments.loadFailed'));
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
  filters.payment_no = '';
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
