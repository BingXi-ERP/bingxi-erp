<!--
  CreateDlg - 新建采购单对话框
  任务编号: P13 批 1 B3 I-1（拆分 purchase/index.vue 新建采购单对话框）
  P9-3 批次 F Pattern A 重构：本地 ref 镜像 + watch 防循环 + emit 整体覆盖父组件
  新增：色号选择 + resolveSkuMapping 回填只读供应商品/色号/协议价
-->
<template>
  <el-dialog
    class="document-large-dialog"
    :model-value="modelValue"
    :title="t('purchase.createDlg.title')"
    :width="isPhone ? '95%' : '1280px'"
    :aria-label="t('purchase.createDlg.ariaLabel')"
    @update:model-value="(v: boolean) => emit('update:modelValue', v)"
  >
    <el-form
      ref="localFormRef"
      :model="localForm"
      :rules="rules"
      label-width="100px"
      :aria-label="t('purchase.createDlg.formAria')"
    >
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchase.createDlg.supplier')" prop="supplier_id">
            <el-select
              v-model="localForm.supplier_id"
              :placeholder="t('purchase.createDlg.supplierPlaceholder')"
              style="width: 100%"
              @change="onSupplierChangeWithLocal"
            >
              <el-option
                v-for="s in suppliers"
                :key="s.id"
                :label="s.supplier_name"
                :value="s.id"
              />
            </el-select>
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchase.createDlg.orderDate')" prop="order_date">
            <el-date-picker
              v-model="localForm.order_date"
              type="date"
              :placeholder="t('purchase.createDlg.datePlaceholder')"
              value-format="YYYY-MM-DD"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchase.createDlg.warehouse')" prop="warehouse_id">
            <el-select
              v-model="localForm.warehouse_id"
              :placeholder="t('purchase.createDlg.warehousePlaceholder')"
              style="width: 100%"
            >
              <el-option
                v-for="w in warehouses"
                :key="w.id"
                :label="w.warehouse_name"
                :value="w.id"
              />
            </el-select>
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchase.createDlg.department')" prop="department_id">
            <el-select
              v-model="localForm.department_id"
              disabled
              :placeholder="t('purchase.createDlg.departmentPlaceholder')"
              style="width: 100%"
            >
              <el-option v-for="d in departments" :key="d.id" :label="d.name" :value="d.id" />
            </el-select>
            <div v-if="!hasAccountDepartment" class="department-hint">
              {{ t('purchase.createDlg.departmentNoAccountHint') }}
            </div>
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchase.createDlg.requiredDate')">
            <el-date-picker
              v-model="localForm.required_date"
              type="date"
              :placeholder="t('purchase.createDlg.datePlaceholder')"
              value-format="YYYY-MM-DD"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchase.createDlg.remark')">
            <el-input
              v-model="localForm.remark"
              :placeholder="t('purchase.createDlg.remarkPlaceholder')"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-form-item :label="t('purchase.createDlg.detail')" prop="items">
        <div class="items-table">
          <div class="items-header">
            <span class="col-product">{{ t('purchase.createDlg.colProduct') }}</span>
            <span class="col-color">{{ t('purchase.createDlg.colColor') }}</span>
            <span class="col-qty">{{ t('purchase.createDlg.colQuantity') }}</span>
            <span class="col-price">{{ t('purchase.createDlg.colUnitPrice') }}</span>
            <span class="col-tax">{{ t('purchase.createDlg.colTaxRate') }}</span>
            <span class="col-supplier-info">{{ t('purchase.createDlg.colSupplierInfo') }}</span>
            <span class="col-amount">{{ t('purchase.createDlg.colAmount') }}</span>
            <span class="col-action">{{ t('purchase.createDlg.colOperation') }}</span>
          </div>
          <div v-for="(item, index) in localForm.items" :key="index" class="items-row">
            <el-select
              v-model="item.product_id"
              :placeholder="t('purchase.createDlg.productPlaceholder')"
              class="col-product"
              filterable
              @change="onProductSelect(index)"
            >
              <el-option v-for="p in products" :key="p.id" :label="p.product_name" :value="p.id" />
            </el-select>
            <el-select-v2
              v-model="item.color_id"
              :options="getColorOptions(index)"
              :placeholder="t('purchase.createDlg.colorPlaceholder')"
              :loading="itemColorLoading[index]"
              filterable
              clearable
              class="col-color"
              @change="onColorSelectWithLocal(index)"
            />
            <NumericInput
              v-model="item.quantity"
              class="col-qty"
              :min="1"
              @change="onCalculateSubtotal(item)"
            />
            <NumericInput
              v-model="item.unit_price"
              class="col-price"
              :placeholder="t('purchase.createDlg.unitPricePlaceholder')"
              :min="0"
              :precision="2"
              @change="onCalculateSubtotal(item)"
            />
            <NumericInput
              v-model="item.tax_rate"
              :placeholder="t('purchase.createDlg.taxRatePlaceholder')"
              class="col-tax"
              :min="0"
              :max="999.9999"
              :precision="4"
            />
            <div class="col-supplier-info">
              <span v-if="item.resolved" class="resolved-text">
                {{ item.resolved.supplier_product_code }}
                <template v-if="item.resolved.supplier_color_no">
                  / {{ item.resolved.supplier_color_no }}
                </template>
              </span>
              <!-- 解析被拒时把后端点名的原因就地显示，不再留一个和"还没选东西"长得一样的空白，
                   操作员据此才知道要去SKU对照表补哪一级对照；列宽不足被截断时靠 title 看全文 -->
              <span
                v-else-if="item.resolve_error"
                class="resolved-error"
                :title="item.resolve_error"
                >{{ item.resolve_error }}</span
              >
              <!-- 只有真正发起了解析请求才显示"正在校验"：三要素齐备但未发起（idle）不是校验中 -->
              <span v-else-if="item.resolve_state === 'resolving'" class="resolved-placeholder">{{
                t('purchase.createDlg.supplierInfoResolving')
              }}</span>
              <span
                v-else-if="item.product_id && item.color_id && localForm.supplier_id"
                class="resolved-placeholder"
                >{{ t('purchase.createDlg.supplierInfoUnresolved') }}</span
              >
              <span v-else-if="item.product_id && item.color_id" class="resolved-placeholder">{{
                t('purchase.createDlg.supplierInfoNeedSupplier')
              }}</span>
              <span v-else class="resolved-placeholder">--</span>
              <!-- 补对照入口独立成行：供应商标识列定宽且不换行，入口挤在同一行会被截断点不到
                   （第三方工单 BUG-002「无快速新建SKU入口」的可见性根因）。
                   就地新建覆盖"供应商商品已存在"的场景，供应商商品本身还没建时只能去对照表补录 -->
              <span
                v-if="
                  item.resolve_error ||
                  (item.product_id &&
                    item.color_id &&
                    localForm.supplier_id &&
                    item.resolve_state !== 'resolving')
                "
                class="supplier-info-actions"
              >
                <el-button
                  v-permission="PERMISSIONS.SKU_MAPPING_CREATE"
                  link
                  type="primary"
                  size="small"
                  class="quick-mapping-btn"
                  @click="openQuickMapping(index)"
                  >{{ t('purchase.createDlg.quickMapping') }}</el-button
                >
                <el-button
                  v-permission="PERMISSIONS.SKU_MAPPING_READ"
                  link
                  type="primary"
                  size="small"
                  class="open-sku-mapping-btn"
                  @click="openSkuMappingList"
                  >{{ t('purchase.createDlg.openSkuMappingList') }}</el-button
                >
              </span>
            </div>
            <NumericInput v-model="item.subtotal" class="col-amount" readonly :precision="2" />
            <el-button
              class="col-action"
              size="small"
              type="danger"
              :disabled="localForm.items.length <= 1"
              @click="onRemoveItem(index)"
              >{{ t('purchase.createDlg.delete') }}</el-button
            >
          </div>
          <el-button type="text" @click="onAddItem">{{
            t('purchase.createDlg.addItem')
          }}</el-button>
        </div>
      </el-form-item>
      <el-form-item :label="t('purchase.createDlg.totalAmount')">
        <span class="total-amount">¥{{ calculateTotal().toLocaleString() }}</span>
      </el-form-item>
    </el-form>
    <template #footer>
      <span class="dialog-footer">
        <el-button @click="onCancel">{{ t('purchase.createDlg.cancel') }}</el-button>
        <el-button type="primary" :loading="creating" :disabled="creating" @click="onSubmit">{{
          t('purchase.createDlg.confirm')
        }}</el-button>
      </span>
    </template>

    <!-- 快速新建 SKU 对照：三要素（供应商/我方产品/我方色号）由当前行带入且只读，
         操作员只需选供应商商品与供应商色号（均可远程搜索，色号必须从下拉选中以落到
         supplier_product_color_id，手敲文本不落库）。 -->
    <el-dialog
      v-model="quickMappingVisible"
      :title="t('purchase.createDlg.quickMappingTitle')"
      width="560px"
      append-to-body
    >
      <el-form label-width="120px">
        <el-form-item :label="t('purchase.createDlg.quickMappingSupplier')">
          <el-input :model-value="quickMapping.supplierName" disabled />
        </el-form-item>
        <el-form-item :label="t('purchase.createDlg.quickMappingProduct')">
          <el-input :model-value="quickMapping.productLabel" disabled />
        </el-form-item>
        <el-form-item :label="t('purchase.createDlg.quickMappingColor')">
          <el-input :model-value="quickMapping.colorLabel" disabled />
        </el-form-item>
        <el-form-item :label="t('purchase.createDlg.quickMappingSupplierProduct')" required>
          <el-select-v2
            v-model="quickMapping.supplierProductId"
            :options="quickMappingProductOptions"
            :loading="quickMappingProductLoading"
            filterable
            remote
            :remote-method="searchQuickMappingProducts"
            style="width: 100%"
            @change="handleQuickMappingProductChange"
          />
        </el-form-item>
        <el-form-item :label="t('purchase.createDlg.quickMappingSupplierColor')">
          <el-select-v2
            v-model="quickMapping.supplierProductColorId"
            :options="quickMappingColorOptions"
            :loading="quickMappingColorLoading"
            :disabled="!quickMapping.supplierProductId"
            filterable
            remote
            :remote-method="searchQuickMappingColors"
            clearable
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="t('purchase.createDlg.quickMappingLeadTime')">
          <NumericInput v-model="quickMapping.leadTime" :min="0" :integer="true" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="quickMappingVisible = false">{{
          t('purchase.createDlg.cancel')
        }}</el-button>
        <el-button
          type="primary"
          :loading="quickMappingSaving"
          :disabled="!quickMapping.supplierProductId"
          @click="submitQuickMapping"
          >{{ t('purchase.createDlg.quickMappingSave') }}</el-button
        >
      </template>
    </el-dialog>
  </el-dialog>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { useBreakpoint } from '@/composables/useBreakpoint';

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
import { deepClone } from '@/utils';
import { logAuxLoadFailure } from '@/utils/logger';
import NumericInput from '@/components/NumericInput.vue';
import { computed, ref, watch, nextTick } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { ElMessage, type FormRules, type FormInstance } from 'element-plus';
import { PERMISSIONS } from '@/constants/permissions';
import { useUserStore } from '@/store/user';
import type { Supplier } from '@/api/supplier';
import type { Product, ProductColor } from '@/api/product';
import type { Warehouse } from '@/api/warehouse';
import type { Department } from '@/api/department';
import { getProductColorList } from '@/api/product';
import { createSkuMapping } from '@/api/sku-mapping';
import { getSupplierProductColorList, getSupplierProductList } from '@/api/supplier-product';
import {
  withLiveResolveFields,
  type CreateFormData,
  type CreateItem,
} from '../composables/useCreate';

