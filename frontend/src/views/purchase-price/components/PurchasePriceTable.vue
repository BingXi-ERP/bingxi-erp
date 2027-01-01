<!--
  PurchasePriceTable.vue - 采购价格列表表格
  拆分自 purchase-price/index.vue（P14 批 2 I-3 ）
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-card shadow="hover" class="table-card">
    <!-- 手机卡片（<768 与采购管理表格同断点同范式） -->
    <section v-if="isPhone" v-loading="loading" class="price-mobile">
      <ul
        v-if="priceList.length > 0"
        class="order-list"
        :aria-label="t('purchasePrice.table.mobileCardAria')"
      >
        <li v-for="row in priceList" :key="row.id" class="order-card">
          <dl class="order-fields">
            <div class="order-number">
              <dt>{{ t('purchasePrice.table.column.productName') }}</dt>
              <dd>{{ row.product_name }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.supplier') }}</dt>
              <dd>{{ row.supplier_name }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.price') }}</dt>
              <dd>{{ formatCurrency(row.price) }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.currency') }}</dt>
              <dd>{{ row.currency }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.unit') }}</dt>
              <dd>{{ row.unit }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.minOrderQty') }}</dt>
              <dd>{{ row.min_order_qty }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.priceType') }}</dt>
              <dd>
                <el-tag>{{ getPriceTypeLabel(row.price_type) }}</el-tag>
              </dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.effectiveDate') }}</dt>
              <dd>{{ row.effective_date }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.expiryDate') }}</dt>
              <dd>{{ row.expiry_date }}</dd>
            </div>
            <div>
              <dt>{{ t('purchasePrice.table.column.status') }}</dt>
              <dd>
                <el-tag :type="getStatusType(row.status)">{{ getStatusLabel(row.status) }}</el-tag>
              </dd>
            </div>
          </dl>
          <div class="order-actions">
            <el-button type="primary" link @click="emit('view', row as PurchasePrice)">
              {{ t('purchasePrice.table.button.view') }}
            </el-button>
            <el-button
              v-if="row.status === PURCHASE_PRICE_STATUS.APPROVED"
              v-permission="PERMISSIONS.PURCHASE_PRICE_UPDATE"
              type="primary"
              link
              @click="emit('edit', row as PurchasePrice)"
            >
              {{ t('purchasePrice.table.button.edit') }}
            </el-button>
            <el-button
              v-if="row.status === PURCHASE_PRICE_STATUS.APPROVED"
              type="warning"
              link
              @click="emit('disable', row as PurchasePrice)"
            >
              {{ t('purchasePrice.table.button.disable') }}
            </el-button>
            <el-button
              v-if="row.status === PURCHASE_PRICE_STATUS.PENDING"
              v-permission="PERMISSIONS.PURCHASE_PRICE_APPROVE"
              type="success"
              link
              @click="emit('approve', row as PurchasePrice)"
            >
              {{ t('purchasePrice.table.button.approve') }}
            </el-button>
            <el-button type="info" link @click="emit('history', row as PurchasePrice)">
              {{ t('purchasePrice.table.button.history') }}
            </el-button>
          </div>
        </li>
      </ul>
      <el-empty v-else :description="t('purchasePrice.table.mobileEmpty')" />
    </section>

    <el-table
      v-else
      v-loading="loading"
      :data="priceList"
      border
      stripe
      :aria-label="t('purchasePrice.table.ariaLabel')"
    >
      <el-table-column
        type="index"
        :label="t('purchasePrice.table.column.index')"
        width="60"
        align="center"
      />
      <el-table-column
        prop="product_name"
        :label="t('purchasePrice.table.column.productName')"
        min-width="180"
        show-overflow-tooltip
      />
      <el-table-column
        prop="supplier_name"
        :label="t('purchasePrice.table.column.supplier')"
        min-width="180"
        show-overflow-tooltip
      />
      <el-table-column
        prop="price"
        :label="t('purchasePrice.table.column.price')"
        width="130"
        align="right"
      >
        <template #default="{ row }">
          {{ formatCurrency(row.price) }}
        </template>
      </el-table-column>
      <el-table-column
        prop="currency"
        :label="t('purchasePrice.table.column.currency')"
        width="80"
        align="center"
      />
      <el-table-column
        prop="unit"
        :label="t('purchasePrice.table.column.unit')"
        width="80"
        align="center"
      />
      <el-table-column
        prop="min_order_qty"
        :label="t('purchasePrice.table.column.minOrderQty')"
        width="100"
        align="right"
      />
      <el-table-column
        prop="price_type"
        :label="t('purchasePrice.table.column.priceType')"
        width="100"
        align="center"
      >
        <template #default="{ row }">
          <el-tag>{{ getPriceTypeLabel(row.price_type) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="effective_date"
        :label="t('purchasePrice.table.column.effectiveDate')"
        width="120"
        align="center"
      />
      <el-table-column
        prop="expiry_date"
        :label="t('purchasePrice.table.column.expiryDate')"
        width="120"
        align="center"
      />
      <el-table-column
        prop="status"
        :label="t('purchasePrice.table.column.status')"
        width="100"
        align="center"
      >
        <template #default="{ row }">
          <el-tag :type="getStatusType(row.status)">{{ getStatusLabel(row.status) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column
        :label="t('purchasePrice.table.column.action')"
        width="220"
        align="center"
        :fixed="isPhone ? false : 'right'"
      >
        <template #default="{ row }">
          <el-button type="primary" link size="small" @click="emit('view', row as PurchasePrice)">{{
            t('purchasePrice.table.button.view')
          }}</el-button>
          <!-- P2-17 修复（ v2 复审）：编辑按钮补齐 v-permission -->
          <el-button
            v-if="row.status === PURCHASE_PRICE_STATUS.APPROVED"
            v-permission="PERMISSIONS.PURCHASE_PRICE_UPDATE"
            type="primary"
            link
            size="small"
            @click="emit('edit', row as PurchasePrice)"
            >{{ t('purchasePrice.table.button.edit') }}</el-button
          >
          <el-button
            v-if="row.status === PURCHASE_PRICE_STATUS.APPROVED"
            type="warning"
            link
            size="small"
            @click="emit('disable', row as PurchasePrice)"
            >{{ t('purchasePrice.table.button.disable') }}</el-button
          >
          <!-- F3 修复：pending 行原为零出边死态。审批出边对齐后端既有端点
               POST /purchase/purchase-prices/{id}/approve（注册于 backend/src/routes/purchase，
               指向 purchase_price_handler::approve_price）。
               权限码取后端注册表真值 purchase-prices:approve
               （init_service_ops/permission 的 purchase_role_resources 对 purchase_manager 显式授予；
               线格式 {resource}:{action} 见 auth_handler 的权限串构造，判定链
               directives/permission.ts → router hasRoutePermission，'*' 通配命中）。
               状态判据用 ppFmts 常量（词表权威 models/status/sales.rs::price_approval），不写裸字面量。 -->
          <el-button
            v-if="row.status === PURCHASE_PRICE_STATUS.PENDING"
            v-permission="PERMISSIONS.PURCHASE_PRICE_APPROVE"
            type="success"
            link
            size="small"
            @click="emit('approve', row as PurchasePrice)"
            >{{ t('purchasePrice.table.button.approve') }}</el-button
          >
          <el-button type="info" link size="small" @click="emit('history', row as PurchasePrice)">{{
            t('purchasePrice.table.button.history')
          }}</el-button>
        </template>
      </el-table-column>
    </el-table>

    <div class="pagination-container" :class="{ 'mobile-pagination': isPhone }">
      <el-pagination
        v-if="!loading"
        :current-page="page"
        :page-size="pageSize"
        :page-sizes="[10, 20, 50, 100]"
        :total="total"
        layout="total, sizes, prev, pager, next, jumper"
        :aria-label="t('purchasePrice.table.ariaLabelPagination')"
        @update:current-page="(v: number) => emit('update:page', v)"
        @update:page-size="(v: number) => emit('update:page-size', v)"
      />
    </div>
  </el-card>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { PERMISSIONS } from '@/constants/permissions';
import type { PurchasePrice } from '@/api/purchase-price';
import {
  formatCurrency,
  getPriceTypeLabel,
  getStatusType,
  getStatusLabel,
  PURCHASE_PRICE_STATUS,
} from '../composables/ppFmts';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

/**
 * 采购价格列表表格组件（：page/pageSize props + v-model 绑定分页）
 */
defineProps<{
  // 列表数据
  priceList: PurchasePrice[];
  // 加载状态
  loading: boolean;
  // 总数
  total: number;
  // 当前页
  page: number;
  // 每页条数
  pageSize: number;
}>();

const emit = defineEmits<{
  view: [row: PurchasePrice];
  edit: [row: PurchasePrice];
  approve: [row: PurchasePrice];
  disable: [row: PurchasePrice];
  history: [row: PurchasePrice];
  'update:page': [v: number];
  'update:page-size': [v: number];
}>();
</script>

<style scoped>
.table-card {
  margin-bottom: 20px;
}
.price-mobile {
  min-width: 0;
}
.order-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0 0 16px;
  list-style: none;
}
.order-card {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.order-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.order-fields > div {
  min-width: 0;
}
.order-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.order-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.order-number dd {
  font-weight: 600;
}
.order-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.order-actions .el-button {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
}
.pagination-container {
  display: flex;
  justify-content: flex-end;
  margin-top: 20px;
}
</style>
