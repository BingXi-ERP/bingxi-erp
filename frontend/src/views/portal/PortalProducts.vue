<!--
  PortalProducts.vue - 客户可见商品档案
  数据源：GET /customer-portal/products（PortalProductView）。
  只提供 search 筛选：后端 PortalProductListQuery 另有 status，但商品状态由
  services/product_ops/crud.rs 透传 args.status、本域未收口出常量词表源，
  门户不猜取值建下拉（选了筛不出数据比没有筛选更糟）。
  product_type / grade 是中文业务词表（坯布/成品布/辅料、等级原值），按后端原值直出，禁止英文化。
-->
<template>
  <div class="portal-list">
    <h2 class="portal-page-title">{{ t('portal.products.title') }}</h2>

    <el-card shadow="never" class="portal-filter">
      <el-form :inline="true">
        <el-form-item :label="t('portal.products.filterSearch')">
          <el-input
            v-model="searchKeyword"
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
        :aria-label="t('portal.products.title')"
      >
        <el-table-column
          prop="code"
          :label="t('portal.products.columnCode')"
          width="150"
          show-overflow-tooltip
        />
        <el-table-column
          prop="name"
          :label="t('portal.products.columnName')"
          min-width="180"
          show-overflow-tooltip
        />
        <el-table-column
          prop="specification"
          :label="t('portal.products.columnSpecification')"
          width="150"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.specification || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="product_type"
          :label="t('portal.products.columnProductType')"
          width="120"
        />
        <el-table-column
          prop="fabric_composition"
          :label="t('portal.products.columnFabricComposition')"
          min-width="160"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.fabric_composition || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="yarn_count"
          :label="t('portal.products.columnYarnCount')"
          width="130"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.yarn_count || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="unit"
          :label="t('portal.products.columnUnit')"
          width="90"
          align="center"
        />
        <el-table-column
          prop="product_grade"
          :label="t('portal.products.columnGrade')"
          width="100"
          align="center"
        >
          <template #default="{ row }">{{ row.product_grade || '—' }}</template>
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
import { getPortalProducts, type PortalProduct } from '@/api/customer-portal';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

const rows = ref<PortalProduct[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const loading = ref(false);
const searchKeyword = ref('');

const fetchRows = async () => {
  loading.value = true;
  try {
    const res = await getPortalProducts({
      search: searchKeyword.value || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    logger.error(t('portal.products.loadFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('portal.products.loadFailed'));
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
  searchKeyword.value = '';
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
