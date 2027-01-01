<!--
  AdjustmentFormDialogTab.vue - 库存调整编辑对话框
  来源：原 inventoryAdjustment/index.vue 中 调整单编辑对话框
  拆分日期：2026-06-15 B3-4
-->
<template>
  <el-dialog
    class="document-large-dialog"
    :model-value="modelValue"
    :title="
      formData.id
        ? t('inventoryAdjustment.formDialogTab.titleEdit')
        : t('inventoryAdjustment.formDialogTab.titleCreate')
    "
    :width="isPhone ? '95%' : '1280px'"
    :aria-label="
      mode === 'view'
        ? t('inventoryAdjustment.formDialogTab.ariaLabelView')
        : formData.id
          ? t('inventoryAdjustment.formDialogTab.ariaLabelEdit')
          : t('inventoryAdjustment.formDialogTab.ariaLabelCreate')
    "
    @update:model-value="(val: boolean) => emit('update:modelValue', val)"
  >
    <el-form
      ref="formRef"
      :model="formData"
      label-width="100px"
      :label-position="isPhone ? 'top' : 'right'"
      :disabled="mode === 'view'"
      :aria-label="t('inventoryAdjustment.formDialogTab.ariaLabelForm')"
    >
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item
            :label="t('inventoryAdjustment.formDialogTab.labelAdjustNo')"
            prop="adjustment_no"
          >
            <!-- 单号由后端 generate_adjustment_no 生成，前端只做展示（建单入参无该字段） -->
            <el-input v-model="formData.adjustment_no" disabled />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item
            :label="t('inventoryAdjustment.formDialogTab.labelAdjustDate')"
            prop="adjustment_date"
          >
            <el-date-picker
              v-model="formData.adjustment_date"
              type="date"
              value-format="YYYY-MM-DD"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-form-item
        :label="t('inventoryAdjustment.formDialogTab.labelWarehouse')"
        prop="warehouse_id"
      >
        <el-select v-model="formData.warehouse_id" style="width: 100%">
          <el-option
            v-for="wh in warehouses"
            :key="wh.id"
            :label="wh.warehouse_name"
            :value="wh.id"
          />
        </el-select>
      </el-form-item>
      <!-- 后端 CreateAdjustmentRequestPayload 必填 adjustment_type / reason_type，
           取值域见 models/inventory_adjustment.rs,31 注释 -->
      <el-form-item
        :label="t('inventoryAdjustment.formDialogTab.labelAdjustmentType')"
        prop="adjustment_type"
      >
        <el-radio-group v-model="formData.adjustment_type">
          <el-radio value="increase">{{
            t('inventoryAdjustment.formDialogTab.adjustmentTypeIncrease')
          }}</el-radio>
          <el-radio value="decrease">{{
            t('inventoryAdjustment.formDialogTab.adjustmentTypeDecrease')
          }}</el-radio>
        </el-radio-group>
      </el-form-item>
      <el-form-item
        :label="t('inventoryAdjustment.formDialogTab.labelReasonType')"
        prop="reason_type"
      >
        <el-select v-model="formData.reason_type" style="width: 100%">
          <el-option
            :label="t('inventoryAdjustment.formDialogTab.reasonTypeDamage')"
            value="damage"
          />
          <el-option
            :label="t('inventoryAdjustment.formDialogTab.reasonTypeSample')"
            value="sample"
          />
          <el-option
            :label="t('inventoryAdjustment.formDialogTab.reasonTypeCorrection')"
            value="correction"
          />
          <el-option
            :label="t('inventoryAdjustment.formDialogTab.reasonTypeOther')"
            value="other"
          />
        </el-select>
      </el-form-item>
      <el-form-item
        :label="t('inventoryAdjustment.formDialogTab.labelReason')"
        prop="reason_description"
      >
        <el-input
          v-model="formData.reason_description"
          type="textarea"
          :rows="2"
          :placeholder="t('inventoryAdjustment.formDialogTab.placeholderReason')"
        />
      </el-form-item>
      <el-divider content-position="left">{{
        t('inventoryAdjustment.formDialogTab.dividerItems')
      }}</el-divider>
      <div
        v-for="(item, index) in formData.items"
        :key="index"
        style="display: flex; gap: 8px; margin-bottom: 8px; align-items: center"
      >
        <!-- 调整单明细按「库存行」选择：后端 items[].stock_id 必须是 inventory_stocks.id，
             与所选仓库一致（service::create_adjustment_items 校验），传产品 ID 会被 404 拒绝 -->
        <el-select
          v-model="item.stock_id"
          :placeholder="t('inventoryAdjustment.formDialogTab.placeholderStock')"
          style="flex: 2"
          filterable
          :loading="stockLoading"
        >
          <el-option
            v-for="s in stockRows"
            :key="s.id"
            :label="stockOptionLabel(s)"
            :value="s.id"
          />
        </el-select>
        <NumericInput
          v-model="item.quantity"
          :placeholder="t('inventoryAdjustment.formDialogTab.placeholderQuantity')"
          style="flex: 1"
          :min="1"
        />
        <NumericInput
          v-model="item.cost_price"
          :placeholder="t('inventoryAdjustment.formDialogTab.placeholderPrice')"
          style="flex: 1"
          :min="0"
          :precision="2"
        />
        <el-input
          v-model="item.remark"
          :placeholder="t('inventoryAdjustment.formDialogTab.placeholderRemark')"
          style="flex: 1.5"
        />
        <el-button
          type="danger"
          :icon="Delete"
          circle
          :disabled="formData.items.length <= 1"
          @click="removeItem(index)"
        />
      </div>
      <el-button type="primary" link @click="addItem">
        <el-icon><Plus /></el-icon>{{ t('inventoryAdjustment.formDialogTab.buttonAddItem') }}
      </el-button>

      <!-- 详情回源：查看模式下展示后端最新明细，pending 态支持行编辑/删除/新增 -->
      <template v-if="mode === 'view' && formData.id">
        <el-divider content-position="left">{{
          t('inventoryAdjustment.formDialogTab.dividerServerItems')
        }}</el-divider>
        <el-table
          v-loading="detailLoading"
          :data="serverItems"
          border
          size="small"
          max-height="300"
        >
          <el-table-column prop="id" label="ID" width="60" />
          <el-table-column
            prop="stock_id"
            :label="t('inventoryAdjustment.formDialogTab.colStockId')"
            width="90"
          />
          <el-table-column
            prop="quantity_before"
            :label="t('inventoryAdjustment.formDialogTab.colQuantityBefore')"
            width="110"
          />
          <el-table-column :label="t('inventoryAdjustment.formDialogTab.colQuantity')" width="150">
            <template #default="{ row }">
              <NumericInput v-if="isPending" v-model="row.quantity" size="small" :min="0" />
              <span v-else>{{ row.quantity }}</span>
            </template>
          </el-table-column>
          <el-table-column
            prop="quantity_after"
            :label="t('inventoryAdjustment.formDialogTab.colQuantityAfter')"
            width="110"
          />
          <el-table-column
            :label="t('inventoryAdjustment.formDialogTab.colOperation')"
            width="140"
            fixed="right"
          >
            <template #default="{ row }">
              <template v-if="isPending">
                <el-button link type="primary" size="small" @click="handleSaveItem(row)">{{
                  t('inventoryAdjustment.formDialogTab.buttonSaveItem')
                }}</el-button>
                <el-button link type="danger" size="small" @click="handleDeleteItem(row)">{{
                  t('inventoryAdjustment.formDialogTab.buttonDeleteItem')
                }}</el-button>
              </template>
              <span v-else>-</span>
            </template>
          </el-table-column>
        </el-table>
        <div v-if="isPending" class="add-item-bar">
          <el-select
            v-model="newItem.stock_id"
            :placeholder="t('inventoryAdjustment.formDialogTab.placeholderStock')"
            style="width: 280px"
            filterable
            :loading="stockLoading"
          >
            <el-option
              v-for="s in stockRows"
              :key="s.id"
              :label="stockOptionLabel(s)"
              :value="s.id"
            />
          </el-select>
          <NumericInput
            v-model="newItem.quantity"
            style="width: 130px"
            :placeholder="t('inventoryAdjustment.formDialogTab.placeholderQuantity')"
            :min="1"
          />
          <el-button type="primary" plain :loading="itemSaving" @click="handleAddItem">{{
            t('inventoryAdjustment.formDialogTab.buttonAddItem')
          }}</el-button>
        </div>
      </template>
    </el-form>
    <template v-if="mode !== 'view'" #footer>
      <el-button @click="emit('update:modelValue', false)">{{
        t('inventoryAdjustment.formDialogTab.buttonCancel')
      }}</el-button>
      <el-button type="primary" :loading="submitLoading" @click="handleSubmit">{{
        t('inventoryAdjustment.formDialogTab.buttonSave')
      }}</el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { ref, reactive, computed, watch, onMounted } from 'vue';
