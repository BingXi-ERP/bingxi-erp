<template>
  <div class="payment-methods-page">
    <div class="page-header">
      <h2>{{ t('paymentMethods.page.title') }}</h2>
      <el-button type="primary" @click="openCreate">{{
        t('paymentMethods.page.create')
      }}</el-button>
    </div>

    <el-table v-loading="loading" :data="rows" border stripe>
      <el-table-column prop="method_code" :label="t('paymentMethods.page.colCode')" width="180" />
      <el-table-column
        prop="method_name"
        :label="t('paymentMethods.page.colName')"
        min-width="140"
      />
      <el-table-column :label="t('paymentMethods.page.colEnabled')" width="100" align="center">
        <template #default="{ row }">
          <el-tag :type="row.enabled ? 'success' : 'info'" size="small">
            {{ row.enabled ? t('paymentMethods.page.enabled') : t('paymentMethods.page.disabled') }}
          </el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="sort_order"
        :label="t('paymentMethods.page.colSortOrder')"
        width="100"
        align="center"
      />
      <el-table-column :label="t('paymentMethods.page.colDefault')" width="100" align="center">
        <template #default="{ row }">
          <el-tag v-if="row.is_default" type="primary" size="small">{{
            t('paymentMethods.page.defaultTag')
          }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column :label="t('common.operation')" width="220" fixed="right">
        <template #default="{ row }">
          <el-button type="primary" link size="small" @click="openEdit(row)">{{
            t('common.edit')
          }}</el-button>
          <el-button
            :type="row.enabled ? 'warning' : 'success'"
            link
            size="small"
            @click="handleToggle(row)"
            >{{
              row.enabled ? t('paymentMethods.page.disable') : t('paymentMethods.page.enable')
            }}</el-button
          >
          <el-button
            v-if="!row.is_default && row.enabled"
            type="info"
            link
            size="small"
            @click="handleSetDefault(row)"
            >{{ t('paymentMethods.page.setDefault') }}</el-button
          >
        </template>
      </el-table-column>
    </el-table>

    <el-dialog
      v-model="dialogVisible"
      :title="isEdit ? t('paymentMethods.page.editTitle') : t('paymentMethods.page.createTitle')"
      width="500px"
      destroy-on-close
      :aria-label="t('paymentMethods.page.dialogAria')"
    >
      <el-form :model="form" label-width="100px">
        <el-form-item :label="t('paymentMethods.page.colCode')">
          <el-input v-model="form.method_code" :disabled="isEdit" />
        </el-form-item>
        <el-form-item :label="t('paymentMethods.page.colName')">
          <el-input v-model="form.method_name" />
        </el-form-item>
        <el-form-item :label="t('paymentMethods.page.colSortOrder')">
          <el-input v-model.number="form.sort_order" />
        </el-form-item>
        <el-form-item :label="t('paymentMethods.page.colDefault')">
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
import { ElMessage } from 'element-plus';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import {
  getPaymentMethodList,
  createPaymentMethod,
  updatePaymentMethod,
  togglePaymentMethod,
  type PaymentMethod,
} from '@/api/payment-method';

const { t } = useI18n();

const rows = ref<PaymentMethod[]>([]);
const loading = ref(false);
const submitLoading = ref(false);
const dialogVisible = ref(false);
const isEdit = ref(false);
const editId = ref(0);

const form = reactive({
  method_code: '',
  method_name: '',
  sort_order: 0,
  is_default: false,
});

const fetchData = async () => {
  loading.value = true;
  try {
    const res = await getPaymentMethodList();
    rows.value = res.data ?? [];
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('paymentMethods.message.loadFailed'));
    }
    rows.value = [];
  } finally {
    loading.value = false;
  }
};

const openCreate = () => {
  isEdit.value = false;
  form.method_code = '';
  form.method_name = '';
  form.sort_order = 0;
  form.is_default = false;
  dialogVisible.value = true;
};

const openEdit = (row: PaymentMethod) => {
  isEdit.value = true;
  editId.value = row.id;
  form.method_code = row.method_code;
  form.method_name = row.method_name;
  form.sort_order = row.sort_order;
  form.is_default = row.is_default;
  dialogVisible.value = true;
};

const handleSubmit = async () => {
  submitLoading.value = true;
  try {
    if (isEdit.value) {
      await updatePaymentMethod(editId.value, {
        method_name: form.method_name,
        sort_order: form.sort_order,
        is_default: form.is_default,
      });
      ElMessage.success(t('paymentMethods.message.updateSuccess'));
    } else {
      await createPaymentMethod({
        method_code: form.method_code,
        method_name: form.method_name,
        sort_order: form.sort_order,
        is_default: form.is_default,
      });
      ElMessage.success(t('paymentMethods.message.createSuccess'));
    }
    dialogVisible.value = false;
    fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('paymentMethods.message.saveFailed'));
    }
  } finally {
    submitLoading.value = false;
  }
};

const handleToggle = async (row: PaymentMethod) => {
  try {
    await togglePaymentMethod(row.id, !row.enabled);
    ElMessage.success(
      row.enabled ? t('paymentMethods.message.disabled') : t('paymentMethods.message.enabled')
    );
    fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('paymentMethods.message.toggleFailed'));
    }
  }
};

const handleSetDefault = async (row: PaymentMethod) => {
  try {
    await updatePaymentMethod(row.id, { is_default: true });
    ElMessage.success(t('paymentMethods.message.defaultSet'));
    fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('paymentMethods.message.saveFailed'));
    }
  }
};

onMounted(fetchData);
</script>

<style scoped>
.payment-methods-page {
  padding: 20px;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}
.page-header h2 {
  margin: 0;
  font-size: 20px;
}
</style>
