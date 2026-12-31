<template>
  <div class="units-page">
    <div class="page-header">
      <h2>{{ t('units.page.title') }}</h2>
      <el-button type="primary" @click="openCreate">{{ t('units.page.create') }}</el-button>
    </div>

    <el-table v-loading="loading" :data="rows" border stripe>
      <el-table-column prop="unit_code" :label="t('units.page.colCode')" width="180" />
      <el-table-column prop="unit_name" :label="t('units.page.colName')" min-width="140" />
      <el-table-column :label="t('units.page.colEnabled')" width="100" align="center">
        <template #default="{ row }">
          <el-tag :type="row.enabled ? 'success' : 'info'" size="small">
            {{ row.enabled ? t('units.page.enabled') : t('units.page.disabled') }}
          </el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="sort_order"
        :label="t('units.page.colSortOrder')"
        width="100"
        align="center"
      />
      <el-table-column :label="t('units.page.colDefault')" width="100" align="center">
        <template #default="{ row }">
          <el-tag v-if="row.is_default" type="primary" size="small">{{
            t('units.page.defaultTag')
          }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column :label="t('common.operation')" width="280" fixed="right">
        <template #default="{ row }">
          <el-button type="primary" link size="small" @click="openEdit(row)">{{
            t('common.edit')
          }}</el-button>
          <el-button
            :type="row.enabled ? 'warning' : 'success'"
            link
            size="small"
            @click="handleToggle(row)"
            >{{ row.enabled ? t('units.page.disable') : t('units.page.enable') }}</el-button
          >
          <el-button
            :disabled="row.is_default"
            type="primary"
            link
            size="small"
            @click="handleSetDefault(row)"
            >{{ t('units.page.setDefault') }}</el-button
          >
          <el-button type="danger" link size="small" @click="handleDelete(row)">{{
            t('common.delete')
          }}</el-button>
        </template>
      </el-table-column>
    </el-table>

    <el-dialog
      v-model="dialogVisible"
      :title="isEdit ? t('units.page.editTitle') : t('units.page.createTitle')"
      width="480"
    >
      <el-form :model="form" label-width="100px">
        <el-form-item :label="t('units.page.colCode')" required>
          <el-input v-model="form.unit_code" :disabled="isEdit" />
        </el-form-item>
        <el-form-item :label="t('units.page.colName')" required>
          <el-input v-model="form.unit_name" maxlength="100" show-word-limit />
        </el-form-item>
        <el-form-item :label="t('units.page.colSortOrder')">
          <el-input v-model="form.sort_order" inputmode="numeric" />
        </el-form-item>
        <el-form-item :label="t('units.page.colDefault')">
          <el-switch v-model="form.is_default" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="handleSubmit">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { logger } from '@/utils/logger';
import { getUnitList, createUnit, updateUnit, deleteUnit, toggleUnit, type Unit } from '@/api/unit';

const { t } = useI18n();

const rows = ref<Unit[]>([]);
const loading = ref(false);
const submitLoading = ref(false);
const dialogVisible = ref(false);
const isEdit = ref(false);
const editId = ref(0);

const form = reactive({
  unit_code: '',
  unit_name: '',
  sort_order: 0,
  is_default: false,
});

const fetchData = async () => {
  loading.value = true;
  try {
    const res = await getUnitList();
    rows.value = res.data;
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('units.message.loadFailed'));
    }
    rows.value = [];
  } finally {
    loading.value = false;
  }
};

const openCreate = () => {
  isEdit.value = false;
  form.unit_code = '';
  form.unit_name = '';
  form.sort_order = 0;
  form.is_default = false;
  dialogVisible.value = true;
};

const openEdit = (row: Unit) => {
  isEdit.value = true;
  editId.value = row.id;
  form.unit_code = row.unit_code;
  form.unit_name = row.unit_name;
  form.sort_order = row.sort_order;
  form.is_default = row.is_default;
  dialogVisible.value = true;
};

const handleSubmit = async () => {
  if (form.unit_code.trim() === '' || form.unit_name.trim() === '') {
    ElMessage.warning(t('units.message.required'));
    return;
  }
  submitLoading.value = true;
  try {
    if (isEdit.value) {
      await updateUnit(editId.value, {
        unit_name: form.unit_name,
        sort_order: form.sort_order,
        is_default: form.is_default,
      });
      ElMessage.success(t('units.message.updateSuccess'));
    } else {
      await createUnit({
        unit_code: form.unit_code,
        unit_name: form.unit_name,
        sort_order: form.sort_order,
        is_default: form.is_default,
      });
      ElMessage.success(t('units.message.createSuccess'));
    }
    dialogVisible.value = false;
    await fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('units.message.submitFailed'));
    }
    logger.error('计量单位保存失败', { error: e });
  } finally {
    submitLoading.value = false;
  }
};

const handleToggle = async (row: Unit) => {
  try {
    await toggleUnit(row.id, !row.enabled);
    ElMessage.success(
      t(row.enabled ? 'units.message.disableSuccess' : 'units.message.enableSuccess')
    );
    await fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('units.message.submitFailed'));
    }
  }
};

const handleSetDefault = async (row: Unit) => {
  try {
    await updateUnit(row.id, { is_default: true });
    ElMessage.success(t('units.message.defaultSuccess'));
    await fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('units.message.submitFailed'));
    }
  }
};

const handleDelete = async (row: Unit) => {
  try {
    await ElMessageBox.confirm(
      t('units.message.deleteConfirm', { name: row.unit_name }),
      t('units.message.deleteTitle'),
      { confirmButtonText: t('common.confirm'), cancelButtonText: t('common.cancel') }
    );
  } catch (e) {
    if (isDialogDismissal(e)) return;
    logger.error('计量单位删除确认框异常', { error: e });
    return;
  }
  try {
    await deleteUnit(row.id);
    ElMessage.success(t('units.message.deleteSuccess'));
    await fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('units.message.submitFailed'));
    }
  }
};

onMounted(() => {
  void fetchData();
});
</script>

<style scoped>
.units-page {
  padding: 16px;
}
.page-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}
</style>