import NumericInput from '@/components/NumericInput.vue';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import type { FormInstance } from 'element-plus';
import { Plus, Delete } from '@element-plus/icons-vue';
import {
  createInventoryAdjustment,
  updateInventoryAdjustment,
  generateInventoryAdjustmentNo,
  getInventoryAdjustment,
  createAdjustmentItem,
  updateAdjustmentItem,
  deleteAdjustmentItem,
  type InventoryAdjustmentEntity,
} from '@/api/inventory-adjustment';
import { getStockList, type InventoryStock } from '@/api/inventory';
import type { Warehouse } from '@/api/warehouse';
import { logger } from '@/utils/logger';
import {
  INVENTORY_ADJUSTMENT_STATUS,
  type InventoryAdjustmentStatus,
} from '@/utils/inventory-adjustment-status';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

interface Props {
  modelValue: boolean;
  currentRow: InventoryAdjustmentEntity | null;
  warehouses: Warehouse[];
  mode: 'create' | 'edit' | 'view';
}

interface Emits {
  (e: 'update:modelValue', val: boolean): void;
  (e: 'submitted'): void;
}

const props = defineProps<Props>();
const emit = defineEmits<Emits>();

const formRef = ref<FormInstance>();
const submitLoading = ref(false);

const formData = reactive({
  id: 0,
  /** 后端生成、入参不接收，仅展示 */
  adjustment_no: '',
  /** 日期控件按 YYYY-MM-DD 取值，提交前转 RFC3339（后端 adjustment_date 是 DateTime<Utc>） */
  adjustment_date: new Date().toISOString().split('T')[0],
  warehouse_id: undefined as number | undefined,
  adjustment_type: 'increase',
  reason_type: 'damage',
  reason_description: '',
  status: INVENTORY_ADJUSTMENT_STATUS.PENDING as InventoryAdjustmentStatus,
  items: [{ stock_id: 0, quantity: 1, cost_price: 0, remark: '' }] as {
    stock_id: number;
    quantity: number;
    cost_price: number;
    remark: string;
  }[],
});

