<!--
  PurchaseContractForm.vue - 采购合同新建/编辑对话框
  拆分自 purchase-contract/index.vue（P14 批 2 I-3 ）
  P9-3 批次 F Pattern A 重构：本地 ref 镜像 + watch 防循环 + emit 整体覆盖父组件
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-dialog
    class="document-large-dialog"
    :model-value="visible"
    :title="title"
    :width="isPhone ? '95%' : '1280px'"
    :close-on-click-modal="false"
    :aria-label="title"
    @update:model-value="onVisibleChange"
  >
    <el-form
      :model="localFormData"
      label-width="100px"
      :aria-label="t('purchaseContract.form.ariaLabel')"
    >
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.contractNo')" prop="contract_no">
            <el-input
              :model-value="localFormData.contract_no"
              readonly
              :placeholder="t('purchaseContract.form.contractNoPlaceholder')"
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.contractName')" prop="contract_name">
            <el-input
              :model-value="localFormData.contract_name"
              :placeholder="t('purchaseContract.form.contractNamePlaceholder')"
              @update:model-value="(v: string) => (localFormData.contract_name = v)"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.supplier')" prop="supplier_id">
            <el-select
              :model-value="localFormData.supplier_id"
              :placeholder="t('purchaseContract.form.supplierPlaceholder')"
              filterable
              @update:model-value="(v: number) => (localFormData.supplier_id = v)"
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
          <el-form-item :label="t('purchaseContract.form.contractType')" prop="contract_type">
            <el-select
              :model-value="localFormData.contract_type"
              :placeholder="t('purchaseContract.form.contractTypePlaceholder')"
              @update:model-value="(v: string) => (localFormData.contract_type = v)"
            >
              <el-option :label="t('purchaseContract.form.typePurchase')" value="PURCHASE" />
              <el-option :label="t('purchaseContract.form.typeFramework')" value="FRAMEWORK" />
              <el-option :label="t('purchaseContract.form.typeSupplement')" value="SUPPLEMENT" />
            </el-select>
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.totalAmount')" prop="total_amount">
            <NumericInput
              v-model="localFormData.total_amount"
              style="width: 100%"
              :min="0"
              :precision="2"
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.signedDate')" prop="signed_date">
            <el-date-picker
              v-model="localFormData.signed_date"
              type="date"
              value-format="YYYY-MM-DD"
              :placeholder="t('purchaseContract.form.signedDatePlaceholder')"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.effectiveDate')" prop="effective_date">
            <el-date-picker
              v-model="localFormData.effective_date"
              type="date"
              value-format="YYYY-MM-DD"
              :placeholder="t('purchaseContract.form.effectiveDatePlaceholder')"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.expiryDate')" prop="expiry_date">
            <el-date-picker
              v-model="localFormData.expiry_date"
              type="date"
              value-format="YYYY-MM-DD"
              :placeholder="t('purchaseContract.form.expiryDatePlaceholder')"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.paymentTerms')" prop="payment_terms">
            <el-input
              :model-value="localFormData.payment_terms"
              :placeholder="t('purchaseContract.form.paymentTermsPlaceholder')"
              @update:model-value="(v: string) => (localFormData.payment_terms = v)"
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.paymentMethod')" prop="payment_method">
            <el-select
              :model-value="localFormData.payment_method"
              :placeholder="t('purchaseContract.form.paymentMethodPlaceholder')"
              @update:model-value="(v: string) => (localFormData.payment_method = v)"
            >
              <el-option
                :label="t('purchaseContract.form.methodBankTransfer')"
                value="BANK_TRANSFER"
              />
              <el-option :label="t('purchaseContract.form.methodCheck')" value="CHECK" />
              <el-option :label="t('purchaseContract.form.methodCash')" value="CASH" />
            </el-select>
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('purchaseContract.form.deliveryDate')" prop="delivery_date">
            <el-date-picker
              v-model="localFormData.delivery_date"
              type="date"
              value-format="YYYY-MM-DD"
              :placeholder="t('purchaseContract.form.deliveryDatePlaceholder')"
              style="width: 100%"
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item
            :label="t('purchaseContract.form.deliveryLocation')"
            prop="delivery_location"
          >
            <el-input
              :model-value="localFormData.delivery_location"
              :placeholder="t('purchaseContract.form.deliveryLocationPlaceholder')"
              @update:model-value="(v: string) => (localFormData.delivery_location = v)"
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-form-item :label="t('purchaseContract.form.template')">
        <el-select
          v-model="localFormData.template_id"
          clearable
          filterable
          :placeholder="t('purchaseContract.form.templatePlaceholder')"
          style="width: 100%"
          @change="onTemplateChange"
        >
          <el-option
            v-for="tpl in templateOptions"
            :key="tpl.id"
            :label="`${tpl.title}（v${tpl.version}）`"
            :value="tpl.id"
          />
        </el-select>
      </el-form-item>
      <el-form-item
        v-if="selectedTemplateClauses.length > 0"
        :label="t('purchaseContract.form.clausePreview')"
      >
        <ul class="clause-preview">
          <li v-for="clause in selectedTemplateClauses" :key="clause.id">
            <strong>{{ clause.title }}</strong>
            <span>{{ clause.library_body || clause.body }}</span>
          </li>
        </ul>
      </el-form-item>
      <el-form-item :label="t('purchaseContract.form.remarks')" prop="remarks">
        <el-input
          :model-value="localFormData.remarks"
          type="textarea"
          :rows="3"
          :placeholder="t('purchaseContract.form.remarksPlaceholder')"
          @update:model-value="(v: string) => (localFormData.remarks = v)"
        />
      </el-form-item>
      <!-- 产品明细（加急⑤）：重量计价 kg=称重优先，否则 米数×克重×幅宽(m)÷1000，
           行金额由后端创建时按该口径算快照（前端仅按同口径预估展示） -->
      <el-divider content-position="left">{{ t('purchaseContract.form.itemsTitle') }}</el-divider>
      <el-table :data="localFormData.items ?? []" size="small" border>
        <el-table-column :label="t('purchaseContract.form.itemProduct')" width="120">
          <template #default="{ row }">
            <el-input v-model="row.product_id" inputmode="numeric" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemColorNo')" width="100">
          <template #default="{ row }">
            <el-input v-model="row.color_no" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemDyeLotNo')" width="100">
          <template #default="{ row }">
            <el-input v-model="row.dye_lot_no" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemPieceNo')" width="100">
          <template #default="{ row }">
            <el-input v-model="row.piece_no" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemQuantity')" width="110">
          <template #default="{ row }">
            <el-input v-model="row.quantity" inputmode="decimal" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemUnit')" width="80">
          <template #default="{ row }">
            <el-input v-model="row.unit" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemQuantityKg')" width="110">
          <template #default="{ row }">
            <el-input v-model="row.quantity_kg" inputmode="decimal" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemGramWeight')" width="100">
          <template #default="{ row }">
            <el-input v-model="row.gram_weight" inputmode="decimal" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemWidth')" width="100">
          <template #default="{ row }">
            <el-input v-model="row.width" inputmode="decimal" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemUnitPrice')" width="110">
          <template #default="{ row }">
            <el-input v-model="row.unit_price" inputmode="decimal" size="small" />
          </template>
        </el-table-column>
        <el-table-column :label="t('purchaseContract.form.itemAmount')" width="120">
          <template #default="{ row }">{{ estimatedAmount(row) }}</template>
        </el-table-column>
        <el-table-column :label="t('common.operation')" width="60" fixed="right">
          <template #default="{ $index }">
            <el-button type="danger" link size="small" @click="removeItemRow($index)">{{
              t('common.delete')
            }}</el-button>
          </template>
        </el-table-column>
      </el-table>
      <el-button class="add-item-btn" type="primary" plain size="small" @click="addItemRow">{{
        t('purchaseContract.form.addItem')
      }}</el-button>
    </el-form>
    <template #footer>
      <el-button @click="emit('update:visible', false)">{{
        t('purchaseContract.form.cancel')
      }}</el-button>
      <el-button type="primary" @click="emit('submit')">{{
        t('purchaseContract.form.confirm')
      }}</el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { ref, watch, nextTick } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { computed } from 'vue';

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
import NumericInput from '@/components/NumericInput.vue';
import { useI18n } from 'vue-i18n';
import type { Supplier } from '@/api/supplier';
import {
  getContractTemplates,
  getContractTemplate,
  type ContractTemplate,
  type ContractTemplateClause,
} from '@/api/contract-template';

