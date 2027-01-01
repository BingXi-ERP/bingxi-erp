<!--
  PurchaseContractDetail.vue - 采购合同查看详情对话框
  拆分自 purchase-contract/index.vue（P14 批 2 I-3 ）
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-dialog
    class="document-large-dialog"
    :model-value="visible"
    :title="t('purchaseContract.detail.title')"
    :width="isPhone ? '95%' : '1280px'"
    :aria-label="t('purchaseContract.detail.ariaLabel')"
    @update:model-value="onVisibleChange"
  >
    <el-descriptions :column="2" border>
      <el-descriptions-item :label="t('purchaseContract.detail.contractNo')">{{
        viewData.contract_no
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.contractName')">{{
        viewData.contract_name
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.supplier')">{{
        viewData.supplier_name
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.contractType')">{{
        viewData.contract_type
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.totalAmount')">{{
        formatCurrency(viewData.total_amount || 0)
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.signedDate')">{{
        viewData.signed_date
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.effectiveDate')">{{
        viewData.effective_date
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.expiryDate')">{{
        viewData.expiry_date
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.paymentTerms')">{{
        viewData.payment_terms || '-'
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.paymentMethod')">{{
        viewData.payment_method || '-'
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.deliveryDate')">{{
        viewData.delivery_date || '-'
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.deliveryLocation')">{{
        viewData.delivery_location || '-'
      }}</el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.status')">
        <el-tag :type="getStatusType(viewData.status)">{{
          getStatusLabel(viewData.status)
        }}</el-tag>
      </el-descriptions-item>
      <el-descriptions-item :label="t('purchaseContract.detail.remarks')" :span="2">{{
        viewData.remarks || '-'
      }}</el-descriptions-item>
    </el-descriptions>
    <!-- 产品明细（加急⑤：重量计价快照） -->
    <el-table
      v-if="detailItems.length > 0"
      :data="detailItems"
      size="small"
      border
      class="detail-items"
    >
      <el-table-column prop="line_no" :label="t('purchaseContract.form.itemLine')" width="60" />
      <el-table-column
        prop="product_id"
        :label="t('purchaseContract.form.itemProduct')"
        width="90"
      />
      <el-table-column prop="color_no" :label="t('purchaseContract.form.itemColorNo')" width="90">
        <template #default="{ row }">{{ row.color_no || '-' }}</template>
      </el-table-column>
      <el-table-column
        prop="dye_lot_no"
        :label="t('purchaseContract.form.itemDyeLotNo')"
        width="90"
      >
        <template #default="{ row }">{{ row.dye_lot_no || '-' }}</template>
      </el-table-column>
      <el-table-column prop="piece_no" :label="t('purchaseContract.form.itemPieceNo')" width="90">
        <template #default="{ row }">{{ row.piece_no || '-' }}</template>
      </el-table-column>
      <el-table-column
        prop="quantity"
        :label="t('purchaseContract.form.itemQuantity')"
        width="100"
      />
      <el-table-column prop="unit" :label="t('purchaseContract.form.itemUnit')" width="70" />
      <el-table-column
        prop="pricing_kg"
        :label="t('purchaseContract.form.itemPricingKg')"
        width="100"
      >
        <template #default="{ row }">{{ row.pricing_kg ?? '-' }}</template>
      </el-table-column>
      <el-table-column
        prop="unit_price"
        :label="t('purchaseContract.form.itemUnitPrice')"
        width="100"
      />
      <el-table-column prop="amount" :label="t('purchaseContract.form.itemAmount')" width="110" />
    </el-table>
  </el-dialog>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { computed } from 'vue';

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
import { useI18n } from 'vue-i18n';
import { formatCurrency, getStatusType, getStatusLabel } from '../composables/pcFmts';
import { getPurchaseContractItems, type PurchaseContractItem } from '@/api/purchase-contract';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

// 详情数据类型（对齐后端 purchase_contract::Model 可空列）
interface PcViewData {
  id?: number;
  contract_no?: string;
  contract_name?: string;
  supplier_name?: string | null;
  contract_type?: string | null;
  total_amount?: number | string | null;
  signed_date?: string | null;
  effective_date?: string | null;
  expiry_date?: string | null;
  payment_terms?: string | null;
  payment_method?: string | null;
  delivery_date?: string | null;
  delivery_location?: string | null;
  status?: string;
  remarks?: string | null;
}

/**
 * 采购合同查看详情对话框组件
 */
const props = defineProps<{
  // 对话框可见性
  visible: boolean;
  // 详情数据
  viewData: PcViewData;
}>();

const detailItems = ref<PurchaseContractItem[]>([]);

watch(
  () => [props.visible, props.viewData.id] as const,
  ([visible, id]) => {
    detailItems.value = [];
    if (visible && id != null) {
      getPurchaseContractItems(id)
        .then(res => {
          detailItems.value = res.data;
        })
        .catch((e: unknown) => {
          logger.error(i18nGlobalLoadFailedMsg(), e);
        });
    }
  },
  { immediate: true }
);

function i18nGlobalLoadFailedMsg(): string {
  return t('purchaseContract.form.itemsLoadFailed');
}

const emit = defineEmits<{
  'update:visible': [v: boolean];
}>();

/** 关闭对话框 */
const onVisibleChange = (v: boolean) => {
  emit('update:visible', v);
};
</script>