/** 按所选仓库加载真实库存行：明细 stock_id 必须落在这些 id 里（产品/批次/色号/缸号由后端校验） */
const stockRows = ref<InventoryStock[]>([]);
const stockLoading = ref(false);

const stockOptionLabel = (s: InventoryStock) =>
  `${s.product_code || s.product_id} - ${s.product_name || '-'} · ${t('inventory.stockTab.colBatchNo')}: ${s.batch_no || '-'} · ${t('inventory.stockTab.colColorCode')}: ${s.color_no || '-'} · ${t('inventory.stockTab.colDyeLot')}: ${s.dye_lot_no || '-'}`;

const loadStockRows = async (warehouseId?: number) => {
  if (!warehouseId) {
    stockRows.value = [];
    return;
  }
  stockLoading.value = true;
  try {
    const res = await getStockList({
      warehouse_id: warehouseId,
      page: 1,
      page_size: 200,
    });
    stockRows.value = (res.data as { items?: InventoryStock[] } | null)?.items || [];
  } catch (error) {
    stockRows.value = [];
    logger.error(
      t('inventoryAdjustment.formDialogTab.stockRowLoadFailed'),
      (error as Error).message
    );
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('inventoryAdjustment.formDialogTab.stockRowLoadFailed'));
    }
  } finally {
    stockLoading.value = false;
  }
};