const { t } = useI18n({ useScope: 'global' });
const router = useRouter();

const props = defineProps<{
  modelValue: boolean;
  form: CreateFormData;
  rules: FormRules;
  suppliers: Supplier[];
  products: Product[];
  warehouses: Warehouse[];
  departments: Department[];
  // 建单在途（父组件管理）：为真时确认按钮转圈并禁用，避免连点重复建单
  creating: boolean;
  onSubmit: () => void;
  onCancel: () => void;
  onAddItem: () => void;
  onRemoveItem: (index: number) => void;
  onProductSelect: (index: number) => void;
  onColorSelect: (
    index: number,
    overrides?: {
      supplier_id?: number | null;
      product_id?: number | null;
      color_id?: number | null;
      color_no?: string | null;
    }
  ) => void;
  onSupplierChange: (supplierId?: number) => void;
  onCalculateSubtotal: (item: CreateItem) => void;
  calculateTotal: () => number;
}>();

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void;
  (e: 'update:form', form: CreateFormData): void;
  (e: 'update:formRef', ref: FormInstance | undefined): void;
}>();

const userStore = useUserStore();
const localForm = ref<CreateFormData>(deepClone(props.form));
// 部门按登录账号所属部门自动填入且始终只读：账号有部门即带入，无部门禁用并给业务化提示，一律不可手选覆盖
const currentDepartmentId = computed(() => userStore.userInfo?.department_id ?? null);
const hasAccountDepartment = computed(() => currentDepartmentId.value !== null);

