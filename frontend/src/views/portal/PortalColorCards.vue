<!--
  PortalColorCards.vue - 已发放给我司的色卡
  数据源：GET /customer-portal/color-cards（PortalColorCardView）。
  后端已把可见性收紧为「已发放给绑定客户且未删除」：
  color_card_issue::Column::CustomerId.eq(绑定客户) + Status.eq(IssueStatus::Issued) + IsDeleted.eq(false)，
  因此本页不含"申请色卡"等写面，只读。
-->
<template>
  <div class="portal-list">
    <h2 class="portal-page-title">{{ t('portal.colorCards.title') }}</h2>

    <el-card shadow="never" class="portal-filter">
      <el-form :inline="true">
        <el-form-item :label="t('portal.colorCards.filterKeyword')">
          <el-input
            v-model="keyword"
            clearable
            :placeholder="t('portal.common.keyword')"
            @keyup.enter="search"
          />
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
        :aria-label="t('portal.colorCards.title')"
      >
        <el-table-column
          prop="card_no"
          :label="t('portal.colorCards.columnNo')"
          width="160"
          show-overflow-tooltip
        />
        <el-table-column
          prop="card_name"
          :label="t('portal.colorCards.columnName')"
          min-width="180"
          show-overflow-tooltip
        />
        <el-table-column prop="card_type" :label="t('portal.colorCards.columnType')" width="130" />
        <el-table-column prop="season" :label="t('portal.colorCards.columnSeason')" width="120">
          <template #default="{ row }">{{ row.season || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="brand"
          :label="t('portal.colorCards.columnBrand')"
          width="130"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.brand || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="total_colors"
          :label="t('portal.colorCards.columnTotalColors')"
          width="110"
          align="right"
        />
        <el-table-column
          prop="color_fastness_grade"
          :label="t('portal.colorCards.columnFastness')"
          width="130"
        >
          <template #default="{ row }">{{ row.color_fastness_grade || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="description"
          :label="t('portal.colorCards.columnDescription')"
          min-width="200"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.description || '—' }}</template>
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
import { onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { getPortalColorCards, type PortalColorCard } from '@/api/customer-portal';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

const rows = ref<PortalColorCard[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const loading = ref(false);
const keyword = ref('');

const fetchRows = async () => {
  loading.value = true;
  try {
    const res = await getPortalColorCards({
      keyword: keyword.value || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    logger.error(t('portal.colorCards.loadFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.colorCards.loadFailed'));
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
  keyword.value = '';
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
