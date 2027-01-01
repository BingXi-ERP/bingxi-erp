<template>
  <div class="export-inspections-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('exportInspections.title') }}</h2>
        <div class="header-actions">
          <el-input
            v-model="queryNo"
            :placeholder="t('exportInspections.noPlaceholder')"
            clearable
            style="width: 180px"
            @keyup.enter="handleFilter"
            @clear="handleFilter"
          />
          <el-select
            v-model="queryResult"
            :placeholder="t('exportInspections.allResults')"
            clearable
            style="width: 140px"
            @change="handleFilter"
          >
            <el-option
              v-for="(label, key) in resultTextMap"
              :key="key"
              :label="label"
              :value="key"
            />
          </el-select>
        </div>
      </div>

      <el-table v-loading="loading" :data="inspectionList" border>
        <el-table-column
          prop="inspection_no"
          :label="t('exportInspections.colInspectionNo')"
          min-width="170"
        />
        <el-table-column
          prop="sales_order_id"
          :label="t('exportInspections.colSalesOrder')"
          width="100"
          align="center"
        />
        <el-table-column
          prop="product_name"
          :label="t('exportInspections.colProduct')"
          min-width="130"
          show-overflow-tooltip
        />
        <el-table-column prop="hs_code" :label="t('exportInspections.colHsCode')" width="120" />
        <el-table-column
          prop="inspection_type"
          :label="t('exportInspections.colInspectionType')"
          width="110"
          align="center"
        />
        <el-table-column
          prop="inspection_agency"
          :label="t('exportInspections.colInspectionAgency')"
          min-width="130"
          show-overflow-tooltip
        />
        <el-table-column
          prop="inspection_date"
          :label="t('exportInspections.colInspectionDate')"
          width="120"
          align="center"
        />
        <el-table-column
          prop="result"
          :label="t('exportInspections.colResult')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="inspectionResultTagMap[row.result] ?? 'info'">
              {{ resultTextMap[row.result] ?? row.result }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="certificate_no"
          :label="t('exportInspections.colCertificateNo')"
          min-width="140"
        >
          <template #default="{ row }">{{ row.certificate_no || '-' }}</template>
        </el-table-column>
        <el-table-column
          :label="t('exportInspections.colActions')"
          width="150"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button size="small" link type="primary" @click="handleDetail(row)">{{
              t('exportInspections.detail')
            }}</el-button>
            <el-button size="small" link type="primary" @click="handlePrint(row)">{{
              t('exportInspections.print')
            }}</el-button>
          </template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :total="total"
        :page-sizes="[10, 20, 50]"
        layout="total, sizes, prev, pager, next"
        style="margin-top: 16px; justify-content: flex-end"
        @current-change="loadList"
        @size-change="handleFilter"
      />
    </el-card>

    <el-dialog
      v-model="detailVisible"
      class="document-large-dialog"
      :title="t('exportInspections.detailTitle')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item :label="t('exportInspections.colInspectionNo')">{{
          detailRow.inspection_no
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colResult')">
          <el-tag :type="inspectionResultTagMap[detailRow.result] ?? 'info'">
            {{ resultTextMap[detailRow.result] ?? detailRow.result }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colSalesOrderId')">{{
          detailRow.sales_order_id
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colDeliveryNoteId')">{{
          detailRow.delivery_id ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colProduct')">{{
          detailRow.product_name
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colHsCode')">{{
          detailRow.hs_code
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colInspectionType')">{{
          detailRow.inspection_type
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colInspectionAgency')">{{
          detailRow.inspection_agency
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colInspectionDate')">{{
          detailRow.inspection_date
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colCertificateNo')">{{
          detailRow.certificate_no || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colCertificateExpiry')">{{
          detailRow.certificate_expiry || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colReportLink')">{{
          detailRow.report_url || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colRemark')" :span="2">{{
          detailRow.remarks || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('exportInspections.colCreatedAt')" :span="2">{{
          detailRow.created_at
        }}</el-descriptions-item>
      </el-descriptions>
      <template #footer>
        <el-button @click="detailVisible = false">{{ t('common.close') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { computed, onMounted, ref } from 'vue';
import { msg } from '@/utils/message';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  getExportInspectionList,
  getExportInspectionPrintUrl,
  inspectionResultTagMap,
  type ExportInspection,
} from '@/api/export-inspection';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const resultTextMap: Record<string, string> = {
  pending: t('exportInspections.resultPending'),
  pass: t('exportInspections.resultPass'),
  fail: t('exportInspections.resultFail'),
};

const loading = ref(false);
const inspectionList = ref<ExportInspection[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const queryNo = ref('');
const queryResult = ref('');
const detailVisible = ref(false);
const detailRow = ref<ExportInspection | null>(null);

/** 响应解包防御：兼容数组 / { items } 分页包装，避免 el-table "r is not iterable" */
const unwrapList = (payload: unknown): ExportInspection[] => {
  if (Array.isArray(payload)) return payload;
  const paged = payload as { items?: ExportInspection[] } | null;
  return paged?.items ?? [];
};

const loadList = async () => {
  loading.value = true;
  try {
    const data = await getExportInspectionList({
      page: page.value,
      page_size: pageSize.value,
      inspection_no: queryNo.value || undefined,
      result: queryResult.value || undefined,
    });
    inspectionList.value = unwrapList(data);
    total.value = Array.isArray(data) ? data.length : (data?.total ?? 0);
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice26');
    }
  } finally {
    loading.value = false;
  }
};

const handleFilter = () => {
  page.value = 1;
  loadList();
};

const handleDetail = (row: ExportInspection) => {
  detailRow.value = row;
  detailVisible.value = true;
};

const handlePrint = (row: ExportInspection) => {
  window.open(getExportInspectionPrintUrl(row.id), '_blank');
};

onMounted(() => {
  loadList();
});
</script>

<style scoped>
.export-inspections-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}

.page-header h2 {
  margin: 0;
  font-size: 20px;
}

.header-actions {
  display: flex;
  gap: 12px;
  align-items: center;
}

@media (max-width: 767px) {
  .export-inspections-page {
    padding: 12px;
  }
}
</style>