const applyAccountDepartment = () => {
  if (currentDepartmentId.value !== null) {
    localForm.value.department_id = currentDepartmentId.value;
  }
};

watch(
  () => props.modelValue,
  visible => {
    if (visible) {
      applyAccountDepartment();
    }
  },
  { immediate: true }
);

// 刷新首屏时 /auth/me 异步补全，账号部门晚于弹窗打开才到达时同样回填
watch(currentDepartmentId, applyAccountDepartment);

// ===== 快速新建 SKU 对照（BUG-001 方案 B：保留强约束，把补录入口带到当前单据）=====
const quickMappingVisible = ref(false);
const quickMappingSaving = ref(false);
const quickMappingProductLoading = ref(false);
const quickMappingColorLoading = ref(false);
const quickMappingItemIndex = ref(-1);
const quickMapping = ref({
  supplierName: '',
  productLabel: '',
  colorLabel: '',
  supplierProductId: null as number | null,
  supplierProductColorId: null as number | null,
  leadTime: 0 as number | undefined,
});
const quickMappingProductOptions = ref<Array<{ label: string; value: number }>>([]);
/** 色号 change 当帧把 dialog 本地表单的当前值显式传给解析函数，绕开 update:form 的 nextTick 异步回写 */
const onColorSelectWithLocal = (index: number) => {
  const item = localForm.value.items[index];
  // 色号选项的真实色号编号（color_no）一并带回父层，提交时透传后端明细 color_no；
  // 未选色号（含清空）时传 null，父层据此清空行上 color_no 并在提交时省略该键
  const color = item?.color_id
    ? (itemColorCache.value[item.product_id!] ?? []).find(c => c.id === item.color_id)
    : undefined;
  props.onColorSelect(index, {
    supplier_id: localForm.value.supplier_id,
    product_id: item?.product_id,
    color_id: item?.color_id,
    color_no: color?.color_no ?? null,
  });
};

