<!--
  crm/assignment.vue - 客户分配规则主入口
  拆分：tabs/RuleDialogTab.vue / tabs/ManualAssignDialogTab.vue
  本主入口承担：列表 + 工具栏 + 公共样式。
-->
<template>
  <div class="assignment-page">
    <div class="page-header">
      <div class="header-left">
        <h1 class="page-title">{{ t('crmAssignment.title') }}</h1>
        <el-breadcrumb separator="/">
          <el-breadcrumb-item :to="{ path: '/' }">{{
            t('crmAssignment.breadcrumb.home')
          }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ t('crmAssignment.breadcrumb.crm') }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ t('crmAssignment.breadcrumb.assignment') }}</el-breadcrumb-item>
        </el-breadcrumb>
      </div>
      <div class="header-actions">
        <el-button type="primary" @click="openCreateRuleDialog">
          <el-icon><Plus /></el-icon>
          {{ t('crmAssignment.createRule') }}
        </el-button>
      </div>
    </div>

    <el-tabs v-model="activeTab" class="assignment-tabs">
      <el-tab-pane :label="t('crmAssignment.tabs.rules')" name="rules">
        <el-card shadow="hover">
          <!-- 手机端：分配规则卡片 -->
          <section v-if="isPhone" v-loading="ruleLoading" class="rule-mobile">
            <ul class="card-list" :aria-label="t('crmAssignment.ruleTable.ariaLabel')">
              <li v-for="(row, index) in ruleList" :key="row.id ?? index" class="card-item">
                <dl class="card-fields">
                  <div class="field field-emphasis">
                    <dt>{{ t('crmAssignment.ruleTable.name') }}</dt>
                    <dd>{{ row.name }}</dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.ruleTable.days') }}</dt>
                    <dd>{{ row.days }}</dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.ruleTable.status') }}</dt>
                    <dd>
                      <el-tag v-if="row.is_enabled" type="success">{{
                        t('crmAssignment.ruleTable.enabled')
                      }}</el-tag>
                      <el-tag v-else type="info">{{
                        t('crmAssignment.ruleTable.disabled')
                      }}</el-tag>
                    </dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.ruleTable.createdAt') }}</dt>
                    <dd>{{ formatDateTime(String(row.created_at ?? '')) }}</dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.ruleTable.updatedAt') }}</dt>
                    <dd>{{ formatDateTime(String(row.updated_at ?? '')) }}</dd>
                  </div>
                </dl>
                <div class="card-actions">
                  <el-button
                    v-permission="'crm_assignment:update'"
                    type="primary"
                    @click="openEditRuleDialog(row)"
                  >
                    {{ t('crmAssignment.ruleTable.edit') }}
                  </el-button>
                  <el-button
                    v-permission="'crm_assignment:delete'"
                    type="danger"
                    @click="handleDeleteRule(row)"
                  >
                    {{ t('crmAssignment.ruleTable.delete') }}
                  </el-button>
                </div>
              </li>
            </ul>
          </section>

          <el-table
            v-if="!isPhone"
            v-loading="ruleLoading"
            :data="ruleList"
            border
            stripe
            :aria-label="t('crmAssignment.ruleTable.ariaLabel')"
          >
            <el-table-column
              type="index"
              :label="t('crmAssignment.ruleTable.index')"
              width="60"
              align="center"
            />
            <el-table-column
              prop="name"
              :label="t('crmAssignment.ruleTable.name')"
              min-width="180"
              show-overflow-tooltip
            />
            <el-table-column
              prop="days"
              :label="t('crmAssignment.ruleTable.days')"
              width="110"
              align="center"
            />
            <el-table-column
              prop="is_enabled"
              :label="t('crmAssignment.ruleTable.status')"
              width="90"
              align="center"
            >
              <template #default="{ row }">
                <el-tag v-if="row.is_enabled" type="success">{{
                  t('crmAssignment.ruleTable.enabled')
                }}</el-tag>
                <el-tag v-else type="info">{{ t('crmAssignment.ruleTable.disabled') }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="created_at"
              :label="t('crmAssignment.ruleTable.createdAt')"
              width="178"
              align="center"
            >
              <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
            </el-table-column>
            <el-table-column
              prop="updated_at"
              :label="t('crmAssignment.ruleTable.updatedAt')"
              width="178"
              align="center"
            >
              <template #default="{ row }">{{ formatDateTime(row.updated_at) }}</template>
            </el-table-column>
            <el-table-column
              :label="t('crmAssignment.ruleTable.operation')"
              width="120"
              align="center"
              fixed="right"
            >
              <template #default="{ row }">
                <!-- P2-17 修复（ v2 复审）：编辑/删除按钮补齐 v-permission -->
                <el-button
                  v-permission="'crm_assignment:update'"
                  type="primary"
                  link
                  size="small"
                  @click="openEditRuleDialog(row)"
                  >{{ t('crmAssignment.ruleTable.edit') }}</el-button
                >
                <el-button
                  v-permission="'crm_assignment:delete'"
                  type="danger"
                  link
                  size="small"
                  @click="handleDeleteRule(row)"
                  >{{ t('crmAssignment.ruleTable.delete') }}</el-button
                >
              </template>
            </el-table-column>
          </el-table>
        </el-card>
      </el-tab-pane>

      <el-tab-pane :label="t('crmAssignment.tabs.manual')" name="manual">
        <el-card shadow="hover">
          <div class="toolbar">
            <el-form
              :inline="true"
              :model="assignQuery"
              class="filter-form"
              :aria-label="t('crmAssignment.manualFilter.ariaLabel')"
            >
              <el-form-item :label="t('crmAssignment.manualFilter.keyword')">
                <el-input
                  v-model="assignQuery.keyword"
                  :placeholder="t('crmAssignment.manualFilter.keywordPlaceholder')"
                  clearable
                  @clear="fetchAssignableCustomers"
                  @keyup.enter="fetchAssignableCustomers"
                />
              </el-form-item>
              <el-form-item>
                <el-button type="primary" @click="fetchAssignableCustomers">{{
                  t('crmAssignment.manualFilter.query')
                }}</el-button>
                <el-button type="success" plain @click="batchAssignVisible = true">
                  {{ t('crmAssignment.batchAssign.title') }}
                </el-button>
              </el-form-item>
            </el-form>
          </div>

          <!-- 手机端：可分配客户卡片 -->
          <section v-if="isPhone" v-loading="assignLoading" class="customer-mobile">
            <ul class="card-list" :aria-label="t('crmAssignment.manualTable.ariaLabel')">
              <li
                v-for="(row, index) in assignableCustomers"
                :key="row.id ?? index"
                class="card-item"
              >
                <dl class="card-fields">
                  <div class="field field-emphasis">
                    <dt>{{ t('crmAssignment.manualTable.customerName') }}</dt>
                    <dd>{{ row.customer_name }}</dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.manualTable.contactPerson') }}</dt>
                    <dd>{{ row.contact_person }}</dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.manualTable.phone') }}</dt>
                    <dd>{{ row.phone }}</dd>
                  </div>
                  <div class="field">
                    <dt>{{ t('crmAssignment.manualTable.currentOwner') }}</dt>
                    <dd>{{ row.owner_name }}</dd>
                  </div>
                </dl>
                <div class="card-actions">
                  <el-button type="primary" @click="openAssignDialog(row)">
                    {{ t('crmAssignment.manualTable.assign') }}
                  </el-button>
                </div>
              </li>
            </ul>
          </section>

          <el-table
            v-if="!isPhone"
            v-loading="assignLoading"
            :data="assignableCustomers"
            border
            stripe
            :aria-label="t('crmAssignment.manualTable.ariaLabel')"
          >
            <el-table-column
              type="index"
              :label="t('crmAssignment.manualTable.index')"
              width="60"
              align="center"
            />
            <el-table-column
              prop="customer_name"
              :label="t('crmAssignment.manualTable.customerName')"
              min-width="220"
              show-overflow-tooltip
            />
            <el-table-column
              prop="contact_person"
              :label="t('crmAssignment.manualTable.contactPerson')"
              width="110"
              show-overflow-tooltip
            />
            <el-table-column
              prop="phone"
              :label="t('crmAssignment.manualTable.phone')"
              width="140"
              show-overflow-tooltip
            />
            <el-table-column
              prop="owner_name"
              :label="t('crmAssignment.manualTable.currentOwner')"
              width="110"
              show-overflow-tooltip
            />
            <el-table-column
              :label="t('crmAssignment.manualTable.operation')"
              width="110"
              align="center"
              fixed="right"
            >
              <template #default="{ row }">
                <el-button type="primary" link size="small" @click="openAssignDialog(row)">{{
                  t('crmAssignment.manualTable.assign')
                }}</el-button>
              </template>
            </el-table-column>
          </el-table>
        </el-card>
      </el-tab-pane>
    </el-tabs>

    <RuleDialogTab
      v-model="ruleDialogVisible"
      :title="ruleDialogTitle"
      :row-data="currentRuleRow"
      :users="users"
      @submitted="fetchRules"
    />

    <ManualAssignDialogTab
      v-model="assignDialogVisible"
      :customer-name="currentCustomerName"
      :customer-id="currentCustomerId"
      :users="users"
      @submitted="fetchAssignableCustomers"
    />

    <!-- 批量分配（batchAssignCustomers：多客户一次分配给同一销售员） -->
    <el-dialog
      v-model="batchAssignVisible"
      :title="t('crmAssignment.batchAssign.title')"
      width="520"
    >
      <el-form :model="batchForm" label-width="110px">
        <el-form-item :label="t('crmAssignment.batchAssign.customerIds')" required>
          <el-input
            v-model="batchForm.customerIdsText"
            type="textarea"
            :rows="3"
            :placeholder="t('crmAssignment.batchAssign.idsPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('crmAssignment.batchAssign.assignTo')" required>
          <el-select v-model="batchForm.assignTo" style="width: 100%" filterable>
            <el-option
              v-for="user in users"
              :key="user.id"
              :label="user.real_name || user.username"
              :value="user.id"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="batchAssignVisible = false">{{
          t('crmAssignment.batchAssign.cancel')
        }}</el-button>
        <el-button type="primary" :loading="batchSaving" @click="handleBatchAssign">
          {{ t('crmAssignment.batchAssign.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { formatDateTime } from '@/utils';
import { isDialogDismissal } from '@/utils/monitor';
import { ref, reactive, computed, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus } from '@element-plus/icons-vue';
import { loadIfNot, createLazyLoader } from '@/utils/lazy-loader';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/utils/permissions';
// D14 Batch 5b：原 crmEnhancedApi 对象已转风格 B 函数
import {
  getRecycleRuleList,
  deleteRecycleRule,
  getSalesUserList,
  batchAssignCustomers,
  getCustomerPoolList,
  type AssignableCustomer,
  type RecycleRule,
  type SalesUser,
} from '@/api/crm-enhanced';
import { useBreakpoint } from '@/composables/useBreakpoint';
import RuleDialogTab from './tabs/RuleDialogTab.vue';
import ManualAssignDialogTab from './tabs/ManualAssignDialogTab.vue';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const userStore = useUserStore();
const isPhone = computed(() => width.value < 768);

// 后端待分配客户出参带负责人展示列，桌面表格早已消费，手机卡片直接绑定需扩展类型
interface AssignableRow extends AssignableCustomer {
  owner_name?: string;
}

const hasLoaded = createLazyLoader();

const activeTab = ref('rules');
const ruleLoading = ref(false);
const ruleList = ref<RecycleRule[]>([]);

const assignLoading = ref(false);
const assignableCustomers = ref<AssignableRow[]>([]);
const assignQuery = reactive({ keyword: '' });

const users = ref<SalesUser[]>([]);

// 规则行对齐后端 RecycleRule 契约（name/days/is_enabled）
const ruleDialogVisible = ref(false);
const ruleDialogTitle = ref('');
const currentRuleRow = ref<RecycleRule | null>(null);
const assignDialogVisible = ref(false);
const currentCustomerId = ref<number | null>(null);
const currentCustomerName = ref('');

const fetchRules = async () => {
  ruleLoading.value = true;
  try {
    // P1-5：调用真实 API 获取分配规则（后端使用 recycle-rules 接口承载规则）
    const res = await getRecycleRuleList();
    // crm API 不嵌套 .data（直接返回 data），保留 ?? 容错
    ruleList.value = (res.data ?? res) as unknown as RecycleRule[];
  } catch (error) {
    const err = error as Error;
    logger.warn(t('crmAssignment.message.loadRulesFailed'), err.message);
  } finally {
    ruleLoading.value = false;
  }
};

const fetchAssignableCustomers = async () => {
  // 可分配客户取自公海池（/crm/pool → pool:read），无读权不发请求
  if (!hasRoutePermission('pool:read', userStore.userInfo?.permissions || [])) return;
  assignLoading.value = true;
  try {
    // P1-5：调用真实 API 获取可分配客户（公海池）
    // 后端 crm_pool_handler.rs::PoolQueryParams 读取 keyword，此前该搜索框的值从未随请求发出
    // （只发 page/page_size），导致筛选框存在却永无效果——现补齐绑定。
    const res = await getCustomerPoolList({
      page: 1,
      page_size: 50,
      keyword: assignQuery.keyword || undefined,
    });
    assignableCustomers.value = res.data.items;
  } catch (error) {
    const err = error as Error;
    logger.warn(t('crmAssignment.message.loadAssignableFailed'), err.message);
  } finally {
    assignLoading.value = false;
  }
};

const fetchUsers = async () => {
  try {
    // 有差异修正：手动分配的分配对象应为销售员（后端 /crm/sales-users），
    // 原实现取全量系统用户（getUserList），语义不符
    const res = await getSalesUserList();
    users.value = res.data;
  } catch (error) {
    logAuxLoadFailure(t('crmAssignment.message.loadSalesUsersFailed'), error);
    users.value = [];
  }
};

const openCreateRuleDialog = () => {
  currentRuleRow.value = null;
  ruleDialogTitle.value = t('crmAssignment.ruleDialogTitle.create');
  ruleDialogVisible.value = true;
};

const openEditRuleDialog = (row: RecycleRule) => {
  currentRuleRow.value = row;
  ruleDialogTitle.value = t('crmAssignment.ruleDialogTitle.edit');
  ruleDialogVisible.value = true;
};

const openAssignDialog = (row: { id: number; customer_name: string }) => {
  currentCustomerId.value = row.id;
  currentCustomerName.value = row.customer_name;
  assignDialogVisible.value = true;
};

// ===== 批量分配（batchAssignCustomers） =====
const batchAssignVisible = ref(false);
const batchSaving = ref(false);
const batchForm = reactive({
  customerIdsText: '',
  assignTo: undefined as number | undefined,
});

const handleBatchAssign = async () => {
  const ids = batchForm.customerIdsText
    .split(/[,，;；\s]+/)
    .map(s => Number(s.trim()))
    .filter(n => Number.isInteger(n) && n > 0);
  if (ids.length === 0 || !batchForm.assignTo) {
    ElMessage.warning(t('crmAssignment.batchAssign.required'));
    return;
  }
  // 后端契约 BatchAssignRequest（crm_assignment_handler.rs）：
  // 多条 lead_ids 分配给同一负责人；assignee_id/assignee_name 非 Option 必填
  const assignee = users.value.find(u => u.id === batchForm.assignTo);
  if (!assignee) {
    ElMessage.warning(t('crmAssignment.batchAssign.required'));
    return;
  }
  batchSaving.value = true;
  try {
    await batchAssignCustomers({
      lead_ids: ids,
      assignee_id: assignee.id,
      assignee_name: assignee.real_name || assignee.username,
    });
    ElMessage.success(t('crmAssignment.batchAssign.success', { count: ids.length }));
    batchAssignVisible.value = false;
    batchForm.customerIdsText = '';
    await fetchAssignableCustomers();
  } catch (error) {
    const err = error as Error;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(err.message || t('crmAssignment.batchAssign.failed'));
    }
  } finally {
    batchSaving.value = false;
  }
};

const handleDeleteRule = async (row: { id: number; name: string }) => {
  try {
    await ElMessageBox.confirm(
      t('crmAssignment.message.deleteConfirm', { name: row.name }),
      t('crmAssignment.message.deleteTitle'),
      {
        type: 'warning',
      }
    );
    // 修复假删除：实际调用 deleteRecycleRule 移除规则
    await deleteRecycleRule(row.id);
    ElMessage.success(t('crmAssignment.message.deleteSuccess'));
    fetchRules();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      const err = error as Error;
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || t('crmAssignment.message.deleteFailed'));
      }
    }
  }
};

onMounted(() => {
  fetchRules();
  loadIfNot('users', fetchUsers, hasLoaded);
});
</script>

<style scoped>
.assignment-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}

.header-left {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.page-title {
  margin: 0;
  font-size: 28px;
  font-weight: 600;
}

.header-actions {
  display: flex;
  gap: 10px;
}

.assignment-tabs {
  background: var(--bx-bg-base);
  border-radius: 4px;
}

.toolbar {
  margin-bottom: 16px;
}

.filter-form {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.rule-mobile .card-list,
.customer-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.rule-mobile .card-item,
.customer-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.rule-mobile .card-fields > div,
.customer-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.rule-mobile .card-fields dt,
.customer-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.rule-mobile .card-fields dd,
.customer-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.rule-mobile .field-emphasis dd,
.customer-mobile .field-emphasis dd {
  font-weight: 500;
}

.rule-mobile .card-actions,
.customer-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.rule-mobile .card-actions .el-button,
.customer-mobile .card-actions .el-button {
  margin: 0;
}
</style>
