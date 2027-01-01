<!--
  OrderViewDialog.vue - 销售订单详情对话框
  来源：原 sales/index.vue 中 订单详情 dialog
  拆分日期：2026-06-15 B3-1
-->
<template>
  <el-dialog
    class="document-large-dialog"
    :model-value="visible"
    :title="t('sales.orderView.title')"
    :width="isPhone ? '95%' : '1280px'"
    :aria-label="t('sales.orderView.dialogAriaLabel')"
    @update:model-value="(v: boolean) => emit('update:visible', v)"
  >
    <el-descriptions :column="2" border>
      <el-descriptions-item :label="t('sales.orderView.orderNo')">{{
        order?.order_no
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.orderStatus')">
        <el-tag :type="getStatusType(order?.status)" size="small">
          {{ getStatusText(order?.status) }}
        </el-tag>
      </el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.customerName')">{{
        order?.customer_name
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.orderDate')">{{
        formatDateOnly(order?.order_date)
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.requiredDate')">{{
        formatDateOnly(order?.required_date)
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.contactPerson')">{{
        order?.contact_person
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.contactPhone')">{{
        order?.contact_phone
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.deliveryAddress')" :span="2">{{
        order?.shipping_address
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.orderAmount')">
        {{ formatOrderAmount(order?.total_amount, order?.currency) }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('sales.orderView.creatorName')">{{
        order?.creator_name
      }}</el-descriptions-item>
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

    <el-divider content-position="left">{{ t('sales.orderView.orderItems') }}</el-divider>
    <el-table :data="order?.items" border :aria-label="t('sales.orderView.itemsTableAriaLabel')">
      <el-table-column prop="product_name" :label="t('sales.orderView.productName')" />
      <el-table-column prop="product_code" :label="t('sales.orderView.productCode')" width="120" />
      <el-table-column :label="t('sales.orderView.colorNo')" width="120">
        <template #default="{ row }">{{ row.color_no || t('sales.orderView.greige') }}</template>
      </el-table-column>
      <el-table-column
        prop="quantity"
        :label="t('sales.orderView.quantity')"
        width="80"
        align="right"
      />
      <el-table-column prop="unit" :label="t('sales.orderView.unit')" width="60" />
      <el-table-column
        prop="unit_price"
        :label="t('sales.orderView.unitPrice')"
        width="100"
        align="right"
      >
        <template #default="{ row }">{{
          formatOrderAmount(row.unit_price, order?.currency)
        }}</template>
      </el-table-column>
      <el-table-column
        prop="subtotal"
        :label="t('sales.orderView.subtotal')"
        width="120"
        align="right"
      >
        <template #default="{ row }">
          <strong>{{ formatOrderAmount(row.subtotal, order?.currency) }}</strong>
        </template>
      </el-table-column>
      <el-table-column
        prop="quantity_tolerance_pct"
        :label="t('sales.orderView.tolerance')"
        width="100"
        align="right"
      >
        <template #default="{ row }">
          {{ row.quantity_tolerance_pct != null ? Number(row.quantity_tolerance_pct) + '%' : '-' }}
        </template>
      </el-table-column>
    </el-table>

    <template #footer>
      <el-button @click="emit('update:visible', false)">{{ t('common.cancel') }}</el-button>
      <el-button
        v-permission="PERMISSIONS.PRINT_TASK_CREATE"
        type="primary"
        :disabled="!order?.id"
        @click="printVisible = true"
      >
        {{ t('printDialog.submit') }}
      </el-button>
    </template>

    <PrintDocumentDialog
      v-model:visible="printVisible"
      doc-type="sales_order"
      :doc-id="order?.id ?? null"
      :doc-label="order?.order_no ?? ''"
      :variables="printVariables"
    />
  </el-dialog>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import type { SalesOrder } from '@/api/sales';
import PrintDocumentDialog from '@/components/Print/PrintDocumentDialog.vue';
import { PERMISSIONS } from '@/constants/permissions';
import { salesStatusLabelKey, salesStatusTagType } from '@/utils/sales-status';
import { formatDateOnly } from '@/utils';
import { loadOrderCurrencies, formatOrderAmount } from './composables/useOrderCurrency';

const { t } = useI18n({ useScope: 'global' });
void loadOrderCurrencies();
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const props = defineProps<{
  visible: boolean;
  order: SalesOrder | null;
}>();

const emit = defineEmits<{
  'update:visible': [value: boolean];
}>();

/** 打印对话框开关：doc_id 由本对话框查看的订单行带出，不在打印面手输主键 */
const printVisible = ref(false);

/** 打印模板变量：把订单真实字段交给模板预览端点做 {{key}} 占位符替换 */
const printVariables = computed<Record<string, unknown>>(() =>
  props.order ? Object.fromEntries(Object.entries(props.order)) : {}
);

const getStatusType = (status: string | undefined) => salesStatusTagType(status);

/** 状态文案：词表外的值由 utils/sales-status 抛错暴露，不再回显裸枚举；订单未加载时无状态可显示 */
const getStatusText = (status: string | undefined) => {
  const key = salesStatusLabelKey(status);
  return key ? t(key) : '';
};
</script>