/**
 * 供应商 change 当帧本地表单已更新、父态 supplier_id 尚未回写：
 * 显式把本次选中的供应商交给父层，避免父层拿旧供应商（或空值）重解析各行。
 */
const onSupplierChangeWithLocal = (supplierId?: number) => {
  props.onSupplierChange(supplierId ?? localForm.value.supplier_id);
};

/**
 * 跳 SKU 对照表维护页：/product 工作区下的 sku-mapping 页签（workspaces.ts 登记）。
 * 目标页的筛选不读路由 query（useSkuMappingList 的 queryParams 不取 route 参数），
 * 因此只带页签定位参数，不臆造本行产品/色号查询参数。
 *
 * 用新标签打开而不是同标签 router.push：补对照必须离开本对话框，同标签跳转会
 * 连带卸载建单弹窗，用户已录但未保存的明细与供应商/产品选择一并丢失。新标签
 * 保留建单现场，补完对照回原页再重新校验。
 */
const openSkuMappingList = () => {
  const href = router.resolve({
    path: '/product',
    query: { workspace_tab: 'sku-mapping' },
  }).href;
  window.open(href, '_blank', 'noopener');
};

const quickMappingColorOptions = ref<Array<{ label: string; value: number }>>([]);

const openQuickMapping = (index: number) => {
  const item = localForm.value.items[index];
  const supplier = props.suppliers.find(s => s.id === localForm.value.supplier_id);
  const product = props.products.find(p => p.id === item?.product_id);
  const color = item?.color_id
    ? (itemColorCache.value[item.product_id!] ?? []).find(c => c.id === item.color_id)
    : undefined;
  quickMappingItemIndex.value = index;
  quickMapping.value = {
    supplierName: supplier?.supplier_name ?? String(localForm.value.supplier_id ?? ''),
    productLabel: product ? `${product.product_code} - ${product.product_name}` : '',
    colorLabel: color ? `${color.color_no} - ${color.color_name}` : '',
    supplierProductId: null,
    supplierProductColorId: null,
    leadTime: 0,
  };
  quickMappingProductOptions.value = [];
  quickMappingColorOptions.value = [];
  quickMappingVisible.value = true;
  void searchQuickMappingProducts('');
};