const { t } = useI18n({ useScope: 'global' });

// 表单数据类型（可空列如实声明 string | null：编辑回显承接后端真实 NULL，
// 提交时由 usePc 的 explicitToNull 显式回传 null 清空，禁止 '' 掩盖空值状态）
interface PurchaseContractFormData {
  id?: number | undefined;
  contract_no?: string;
  contract_name?: string;
  supplier_id?: number | undefined;
  contract_type?: string | null;
  total_amount?: number;
  signed_date?: string | null;
  effective_date?: string | null;
  expiry_date?: string | null;
  payment_terms?: string | null;
  payment_method?: string | null;
  delivery_date?: string | null;
  delivery_location?: string | null;
  remarks?: string | null;
  template_id?: number | undefined;
  items?: Array<{
    product_id: number | undefined;
    color_no: string;
    dye_lot_no: string;
    piece_no: string;
    quantity: number | undefined;
    unit: string;
    quantity_kg: number | undefined;
    gram_weight: number | undefined;
    width: number | undefined;
    unit_price: number | undefined;
    remarks: string;
  }>;
}

const props = defineProps<{
  // 对话框可见性
  visible: boolean;
  // 标题
  title: string;
  // 表单数据（由父组件管理，子组件通过 emit('update:formData') 回写）
  formData: PurchaseContractFormData;
  // 供应商列表
  suppliers: Supplier[];
}>();

