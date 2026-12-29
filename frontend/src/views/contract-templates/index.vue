<!--
  ContractTemplates.vue - 合同模板管理
  后端 API：/api/v1/erp/contract-templates（14 端点，见 api/contract-template.ts）
  模板与条款正文由 clause_library 种子落库（draft/pending），法务在此复核并启用。
-->
<template>
  <div class="contract-templates">
    <el-card shadow="never">
      <template #header>
        <div class="page-header">
          <span class="page-title">{{ t('contractTemplate.title') }}</span>
          <span class="page-actions">
            <el-button
              v-permission="PERMISSIONS.CONTRACT_TEMPLATE_CREATE"
              type="primary"
              @click="openCreate"
            >
              {{ t('contractTemplate.create') }}
            </el-button>
            <el-button :loading="loading" @click="fetchTemplates">
              {{ t('common.search') }}
            </el-button>
          </span>
        </div>
      </template>

      <el-form :inline="true" :model="query" class="filter-form">
        <el-form-item :label="t('contractTemplate.contractType')">
          <el-select v-model="query.contract_type" clearable style="width: 180px">
            <el-option
              v-for="opt in contractTypes"
              :key="opt.value"
              :label="t(opt.labelKey)"
              :value="opt.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('contractTemplate.status')">
          <el-select v-model="query.status" clearable style="width: 140px">
            <el-option v-for="s in statuses" :key="s" :label="t(statusLabelKey(s))" :value="s" />
          </el-select>
        </el-form-item>
      </el-form>

      <el-table :data="templates" border stripe v-loading="loading">
        <el-table-column
          prop="template_code"
          :label="t('contractTemplate.code')"
          width="180"
          show-overflow-tooltip
        />
        <el-table-column
          prop="title"
          :label="t('contractTemplate.name')"
          min-width="180"
          show-overflow-tooltip
        />
        <el-table-column
          prop="contract_type"
          :label="t('contractTemplate.contractType')"
          width="180"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ contractTypeLabel(row.contract_type) }}</template>
        </el-table-column>
        <el-table-column prop="party_side" :label="t('contractTemplate.partySide')" width="100">
          <template #default="{ row }">{{ partySideLabel(row.party_side) }}</template>
        </el-table-column>
        <el-table-column prop="version" :label="t('contractTemplate.version')" width="80" />
        <el-table-column prop="status" :label="t('contractTemplate.status')" width="100">
          <template #default="{ row }">{{ t(statusLabelKey(row.status)) }}</template>
        </el-table-column>
        <el-table-column
          :label="t('common.operation')"
          width="340"
          :fixed="isPhone ? undefined : 'right'"
        >
          <template #default="{ row }">
            <el-button link type="primary" @click="openDetail(row)">
              {{ t('contractTemplate.clauses') }}
            </el-button>
            <el-button
              v-if="row.status === 'draft' && !row.approved_by"
              v-permission="PERMISSIONS.CONTRACT_TEMPLATE_UPDATE"
              link
              type="primary"
              @click="openEdit(row)"
            >
              {{ t('common.edit') }}
            </el-button>
            <el-button
              v-if="row.status === 'draft' && !row.approved_by"
              v-permission="PERMISSIONS.CONTRACT_TEMPLATE_APPROVE"
              link
              type="success"
              @click="legalReviewTemplate(row)"
            >
              {{ t('contractTemplate.legalReview') }}
            </el-button>
            <el-button
              v-if="row.status === 'draft'"
              v-permission="PERMISSIONS.CONTRACT_TEMPLATE_UPDATE"
              link
              type="success"
              @click="activateTemplate(row)"
            >
              {{ t('contractTemplate.activate') }}
            </el-button>
            <el-button
              v-if="row.status === 'active'"
              v-permission="PERMISSIONS.CONTRACT_TEMPLATE_UPDATE"
              link
              type="warning"
              @click="retireTemplate(row)"
            >
              {{ t('contractTemplate.disable') }}
            </el-button>
            <el-button
              v-if="row.status === 'draft'"
              v-permission="PERMISSIONS.CONTRACT_TEMPLATE_DELETE"
              link
              type="danger"
              @click="removeTemplate(row)"
            >
              {{ t('common.delete') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
      <el-pagination
        v-if="!loading"
        v-model:current-page="query.page"
        v-model:page-size="query.page_size"
        :total="total"
        layout="total, sizes, prev, pager, next"
        @current-change="fetchTemplates"
        @size-change="fetchTemplates"
      />

      <el-dialog
        v-model="detailVisible"
        :title="`${current?.title ?? ''} - ${t('contractTemplate.clauses')}`"
        width="900px"
      >
        <el-table :data="clauses" border stripe v-loading="clauseLoading">
          <el-table-column prop="sort" :label="t('contractTemplate.sort')" width="70" />
          <el-table-column
            prop="clause_code"
            :label="t('contractTemplate.clauseCode')"
            width="180"
          />
          <el-table-column prop="title" :label="t('contractTemplate.clauseTitle')" width="150" />
          <el-table-column :label="t('contractTemplate.body')" min-width="300">
            <template #default="{ row }">
              <el-input
                v-model="row.body"
                type="textarea"
                :rows="2"
                :disabled="row.legal_review_status === 'approved' || current?.status !== 'draft'"
              />
            </template>
          </el-table-column>
          <el-table-column :label="t('contractTemplate.reviewStatus')" width="110">
            <template #default="{ row }">
              {{ t(statusLabelKey(row.legal_review_status)) }}
            </template>
          </el-table-column>
          <el-table-column
            :label="t('common.operation')"
            width="120"
            :fixed="isPhone ? undefined : 'right'"
          >
            <template #default="{ row }">
              <el-button
                v-if="current?.status === 'draft' && row.legal_review_status !== 'approved'"
                link
                type="success"
                @click="approveClause(row)"
              >
                {{ t('contractTemplate.approve') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
        <template v-if="current?.status === 'draft'" #footer>
          <el-button @click="detailVisible = false">
            {{ t('common.cancel') }}
          </el-button>
          <el-button
            v-permission="PERMISSIONS.CONTRACT_TEMPLATE_UPDATE"
            type="primary"
            :loading="clauseSaving"
            @click="saveClauses(current!)"
          >
            {{ t('contractTemplate.saveClauses') }}
          </el-button>
        </template>
      </el-dialog>

      <!-- 新建/编辑模板：只建草稿头，条款在详情页逐条录入与复核 -->
      <el-dialog
        v-model="createVisible"
        :title="editingId ? t('common.edit') : t('contractTemplate.create')"
        width="520px"
      >
        <el-form ref="createFormRef" :model="createForm" :rules="createRules" label-width="96px">
          <el-form-item :label="t('contractTemplate.code')" prop="template_code">
            <el-input v-model="createForm.template_code" :disabled="editingId !== null" />
          </el-form-item>
          <el-form-item :label="t('contractTemplate.name')" prop="title">
            <el-input v-model="createForm.title" />
          </el-form-item>
          <el-form-item :label="t('contractTemplate.contractType')" prop="contract_type">
            <el-select
              v-model="createForm.contract_type"
              :disabled="editingId !== null"
              style="width: 100%"
            >
              <el-option
                v-for="opt in contractTypes"
                :key="opt.value"
                :label="t(opt.labelKey)"
                :value="opt.value"
              />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('contractTemplate.partySide')" prop="party_side">
            <el-select
              v-model="createForm.party_side"
              :disabled="editingId !== null"
              style="width: 100%"
            >
              <el-option
                v-for="opt in partySides"
                :key="opt.value"
                :label="t(opt.labelKey)"
                :value="opt.value"
              />
            </el-select>
          </el-form-item>
          <el-alert
            v-if="editingId !== null"
            :title="t('contractTemplate.editLockedFields')"
            type="info"
            :closable="false"
            show-icon
          />
        </el-form>
        <template #footer>
          <el-button @click="createVisible = false">{{ t('common.cancel') }}</el-button>
          <el-button type="primary" :loading="createSaving" @click="submitCreate">
            {{ t('common.confirm') }}
          </el-button>
        </template>
      </el-dialog>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { statusLabelKey } from '@/utils/status-display';
import { ref, reactive, computed } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import {
  createContractTemplate,
  getContractTemplates,
  getContractTemplateClauses,
  approveContractTemplate,
  activateContractTemplate,
  updateContractTemplateHeader,
  deleteContractTemplate,
  retireContractTemplate,
  updateContractTemplateClause,
  reviewContractTemplateClause,
  type ContractTemplate,
  type ContractTemplateClause,
  type CreateTemplatePayload,
  type TemplateListQuery,
} from '@/api/contract-template';
import { PERMISSIONS } from '@/constants/permissions';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import type { FormInstance, FormRules } from 'element-plus';
import { ElMessageBox } from 'element-plus';
import { msg } from '@/utils/message';
import { logger } from '@/utils/logger';
import { isDialogDismissal } from '@/utils/monitor';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const loading = ref(false);
const clauseLoading = ref(false);
const templates = ref<ContractTemplate[]>([]);
const clauses = ref<ContractTemplateClause[]>([]);
const total = ref(0);
const detailVisible = ref(false);
const current = ref<ContractTemplate | null>(null);
const createVisible = ref(false);
const createSaving = ref(false);
const createFormRef = ref<FormInstance>();
/** 编辑态模板 id：null=新建，非 null=编辑草稿头（复用同一弹窗） */
const editingId = ref<number | null>(null);
const createForm = reactive<CreateTemplatePayload>({
  template_code: '',
  title: '',
  contract_type: '',
  party_side: '',
});

const query = reactive<TemplateListQuery>({
  contract_type: undefined,
  status: undefined,
  page: 1,
  page_size: 20,
});

const contractTypes = computed(() => [
  { value: 'domestic_sales', labelKey: 'contractTemplate.typeDomesticSales' },
  { value: 'export_sales', labelKey: 'contractTemplate.typeExportSales' },
  { value: 'fabric_yarn_purchase', labelKey: 'contractTemplate.typeFabricYarnPurchase' },
  { value: 'accessory_packaging_purchase', labelKey: 'contractTemplate.typeAccessoryPurchase' },
  { value: 'outsourcing_processing', labelKey: 'contractTemplate.typeOutsourcing' },
  { value: 'dyeing_finishing', labelKey: 'contractTemplate.typeDyeing' },
  { value: 'labor_employment', labelKey: 'contractTemplate.typeLabor' },
  { value: 'freight_transport', labelKey: 'contractTemplate.typeFreight' },
  { value: 'warehousing_storage', labelKey: 'contractTemplate.typeWarehousing' },
  { value: 'confidentiality_framework', labelKey: 'contractTemplate.typeConfidentiality' },
]);
const statuses = ['draft', 'active', 'retired'];

// 取值域与后端 contract_party_side::ALL 逐字一致（seller/buyer/both）
const partySides = computed(() => [
  { value: 'seller', labelKey: 'contractTemplate.partySeller' },
  { value: 'buyer', labelKey: 'contractTemplate.partyBuyer' },
  { value: 'both', labelKey: 'contractTemplate.partyBoth' },
]);

const contractTypeLabel = (value: string): string => {
  const key = contractTypes.value.find(item => item.value === value)?.labelKey;
  if (!key) {
    logger.error(t('contractTemplate.logUnknownType'), { value });
    return value;
  }
  return t(key);
};

const partySideLabel = (value: string): string => {
  const key = partySides.value.find(item => item.value === value)?.labelKey;
  if (!key) {
    logger.error(t('contractTemplate.logUnknownPartySide'), { value });
    return value;
  }
  return t(key);
};

const createRules: FormRules = {
  template_code: [{ required: true, message: t('contractTemplate.codeRequired'), trigger: 'blur' }],
  title: [{ required: true, message: t('contractTemplate.nameRequired'), trigger: 'blur' }],
  contract_type: [
    { required: true, message: t('contractTemplate.contractTypeRequired'), trigger: 'change' },
  ],
  party_side: [
    { required: true, message: t('contractTemplate.partySideRequired'), trigger: 'change' },
  ],
};

const openCreate = () => {
  editingId.value = null;
  createForm.template_code = '';
  createForm.title = '';
  createForm.contract_type = '';
  createForm.party_side = '';
  createVisible.value = true;
  createFormRef.value?.clearValidate();
};

/** 编辑草稿头（与新建共用弹窗） */
const openEdit = (row: ContractTemplate) => {
  editingId.value = row.id;
  createForm.template_code = row.template_code;
  createForm.title = row.title;
  createForm.contract_type = row.contract_type;
  createForm.party_side = row.party_side;
  createVisible.value = true;
  createFormRef.value?.clearValidate();
};

const submitCreate = async () => {
  if (!createFormRef.value) return;
  const valid = await createFormRef.value.validate().catch(() => false);
  if (!valid) return;
  createSaving.value = true;
  try {
    if (editingId.value !== null) {
      // 表头更新端点只持久化 title/effective_from/remark：
      // 编码、类别、立场在编辑态只读，不送（送了也不会落库，易误以为已改）。
      await updateContractTemplateHeader(editingId.value, {
        title: createForm.title.trim(),
      });
    } else {
      await createContractTemplate({
        template_code: createForm.template_code.trim(),
        title: createForm.title.trim(),
        contract_type: createForm.contract_type,
        party_side: createForm.party_side,
      });
    }
    msg.success('operationSuccess');
    createVisible.value = false;
    await fetchTemplates();
  } catch (e) {
    logger.error(t('contractTemplate.logSaveTemplateFailed'), e);
    if (!isGlobalErrorShown(e)) msg.error('operationFailed');
  } finally {
    createSaving.value = false;
  }
};

/** 停用已启用的模板 */
const retireTemplate = async (row: ContractTemplate) => {
  try {
    await retireContractTemplate(row.id);
    msg.success('operationSuccess');
    await fetchTemplates();
  } catch (e) {
    logger.error(t('contractTemplate.logDisableTemplateFailed'), e);
    if (!isGlobalErrorShown(e)) msg.error('operationFailed');
  }
};

/** 删除草稿模板；弹窗取消不算错误 */
const removeTemplate = async (row: ContractTemplate) => {
  try {
    await ElMessageBox.confirm(t('contractTemplate.deleteConfirm'), t('common.delete'), {
      type: 'warning',
    });
  } catch (e) {
    if (isDialogDismissal(e)) return;
    throw e;
  }
  try {
    await deleteContractTemplate(row.id);
    msg.success('operationSuccess');
    await fetchTemplates();
  } catch (e) {
    logger.error(t('contractTemplate.logDeleteTemplateFailed'), e);
    if (!isGlobalErrorShown(e)) msg.error('operationFailed');
  }
};

const fetchTemplates = async () => {
  loading.value = true;
  try {
    const res = await getContractTemplates(query);
    templates.value = res.data?.items ?? [];
    total.value = res.data?.total ?? 0;
  } catch (e) {
    logger.error(t('contractTemplate.logLoadTemplatesFailed'), e);
    if (!isGlobalErrorShown(e)) {
      msg.error('loadFailed');
    }
  } finally {
    loading.value = false;
  }
};

/** 详情弹窗内条款正文的原始值（按 clause id 记录），用于只提交发生改动的行 */
const originalClauseBodies = ref<Record<number, string>>({});

const openDetail = async (row: ContractTemplate) => {
  current.value = row;
  detailVisible.value = true;
  clauseLoading.value = true;
  try {
    const res = await getContractTemplateClauses(row.id);
    clauses.value = (res.data ?? []).map(c => ({ ...c, body: c.body ?? c.library_body ?? '' }));
    originalClauseBodies.value = Object.fromEntries(clauses.value.map(c => [c.id, c.body ?? '']));
  } catch (e) {
    logger.error(t('contractTemplate.logLoadClausesFailed'), e);
    if (!isGlobalErrorShown(e)) {
      msg.error('loadFailed');
    }
  } finally {
    clauseLoading.value = false;
  }
};

// 模板级法务复核：写 contract_template.approved_by/approved_at（启用门的前置）。
// 与条款级复核（contract_template_clause.legal_review_status）是两层独立门，缺一不可。
const legalReviewTemplate = async (row: ContractTemplate) => {
  try {
    await approveContractTemplate(row.id);
    msg.success('operationSuccess');
    await fetchTemplates();
  } catch (e) {
    if (!isDialogDismissal(e) && !isGlobalErrorShown(e)) msg.error('operationFailed');
  }
};

/**
 * 保存详情弹窗内已编辑的条款正文：仅提交正文发生改动的条款项，
 * 引用条款库的行转为自带 body（library_clause_id=null，与 approveClause 同纪律），
 * 未改动的引用行跳过以保留条款库引用。仅草稿模板可调（后端 require_draft_template 门控）。
 */
const clauseSaving = ref(false);
const saveClauses = async (row: ContractTemplate) => {
  const changed = clauses.value.filter(
    c => (c.body ?? '') !== (originalClauseBodies.value[c.id] ?? '')
  );
  if (!changed.length) {
    msg.success('operationSuccess');
    return;
  }
  clauseSaving.value = true;
  try {
    for (const c of changed) {
      await updateContractTemplateClause(row.id, c.id, {
        clause_code: c.clause_code,
        title: c.title,
        body: c.body,
        library_clause_id: null,
        required: c.required,
        sort: c.sort,
        applies_when: c.applies_when,
      });
    }
    msg.success('operationSuccess');
    await openDetail(row);
    await fetchTemplates();
  } catch (e) {
    logger.error(t('contractTemplate.logSaveClausesFailed'), e);
    if (!isGlobalErrorShown(e)) msg.error('operationFailed');
  } finally {
    clauseSaving.value = false;
  }
};

const activateTemplate = async (row: ContractTemplate) => {
  try {
    await activateContractTemplate(row.id);
    msg.success('operationSuccess');
    await fetchTemplates();
  } catch (e) {
    if (!isDialogDismissal(e) && !isGlobalErrorShown(e)) msg.error('operationFailed');
  }
};

// 逐条复核：先保存正文（body 改动），再记法务复核通过。
// 条款项自带 body 的行直接改 body；引用条款库的行先转为自带 body（library_clause_id=null）。
const approveClause = async (row: ContractTemplateClause) => {
  if (!current.value) return;
  try {
    await updateContractTemplateClause(current.value.id, row.id, {
      clause_code: row.clause_code,
      title: row.title,
      body: row.body,
      library_clause_id: null,
      required: row.required,
      sort: row.sort,
      applies_when: row.applies_when,
    });
    await reviewContractTemplateClause(current.value.id, row.id, {
      legal_review_status: 'approved',
    });
    msg.success('operationSuccess');
    await openDetail(current.value);
  } catch (e) {
    if (!isDialogDismissal(e)) {
      logger.error(t('contractTemplate.logReviewClausesFailed'), e);
      if (!isGlobalErrorShown(e)) {
        msg.error('operationFailed');
      }
    }
  }
};

fetchTemplates();
</script>

<style scoped>
.page-actions {
  display: inline-flex;
  gap: 8px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.page-title {
  font-size: 16px;
  font-weight: 600;
}
.filter-form {
  margin-bottom: 12px;
}
</style>