const searchQuickMappingProducts = async (query: string) => {
  const supplierId = localForm.value.supplier_id;
  if (!supplierId) return;
  quickMappingProductLoading.value = true;
  try {
    const res = await getSupplierProductList({
      supplier_id: supplierId,
      keyword: query || undefined,
      page: 1,
      page_size: 50,
    });
    const list = res.data?.items ?? [];
    quickMappingProductOptions.value = list.map(p => ({
      label: `${p.product_code} - ${p.product_name ?? ''}`,
      value: p.id,
    }));
  } catch (e) {
    logAuxLoadFailure(t('purchase.createDlg.quickMappingLoadProductsFailed'), e);
  } finally {
    quickMappingProductLoading.value = false;
  }
};

const searchQuickMappingColors = async (query: string) => {
  const supplierProductId = quickMapping.value.supplierProductId;
  if (!supplierProductId) return;
  quickMappingColorLoading.value = true;
  try {
    const res = await getSupplierProductColorList({
      supplier_product_id: supplierProductId,
      keyword: query || undefined,
      page: 1,
      page_size: 50,
    });
    const list = res.data?.items ?? [];
    quickMappingColorOptions.value = list.map(c => ({
      label: `${c.color_no} - ${c.color_name ?? ''}`,
      value: c.id,
    }));
  } catch (e) {
    logAuxLoadFailure(t('purchase.createDlg.quickMappingLoadColorsFailed'), e);
  } finally {
    quickMappingColorLoading.value = false;
  }
};

const handleQuickMappingProductChange = () => {
  quickMapping.value.supplierProductColorId = null;
  quickMappingColorOptions.value = [];
  void searchQuickMappingColors('');
};

const submitQuickMapping = async () => {
  const index = quickMappingItemIndex.value;
  const item = localForm.value.items[index];
  if (!item || !item.product_id || !item.color_id || !localForm.value.supplier_id) {
    ElMessage.warning(t('purchase.createDlg.quickMappingPrereqMissing'));
    return;
  }
  quickMappingSaving.value = true;
  try {
    await createSkuMapping({
      product_id: item.product_id,
      product_color_id: item.color_id,
      supplier_id: localForm.value.supplier_id,
      supplier_product_id: quickMapping.value.supplierProductId,
      supplier_product_color_id: quickMapping.value.supplierProductColorId,
      lead_time: quickMapping.value.leadTime ?? null,
      is_enabled: true,
    } as never);
    ElMessage.success(t('purchase.createDlg.quickMappingSaved'));
    quickMappingVisible.value = false;
    // 建完立即重跑本行解析：用户不必跳出单据再回来重选色号
    onColorSelectWithLocal(index);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('purchase.createDlg.quickMappingSaveFailed'));
    }
  } finally {
    quickMappingSaving.value = false;
  }
};

const localFormRef = ref<FormInstance>();
watch(localFormRef, v => emit('update:formRef', v));

let syncing = false;

watch(
  () => props.form,
  newForm => {
    if (syncing) return;
    syncing = true;
    localForm.value = deepClone(newForm);
    // 打开弹窗同 tick 的表单重置（defaultForm 部门为空）会覆盖 modelValue 监听刚写入的部门，克隆后立即重挂
    applyAccountDepartment();
    nextTick(() => {
      syncing = false;
    });
  },
  { deep: true }
);