watch(
  () => formData.warehouse_id,
  async (wid, oldWid) => {
    if (wid !== oldWid) {
      for (const it of formData.items) it.stock_id = 0;
    }
    await loadStockRows(wid);
  }
);

const resetForm = () => {
  formData.id = 0;
  formData.adjustment_no = '';
  formData.adjustment_date = new Date().toISOString().split('T')[0];
  formData.warehouse_id = undefined;
  formData.adjustment_type = 'increase';
  formData.reason_type = 'damage';
  formData.reason_description = '';
  formData.status = INVENTORY_ADJUSTMENT_STATUS.PENDING;
  formData.items = [{ stock_id: 0, quantity: 1, cost_price: 0, remark: '' }];
};

const addItem = () => {
  formData.items.push({ stock_id: 0, quantity: 1, cost_price: 0, remark: '' });
};
const removeItem = (index: number) => {
  if (formData.items.length > 1) formData.items.splice(index, 1);
};

const generateNo = async () => {
  try {
    const res = await generateInventoryAdjustmentNo();
    formData.adjustment_no = res.data?.adjustment_no || '';
  } catch (error) {
    logger.error(
      t('inventoryAdjustment.formDialogTab.messageGenerateNoFailed'),
      (error as Error).message
    );
  }
};

watch(
  () => props.modelValue,
  async val => {
    if (val) {
      if (props.currentRow) {
        Object.assign(formData, props.currentRow);
        if (!formData.items || formData.items.length === 0) {
          formData.items = [{ stock_id: 0, quantity: 1, cost_price: 0, remark: '' }];
        }
        if (props.mode === 'view' && formData.id) await fetchServerItems();
      } else {
        resetForm();
        await generateNo();
      }
    }
  }
);

onMounted(() => {
  if (props.modelValue && !props.currentRow) {
    generateNo();
  }
});

// ===== 查看模式：后端明细回源与行级维护（getInventoryAdjustment + 明细 CRUD） =====
interface ServerItem {
  id: number;
  stock_id: number;
  quantity: number;
  quantity_before: number;
  quantity_after: number;
  unit_cost?: number;
  amount?: number;
  notes?: string | null;
}

const serverItems = ref<ServerItem[]>([]);
const detailLoading = ref(false);
const itemSaving = ref(false);
const newItem = reactive({ stock_id: 0, quantity: 1 });

const isPending = computed(() => formData.status === INVENTORY_ADJUSTMENT_STATUS.PENDING);

const fetchServerItems = async () => {
  detailLoading.value = true;
  try {
    const res = (await getInventoryAdjustment(formData.id)) as {
      data?: { items?: ServerItem[] };
    };
    serverItems.value = res.data?.items ?? [];
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('inventoryAdjustment.listTab.messageFailure'));
    }
  } finally {
    detailLoading.value = false;
  }
};

const handleAddItem = async () => {
  if (!formData.id || !newItem.stock_id || !newItem.quantity) {
    ElMessage.warning(t('inventoryAdjustment.formDialogTab.placeholderQuantity'));
    return;
  }
  itemSaving.value = true;
  try {
    await createAdjustmentItem(formData.id, {
      stock_id: newItem.stock_id,
      quantity: String(newItem.quantity),
    });
    ElMessage.success(t('inventoryAdjustment.listTab.messageSuccess'));
    await fetchServerItems();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('inventoryAdjustment.listTab.messageFailure'));
    }
  } finally {
    itemSaving.value = false;
  }
};

