<template>
  <div class="production-recipes-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('productionRecipes.title') }}</h2>
        <div class="header-actions">
          <el-button type="primary" @click="handleCreate">{{
            t('productionRecipes.newRecipe')
          }}</el-button>
          <el-button plain @click="calcVisible = true">{{ t('productionRecipes.calc') }}</el-button>
        </div>
      </div>

      <el-table v-loading="loading" :data="list" border>
        <el-table-column
          :prop="'recipe_no'"
          :label="t('productionRecipes.columns.recipeNo')"
          min-width="160"
        />
        <el-table-column
          prop="fabric_name"
          :label="t('productionRecipes.columns.fabricName')"
          min-width="140"
        >
          <template #default="{ row }">{{ row.fabric_name || '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="fabric_spec"
          :label="t('productionRecipes.columns.fabricSpec')"
          min-width="120"
        >
          <template #default="{ row }">{{ row.fabric_spec || '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="color_no"
          :label="t('productionRecipes.columns.colorNo')"
          width="120"
        >
          <template #default="{ row }">{{ row.color_no || '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('productionRecipes.columns.status')"
          width="110"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="statusTag(row.status)">{{ statusText(row.status) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :label="t('productionRecipes.columns.action')"
          width="280"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button size="small" link type="primary" @click="openDetail(row)">{{
              t('productionRecipes.buttons.detail')
            }}</el-button>
            <el-button
              v-if="row.status === 'draft'"
              size="small"
              link
              type="primary"
              @click="openEdit(row)"
              >{{ t('productionRecipes.buttons.edit') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft'"
              size="small"
              link
              type="success"
              @click="handleApprove(row)"
              >{{ t('productionRecipes.buttons.approve') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft' || row.status === 'approved'"
              size="small"
              link
              type="warning"
              @click="handleClose(row)"
              >{{ t('productionRecipes.buttons.close') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft'"
              size="small"
              link
              type="danger"
              @click="handleCancel(row)"
              >{{ t('productionRecipes.buttons.cancel') }}</el-button
            >
            <el-button
              v-if="row.status === 'draft'"
              size="small"
              link
              type="danger"
              @click="handleDelete(row)"
              >{{ t('productionRecipes.buttons.delete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog
      v-model="dialogVisible"
      class="document-large-dialog"
      :title="editingId ? t('productionRecipes.editTitle') : t('productionRecipes.createTitle')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-form :model="form" label-width="90px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('productionRecipes.form.fabricName')" required>
          <el-input v-model="form.fabric_name" />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.form.fabricWeight')" required>
          <NumericInput v-model="form.fabric_weight" style="width: 100%" :min="1" />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.form.colorNo')">
          <el-input v-model="form.color_no" />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.form.liquorRatio')" required>
          <el-input
            v-model="form.liquor_ratio"
            :placeholder="t('productionRecipes.form.liquorRatioPlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{
          t('productionRecipes.form.cancel')
        }}</el-button>
        <el-button type="primary" :loading="submitting" @click="submitForm">{{
          t('productionRecipes.form.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="detailVisible"
      class="document-large-dialog"
      :title="t('productionRecipes.detail.title')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item :label="t('productionRecipes.detail.recipeNo')">{{
          detailRow.recipe_no
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('productionRecipes.detail.fabricName')">{{
          detailRow.fabric_name || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('productionRecipes.detail.fabricSpec')">{{
          detailRow.fabric_spec || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('productionRecipes.detail.colorNo')">{{
          detailRow.color_no || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('productionRecipes.detail.liquorRatio')">{{
          detailRow.liquor_ratio || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('productionRecipes.detail.status')">{{
          statusText(detailRow.status)
        }}</el-descriptions-item>
      </el-descriptions>

      <h4 class="section-title">{{ t('productionRecipes.detail.additionsTitle') }}</h4>
      <el-table v-loading="additionLoading" :data="additions" border size="small" max-height="260">
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column
          :prop="'addition_reason'"
          :label="t('productionRecipes.detail.additionReason')"
          min-width="140"
        >
          <template #default="{ row }">{{ row.addition_reason || '-' }}</template>
        </el-table-column>
        <el-table-column
          :prop="'total_cost'"
          :label="t('productionRecipes.detail.totalCost')"
          width="100"
        >
          <template #default="{ row }">{{ row.total_cost ?? '-' }}</template>
        </el-table-column>
        <el-table-column prop="status" :label="t('productionRecipes.columns.status')" width="100">
          <template #default="{ row }">{{ row.status || '-' }}</template>
        </el-table-column>
        <el-table-column
          :label="t('productionRecipes.columns.action')"
          width="150"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button
              v-if="row.status === 'pending'"
              link
              type="success"
              size="small"
              @click="handleApproveAddition(row)"
              >{{ t('productionRecipes.buttons.approve') }}</el-button
            >
            <el-button
              v-if="row.status === 'approved'"
              link
              type="warning"
              size="small"
              @click="handleCloseAddition(row)"
              >{{ t('productionRecipes.buttons.close') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>
      <div class="toolbar" style="margin-top: 8px">
        <el-button type="primary" plain size="small" @click="additionDialogVisible = true">
          新增加料
        </el-button>
      </div>
      <template #footer>
        <el-button @click="detailVisible = false">{{
          t('productionRecipes.detail.close')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="additionDialogVisible"
      class="document-large-dialog"
      :title="t('productionRecipes.additionDialog.title')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-form
        :model="additionForm"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('productionRecipes.additionDialog.reason')">
          <el-input
            v-model="additionForm.addition_reason"
            :placeholder="t('productionRecipes.additionDialog.reasonPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.calcDialog.detail')" required>
          <el-input
            v-model="additionForm.detailText"
            type="textarea"
            :rows="4"
            :placeholder="t('productionRecipes.additionDialog.detailPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.additionDialog.totalCost')">
          <NumericInput v-model="additionForm.total_cost" :min="0" :precision="2" />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.additionDialog.remarks')"
          ><el-input v-model="additionForm.remarks"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="additionDialogVisible = false">{{
          t('productionRecipes.additionDialog.cancel')
        }}</el-button>
        <el-button type="primary" :loading="additionSaving" @click="handleSaveAddition">
          {{ t('productionRecipes.additionDialog.save') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="calcVisible"
      class="document-large-dialog"
      :title="t('productionRecipes.calcDialog.title')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-form :model="calcForm" label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('productionRecipes.calcDialog.fabricWeight')" required>
          <NumericInput v-model="calcForm.fabric_weight" :min="0.01" :precision="2" />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.calcDialog.liquorRatio')" required>
          <el-input
            v-model="calcForm.liquor_ratio"
            :placeholder="t('productionRecipes.calcDialog.liquorRatioPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.calcDialog.adjustmentFactor')">
          <NumericInput v-model="calcForm.adjustment_factor" :min="0" :precision="2" />
        </el-form-item>
        <el-form-item :label="t('productionRecipes.additionDialog.detail')" required>
          <el-input
            v-model="calcForm.itemsText"
            type="textarea"
            :rows="4"
            :placeholder="t('productionRecipes.calcDialog.detailPlaceholder')"
          />
        </el-form-item>
      </el-form>
      <el-table v-if="calcResult.length" :data="calcResult" border size="small" max-height="240">
        <el-table-column
          :prop="'material_code'"
          :label="t('productionRecipes.calcDialog.materialCode')"
          min-width="110"
        />
        <el-table-column
          :prop="'material_name'"
          :label="t('productionRecipes.calcDialog.materialName')"
          min-width="120"
        />
        <el-table-column
          :prop="'amount'"
          :label="t('productionRecipes.calcDialog.amount')"
          width="100"
        />
        <el-table-column
          :prop="'unit'"
          :label="t('productionRecipes.calcDialog.unit')"
          width="80"
        />
      </el-table>
      <template #footer>
        <el-button @click="calcVisible = false">{{
          t('productionRecipes.calcDialog.cancel')
        }}</el-button>
        <el-button type="primary" :loading="calcLoading" @click="handleCalculate">{{
          t('productionRecipes.calcDialog.run')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { computed, ref, reactive, onMounted } from 'vue';
import { msg } from '@/utils/message';
import { useBreakpoint } from '@/composables/useBreakpoint';
import NumericInput from '@/components/NumericInput.vue';
import { logger } from '@/utils/logger';
import { ElMessage, ElMessageBox } from 'element-plus';
import { useI18n } from 'vue-i18n';
import {
  getProductionRecipeList,
  getProductionRecipe,
  createProductionRecipe,
  updateProductionRecipe,
  deleteProductionRecipe,
  approveProductionRecipe,
  closeProductionRecipe,
  cancelProductionRecipe,
  calculateRecipeAmounts,
  listRecipeAdditions,
  createRecipeAddition,
  approveRecipeAddition,
  closeRecipeAddition,
  type ProductionRecipe,
  type ProductionRecipeStatus,
} from '@/api/production-recipe';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
const loading = ref(false);
const submitting = ref(false);
const dialogVisible = ref(false);
const list = ref<ProductionRecipe[]>([]);

const form = reactive({
  fabric_name: '',
  color_no: '',
  fabric_weight: 100,
  liquor_ratio: '1:10',
});

const RECIPE_STATUS_TOKENS = new Set(['draft', 'approved', 'closed', 'cancelled']);

const statusText = (s: string) =>
  RECIPE_STATUS_TOKENS.has(s) ? t(`productionRecipes.statusLabels.${s}`) : s;
const statusTag = (s: ProductionRecipeStatus | string) =>
  (({ approved: 'success', closed: 'info', cancelled: 'danger' }) as Record<string, string>)[s] ??
  'warning';

const unwrap = (payload: unknown): ProductionRecipe[] => {
  const p = payload as unknown;
  return Array.isArray(p) ? p : ((p as { items?: ProductionRecipe[] })?.items ?? []);
};

const loadList = async () => {
  loading.value = true;
  try {
    const res = await getProductionRecipeList({ page: 1, page_size: 50 });
    list.value = unwrap(res.data);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(`${t('productionRecipes.messages.loadFailed')}: ${(e as Error).message}`);
    }
  } finally {
    loading.value = false;
  }
};

const handleCreate = () => {
  Object.assign(form, {
    fabric_name: '',
    color_no: '',
    fabric_weight: 100,
    liquor_ratio: '1:10',
  });
  dialogVisible.value = true;
};

const submitCreate = async () => {
  if (!form.fabric_name) {
    msg.warning('legacyNotice139');
    return;
  }
  submitting.value = true;
  try {
    await createProductionRecipe(form);
    msg.success('legacyNotice135');
    dialogVisible.value = false;
    await loadList();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(`${t('productionRecipes.messages.createFailed')}: ${(e as Error).message}`);
    }
  } finally {
    submitting.value = false;
  }
};

const runAction = async (_row: ProductionRecipe, label: string, fn: () => Promise<unknown>) => {
  try {
    await fn();
    ElMessage.success(t('productionRecipes.messages.actionSuccess', { action: label }));
    await loadList();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        `${t('productionRecipes.messages.actionFailed', { action: label })}: ${(e as Error).message}`
      );
    }
  }
};

const handleApprove = (row: ProductionRecipe) => {
  // 审批人身份由后端按会话（AuthContext.user_id）派生，请求体不承载；
  // 前端不得再取登录 ID 组装载荷或对缺失身份做前置锁死。
  return runAction(row, t('productionRecipes.actions.approve'), () =>
    approveProductionRecipe(row.id)
  );
};
const handleClose = (row: ProductionRecipe) =>
  runAction(row, t('productionRecipes.actions.close'), () => closeProductionRecipe(row.id));
const handleCancel = (row: ProductionRecipe) =>
  runAction(row, t('productionRecipes.actions.cancel'), () => cancelProductionRecipe(row.id));
const handleDelete = async (row: ProductionRecipe) => {
  await ElMessageBox.confirm(
    t('productionRecipes.messages.deleteConfirm', { no: row.recipe_no }),
    t('productionRecipes.messages.deleteTitle'),
    { type: 'warning' }
  );
  await runAction(row, t('productionRecipes.actions.delete'), () => deleteProductionRecipe(row.id));
};

// ===== 编辑（draft 态，updateProductionRecipe） =====
const editingId = ref<number | null>(null);

const openEdit = (row: ProductionRecipe) => {
  editingId.value = row.id;
  Object.assign(form, {
    fabric_name: row.fabric_name || '',
    color_no: row.color_no || '',
    fabric_weight: Number(row.fabric_weight) || 100,
    liquor_ratio: row.liquor_ratio || '1:10',
  });
  dialogVisible.value = true;
};

const submitForm = async () => {
  if (editingId.value) {
    submitting.value = true;
    try {
      await updateProductionRecipe(editingId.value, {
        fabric_name: form.fabric_name || undefined,
        color_no: form.color_no || undefined,
        fabric_weight: form.fabric_weight,
        liquor_ratio: form.liquor_ratio,
      });
      msg.success('legacyNotice136');
      dialogVisible.value = false;
      editingId.value = null;
      await loadList();
    } catch (e) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(`${t('productionRecipes.messages.updateFailed')}: ${(e as Error).message}`);
      }
    } finally {
      submitting.value = false;
    }
  } else {
    await submitCreate();
  }
};

// ===== 详情回源 + 加料处方（getProductionRecipe/listRecipeAdditions/...） =====
const detailVisible = ref(false);
const detailRow = ref<ProductionRecipe | null>(null);
const additions = ref<Array<Record<string, unknown>>>([]);
const additionLoading = ref(false);
const additionDialogVisible = ref(false);
const additionSaving = ref(false);
const additionForm = reactive({
  addition_reason: '',
  detailText: '',
  total_cost: 0,
  remarks: '',
});

const openDetail = async (row: ProductionRecipe) => {
  detailRow.value = row;
  detailVisible.value = true;
  additionLoading.value = true;
  try {
    const res = await getProductionRecipe(row.id);
    if (res.data) detailRow.value = res.data;
  } catch (error) {
    logger.error(t('message.loadProductionRecipeDetailFailed'), error);
  }
  await loadAdditions();
};

const loadAdditions = async () => {
  if (!detailRow.value) return;
  additionLoading.value = true;
  try {
    const res = await listRecipeAdditions(detailRow.value.id);
    const d = res.data as unknown;
    additions.value = Array.isArray(d)
      ? d
      : ((d as { items?: Array<Record<string, unknown>> })?.items ?? []);
  } finally {
    additionLoading.value = false;
  }
};

const handleSaveAddition = async () => {
  if (!detailRow.value) return;
  let detail: unknown;
  try {
    detail = JSON.parse(additionForm.detailText || '[]');
  } catch {
    msg.warning('legacyNotice80');
    return;
  }
  if (!Array.isArray(detail) || detail.length === 0) {
    msg.warning('legacyNotice108');
    return;
  }
  additionSaving.value = true;
  try {
    await createRecipeAddition(detailRow.value.id, {
      production_recipe_id: detailRow.value.id,
      addition_reason: additionForm.addition_reason || undefined,
      addition_detail: detail as Array<{
        material_code: string;
        material_name: string;
        amount: number;
        unit: string;
        category: string;
      }>,
      total_cost: additionForm.total_cost || undefined,
      remarks: additionForm.remarks || undefined,
    });
    msg.success('legacyNotice19');
    additionDialogVisible.value = false;
    await loadAdditions();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(`${t('productionRecipes.messages.createFailed')}: ${(e as Error).message}`);
    }
  } finally {
    additionSaving.value = false;
  }
};

const handleApproveAddition = async (row: Record<string, unknown>) => {
  // 审批人身份由后端按会话（AuthContext.user_id）派生，请求体不承载。
  try {
    await approveRecipeAddition(row.id as number);
    msg.success('legacyNotice20');
    await loadAdditions();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(`${t('productionRecipes.messages.approveFailed')}: ${(e as Error).message}`);
    }
  }
};

const handleCloseAddition = async (row: Record<string, unknown>) => {
  try {
    await closeRecipeAddition(row.id as number);
    msg.success('legacyNotice18');
    await loadAdditions();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(`${t('productionRecipes.messages.closeFailed')}: ${(e as Error).message}`);
    }
  }
};

// ===== 配方试算（calculateRecipeAmounts） =====
const calcVisible = ref(false);
const calcLoading = ref(false);
const calcResult = ref<Array<Record<string, unknown>>>([]);
const calcForm = reactive({
  fabric_weight: 100,
  liquor_ratio: '1:10',
  adjustment_factor: 1,
  itemsText: '',
});

const handleCalculate = async () => {
  let items: unknown;
  try {
    items = JSON.parse(calcForm.itemsText || '[]');
  } catch {
    msg.warning('legacyNotice80');
    return;
  }
  if (!Array.isArray(items) || items.length === 0) {
    msg.warning('legacyNotice108');
    return;
  }
  calcLoading.value = true;
  try {
    const res = await calculateRecipeAmounts({
      fabric_weight: calcForm.fabric_weight,
      liquor_ratio: calcForm.liquor_ratio,
      adjustment_factor: calcForm.adjustment_factor || undefined,
      items: items as import('@/api/production-recipe').RecipeMaterialItemInput[],
    });
    const d = res.data as unknown;
    calcResult.value = Array.isArray(d)
      ? d
      : ((d as { items?: Array<Record<string, unknown>> })?.items ?? []);
    msg.success('legacyNotice93');
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(`${t('productionRecipes.messages.calcFailed')}: ${(e as Error).message}`);
    }
  } finally {
    calcLoading.value = false;
  }
};

onMounted(() => {
  loadList();
});
</script>

<style scoped>
.production-recipes-page {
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
.section-title {
  margin: 16px 0 8px;
  font-size: 14px;
}
.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
}

@media (max-width: 767px) {
  .production-recipes-page {
    padding: 12px;
  }
}
</style>
