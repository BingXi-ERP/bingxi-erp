<!--
  InventoryTransactionTab.vue - 库存交易流水
  全量出入库流水查询（getTransactionList）
-->
<template>
  <div class="transaction-tab">
    <div class="tab-toolbar">
      <el-button :loading="loading" @click="fetchTransactions">
        {{ t('common.refresh') }}
      </el-button>
    </div>

    <section v-if="isPhone" v-loading="loading" class="transaction-mobile">
      <ul class="card-list">
        <li
          v-for="(row, index) in transactions"
          :key="(row.id as number) ?? index"
          class="card-item"
        >
          <dl class="card-fields">
            <div class="field field-emphasis">
              <dt>{{ t('inventory.transaction.colNo') }}</dt>
              <dd>{{ row.source_bill_no || `#${row.id}` }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.transaction.colType') }}</dt>
              <dd>
                <el-tag size="small" :type="transactionTypeTagType(String(row.transaction_type))">
                  {{ transactionTypeText(String(row.transaction_type)) }}
                </el-tag>
              </dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colProductName') }}</dt>
              <dd>#{{ row.product_id }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colDyeLot') }}</dt>
              <dd>{{ row.dye_lot_no || '-' }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colQuantity') }}</dt>
              <dd>{{ Number(row.quantity_meters ?? 0).toLocaleString() }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colWarehouse') }}</dt>
              <dd>#{{ row.warehouse_id }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('common.createTime') }}</dt>
              <dd>{{ formatDateTime(String(row.created_at ?? '')) }}</dd>
            </div>
          </dl>
        </li>
      </ul>
    </section>

    <el-table
      v-if="!isPhone"
      v-loading="loading"
      :data="transactions"
      border
      stripe
      max-height="520"
    >
      <el-table-column prop="id" label="ID" width="70" />
      <el-table-column
        prop="source_bill_no"
        :label="t('inventory.transaction.colNo')"
        min-width="160"
      >
        <template #default="{ row }">{{ row.source_bill_no || `#${row.id}` }}</template>
      </el-table-column>
      <el-table-column
        prop="transaction_type"
        :label="t('inventory.transaction.colType')"
        width="110"
      >
        <template #default="{ row }">
          <el-tag size="small" :type="transactionTypeTagType(String(row.transaction_type))">
            {{ transactionTypeText(String(row.transaction_type)) }}
          </el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="product_id"
        :label="t('inventory.stockTab.colProductName')"
        min-width="150"
      >
        <template #default="{ row }">#{{ row.product_id }}</template>
      </el-table-column>
      <el-table-column prop="dye_lot_no" :label="t('inventory.stockTab.colDyeLot')" width="130">
        <template #default="{ row }">{{ row.dye_lot_no || '-' }}</template>
      </el-table-column>
      <el-table-column
        prop="quantity_meters"
        :label="t('inventory.stockTab.colQuantity')"
        width="110"
        align="right"
      >
        <template #default="{ row }">{{
          Number(row.quantity_meters ?? 0).toLocaleString()
        }}</template>
      </el-table-column>
      <el-table-column
        prop="warehouse_id"
        :label="t('inventory.stockTab.colWarehouse')"
        width="120"
      >
        <template #default="{ row }">#{{ row.warehouse_id }}</template>
      </el-table-column>
      <el-table-column prop="created_at" :label="t('common.createTime')" width="170" />
    </el-table>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { formatDateTime } from '@/utils';
import { ref, computed, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { getTransactionList, type TransactionQueryParams } from '@/api/inventory';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  inventoryTransactionTypeLabelKey,
  inventoryTransactionTypeTagType,
} from '@/constants/inventory-transaction-type';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

/** 交易类型 → 文案：表外取值按原值展示，不猜含义 */
const transactionTypeText = (transactionType: string) => {
  const key = inventoryTransactionTypeLabelKey(transactionType);
  return key ? t(key) : transactionType;
};

const transactionTypeTagType = (transactionType: string) =>
  inventoryTransactionTypeTagType(transactionType);

const transactions = ref<Record<string, unknown>[]>([]);
const loading = ref(false);

const fetchTransactions = async () => {
  loading.value = true;
  try {
    const res = await getTransactionList({ page: 1, page_size: 100 } as TransactionQueryParams);
    const d = res.data as unknown as
      { items?: Record<string, unknown>[] } | Record<string, unknown>[] | undefined;
    transactions.value =
      (d && typeof d === 'object' && !Array.isArray(d)
        ? d.items
        : (d as Record<string, unknown>[])) || [];
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    loading.value = false;
  }
};

defineExpose({ refresh: fetchTransactions });

onMounted(() => {
  fetchTransactions();
});
</script>

<style scoped>
.tab-toolbar {
  margin-bottom: 12px;
  display: flex;
  gap: 8px;
}

.transaction-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.transaction-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.transaction-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.transaction-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.transaction-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.transaction-mobile .field-emphasis dd {
  font-weight: 500;
}
</style>