const handleSaveItem = async (row: ServerItem) => {
  try {
    await updateAdjustmentItem(row.id, {
      stock_id: row.stock_id,
      quantity: String(Number(row.quantity)),
    });
    ElMessage.success(t('inventoryAdjustment.listTab.messageSuccess'));
    await fetchServerItems();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('inventoryAdjustment.listTab.messageFailure'));
    }
  }
};

const handleDeleteItem = async (row: ServerItem) => {
  try {
    await ElMessageBox.confirm(
      t('inventoryAdjustment.formDialogTab.messageDeleteItemConfirm'),
      t('inventoryAdjustment.listTab.titleDeleteConfirm'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('inventoryAdjustment.handleDeleteItem', error);
  }
  try {
    await deleteAdjustmentItem(row.id);
    ElMessage.success(t('inventoryAdjustment.listTab.messageSuccess'));
    await fetchServerItems();
  } catch (e) {
    if (!isDialogDismissal(e)) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error((e as Error).message || t('inventoryAdjustment.listTab.messageFailure'));
      }
    }
  }
};

const handleSubmit = async () => {
  if (!formData.warehouse_id) {
    ElMessage.warning(t('inventoryAdjustment.formDialogTab.warehouseRequired'));
    return;
  }
  // 列表行的 adjustment_date 由后端补齐前为空（见 api 层注释），
  // 空值直接提交会被后端解析成 1970 或报日期格式错，故先行拦截。
  if (!formData.adjustment_date) {
    ElMessage.warning(t('inventoryAdjustment.formDialogTab.adjustmentDateRequired'));
    return;
  }
  // 新建（或编辑补录明细）路径：每条明细必须绑定到真实库存行，否则后端 stock_map 查不到 404
  if (!formData.id && !formData.items.every(item => item.stock_id)) {
    ElMessage.warning(t('inventoryAdjustment.formDialogTab.stockRequired'));
    return;
  }
  submitLoading.value = true;
  try {
    // 后端入参键名逐一对应 CreateAdjustmentRequestPayload / UpdateAdjustmentRequestPayload
    // （handlers/inventory_adjustment_handler.rs,382）：adjustment_date 需 RFC3339，
    // 明细数量为字符串；单号与状态由后端生成/流转，前端不提交。
    const fields = {
      warehouse_id: formData.warehouse_id,
      adjustment_date: new Date(formData.adjustment_date).toISOString(),
      adjustment_type: formData.adjustment_type,
      reason_type: formData.reason_type,
      reason_description: formData.reason_description,
    };
    if (formData.id) {
      // 三态语义（后端 UpdateAdjustmentRequestPayload DoubleOption，RFC 7386）：
      // 对话框已回显原值，NOT NULL 列（warehouse_id/adjustment_date/adjustment_type/
      // reason_type）恒送值（送 null 被后端 400 拒绝）；DB 可空列 reason_description
      // UI 清空 ⇒ 送显式 null（=清空为 NULL），塌成省略会"改了不生效"；
      // notes 不在本表单采集范围 ⇒ 不提交该键（缺席=保持原值）。
      await updateInventoryAdjustment(formData.id, {
        warehouse_id: formData.warehouse_id,
        adjustment_date: new Date(formData.adjustment_date).toISOString(),
        adjustment_type: formData.adjustment_type,
        reason_type: formData.reason_type,
        reason_description: formData.reason_description || null,
      });
    } else {
      await createInventoryAdjustment({
        ...fields,
        items: formData.items.map(item => ({
          stock_id: item.stock_id,
          quantity: String(item.quantity),
          unit_cost: String(item.cost_price),
          notes: item.remark,
        })),
      });
    }
    ElMessage.success(t('inventoryAdjustment.formDialogTab.messageSuccess'));
    emit('update:modelValue', false);
    emit('submitted');
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error as Error).message || t('inventoryAdjustment.formDialogTab.messageFailed')
      );
    }
    logger.error(
      t('inventoryAdjustment.formDialogTab.messageSaveFailed'),
      (error as Error).message
    );
  } finally {
    submitLoading.value = false;
  }
};
</script>