watch(
  localForm,
  newForm => {
    if (syncing) return;
    syncing = true;
    // 回写父层前保留父层现值的解析三件套：克隆里的 resolved/resolve_state 是发请求前的旧值，
    // 直接整体覆盖会把在途/刚解析出的结果打回 idle，供应商标识列就此卡在「SKU对照尚未解析」
    emit('update:form', withLiveResolveFields(deepClone(newForm), props.form));
    nextTick(() => {
      syncing = false;
    });
  },
  { deep: true }
);

// 每行色号选项（懒加载缓存）
const itemColorCache = ref<Record<number, ProductColor[]>>({});
const itemColorLoading = ref<Record<number, boolean>>({});

const getColorOptions = (index: number) => {
  const pid = localForm.value.items[index]?.product_id;
  if (!pid) return [];
  return (itemColorCache.value[pid] ?? []).map(c => ({
    value: c.id,
    label: `${c.color_no} - ${c.color_name}`,
  }));
};

watch(
  () => localForm.value.items.map(i => i.product_id),
  async (ids, oldIds) => {
    for (let i = 0; i < ids.length; i++) {
      const pid = ids[i];
      if (pid && pid !== oldIds?.[i] && !itemColorCache.value[pid]) {
        itemColorLoading.value[i] = true;
        try {
          const res = await getProductColorList(pid);
          itemColorCache.value[pid] = res.data ?? [];
          // 产品档案本身可能未维护色号（建档不自动生成），下拉为空时给出温和说明：
          // 不阻断建单——未维护色号时可在明细行直接填写单价，照常创建无色号采购单。
          if (itemColorCache.value[pid].length === 0) {
            ElMessage.warning(t('purchase.createDlg.noColorsHint'));
          }
        } catch (e) {
          logAuxLoadFailure(t('purchase.createDlg.loadColorsFailed'), e);
          if (!isGlobalErrorShown(e)) {
            ElMessage.error(t('purchase.createDlg.loadColorsFailed'));
          }
        } finally {
          itemColorLoading.value[i] = false;
        }
      }
    }
  },
  { deep: true }
);
</script>

<style scoped>
.items-table {
  width: 100%;
  overflow-x: auto;
}

/* 表头与明细行共用同一套定轨：flex 布局下表头「操作」文本与行内删除按钮宽度不同，
   唯一可伸缩的产品列在表头/行分到的余量不一致，色号起整排右移 20-40px、金额落到
   操作列头下；单行时按钮再被 v-if 摘掉，错位更甚。grid 定轨后逐列严格对齐，
   删除按钮常驻（单行时禁用）保证单元格数恒等于表头列数。
   仅产品列可伸缩；税率列 120px 容纳 4 位小数完整显示；
   1920 宽下固定列合计 794px + 产品列 150px + 间距 < 弹窗内容宽，无横向滚动 */
.items-header,
.items-row {
  display: grid;
  grid-template-columns: minmax(150px, 1fr) 150px 100px 100px 120px 160px 100px 64px;
  gap: 6px;
  align-items: center;
}

.items-header > *,
.items-row > * {
  min-width: 0;
}

.items-header {
  padding: 8px 0;
  font-weight: 600;
  color: var(--bx-text-primary);
  border-bottom: 1px solid var(--bx-border-lighter);
}

.items-row {
  padding: 8px 0;
  border-bottom: 1px solid #f0f0f0;
}

.col-supplier-info {
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.department-hint {
  width: 100%;
  font-size: 12px;
  line-height: 1.5;
  color: var(--bx-color-danger);
}

@media (max-width: 768px) {
  /* 明细行在竖屏改为逐字段堆叠，固定列宽会撑破弹窗内容区 */
  .items-header {
    display: none;
  }

  .items-row {
    grid-template-columns: 1fr;
    gap: 8px;
    padding: 10px 0;
  }

  .col-supplier-info {
    white-space: normal;
    text-overflow: clip;
  }
}

.resolved-text {
  color: var(--bx-color-primary);
}

.resolved-placeholder {
  color: var(--bx-text-placeholder);
}

.resolved-error {
  color: var(--bx-color-danger);
}

/* 补对照入口独立成行：col-supplier-info 定宽且 nowrap，入口与文案同行会被截断点不到 */
.supplier-info-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  white-space: normal;
}

.total-amount {
  font-size: 20px;
  font-weight: 700;
  color: var(--bx-color-danger);
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
