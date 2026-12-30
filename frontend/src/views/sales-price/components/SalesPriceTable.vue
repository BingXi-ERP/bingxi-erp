<!--
  SalesPriceTable.vue - 销售价格列表表格
  拆分自 sales-price/index.vue（P14 批 2 I-3 ）
  ：接入 useTableApi 模式（page/pageSize props + v-model 绑定分页）
-->
<template>
  <el-card shadow="hover" class="table-card">
    <section v-if="isPhone" v-loading="loading" class="price-mobile">
      <ul class="price-list" :aria-label="t('salesPrice.table.mobileCardAria')">
        <li v-for="row in priceList" :key="row.id" class="price-card">
          <dl class="price-fields">
            <div class="price-number">
              <dt>{{ t('salesPrice.table.columnProductName') }}</dt>
              <dd>{{ row.product_name }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnCustomer') }}</dt>
              <dd>{{ row.customer_name }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnPrice') }}</dt>
              <dd>{{ formatCurrency(row.price) }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnCurrency') }}</dt>
              <dd>{{ row.currency }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnUnit') }}</dt>
              <dd>{{ row.unit }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnMinOrderQty') }}</dt>
              <dd>{{ row.min_order_qty }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnPriceType') }}</dt>
              <dd>
                <el-tag v-if="row.price_type">{{ getPriceTypeLabel(row.price_type) }}</el-tag>
                <span v-else>{{ t('common.valueMissing') }}</span>
              </dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnPriceLevel') }}</dt>
              <dd>{{ row.price_level }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnEffectiveDate') }}</dt>
              <dd>{{ row.effective_date }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnExpiryDate') }}</dt>
              <dd>{{ row.expiry_date }}</dd>
            </div>
            <div>
              <dt>{{ t('salesPrice.table.columnStatus') }}</dt>
              <dd>
                <el-tag :type="getStatusType(row.status)">{{ getStatusLabel(row.status) }}</el-tag>
              </dd>
            </div>
          </dl>
          <div class="price-actions">
            <el-button type="primary" link size="small" @click="emit('view', row)">
              {{ t('salesPrice.table.buttonView') }}
            </el-button>
            <el-button
              v-if="row.status === 'pending'"
              v-permission="PERMISSIONS.SALES_PRICE_UPDATE"
              type="primary"
              link
              size="small"
              @click="emit('edit', row)"
            >
              {{ t('salesPrice.table.buttonEdit') }}
            </el-button>
            <el-button
              v-if="row.status === 'pending'"
              type="success"
              link
              size="small"
              @click="emit('approve', row)"
            >
              {{ t('salesPrice.table.buttonApprove') }}
            </el-button>
            <el-button type="info" link size="small" @click="emit('history', row)">
              {{ t('salesPrice.table.buttonHistory') }}
            </el-button>
          </div>
        </li>
      </ul>
      <el-empty
        v-if="!loading && priceList.length === 0"
        :description="t('components.v2Table.empty')"
      />
    </section>
    <el-table
      v-if="!isPhone"
      v-else
      v-loading="loading"
      :data="priceList"
      border
      stripe
      :aria-label="t('salesPrice.table.ariaLabel')"
    >
      <el-table-column
        type="index"
        :label="t('salesPrice.table.columnIndex')"
        width="60"
        align="center"
      />
      <!--
        产品名称/客户列的数据源 = 后端列表读模型 SalesPriceView 的 LEFT JOIN 富化列
        （sales_price_service.rs::get_prices_list 以 column_as + LeftJoin(products/customers) 产出，
        防漂移锁 backend/tests/sales_price_read_enrichment_drift_test.rs 钉死）。
        两表无外键 ⇒ 孤儿引用与无客户标准价行名称为 NULL，el-table 将 null 渲染为空白——如实呈现，
        禁止 '未知'/'-' 造名或本地缓存回填（列表显名唯一正解 = 后端 JOIN）。
      -->
      <el-table-column
        prop="product_name"
        :label="t('salesPrice.table.columnProductName')"
        min-width="150"
        show-overflow-tooltip
      />
      <el-table-column
        prop="customer_name"
        :label="t('salesPrice.table.columnCustomer')"
        min-width="150"
        show-overflow-tooltip
      />
      <el-table-column
        prop="price"
        :label="t('salesPrice.table.columnPrice')"
        width="120"
        align="right"
      >
        <template #default="{ row }">
          {{ formatCurrency(row.price) }}
        </template>
      </el-table-column>
      <el-table-column
        prop="currency"
        :label="t('salesPrice.table.columnCurrency')"
        width="80"
        align="center"
      />
      <el-table-column
        prop="unit"
        :label="t('salesPrice.table.columnUnit')"
        width="80"
        align="center"
      />
      <el-table-column
        prop="min_order_qty"
        :label="t('salesPrice.table.columnMinOrderQty')"
        width="100"
        align="right"
      />
      <el-table-column
        prop="price_type"
        :label="t('salesPrice.table.columnPriceType')"
        width="100"
        align="center"
      >
        <template #default="{ row }">
          <el-tag>{{ getPriceTypeLabel(row.price_type) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="price_level"
        :label="t('salesPrice.table.columnPriceLevel')"
        width="100"
        align="center"
      />
      <el-table-column
        prop="effective_date"
        :label="t('salesPrice.table.columnEffectiveDate')"
        width="120"
        align="center"
      />
      <el-table-column
        prop="expiry_date"
        :label="t('salesPrice.table.columnExpiryDate')"
        width="120"
        align="center"
      />
      <el-table-column
        prop="status"
        :label="t('salesPrice.table.columnStatus')"
        width="100"
        align="center"
      >
        <template #default="{ row }">
          <el-tag :type="getStatusType(row.status)">{{ getStatusLabel(row.status) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column
        :label="t('salesPrice.table.columnAction')"
        width="200"
        align="center"
        fixed="right"
      >
        <template #default="{ row }">
          <el-button type="primary" link size="small" @click="emit('view', row as SalesPriceRow)">{{
            t('salesPrice.table.buttonView')
          }}</el-button>
          <!-- P2-17 修复（ v2 复审）：编辑按钮补齐 v-permission -->
          <el-button
            v-if="row.status === 'pending'"
            v-permission="PERMISSIONS.SALES_PRICE_UPDATE"
            type="primary"
            link
            size="small"
            @click="emit('edit', row as SalesPriceRow)"
            >{{ t('salesPrice.table.buttonEdit') }}</el-button
          >
          <el-button
            v-if="row.status === 'pending'"
            type="success"
            link
            size="small"
            @click="emit('approve', row as SalesPriceRow)"
            >{{ t('salesPrice.table.buttonApprove') }}</el-button
          >
          <el-button type="info" link size="small" @click="emit('history', row as SalesPriceRow)">{{
            t('salesPrice.table.buttonHistory')
          }}</el-button>
        </template>
      </el-table-column>
    </el-table>

    <div class="pagination-container">
      <el-pagination
        v-if="!loading"
        :current-page="page"
        :page-size="pageSize"
        :page-sizes="[10, 20, 50, 100]"
        :total="total"
        layout="total, sizes, prev, pager, next, jumper"
        :aria-label="t('salesPrice.table.paginationAriaLabel')"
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
import type { SalesPriceRow } from '@/api/sales-price';
// 价格类型/状态文案统一走 spFmts（i18n 键 + 未知 token 抛错；词表权威 models/status/sales.rs::price_approval），删除组件局部 map
import {
  formatCurrency,
  getStatusType,
  getStatusLabel,
  getPriceTypeLabel,
} from '../composables/spFmts';
//  ：引入权限码常量，与后端 sales-prices 资源对齐
import { PERMISSIONS } from '@/constants/permissions';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

/**
 * 销售价格列表表格组件（：page/pageSize props + v-model 绑定分页）
 */
defineProps<{
  // 列表数据（后端 list_prices 富化行 SalesPriceView ⇒ SalesPriceRow）
  priceList: SalesPriceRow[];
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
  view: [row: SalesPriceRow];
  edit: [row: SalesPriceRow];
  approve: [row: SalesPriceRow];
  history: [row: SalesPriceRow];
  'update:page': [v: number];
  'update:page-size': [v: number];
}>();
</script>

<style scoped>
.table-card {
  margin-bottom: 20px;
}
.pagination-container {
  display: flex;
  justify-content: flex-end;
  margin-top: 20px;
}
.price-mobile {
  min-width: 0;
}
.price-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0 0 16px;
  list-style: none;
}
.price-card {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.price-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.price-fields > div {
  min-width: 0;
}
.price-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.price-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.price-number dd {
  font-weight: 600;
}
.price-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.price-actions .el-button {
  min-height: 44px;
  margin: 0;
}
</style>
