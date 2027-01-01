<template>
  <div class="certificates-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('certificatesOfOrigin.title') }}</h2>
        <div class="header-actions">
          <el-input
            v-model="queryInspectionId"
            :placeholder="t('certificatesOfOrigin.inspectionIdPlaceholder')"
            clearable
            style="width: 160px"
            @keyup.enter="handleFilter"
            @clear="handleFilter"
          />
          <el-select
            v-model="queryStatus"
            :placeholder="t('certificatesOfOrigin.allStatuses')"
            clearable
            style="width: 140px"
            @change="handleFilter"
          >
            <el-option
              v-for="(label, key) in statusTextMap"
              :key="key"
              :label="label"
              :value="key"
            />
          </el-select>
        </div>
      </div>

      <el-table v-loading="loading" :data="certificateList" border>
        <el-table-column
          prop="certificate_no"
          :label="t('certificatesOfOrigin.colCertificateNo')"
          min-width="170"
        />
        <el-table-column
          prop="inspection_id"
          :label="t('certificatesOfOrigin.colInspectionId')"
          width="110"
          align="center"
        >
          <template #default="{ row }">{{ row.inspection_id ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="product_name"
          :label="t('certificatesOfOrigin.colProduct')"
          min-width="130"
          show-overflow-tooltip
        />
        <el-table-column prop="hs_code" :label="t('certificatesOfOrigin.colHsCode')" width="120" />
        <el-table-column
          prop="origin_country"
          :label="t('certificatesOfOrigin.colOriginCountry')"
          width="100"
          align="center"
        />
        <el-table-column
          prop="destination_country"
          :label="t('certificatesOfOrigin.colDestinationCountry')"
          width="100"
          align="center"
        />
        <el-table-column :label="t('certificatesOfOrigin.colQuantity')" width="110" align="right">
          <template #default="{ row }">{{ row.quantity }} {{ row.unit }}</template>
        </el-table-column>
        <el-table-column
          prop="certificate_type"
          :label="t('certificatesOfOrigin.colCertificateType')"
          width="110"
          align="center"
        />
        <el-table-column
          prop="issue_date"
          :label="t('certificatesOfOrigin.colIssueDate')"
          width="120"
          align="center"
        />
        <el-table-column
          prop="status"
          :label="t('certificatesOfOrigin.colStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="certificateStatusTagMap[row.status] ?? 'info'">
              {{ statusTextMap[row.status] ?? t('certificatesOfOrigin.unknownStatus') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :label="t('certificatesOfOrigin.colActions')"
          width="150"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button size="small" link type="primary" @click="handleDetail(row)">{{
              t('certificatesOfOrigin.detail')
            }}</el-button>
            <el-button size="small" link type="primary" @click="handlePrint(row)">{{
              t('certificatesOfOrigin.print')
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
      :title="t('certificatesOfOrigin.detailTitle')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item :label="t('certificatesOfOrigin.colCertificateNo')">{{
          detailRow.certificate_no
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colStatus')">
          <el-tag :type="certificateStatusTagMap[detailRow.status] ?? 'info'">
            {{ statusTextMap[detailRow.status] ?? t('certificatesOfOrigin.unknownStatus') }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colInspectionId')">{{
          detailRow.inspection_id ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colCertificateType')">{{
          detailRow.certificate_type
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colProduct')">{{
          detailRow.product_name
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colHsCode')">{{
          detailRow.hs_code
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colOriginCountry')">{{
          detailRow.origin_country
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colDestinationCountry')">{{
          detailRow.destination_country
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colQuantity')"
          >{{ detailRow.quantity }} {{ detailRow.unit }}</el-descriptions-item
        >
        <el-descriptions-item :label="t('certificatesOfOrigin.colInvoiceAmount')">{{
          detailRow.invoice_amount ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colIssueDate')">{{
          detailRow.issue_date
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colExpiryDate')">{{
          detailRow.expiry_date || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colRemark')" :span="2">{{
          detailRow.remarks || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('certificatesOfOrigin.colCreatedAt')" :span="2">{{
          formatDateTime(detailRow.created_at)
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
import { formatDateTime } from '@/utils';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  getCertificateOfOriginList,
  getCertificateOfOriginPrintUrl,
  certificateStatusTagMap,
  type CertificateOfOrigin,
} from '@/api/certificate-of-origin';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const statusTextMap: Record<string, string> = {
  active: t('certificatesOfOrigin.statusActive'),
  revoked: t('certificatesOfOrigin.statusRevoked'),
  expired: t('certificatesOfOrigin.statusExpired'),
};

const loading = ref(false);
const certificateList = ref<CertificateOfOrigin[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const queryInspectionId = ref('');
const queryStatus = ref('');
const detailVisible = ref(false);
const detailRow = ref<CertificateOfOrigin | null>(null);

/** 响应解包防御：兼容数组 / { items } 分页包装，避免 el-table "r is not iterable" */
const unwrapList = (payload: unknown): CertificateOfOrigin[] => {
  if (Array.isArray(payload)) return payload;
  const paged = payload as { items?: CertificateOfOrigin[] } | null;
  return paged?.items ?? [];
};

const loadList = async () => {
  loading.value = true;
  try {
    const inspectionId = Number(queryInspectionId.value);
    const data = await getCertificateOfOriginList({
      page: page.value,
      page_size: pageSize.value,
      inspection_id: Number.isFinite(inspectionId) && inspectionId > 0 ? inspectionId : undefined,
      status: queryStatus.value || undefined,
    });
    certificateList.value = unwrapList(data);
    total.value = Array.isArray(data) ? data.length : (data?.total ?? 0);
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice21');
    }
  } finally {
    loading.value = false;
  }
};

const handleFilter = () => {
  page.value = 1;
  loadList();
};

const handleDetail = (row: CertificateOfOrigin) => {
  detailRow.value = row;
  detailVisible.value = true;
};

const handlePrint = (row: CertificateOfOrigin) => {
  window.open(getCertificateOfOriginPrintUrl(row.id), '_blank');
};

onMounted(() => {
  loadList();
});
</script>

<style scoped>
.certificates-page {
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
  .certificates-page {
    padding: 12px;
  }
}
</style>