const emit = defineEmits<{
  (e: 'update:visible', v: boolean): void;
  (e: 'submit'): void;
  // 整体回写表单数据（父组件监听此事件并 Object.assign 到自己的 formData）
  (e: 'update:formData', formData: PurchaseContractFormData): void;
}>();

// 本地镜像：避免直接修改 prop 触发 vue/no-mutating-props
const localFormData = ref<PurchaseContractFormData>({ ...props.formData });

function addItemRow() {
  localFormData.value.items = localFormData.value.items ?? [];
  localFormData.value.items.push({
    product_id: undefined,
    color_no: '',
    dye_lot_no: '',
    piece_no: '',
    quantity: undefined,
    unit: 'm',
    quantity_kg: undefined,
    gram_weight: undefined,
    width: undefined,
    unit_price: undefined,
    remarks: '',
  });
}

function removeItemRow(index: number) {
  localFormData.value.items?.splice(index, 1);
}

/** 行金额预估（与后端口径一致：称重优先，否则 米数×克重×幅宽(m)÷1000 × 单价） */
function estimatedAmount(row: {
  quantity: number | undefined;
  quantity_kg: number | undefined;
  gram_weight: number | undefined;
  width: number | undefined;
  unit_price: number | undefined;
}): string {
  const qty = Number(row.quantity);
  const price = Number(row.unit_price);
  if (!Number.isFinite(price) || price <= 0) return '-';
  let basis: number;
  const weighed = Number(row.quantity_kg);
  if (Number.isFinite(weighed) && weighed > 0) {
    basis = weighed;
  } else {
    const gw = Number(row.gram_weight);
    const w = Number(row.width);
    if (
      !Number.isFinite(qty) ||
      qty <= 0 ||
      !Number.isFinite(gw) ||
      gw <= 0 ||
      !Number.isFinite(w) ||
      w <= 0
    )
      return '-';
    basis = (qty * gw * (w / 100)) / 1000;
  }
  if (basis <= 0) return '-';
  return (basis * price).toFixed(2);
}
const templateOptions = ref<ContractTemplate[]>([]);
const selectedTemplateClauses = ref<ContractTemplateClause[]>([]);

async function loadTemplates() {
  try {
    // 采购侧已生效模板：签约应选当前有效版本
    const res = await getContractTemplates({
      party_side: 'purchase',
      status: 'active',
      page_size: 100,
    });
    templateOptions.value = res.data?.items ?? [];
  } catch {
    templateOptions.value = [];
  }
}

async function onTemplateChange(templateId: number | null | undefined) {
  selectedTemplateClauses.value = [];
  if (templateId == null) return;
  try {
    const res = await getContractTemplate(templateId);
    const clauses = (res.data as unknown as { clauses?: ContractTemplateClause[] }).clauses;
    selectedTemplateClauses.value = clauses ?? [];
  } catch {
    selectedTemplateClauses.value = [];
  }
}

// 同步标志位：防止 prop → local 与 local → emit 形成循环
let syncing = false;

// 外部 prop 变化时同步到 local（如父组件编辑/新建时填充数据）
watch(
  () => props.formData,
  newData => {
    if (syncing) return;
    syncing = true;
    localFormData.value = { ...newData };
    nextTick(() => {
      syncing = false;
    });
  },
  { deep: true }
);

// 本地变化时通知父组件（用户输入）
watch(
  localFormData,
  newData => {
    if (syncing) return;
    syncing = true;
    emit('update:formData', { ...newData });
    nextTick(() => {
      syncing = false;
    });
  },
  { deep: true }
);

/** 打开时加载采购侧已生效模板；关闭时清空条款预览（下次打开重算） */
watch(
  () => props.visible,
  v => {
    if (v) {
      void loadTemplates();
      // 编辑态回显：表单已带 template_id 时直接加载其条款预览
      if (props.formData.template_id != null) {
        void onTemplateChange(props.formData.template_id);
      } else {
        selectedTemplateClauses.value = [];
      }
    }
  },
  { immediate: true }
);

/** 关闭对话框 */
const onVisibleChange = (v: boolean) => {
  emit('update:visible', v);
};
</script>
