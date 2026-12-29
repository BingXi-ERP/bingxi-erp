<!--
  PortalOrderDetail.vue - 我的订单详情
  数据源：GET /customer-portal/sales-orders/{id}，出参是 PortalOrderView 单头视图。
  后端该视图不含订单行明细（白名单只放单号/状态/日期/金额/缸号批次），
  因此本页只渲染单头字段，不伪造明细表。非本客户的 ID 后端返 404，这里如实提示。
-->
<template>
  <div class="portal-detail">
    <div class="portal-detail__head">
      <el-button link @click="goBack">← {{ t('portal.common.back') }}</el-button>
      <h2 class="portal-page-title">{{ t('portal.detail.title') }}</h2>
    </div>

    <div v-loading="loading">
      <el-alert
        v-if="notFound"
        :title="t('portal.detail.notFound')"
        type="warning"
        :closable="false"
        show-icon
      />
      <el-descriptions v-else-if="data" :column="2" border>
        <el-descriptions-item :label="t('portal.detail.orderNo')">
          {{ data.order_no }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.orders.columnStatus')">
          <StatusTag :color-key="salesStatusColor(data.status)" size="small">
            {{ t(salesStatusLabelKey(data.status) ?? 'common.statusUnknown') }}
          </StatusTag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.orderDate')">
          {{ data.order_date.slice(0, 10) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.requiredDate')">
          {{ data.required_date ? data.required_date.slice(0, 10) : '—' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.shipDate')">
          {{ data.ship_date ? data.ship_date.slice(0, 10) : '—' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.grade')">
          {{ gradeText }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.orders.columnTotalAmount')">
          {{ formatDecimalText(data.total_amount) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.subtotal')">
          {{ formatDecimalText(data.subtotal) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.taxAmount')">
          {{ formatDecimalText(data.tax_amount) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.discountAmount')">
          {{ formatDecimalText(data.discount_amount) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.shippingCost')">
          {{ formatDecimalText(data.shipping_cost) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.orders.columnPaidAmount')">
          {{ formatDecimalText(data.paid_amount) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.orders.columnBalanceAmount')">
          {{ formatDecimalText(data.balance_amount) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.batchNo')">
          {{ data.batch_no || '—' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.colorNo')">
          {{ data.color_no || '—' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('portal.detail.dyeLotNo')">
          {{ data.dye_lot_no || '—' }}
        </el-descriptions-item>
      </el-descriptions>
    </div>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { computed, onMounted, ref } from 'vue';
import StatusTag from '@/components/StatusTag.vue';
import { useI18n } from 'vue-i18n';
import { useRoute, useRouter } from 'vue-router';
import { ElMessage } from 'element-plus';
import { getPortalOrder, type PortalOrder } from '@/api/customer-portal';
import { salesStatusLabelKey, salesStatusColor } from '@/utils/sales-status';
import { formatDecimalText } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });
const route = useRoute();
const router = useRouter();

const data = ref<PortalOrder | null>(null);
const loading = ref(false);
const notFound = ref(false);

/** grade 是中文等级词表（一等品/二等品/等外品），后端原值直出，不得英文化 */
const gradeText = computed(() => data.value?.grade || '—');

const fetchDetail = async () => {
  const id = Number(route.params.id);
  if (!Number.isInteger(id) || id <= 0) {
    notFound.value = true;
    return;
  }
  loading.value = true;
  notFound.value = false;
  try {
    const res = await getPortalOrder(id);
    data.value = res.data;
  } catch (e) {
    logger.error(t('portal.detail.loadFailed'), e);
    notFound.value = true;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.detail.loadFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const goBack = () => {
  router.push('/portal/orders');
};

onMounted(() => {
  fetchDetail();
});
</script>

<style scoped>
.portal-page-title {
  margin: 0;
  font-size: 20px;
  color: var(--el-text-color-primary);
}

.portal-detail__head {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-bottom: 16px;
}
</style>
