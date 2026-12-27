<!--
  FabricStockTab.vue - 面料库存（批次+色号+仓库维度）
  列表查询（getStockFabricList）+ 面料入库（createStockFabric）
  数据源：/inventory/stock/fabric（api/inventory.ts 封装）
-->
<template>
  <div class="fabric-stock-tab">
    <div class="tab-toolbar">
      <el-button type="primary" @click="dialogVisible = true">
        {{ t('inventory.fabricStock.create') }}
      </el-button>
      <el-button :loading="loading" @click="fetchFabricStock">
        {{ t('common.refresh') }}
      </el-button>
    </div>

    <section v-if="isPhone" v-loading="loading" class="fabric-mobile">
      <ul class="card-list">
        <li v-for="(row, index) in rows" :key="(row.id as number) ?? index" class="card-item">
          <dl class="card-fields">
            <div class="field">
              <dt>ID</dt>
              <dd>{{ row.id }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.reservation.product') }}</dt>
              <dd>{{ productLabel(row.product_id) }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colWarehouse') }}</dt>
              <dd>{{ warehouseLabel(row.warehouse_id) }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colBatchNo') }}</dt>
              <dd>{{ row.batch_no }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colDyeLot') }}</dt>
              <dd>{{ row.dye_lot_no || '-' }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.stockTab.colLocation') }}</dt>
              <dd>{{ row.bin_location || '-' }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.fabricStock.colorNo') }}</dt>
              <dd>{{ row.color_no }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.fabricStock.grade') }}</dt>
              <dd>{{ row.grade }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.fabricStock.meters') }}</dt>
              <dd>{{ row.quantity_meters }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('inventory.fabricStock.kg') }}</dt>
              <dd>{{ row.quantity_kg }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('common.createTime') }}</dt>
              <dd>{{ formatDateTime(row.created_at) }}</dd>
            </div>
          </dl>
        </li>
      </ul>
    </section>

    <el-table v-if="!isPhone" v-loading="loading" :data="rows" border stripe>
      <el-table-column prop="id" label="ID" width="70" />
      <el-table-column :label="t('inventory.reservation.product')" width="140">
        <template #default="{ row }">{{ productLabel(row.product_id) }}</template>
      </el-table-column>
      <el-table-column :label="t('inventory.stockTab.colWarehouse')" width="120">
        <template #default="{ row }">{{ warehouseLabel(row.warehouse_id) }}</template>
      </el-table-column>
      <el-table-column prop="batch_no" :label="t('inventory.stockTab.colBatchNo')" width="130" />
      <el-table-column prop="color_no" :label="t('inventory.fabricStock.colorNo')" width="110" />
      <el-table-column prop="grade" :label="t('inventory.fabricStock.grade')" width="90" />
      <el-table-column
        prop="quantity_meters"
        :label="t('inventory.fabricStock.meters')"
        width="110"
        align="right"
      >
        <template #default="{ row }">{{
          Number(row.quantity_meters ?? 0).toLocaleString()
        }}</template>
      </el-table-column>
      <el-table-column
        prop="quantity_kg"
        :label="t('inventory.fabricStock.kg')"
        width="110"
        align="right"
      >
        <template #default="{ row }">{{ Number(row.quantity_kg ?? 0).toLocaleString() }}</template>
      </el-table-column>
      <el-table-column :label="t('inventory.stockTab.colLocation')" width="110">
        <template #default="{ row }">{{ row.bin_location || '-' }}</template>
      </el-table-column>
      <el-table-column :label="t('common.createTime')" width="170">
        <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
      </el-table-column>
    </el-table>

    <el-dialog
      v-model="dialogVisible"
      :title="t('inventory.fabricStock.create')"
      :width="isPhone ? '95%' : '500px'"
    >
      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="110px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('inventory.reservation.product')" prop="product_id">
          <!--
            产品选择为服务端搜索（GET /products 分页上限 100，本地全量过滤会截断）：
            按名称/编码搜索取首页，选中值写 form.product_id 随保存落库；
            替代原「产品 ID」数字输入：可搜名称、搜不到才输 ID 且必须命中真实产品；选中后带入匹配可回显、带不出来才允许匹配。
          -->
          <el-select
            v-model="form.product_id"
            filterable
            remote
            clearable
            :remote-method="searchProducts"
            :loading="productLoading"
            :placeholder="t('quotations.itemEditor.selectProduct')"
            style="width: 100%"
            @change="handleProductChange"
          >
            <el-option
              v-for="p in productOptions"
              :key="p.id"
              :label="p.product_name"
              :value="p.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('inventory.stockTab.colWarehouse')" prop="warehouse_id">
          <el-select v-model="form.warehouse_id" filterable>
            <el-option
              v-for="wh in warehouses"
              :key="wh.id"
              :label="wh.warehouse_name"
              :value="wh.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('inventory.stockTab.colBatchNo')" prop="batch_no">
          <el-input v-model="form.batch_no" />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.colorNo')" prop="color_no">
          <el-input v-model="form.color_no" />
        </el-form-item>
        <el-form-item :label="t('inventory.stockTab.colDyeLot')" prop="dye_lot_no">
          <el-input v-model="form.dye_lot_no" />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.pieceNo')" prop="piece_no">
          <el-input
            v-model="form.piece_no"
            :placeholder="t('inventory.fabricStock.pieceNoPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.binLocation')" prop="bin_location">
          <el-input
            v-model="form.bin_location"
            :placeholder="t('inventory.fabricStock.binLocationPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.grade')" prop="grade">
          <el-select v-model="form.grade">
            <el-option label="一等品" value="一等品" />
            <el-option label="二等品" value="二等品" />
            <el-option label="合格品" value="合格品" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.meters')" prop="quantity_meters">
          <NumericInput v-model="form.quantity_meters" :min="0" :precision="2" />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.kg')" prop="quantity_kg">
          <NumericInput v-model="form.quantity_kg" :min="0" :precision="2" />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.gramWeight')" prop="gram_weight">
          <NumericInput v-model="form.gram_weight" :min="0" :precision="2" />
        </el-form-item>
        <el-form-item :label="t('inventory.fabricStock.width')" prop="width">
          <NumericInput v-model="form.width" :min="0" :precision="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="submitting" @click="handleSubmit">
          {{ t('common.save') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, onMounted } from 'vue';
import { logAuxLoadFailure } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import type { FormInstance, FormRules } from 'element-plus';
import { getStockFabricList, createStockFabric, type StockFabricResponse } from '@/api/inventory';
import { formatDateTime } from '@/utils';
import { isGlobalErrorShown } from '@/api/request';
import { getWarehouseList, type Warehouse } from '@/api/warehouse';
import { getProductList, type Product } from '@/api/product';
import NumericInput from '@/components/NumericInput.vue';
import { useBreakpoint } from '@/composables/useBreakpoint';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const rows = ref<StockFabricResponse[]>([]);
const warehouses = ref<Warehouse[]>([]);
const productOptions = ref<Product[]>([]);
const productLoading = ref(false);
const loading = ref(false);
const dialogVisible = ref(false);
const submitting = ref(false);
const formRef = ref<FormInstance>();

const productLabel = (productId: number | undefined) =>
  productOptions.value.find(p => p.id === productId)?.product_name ?? String(productId ?? '');
const warehouseLabel = (warehouseId: number | undefined) =>
  warehouses.value.find(w => w.id === warehouseId)?.warehouse_name ?? String(warehouseId ?? '');

const fetchFabricStock = async () => {
  loading.value = true;
  try {
    const res = await getStockFabricList({ page: 1, page_size: 100 });
    rows.value = res.data ?? [];
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    loading.value = false;
  }
};

const form = reactive({
  product_id: undefined as number | undefined,
  warehouse_id: undefined as number | undefined,
  batch_no: '',
  color_no: '',
  dye_lot_no: '',
  piece_no: '',
  bin_location: '',
  grade: '一等品',
  quantity_meters: 0,
  quantity_kg: 0,
  gram_weight: 0,
  width: 0,
});

const rules: FormRules = {
  product_id: [
    { required: true, message: t('inventory.reservation.productRequired'), trigger: 'change' },
  ],
  warehouse_id: [
    { required: true, message: t('inventory.reservation.warehouseRequired'), trigger: 'change' },
  ],
  batch_no: [
    { required: true, message: t('inventory.fabricStock.batchRequired'), trigger: 'blur' },
  ],
};

/** 选中产品后从主档带出克重/幅宽（主档未配置则置空，不伪造 0） */
const handleProductChange = (productId: number | undefined) => {
  if (!productId) {
    form.gram_weight = 0;
    form.width = 0;
    return;
  }
  const product = productOptions.value.find(p => p.id === productId);
  const gram = Number(product?.gram_weight ?? 0);
  const width = Number(product?.width ?? 0);
  form.gram_weight = Number.isFinite(gram) ? gram : 0;
  form.width = Number.isFinite(width) ? width : 0;
};

const handleSubmit = async () => {
  const valid = await formRef.value?.validate().catch(() => false);
  if (!valid || !form.product_id || !form.warehouse_id) return;
  submitting.value = true;
  try {
    // 表单字段与 CreateStockRequest 一致，显式构造强类型请求体
    await createStockFabric({
      product_id: form.product_id,
      warehouse_id: form.warehouse_id,
      batch_no: form.batch_no,
      color_no: form.color_no,
      dye_lot_no: form.dye_lot_no || undefined,
      piece_no: form.piece_no.trim() || undefined,
      bin_location: form.bin_location.trim() || undefined,
      grade: form.grade,
      quantity_meters: form.quantity_meters,
      quantity_kg: form.quantity_kg,
      gram_weight: form.gram_weight || undefined,
      width: form.width || undefined,
    });
    ElMessage.success(t('common.success'));
    dialogVisible.value = false;
    fetchFabricStock();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    submitting.value = false;
  }
};

const fetchWarehouses = async () => {
  try {
    const res = await getWarehouseList({ page: 1, page_size: 1000 });
    warehouses.value = res.data?.items || [];
  } catch (error) {
    logAuxLoadFailure(t('inventory.fabricStock.loadWarehousesFailed'), error);
    warehouses.value = [];
  }
};

// 服务端搜索产品（与仓内既有可搜索选择器同口径：filterable remote + 关键词搜索取首页）。
// 后端列表 page_size 上限为 100，一次性全量取数不可行，靠搜索命中。
const searchProducts = async (keyword: string) => {
  productLoading.value = true;
  try {
    const res = await getProductList({
      page: 1,
      page_size: 50,
      status: 'active',
      ...(keyword ? { search: keyword } : {}),
    });
    productOptions.value = res.data?.items ?? [];
  } catch (error) {
    logAuxLoadFailure(t('quotations.itemEditor.productLoadFailed'), error);
    productOptions.value = [];
  } finally {
    productLoading.value = false;
  }
};

defineExpose({ refresh: fetchFabricStock });

onMounted(() => {
  fetchFabricStock();
  fetchWarehouses();
  void searchProducts('');
});
</script>

<style scoped>
.tab-toolbar {
  margin-bottom: 12px;
  display: flex;
  gap: 8px;
}

.fabric-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.fabric-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.fabric-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.fabric-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.fabric-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}
</style>
