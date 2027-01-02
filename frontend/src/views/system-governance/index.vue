<!--
  系统治理中心页（路由 /system-governance）
  调用方：MainLayout 侧栏 系统管理 分组下的 系统治理中心 菜单项
  职责：角色关系、AI 模型版本治理、角色变更审批三个治理面
  展示文案全部走 i18n（中英双侧同源）；表格列按下后端各 Model 真实键集显式定义并逐列挂词条，
  不再用列名转下划线或 Object.keys 截断自动派生（那会把 snake_case 原始列名与漂移列直接露到界面）；
  写操作载荷键集逐字对齐各 handler 请求 DTO，缺失即后端 422，故每个创建/流转都显式补齐必填键并捕获失败。
-->
<template>
  <div class="page">
    <el-tabs v-model="activeTab" type="border-card">
      <!-- 角色关系 -->
      <el-tab-pane :label="t('systemGovernance.tab.roleRelation')" name="role-relation">
        <div class="toolbar mb">
          <el-button type="primary" @click="relationDialogVisible = true">{{
            t('systemGovernance.button.newRelation')
          }}</el-button>
        </div>
        <el-table v-loading="loadingRelations" :data="relations" border>
          <el-table-column
            v-for="col in relationCols"
            :key="col.prop"
            :prop="col.prop"
            :label="t(col.labelKey)"
            :width="col.width"
            :min-width="col.width ? undefined : 140"
            show-overflow-tooltip
          >
            <template #default="{ row }">{{ renderCell(col, row) }}</template>
          </el-table-column>
          <el-table-column
            :label="t('systemGovernance.column.action')"
            width="120"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" type="danger" plain @click="onDeleteRelation(row)">{{
                t('systemGovernance.button.delete')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>

      <!-- AI 模型治理 -->
      <el-tab-pane :label="t('systemGovernance.tab.aiModel')" name="ai">
        <div class="toolbar mb">
          <el-button type="primary" @click="versionDialogVisible = true">{{
            t('systemGovernance.button.newModelVersion')
          }}</el-button>
          <el-button plain @click="onReconcile">{{
            t('systemGovernance.button.reconcile')
          }}</el-button>
          <el-button plain @click="onAccuracyReports">{{
            t('systemGovernance.button.accuracyReports')
          }}</el-button>
          <el-button plain @click="onModelEvaluation()">{{
            t('systemGovernance.button.modelEvaluation')
          }}</el-button>
          <el-button plain @click="onDecisionLogs">{{
            t('systemGovernance.button.decisionLogs')
          }}</el-button>
        </div>
        <el-table v-loading="loadingModels" :data="modelVersions" border>
          <el-table-column
            v-for="col in modelCols"
            :key="col.prop"
            :prop="col.prop"
            :label="t(col.labelKey)"
            :width="col.width"
            :min-width="col.width ? undefined : 140"
            show-overflow-tooltip
          >
            <template #default="{ row }">{{ renderCell(col, row) }}</template>
          </el-table-column>
          <el-table-column
            :label="t('systemGovernance.column.action')"
            width="340"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" type="success" @click="onApprove(row)">{{
                t('systemGovernance.button.approve')
              }}</el-button>
              <el-button size="small" type="primary" plain @click="onDrift(row)">{{
                t('systemGovernance.button.drift')
              }}</el-button>
              <el-button size="small" @click="onEvaluations(row)">{{
                t('systemGovernance.button.evaluations')
              }}</el-button>
              <el-button size="small" type="warning" plain @click="onModelStatus(row, 'active')">{{
                t('systemGovernance.button.activate')
              }}</el-button>
              <el-button size="small" type="info" plain @click="onModelStatus(row, 'retired')">{{
                t('systemGovernance.button.retire')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
        <pre v-if="aiResult" class="result-box">{{ aiResult }}</pre>
      </el-tab-pane>

      <!-- 角色变更审批 -->
      <el-tab-pane :label="t('systemGovernance.tab.roleChange')" name="role-change">
        <div class="toolbar mb">
          <el-button type="primary" :loading="roleChangeLoading" @click="loadRoleChanges">{{
            t('systemGovernance.button.refresh')
          }}</el-button>
          <el-button type="primary" plain @click="roleChangeDialogVisible = true">{{
            t('systemGovernance.button.newApproval')
          }}</el-button>
        </div>
        <el-table v-loading="roleChangeLoading" :data="roleChanges" border>
          <el-table-column
            v-for="col in roleChangeCols"
            :key="col.prop"
            :prop="col.prop"
            :label="t(col.labelKey)"
            :width="col.width"
            :min-width="col.width ? undefined : 130"
            show-overflow-tooltip
          >
            <template #default="{ row }">{{ renderCell(col, row) }}</template>
          </el-table-column>
          <el-table-column
            :label="t('systemGovernance.column.action')"
            width="360"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" @click="onRoleChangeDetail(row)">{{
                t('systemGovernance.button.detail')
              }}</el-button>
              <el-button
                v-if="row.status === 'pending_l1'"
                size="small"
                type="success"
                @click="openApprovalDialog(row, 'approve-l1')"
                >{{ t('systemGovernance.button.approveL1') }}</el-button
              >
              <el-button
                v-if="row.status === 'pending_l2'"
                size="small"
                type="success"
                @click="openApprovalDialog(row, 'approve-l2')"
                >{{ t('systemGovernance.button.approveL2') }}</el-button
              >
              <el-button
                v-if="row.status === 'pending_l1' || row.status === 'pending_l2'"
                size="small"
                type="danger"
                @click="openApprovalDialog(row, 'reject')"
                >{{ t('systemGovernance.button.reject') }}</el-button
              >
              <el-button size="small" @click="onRoleChangeCancel(row)">{{
                t('systemGovernance.button.cancelApproval')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>
    </el-tabs>

    <el-dialog
      v-model="relationDialogVisible"
      :title="t('systemGovernance.dialog.newRelation')"
      :width="isPhone ? '95%' : '460px'"
    >
      <el-form
        :model="relationForm"
        label-width="110px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <!-- 键集逐字对齐后端 CreateRoleRelationRequest：parent_role_code/child_role_code/
             relation_type 必填、description 可选（原 role_a/role_b 后端无此键，serde 缺必填即 422） -->
        <el-form-item :label="t('systemGovernance.form.parentRoleCode')" required>
          <el-select v-model="relationForm.parent_role_code" filterable class="w-full">
            <el-option
              v-for="r in roleOptions"
              :key="r.code"
              :label="roleLabel(r.code)"
              :value="r.code"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.childRoleCode')" required>
          <el-select v-model="relationForm.child_role_code" filterable class="w-full">
            <el-option
              v-for="r in roleOptions"
              :key="r.code"
              :label="roleLabel(r.code)"
              :value="r.code"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.relationType')" required>
          <el-select v-model="relationForm.relation_type" class="w-full">
            <el-option
              :label="t('systemGovernance.relationType.mutualExclusive')"
              value="mutual_exclusive"
            />
            <el-option
              :label="t('systemGovernance.relationType.inheritance')"
              value="inheritance"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.description')">
          <el-input v-model="relationForm.description" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="relationDialogVisible = false">{{
          t('systemGovernance.button.cancel')
        }}</el-button>
        <el-button type="primary" @click="onCreateRelation">{{
          t('systemGovernance.button.save')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="versionDialogVisible"
      :title="t('systemGovernance.dialog.newModelVersion')"
      :width="isPhone ? '95%' : '480px'"
    >
      <el-form :model="versionForm" label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <!-- 键集对齐后端 CreateModelVersionRequest：model_name/version/algorithm 必填、
             change_reason 可选（原 description 后端无此键，算法漏填即 422） -->
        <el-form-item :label="t('systemGovernance.form.modelName')" required>
          <el-input v-model="versionForm.model_name" />
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.version')" required>
          <el-input v-model="versionForm.version" />
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.algorithm')" required>
          <el-input v-model="versionForm.algorithm" />
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.changeReason')">
          <el-input v-model="versionForm.change_reason" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="versionDialogVisible = false">{{
          t('systemGovernance.button.cancel')
        }}</el-button>
        <el-button type="primary" @click="onCreateVersion">{{
          t('systemGovernance.button.save')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="roleChangeDialogVisible"
      :title="t('systemGovernance.dialog.newRoleChange')"
      :width="isPhone ? '95%' : '500px'"
    >
      <el-form
        :model="roleChangeForm"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <!-- change_type 取值域=后端服务层白名单（越界 422）；target_role_code 为非 Option 必填；
             后端 DTO/审批表均无 reason 字段，变更原因输入被丢弃（缺失已登记串行清单），故移除 -->
        <el-form-item :label="t('systemGovernance.form.changeType')" required>
          <el-select v-model="roleChangeForm.change_type" class="w-full">
            <el-option :label="t('systemGovernance.changeType.assignRole')" value="assign_role" />
            <el-option
              :label="t('systemGovernance.changeType.assignPermission')"
              value="assign_permission"
            />
            <el-option
              :label="t('systemGovernance.changeType.removePermission')"
              value="remove_permission"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.targetRoleId')" required>
          <el-select v-model="roleChangeForm.target_role_id" filterable class="w-full">
            <el-option
              v-for="r in roleOptions"
              :key="r.id"
              :label="roleLabel(r.code)"
              :value="r.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('systemGovernance.form.targetUserId')">
          <el-select-v2
            v-model="roleChangeForm.target_user_id"
            :options="userSelectOptions"
            filterable
            clearable
            class="w-full"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="roleChangeDialogVisible = false">{{
          t('systemGovernance.button.cancel')
        }}</el-button>
        <el-button type="primary" @click="onSaveRoleChange">{{
          t('systemGovernance.button.submit')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 审批意见弹窗：同意/不同意共用，不同意时原因必填（与后端 reject 校验同口径） -->
    <el-dialog
      v-model="approvalDialogVisible"
      :title="t(APPROVAL_TITLE_KEYS[approvalAction])"
      :width="isPhone ? '95%' : '460px'"
    >
      <el-form label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item
          :label="t('systemGovernance.form.approvalComment')"
          :required="approvalAction === 'reject'"
        >
          <el-input
            v-model="approvalComment"
            type="textarea"
            :rows="3"
            maxlength="255"
            show-word-limit
            :placeholder="
              t(
                approvalAction === 'reject'
                  ? 'systemGovernance.form.rejectCommentPlaceholder'
                  : 'systemGovernance.form.approvalCommentPlaceholder'
              )
            "
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="approvalDialogVisible = false">{{
          t('systemGovernance.button.cancel')
        }}</el-button>
        <el-button type="primary" :loading="approvalSubmitting" @click="onSubmitApproval">{{
          t('systemGovernance.button.submit')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 审批单详情：结构化回显两级审批人/意见/时间（键名=role_change_approvals 实体列） -->
    <el-dialog
      v-model="roleChangeDetailVisible"
      :title="t('systemGovernance.dialog.roleChangeDetail')"
      :width="isPhone ? '95%' : '640px'"
    >
      <el-descriptions v-if="roleChangeDetail" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item :label="t('systemGovernance.column.approvalNo')">{{
          detailCell('approval_no')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.changeType')">{{
          detailCell('change_type')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.targetRoleCode')">{{
          detailCell('target_role_code')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.applicant')">{{
          detailCell('applicant_username')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.status')">{{
          detailCell('status')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.approver1')">{{
          approverLabel(roleChangeDetail.approver1_id)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.approver1Comment')">{{
          detailCell('approver1_comment')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.approver1At')">{{
          detailCell('approver1_at')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.approver2')">{{
          approverLabel(roleChangeDetail.approver2_id)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.approver2Comment')">{{
          detailCell('approver2_comment')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.approver2At')">{{
          detailCell('approver2_at')
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemGovernance.column.completedAt')">{{
          detailCell('completed_at')
        }}</el-descriptions-item>
      </el-descriptions>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { onMounted, reactive, ref, computed, watch } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { formatDateTime } from '@/utils';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import type { ApiResponse } from '@/types/api';
import { getUserList } from '@/api/user';
import { getRoleList } from '@/api/role';
import type { RoleChangeType } from '@/api/system-governance';
import {
  approveModelVersion,
  reconcileMonthly,
  createModelVersion,
  createRoleRelation,
  deleteRoleRelation,
  detectModelDrift,
  getAccuracyReports,
  getModelEvaluations,
  getModelVersionList,
  getRoleRelations,
  changeModelStatus,
  createModelEvaluation,
  getDecisionLogs,
  getRoleChangeApprovals,
  getRoleChangeApproval,
  createRoleChangeApproval,
  approveRoleChangeL1,
  approveRoleChangeL2,
  rejectRoleChangeApproval,
  cancelRoleChangeApproval,
} from '@/api/system-governance';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const activeTab = ref('role-relation');
// 角色关系 / AI 模型版本：后端 ApiResponse::success(Vec) → data 为裸数组
const unwrapDataArray = <T,>(p: unknown): T[] => (p as { data: T[] }).data;
// 决策日志 / 角色变更审批：调用方已传入 res.data（数组或 {items}），沿用既有解包
const unwrapList = <T,>(p: unknown): T[] =>
  Array.isArray(p) ? p : ((p as { items?: T[] })?.items ?? []);

// 角色变更目标用户：从用户列表拉取下拉选项，禁止手填 ID
const userOptions = ref<Array<{ id: number; label: string }>>([]);
// 角色关系与角色变更目标角色：从角色列表拉取下拉选项，界面按语言显示双语角色标签
const roleOptions = ref<Array<{ id: number; code: string; name: string }>>([]);
const roleNameByCode = computed(() => new Map(roleOptions.value.map(r => [r.code, r.name])));
// 角色码（含历史遗留英文码及可能以中文角色名落库的旧行）→ 完整 i18n 键，
// 覆盖后端 15 个内置角色与角色关系表里旧的英文角色码；键写成完整字面量供 i18n 静态判定。
const ROLE_LABEL_KEYS: Record<string, string> = {
  admin: 'systemGovernance.roleLabel.admin',
  operator: 'systemGovernance.roleLabel.operator',
  gm: 'systemGovernance.roleLabel.gm',
  sales_manager: 'systemGovernance.roleLabel.sales_manager',
  sales_rep: 'systemGovernance.roleLabel.sales_rep',
  customer: 'systemGovernance.roleLabel.customer',
  purchase: 'systemGovernance.roleLabel.purchase',
  warehouse: 'systemGovernance.roleLabel.warehouse',
  production: 'systemGovernance.roleLabel.production',
  quality_safety: 'systemGovernance.roleLabel.quality_safety',
  finance: 'systemGovernance.roleLabel.finance',
  cashier: 'systemGovernance.roleLabel.cashier',
  logistics: 'systemGovernance.roleLabel.logistics',
  hr: 'systemGovernance.roleLabel.hr',
  auditor: 'systemGovernance.roleLabel.auditor',
  purchase_manager: 'systemGovernance.roleLabel.purchase_manager',
  purchase_clerk: 'systemGovernance.roleLabel.purchase_clerk',
  inventory_manager: 'systemGovernance.roleLabel.inventory_manager',
  warehouse_keeper: 'systemGovernance.roleLabel.warehouse_keeper',
  qc_manager: 'systemGovernance.roleLabel.qc_manager',
  quality_inspector: 'systemGovernance.roleLabel.quality_inspector',
  finance_manager: 'systemGovernance.roleLabel.finance_manager',
  accountant: 'systemGovernance.roleLabel.accountant',
  hr_manager: 'systemGovernance.roleLabel.hr_manager',
  hr_specialist: 'systemGovernance.roleLabel.hr_specialist',
  crm_manager: 'systemGovernance.roleLabel.crm_manager',
  crm_rep: 'systemGovernance.roleLabel.crm_rep',
  // 旧数据直接以中文角色名写入角色码列时的别名
  销售执行: 'systemGovernance.roleLabel.sales_rep',
};
const roleLabel = (code: string): string => {
  const key = ROLE_LABEL_KEYS[code];
  return key ? t(key) : (roleNameByCode.value.get(code) ?? code);
};
const userSelectOptions = computed(() =>
  userOptions.value.map(u => ({ label: u.label, value: u.id }))
);

async function loadOptionSources() {
  try {
    const users: Array<{ id: number; label: string }> = [];
    let page = 1;
    for (;;) {
      const res = await getUserList({ page, page_size: 100 });
      users.push(
        ...res.data.users.map(u => ({
          id: u.id,
          label: u.real_name ? `${u.real_name} (${u.username})` : u.username,
        }))
      );
      if (users.length >= res.data.total || res.data.users.length === 0) break;
      page += 1;
    }
    userOptions.value = users;
  } catch (e: unknown) {
    logAuxLoadFailure(t('systemGovernance.msg.loadFailed'), e);
  }
  try {
    const res = await getRoleList();
    roleOptions.value = res.data.roles.map(r => ({ id: r.id, code: r.code, name: r.name }));
  } catch (e: unknown) {
    logAuxLoadFailure(t('systemGovernance.msg.loadFailed'), e);
  }
}

/**
 * 表格列描述符。prop=后端 Model 真实键；labelKey=列头 i18n 键；
 * tokenLabels=枚举列的「后端 token → 完整 i18n 展示键」映射（词表外原样显示），
 * 非枚举列留空原样显示；width=定宽（时间/枚举列给宽，避免挤压换行）。
 * 列的集合与次序由本表显式钉死，不再 Object.keys(首行).slice(0,n)，杜绝序列化顺序漂移把
 * 未翻译的 snake_case 原名或随机截断的列露到界面。
 * 枚举映射键写成完整字面量（不用命名空间动态拼接），让每个可见文案都落到真实词条、
 * 可被 i18n 检查静态判定，缺失即在构建期暴露而非运行时露原始键串。
 */
interface ColumnDef {
  prop: string;
  labelKey: string;
  tokenLabels?: Record<string, string>;
  date?: boolean;
  width?: number;
}

/**
 * 单元格取值渲染：枚举列按后端 token 查显式映射表得展示文案（词表外原样显示并 warn 一次），
 * 角色码列优先查双语角色标签字典，时间列格式化为本地 YYYY-MM-DD HH:mm:ss，
 * 空值显示占位破折号。
 * 入参：列描述符与行对象；出参：用于渲染的字符串。
 */
const renderCell = (col: ColumnDef, row: Record<string, unknown>): string => {
  const raw = row[col.prop];
  if (raw === null || raw === undefined || raw === '') return '-';
  if (col.tokenLabels) {
    const token = String(raw);
    const labelKey = col.tokenLabels[token];
    if (!labelKey) {
      warnEnumTokenOnce(
        `${col.prop}:${token}`,
        `${t('systemGovernance.msg.unknownToken')}${token}`
      );
      return token;
    }
    return t(labelKey);
  }
  if (col.prop === 'parent_role_code' || col.prop === 'child_role_code') {
    return roleLabel(String(raw));
  }
  if (col.date) return formatDateTime(String(raw));
  return String(raw);
};

// 同一 token 只点名一次，避免整表逐行刷屏把真实漂移淹掉
const warnedTokens = new Set<string>();
const warnEnumTokenOnce = (mark: string, message: string): void => {
  if (warnedTokens.has(mark)) return;
  warnedTokens.add(mark);
  logger.warn(message);
};

// 角色关系列：对齐 models/role_relation.rs（parent_role_code/child_role_code/relation_type/description/created_at）
const relationCols: ColumnDef[] = [
  { prop: 'id', labelKey: 'systemGovernance.column.id', width: 80 },
  { prop: 'parent_role_code', labelKey: 'systemGovernance.column.parentRoleCode' },
  { prop: 'child_role_code', labelKey: 'systemGovernance.column.childRoleCode' },
  {
    prop: 'relation_type',
    labelKey: 'systemGovernance.column.relationType',
    tokenLabels: {
      mutual_exclusive: 'systemGovernance.relationTypeToken.mutual_exclusive',
      inheritance: 'systemGovernance.relationTypeToken.inheritance',
      inherit: 'systemGovernance.relationTypeToken.inherit',
    },
    width: 140,
  },
  { prop: 'description', labelKey: 'systemGovernance.column.description' },
  { prop: 'created_at', labelKey: 'systemGovernance.column.createdAt', date: true, width: 180 },
];

// 模型版本列：对齐 models/ai_model_version.rs（json 大字段不进主表，详情弹窗看全量）
const modelCols: ColumnDef[] = [
  { prop: 'id', labelKey: 'systemGovernance.column.id', width: 80 },
  { prop: 'model_name', labelKey: 'systemGovernance.column.modelName' },
  { prop: 'version', labelKey: 'systemGovernance.column.version', width: 120 },
  { prop: 'algorithm', labelKey: 'systemGovernance.column.algorithm', width: 140 },
  {
    prop: 'status',
    labelKey: 'systemGovernance.column.status',
    tokenLabels: {
      draft: 'systemGovernance.modelStatus.draft',
      active: 'systemGovernance.modelStatus.active',
      retired: 'systemGovernance.modelStatus.retired',
      archived: 'systemGovernance.modelStatus.archived',
    },
    width: 120,
  },
  {
    prop: 'approval_status',
    labelKey: 'systemGovernance.column.approvalStatus',
    tokenLabels: {
      pending: 'systemGovernance.approvalStatus.pending',
      approved: 'systemGovernance.approvalStatus.approved',
      rejected: 'systemGovernance.approvalStatus.rejected',
    },
    width: 130,
  },
  { prop: 'created_at', labelKey: 'systemGovernance.column.createdAt', date: true, width: 180 },
];

// 角色变更审批列：对齐 role_change_approvals handler 的真实键（role_id/reason 不存在，恒空白已修）
const roleChangeCols: ColumnDef[] = [
  { prop: 'id', labelKey: 'systemGovernance.column.id', width: 80 },
  { prop: 'approval_no', labelKey: 'systemGovernance.column.approvalNo', width: 160 },
  {
    prop: 'change_type',
    labelKey: 'systemGovernance.column.changeType',
    tokenLabels: {
      assign_role: 'systemGovernance.changeTypeToken.assign_role',
      assign_permission: 'systemGovernance.changeTypeToken.assign_permission',
      remove_permission: 'systemGovernance.changeTypeToken.remove_permission',
    },
    width: 140,
  },
  { prop: 'target_role_code', labelKey: 'systemGovernance.column.targetRoleCode' },
  { prop: 'target_user_id', labelKey: 'systemGovernance.column.targetUserId', width: 110 },
  { prop: 'applicant_username', labelKey: 'systemGovernance.column.applicant', width: 120 },
  {
    prop: 'status',
    labelKey: 'systemGovernance.column.status',
    tokenLabels: {
      pending_l1: 'systemGovernance.roleChangeStatus.pending_l1',
      pending_l2: 'systemGovernance.roleChangeStatus.pending_l2',
      approved: 'systemGovernance.roleChangeStatus.approved',
      rejected: 'systemGovernance.roleChangeStatus.rejected',
      cancelled: 'systemGovernance.roleChangeStatus.cancelled',
    },
    width: 130,
  },
  { prop: 'created_at', labelKey: 'systemGovernance.column.createdAt', date: true, width: 180 },
];

// 角色关系
const relations = ref<Array<Record<string, unknown>>>([]);
const loadingRelations = ref(false);
const relationDialogVisible = ref(false);
// 键集逐字对齐后端 CreateRoleRelationRequest：parent_role_code/child_role_code/relation_type 必填
const relationForm = reactive({
  parent_role_code: '',
  child_role_code: '',
  relation_type: 'mutual_exclusive',
  description: '',
});

async function loadRelations() {
  loadingRelations.value = true;
  try {
    relations.value = unwrapDataArray(await getRoleRelations());
  } catch (e: unknown) {
    logAuxLoadFailure(t('systemGovernance.msg.relationLoadFailed'), e);
  } finally {
    loadingRelations.value = false;
  }
}

async function onCreateRelation() {
  if (!relationForm.parent_role_code.trim() || !relationForm.child_role_code.trim()) {
    ElMessage.warning(t('systemGovernance.msg.fillBothRoles'));
    return;
  }
  try {
    await createRoleRelation({
      parent_role_code: relationForm.parent_role_code.trim(),
      child_role_code: relationForm.child_role_code.trim(),
      relation_type: relationForm.relation_type,
      // 可选 description 空则省略键，不发送空串污染后端
      ...(relationForm.description.trim() ? { description: relationForm.description.trim() } : {}),
    });
    ElMessage.success(t('systemGovernance.msg.relationCreated'));
    relationDialogVisible.value = false;
    await loadRelations();
  } catch (e: unknown) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

async function onDeleteRelation(row: Record<string, unknown>) {
  try {
    await ElMessageBox.confirm(
      t('systemGovernance.msg.confirmDeleteRelation'),
      t('systemGovernance.msg.confirmTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('systemGovernance.onDeleteRelation', error);
  }
  try {
    await deleteRoleRelation(row.id as number);
    ElMessage.success(t('systemGovernance.msg.relationDeleted'));
    await loadRelations();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

// AI 模型
const modelVersions = ref<Array<Record<string, unknown>>>([]);
const loadingModels = ref(false);
const aiResult = ref('');
const versionDialogVisible = ref(false);
// 键集对齐后端 CreateModelVersionRequest：model_name/version/algorithm 必填、change_reason 可选
const versionForm = reactive({ model_name: '', version: '', algorithm: '', change_reason: '' });

async function loadModels() {
  loadingModels.value = true;
  try {
    modelVersions.value = unwrapDataArray(await getModelVersionList());
  } catch (e: unknown) {
    logAuxLoadFailure(t('systemGovernance.msg.modelLoadFailed'), e);
  } finally {
    loadingModels.value = false;
  }
}

async function onCreateVersion() {
  if (
    !versionForm.model_name.trim() ||
    !versionForm.version.trim() ||
    !versionForm.algorithm.trim()
  ) {
    ElMessage.warning(t('systemGovernance.msg.fillModelNameVersionAlgorithm'));
    return;
  }
  try {
    await createModelVersion({
      model_name: versionForm.model_name.trim(),
      version: versionForm.version.trim(),
      algorithm: versionForm.algorithm.trim(),
      ...(versionForm.change_reason.trim()
        ? { change_reason: versionForm.change_reason.trim() }
        : {}),
    });
    ElMessage.success(t('systemGovernance.msg.modelVersionCreated'));
    versionDialogVisible.value = false;
    await loadModels();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

async function onApprove(row: Record<string, unknown>) {
  try {
    await ElMessageBox.confirm(
      t('systemGovernance.msg.confirmApproveModel'),
      t('systemGovernance.msg.confirmTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('systemGovernance.onApprove', error);
  }
  try {
    // 后端 ApproveModelVersionRequest 必填 approval_status，取值域 pending/approved/rejected；
    // 原载荷发 {} 缺该键必 422，审批恒失败
    await approveModelVersion(row.id as number, { approval_status: 'approved' });
    ElMessage.success(t('systemGovernance.msg.modelApproved'));
    await loadModels();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

async function onDrift(row: Record<string, unknown>) {
  try {
    aiResult.value = JSON.stringify(await detectModelDrift(row.id as number), null, 2);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

async function onEvaluations(row: Record<string, unknown>) {
  try {
    aiResult.value = JSON.stringify(await getModelEvaluations(row.id as number), null, 2);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

async function onReconcile() {
  try {
    aiResult.value = JSON.stringify(await reconcileMonthly(), null, 2);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

async function onAccuracyReports() {
  try {
    aiResult.value = JSON.stringify(await getAccuracyReports(), null, 2);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
}

// 模型版本状态流转（激活 active / 弃用 retired）
// 后端 ChangeModelStatusRequest 键为 new_status（非 status），取值域 draft/active/retired/archived；
// 原前端发 {status} 键名不符必 422，且把"弃用"发成非法值 deprecated（词表无此值）
const onModelStatus = async (row: Record<string, unknown>, newStatus: 'active' | 'retired') => {
  try {
    await changeModelStatus(Number(row.id), { new_status: newStatus });
    ElMessage.success(
      newStatus === 'active'
        ? t('systemGovernance.msg.modelActivated')
        : t('systemGovernance.msg.modelRetired')
    );
    loadModels();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
};

// 模型评估登记（对选中版本创建评估记录）
// 后端 CreateModelEvaluationRequest：model_version_id 必填、sample_count 必填 i32，
// 原前端发 evaluation_type/result 后端无此键、又漏 sample_count，评估恒 422
const onModelEvaluation = async (row?: Record<string, unknown>) => {
  const versionId = row ? Number(row.id) : (modelVersions.value[0]?.id as number | undefined);
  if (!versionId) {
    ElMessage.warning(t('systemGovernance.msg.noModelVersion'));
    return;
  }
  try {
    await createModelEvaluation({
      model_version_id: versionId,
      sample_count: 0,
      evaluation_report: 'manual evaluation',
    });
    ElMessage.success(t('systemGovernance.msg.evaluationCreated'));
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
};

// 决策日志查询（弹窗展示）
const onDecisionLogs = async () => {
  try {
    const res = (await getDecisionLogs({})) as ApiResponse<unknown>;
    const logs = unwrapList<Record<string, unknown>>(res.data);
    const lines = logs
      .slice(0, 20)
      .map(
        l =>
          `#${l.id} ${l.decision_type || ''} ${l.created_at ? formatDateTime(String(l.created_at)) : ''}`
      );
    ElMessageBox.alert(
      lines.join('\n') || t('systemGovernance.msg.noDecisionLogs'),
      t('systemGovernance.msg.decisionLogsTitle'),
      {
        type: 'info',
      }
    );
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
};

// 角色变更审批：列表 + L1/L2 审批/驳回/撤销
const roleChanges = ref<Record<string, unknown>[]>([]);
const roleChangeLoading = ref(false);

const loadRoleChanges = async () => {
  roleChangeLoading.value = true;
  try {
    const res = (await getRoleChangeApprovals({})) as ApiResponse<unknown>;
    roleChanges.value = unwrapList<Record<string, unknown>>(res.data);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.loadFailed'));
    }
  } finally {
    roleChangeLoading.value = false;
  }
};

// 新建角色变更审批
const roleChangeDialogVisible = ref(false);
// 键集与后端 CreateRoleChangeApprovalRequest 逐字一致：
// change_type/target_role_id/target_role_code 必填；无 reason（后端缺口，见串行清单）
// change_type 源保持 string 供 el-select v-model 回写，提交前用守卫收窄（禁止裸断言）
// target_role_id 从角色下拉选择（同时带出 target_role_code）；target_user_id 从用户下拉选择
const ROLE_CHANGE_TYPES: readonly RoleChangeType[] = [
  'assign_role',
  'assign_permission',
  'remove_permission',
];
const isRoleChangeType = (v: string): v is RoleChangeType =>
  (ROLE_CHANGE_TYPES as readonly string[]).includes(v);

const roleChangeForm = reactive({
  change_type: 'assign_role',
  target_role_id: '' as number | '',
  target_user_id: '' as number | '' | undefined,
});

const onSaveRoleChange = async () => {
  const pickedRole = roleOptions.value.find(r => r.id === roleChangeForm.target_role_id);
  if (!pickedRole) {
    ElMessage.warning(t('systemGovernance.msg.fillTargetRoleId'));
    return;
  }
  const targetRoleId = pickedRole.id;
  const targetRoleCode = pickedRole.code;
  // 目标用户为可选：选了才按键发送，留空则省略键
  const targetUserId =
    typeof roleChangeForm.target_user_id === 'number' ? roleChangeForm.target_user_id : undefined;
  const changeType = roleChangeForm.change_type;
  if (!isRoleChangeType(changeType)) {
    ElMessage.warning(t('systemGovernance.roleChange.invalidChangeType'));
    return;
  }
  try {
    await createRoleChangeApproval({
      change_type: changeType,
      target_role_id: targetRoleId,
      target_role_code: targetRoleCode,
      ...(targetUserId !== undefined ? { target_user_id: targetUserId } : {}),
    });
    ElMessage.success(t('systemGovernance.roleChange.created'));
    roleChangeDialogVisible.value = false;
    await loadRoleChanges();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
};

// 审批单详情：结构化回显两级审批人/意见/时间（键名 = role_change_approvals 实体列）
const roleChangeDetailVisible = ref(false);
const roleChangeDetail = ref<Record<string, unknown> | null>(null);

// 枚举列复用列表列同一词表（token → 完整 i18n 键）
const ROLE_CHANGE_DETAIL_TOKENS: Record<string, Record<string, string>> = {
  change_type: {
    assign_role: 'systemGovernance.changeTypeToken.assign_role',
    assign_permission: 'systemGovernance.changeTypeToken.assign_permission',
    remove_permission: 'systemGovernance.changeTypeToken.remove_permission',
  },
  status: {
    pending_l1: 'systemGovernance.roleChangeStatus.pending_l1',
    pending_l2: 'systemGovernance.roleChangeStatus.pending_l2',
    approved: 'systemGovernance.roleChangeStatus.approved',
    rejected: 'systemGovernance.roleChangeStatus.rejected',
    cancelled: 'systemGovernance.roleChangeStatus.cancelled',
  },
};

const DETAIL_DATE_PROPS = new Set(['approver1_at', 'approver2_at', 'completed_at']);

const detailCell = (prop: string): string => {
  const raw = roleChangeDetail.value?.[prop];
  if (raw === null || raw === undefined || raw === '') return '-';
  if (DETAIL_DATE_PROPS.has(prop)) return formatDateTime(String(raw));
  const tokenMap = ROLE_CHANGE_DETAIL_TOKENS[prop];
  if (tokenMap) {
    const key = tokenMap[String(raw)];
    if (key) return t(key);
  }
  return String(raw);
};

const approverLabel = (id: unknown): string => {
  if (id === null || id === undefined || id === '') return '-';
  const uid = Number(id);
  const name = userOptions.value.find(u => u.id === uid)?.label;
  return name
    ? t('systemGovernance.msg.approverWithName', { name, id: uid })
    : t('systemGovernance.msg.approverWithId', { id: uid });
};

const onRoleChangeDetail = async (row: Record<string, unknown>) => {
  try {
    const res = (await getRoleChangeApproval(Number(row.id))) as ApiResponse<unknown>;
    roleChangeDetail.value = (res.data ?? res) as Record<string, unknown>;
    roleChangeDetailVisible.value = true;
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
};

// 审批弹窗：同意/不同意共用，键名 comments 与后端 ApproveRoleChangeRequest 逐字一致
type ApprovalAction = 'approve-l1' | 'approve-l2' | 'reject';
const APPROVAL_TITLE_KEYS: Record<ApprovalAction, string> = {
  'approve-l1': 'systemGovernance.dialog.approveL1Title',
  'approve-l2': 'systemGovernance.dialog.approveL2Title',
  reject: 'systemGovernance.msg.rejectTitle',
};
const approvalDialogVisible = ref(false);
const approvalSubmitting = ref(false);
const approvalAction = ref<ApprovalAction>('approve-l1');
const approvalTargetId = ref(0);
const approvalComment = ref('');

const openApprovalDialog = (row: Record<string, unknown>, action: ApprovalAction) => {
  approvalAction.value = action;
  approvalTargetId.value = Number(row.id);
  approvalComment.value = '';
  approvalDialogVisible.value = true;
};

const onSubmitApproval = async () => {
  const comment = approvalComment.value.trim();
  // 与后端 reject 校验同口径：不同意必须带原因
  if (approvalAction.value === 'reject' && comment === '') {
    ElMessage.warning(t('systemGovernance.msg.rejectReasonRequired'));
    return;
  }
  approvalSubmitting.value = true;
  try {
    const id = approvalTargetId.value;
    if (approvalAction.value === 'approve-l1')
      await approveRoleChangeL1(id, { comments: comment || undefined });
    else if (approvalAction.value === 'approve-l2')
      await approveRoleChangeL2(id, { comments: comment || undefined });
    else await rejectRoleChangeApproval(id, { comments: comment });
    ElMessage.success(t('systemGovernance.msg.actionDone'));
    approvalDialogVisible.value = false;
    loadRoleChanges();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  } finally {
    approvalSubmitting.value = false;
  }
};

const onRoleChangeCancel = async (row: Record<string, unknown>) => {
  try {
    await ElMessageBox.confirm(
      t('systemGovernance.msg.confirmCancelApproval'),
      t('systemGovernance.msg.confirmTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('systemGovernance.onRoleChangeCancel', error);
  }
  try {
    await cancelRoleChangeApproval(Number(row.id));
    ElMessage.success(t('systemGovernance.msg.actionDone'));
    loadRoleChanges();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('systemGovernance.msg.operationFailed'));
    }
  }
};

watch(activeTab, tab => {
  if (tab === 'role-change') loadRoleChanges();
});

onMounted(() => {
  loadOptionSources();
  loadRelations();
  loadModels();
});
</script>

<style scoped>
.mb {
  margin-bottom: 12px;
}
.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
}
.w-full {
  width: 100%;
}
.result-box {
  background: var(--el-fill-color-light);
  border-radius: 4px;
  padding: 12px;
  font-size: 12px;
  max-height: 320px;
  overflow: auto;
  white-space: pre-wrap;
  margin-top: 12px;
}
</style>
