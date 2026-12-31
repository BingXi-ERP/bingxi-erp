<!--
  sales/OrderDetail.vue - 销售订单详情页
  供报价单转订单后的跳转查看（/sales/orders/:id），
  展示订单主信息 + 明细行，返回按钮回销售列表
-->
<template>
  <div class="order-detail-page">
    <div class="page-header">
      <h2 class="page-title">{{ t('sales.orderDetail.title') }}</h2>
      <div class="header-actions">
        <!-- 与列表行操作同源：已有合同显示「查看合同」并隐藏「转合同」；
             未转合同的入口按已审核起活跃态 + 持 sales-contracts:create 门控。 -->
        <el-button v-if="order?.contract_id != null" type="primary" @click="onViewContract">
          {{ t('sales.table.viewContract') }}
        </el-button>
        <el-button
          v-else-if="canConvertContract"
          type="primary"
          @click="convertDialogVisible = true"
        >
          {{ t('sales.table.convertContract') }}
        </el-button>
        <el-button @click="router.push('/sales')">{{ t('sales.orderDetail.back') }}</el-button>
      </div>
    </div>

    <el-card v-loading="loading">
      <el-descriptions :column="isPhone ? 1 : 3" border>
        <el-descriptions-item :label="t('sales.orderDetail.orderNo')">
          {{ order?.order_no }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.customer')">
          {{ order?.customer_name }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.status')">
          <StatusTag size="small" :color-key="salesStatusColor(order?.status)">{{
            statusLabel
          }}</StatusTag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.orderDate')">
          {{ formatDateOnly(order?.order_date) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.requiredDate')">
          {{ formatDateOnly(order?.required_date) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.totalAmount')">
          {{ formatOrderAmount(order?.total_amount, order?.currency) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.contactPerson')">
          {{ order?.contact_person || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.contactPhone')">
          {{ order?.contact_phone || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('sales.orderDetail.shippingAddress')">
          {{ order?.shipping_address || '-' }}
        </el-descriptions-item>
        <!-- 审批结论回显：与报价单域同范式（quotations/approval.vue）——后端出参
             （SalesOrderDetail 的 approval_reason/rejected_reason，Option<String> 键恒存在）
             有值才出行；无值（null）整行不出、不补占位文案、不做 ?? '' 兜底；标签复用既有双语键 -->
        <el-descriptions-item
          v-if="order?.approval_reason"
          :label="t('actionForm.approvalReasonTitle')"
          :span="2"
        >
          {{ order?.approval_reason }}
        </el-descriptions-item>
        <el-descriptions-item
          v-if="order?.rejected_reason"
          :label="t('actionForm.rejectReasonTitle')"
          :span="2"
        >
          {{ order?.rejected_reason }}
        </el-descriptions-item>
      </el-descriptions>

      <section v-if="isPhone" class="items-mobile">
        <ul class="card-list" :aria-label="t('sales.orderDetail.title')">
          <li v-for="(row, index) in order?.items || []" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field">
                <dt>{{ t('sales.orderDetail.productCode') }}</dt>
                <dd>{{ row.product_code }}</dd>
              </div>
              <div class="field field-emphasis">
                <dt>{{ t('sales.orderDetail.product') }}</dt>
                <dd>{{ row.product_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.colorNo') }}</dt>
                <dd>{{ row.color_no || t('sales.orderDetail.greige') }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.dyeLotNo') }}</dt>
                <dd>{{ row.dye_lot_requirement }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.quantity') }}</dt>
                <dd>{{ row.quantity }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.quantityKg') }}</dt>
                <dd>{{ row.quantity_kg != null ? row.quantity_kg : '-' }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.pricingKg') }}</dt>
                <dd>{{ row.pricing_kg != null ? row.pricing_kg : '-' }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.unitPrice') }}</dt>
                <dd>{{ row.unit_price }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.subtotal') }}</dt>
                <dd>{{ row.subtotal }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('sales.orderDetail.tolerance') }}</dt>
                <dd>{{ row.quantity_tolerance_pct }}</dd>
              </div>
            </dl>
          </li>
        </ul>
      </section>

      <el-table v-if="!isPhone" :data="order?.items || []" border class="items-table">
        <el-table-column
          prop="product_code"
          :label="t('sales.orderDetail.productCode')"
          width="140"
        />
        <el-table-column
          prop="product_name"
          :label="t('sales.orderDetail.product')"
          min-width="160"
        />
        <el-table-column :label="t('sales.orderDetail.colorNo')" width="110">
          <template #default="{ row }">{{
            row.color_no || t('sales.orderDetail.greige')
          }}</template>
        </el-table-column>
        <el-table-column
          prop="dye_lot_requirement"
          :label="t('sales.orderDetail.dyeLotNo')"
          width="110"
        />
        <el-table-column
          prop="quantity"
          :label="t('sales.orderDetail.quantity')"
          width="100"
          align="right"
        />
        <el-table-column :label="t('sales.orderDetail.quantityKg')" width="120" align="right">
          <template #default="{ row }">{{
            row.quantity_kg != null ? row.quantity_kg : '-'
          }}</template>
        </el-table-column>
        <el-table-column :label="t('sales.orderDetail.pricingKg')" width="120" align="right">
          <template #default="{ row }">{{
            row.pricing_kg != null ? row.pricing_kg : '-'
          }}</template>
        </el-table-column>
        <el-table-column
          prop="unit_price"
          :label="t('sales.orderDetail.unitPrice')"
          width="100"
          align="right"
        />
        <el-table-column
          prop="subtotal"
          :label="t('sales.orderDetail.subtotal')"
          width="120"
          align="right"
        />
        <el-table-column
          prop="quantity_tolerance_pct"
          :label="t('sales.orderDetail.tolerance')"
          width="100"
          align="right"
        >
          <template #default="{ row }">
            {{
              row.quantity_tolerance_pct != null ? Number(row.quantity_tolerance_pct) + '%' : '-'
            }}
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <ConvertToContractDialog
      v-model:visible="convertDialogVisible"
      :order-id="order?.id ?? null"
      @success="onConvertSuccess"
    />
  </div>
</template>

<script setup lang="ts">
import { computed, ref, onMounted } from 'vue';
import StatusTag from '@/components/StatusTag.vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { getSalesOrderById, type SalesOrder } from '@/api/sales';
import {
  SALES_ORDER_CONVERTIBLE_TO_CONTRACT_STATUSES,
  salesStatusLabelKey,
  salesStatusColor,
} from '@/utils/sales-status';
import { logAuxLoadFailure } from '@/utils/logger';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/router';
import { PERMISSIONS } from '@/constants/permissions';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { loadOrderCurrencies, formatOrderAmount } from './composables/useOrderCurrency';
import { formatDateOnly } from '@/utils';
import ConvertToContractDialog from './ConvertToContractDialog.vue';

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const route = useRoute();
const router = useRouter();
const { t } = useI18n({ useScope: 'global' });
const userStore = useUserStore();

const order = ref<SalesOrder | null>(null);
const loading = ref(false);
const convertDialogVisible = ref(false);

/** 状态文案：词表外的值由 utils/sales-status 抛错暴露，不再回显裸枚举；详情未加载时无状态可显示 */
const statusLabel = computed(() => {
  const key = salesStatusLabelKey(order.value?.status);
  return key ? t(key) : '';
});

// 转合同入口可见性与后端转换门同源：仅「已审核起活跃态」且持 sales-contracts:create 才给入口，
// 与列表行操作共用 utils/sales-status 的同一集合常量。重复转换在对话框内按 preview 提示。
const canConvertContract = computed(() => {
  const status = order.value?.status;
  if (!status) return false;
  if (!(SALES_ORDER_CONVERTIBLE_TO_CONTRACT_STATUSES as readonly string[]).includes(status)) {
    return false;
  }
  return hasRoutePermission(
    PERMISSIONS.SALES_CONTRACT_CREATE,
    userStore.userInfo?.permissions || []
  );
});

/** 转换成功（草稿合同已建）：跳到销售合同页并按 contract_id 定位打开该合同全文 */
function onConvertSuccess(contractId: number) {
  void router.push({
    path: '/sales',
    query: { workspace_tab: 'contracts', contract_id: String(contractId) },
  });
}

/** 已有合同的订单：跳到销售合同页并按 contract_id 打开该合同全文 */
function onViewContract() {
  if (order.value?.contract_id == null) return;
  void router.push({
    path: '/sales',
    query: { workspace_tab: 'contracts', contract_id: String(order.value.contract_id) },
  });
}

onMounted(async () => {
  void loadOrderCurrencies();
  loading.value = true;
  try {
    const res = await getSalesOrderById(Number(route.params.id));
    order.value = res.data ?? null;
  } catch (e: unknown) {
    logAuxLoadFailure(t('sales.orderDetail.log.loadFailed'), e);
  } finally {
    loading.value = false;
  }
});
</script>

<style scoped>
.order-detail-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}
.page-title {
  font-size: 20px;
  color: var(--bx-text-primary);
  margin: 0;
}
.header-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}
.items-table {
  margin-top: 16px;
  width: 100%;
}

.items-mobile {
  margin-top: 16px;
}

.items-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.items-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.items-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.items-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.items-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.items-mobile .field-emphasis dd {
  font-weight: 500;
}
</style>
