<template>
  <div class="page">
    <el-tabs v-model="activeTab" type="border-card">
      <!-- 合同签署 -->
      <el-tab-pane :label="t('customerCollab.tabs.signature')" name="signature">
        <div class="toolbar mb">
          <el-button type="primary" @click="signVisible = true">{{
            t('customerCollab.buttons.signContract')
          }}</el-button>
        </div>
        <el-table v-loading="loadingSig" :data="signatures" border>
          <el-table-column prop="id" label="ID" width="70" />
          <el-table-column
            v-for="[key, label] in SIGNATURE_COLUMNS"
            :key="key"
            :prop="key"
            :label="label"
            min-width="150"
            show-overflow-tooltip
          />
          <el-table-column
            :label="t('common.operation')"
            width="180"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" type="primary" plain @click="onVerify(row)">{{
                t('customerCollab.buttons.verify')
              }}</el-button>
              <el-button size="small" type="danger" plain @click="onRevoke(row)">{{
                t('customerCollab.buttons.revoke')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>

      <!-- 客户共享 -->
      <el-tab-pane :label="t('customerCollab.tabs.share')" name="share">
        <div class="toolbar mb">
          <el-button type="primary" @click="shareVisible = true">{{
            t('customerCollab.buttons.shareCustomer')
          }}</el-button>
          <el-button plain @click="onExpireOverdue">{{
            t('customerCollab.buttons.clearExpiredShares')
          }}</el-button>
          <el-button plain @click="onSharesByCustomer">{{
            t('customerCollab.buttons.queryByCustomer')
          }}</el-button>
          <el-button plain @click="onSharesByUser">{{
            t('customerCollab.buttons.queryByUser')
          }}</el-button>
          <el-button plain @click="onCheckSharePermission">{{
            t('customerCollab.buttons.checkSharePermission')
          }}</el-button>
        </div>
        <el-table v-loading="loadingShare" :data="shares" border>
          <el-table-column prop="id" label="ID" width="70" />
          <el-table-column
            v-for="[key, label] in SHARE_COLUMNS"
            :key="key"
            :prop="key"
            :label="label"
            min-width="150"
            show-overflow-tooltip
          />
          <el-table-column
            :label="t('common.operation')"
            width="120"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" type="danger" plain @click="onRevokeShare(row)">{{
                t('customerCollab.buttons.revoke')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>

      <!-- 客户团队 -->
      <el-tab-pane :label="t('customerCollab.tabs.team')" name="team">
        <el-form ref="teamQueryRef" :model="teamQuery" :rules="teamQueryRules" inline class="mb">
          <el-form-item :label="t('customerCollab.forms.customerId')" prop="customer_id"
            ><el-input
              v-model="teamQuery.customer_id"
              inputmode="numeric"
              :placeholder="t('customerCollab.forms.customerId')"
          /></el-form-item>
          <el-form-item
            ><el-button type="primary" plain @click="onLoadTeam">{{
              t('customerCollab.buttons.queryTeam')
            }}</el-button></el-form-item
          >
          <el-form-item
            ><el-button plain @click="teamVisible = true">{{
              t('customerCollab.buttons.addMember')
            }}</el-button></el-form-item
          >
          <el-form-item :label="t('customerCollab.forms.userId')" prop="user_id"
            ><el-input
              v-model="teamQuery.user_id"
              inputmode="numeric"
              :placeholder="t('customerCollab.forms.userId')"
          /></el-form-item>
          <el-form-item
            ><el-button plain @click="onListUserTeams">{{
              t('customerCollab.buttons.listUserTeams')
            }}</el-button></el-form-item
          >
          <el-form-item
            ><el-button plain @click="onCheckTeamMember">{{
              t('customerCollab.buttons.checkMember')
            }}</el-button></el-form-item
          >
        </el-form>
        <el-table :data="teamMembers" border>
          <el-table-column prop="id" label="ID" width="70" />
          <template v-for="[key, label] in TEAM_COLUMNS" :key="key">
            <el-table-column :prop="key" :label="label" min-width="150" show-overflow-tooltip />
          </template>
          <el-table-column
            :label="t('common.operation')"
            width="120"
            :fixed="isPhone ? false : 'right'"
          >
            <template #default="{ row }">
              <el-button size="small" type="danger" plain @click="onRemoveMember(row)">{{
                t('customerCollab.buttons.remove')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>
    </el-tabs>

    <el-dialog v-model="signVisible" :title="t('customerCollab.buttons.signContract')" width="480">
      <el-form
        ref="signFormRef"
        :model="signForm"
        :rules="signRules"
        label-width="110px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('customerCollab.forms.contractType')" required>
          <el-select v-model="signForm.contract_type" class="w-full">
            <el-option
              :label="t('customerCollab.contractTypes.purchaseContract')"
              value="purchase_contract"
            />
            <el-option
              :label="t('customerCollab.contractTypes.salesContract')"
              value="sales_contract"
            />
            <el-option
              :label="t('customerCollab.contractTypes.outsourcingContract')"
              value="outsourcing_contract"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('customerCollab.forms.contractId')" prop="contract_id" required
          ><el-input v-model="signForm.contract_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item :label="t('customerCollab.forms.signerId')" prop="signer_id" required
          ><el-input v-model="signForm.signer_id" inputmode="numeric" class="w-full"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="signVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" @click="onSign">{{ t('customerCollab.buttons.sign') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="shareVisible"
      :title="t('customerCollab.buttons.shareCustomer')"
      width="480"
    >
      <el-form
        ref="shareFormRef"
        :model="shareForm"
        :rules="shareRules"
        label-width="110px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('customerCollab.forms.customerId')" prop="customer_id" required
          ><el-input v-model="shareForm.customer_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item
          :label="t('crmCustomerShare.sharedToUserId')"
          prop="shared_to_user_id"
          required
          ><el-input v-model="shareForm.shared_to_user_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item :label="t('customerCollab.forms.permission')" required>
          <!-- 后端词表唯一真相：customer_share.rs SHARE_PERMISSION_VIEW/EDIT/FULL = view/edit/full，
               服务层 validate_share_permission_type 强校验（旧值 read/write 必 422） -->
          <el-select v-model="shareForm.permission" class="w-full">
            <el-option :label="t('crmCustomerShare.permissionView')" value="view" />
            <el-option :label="t('crmCustomerShare.permissionEdit')" value="edit" />
            <el-option :label="t('crmCustomerShare.permissionFull')" value="full" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="shareVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" @click="onShare">{{ t('common.save') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="teamVisible" :title="t('customerCollab.buttons.addMember')" width="460">
      <el-form
        ref="teamFormRef"
        :model="teamForm"
        :rules="teamFormRules"
        label-width="110px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('customerCollab.forms.customerId')" prop="customer_id" required
          ><el-input v-model="teamForm.customer_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item :label="t('customerCollab.forms.userId')" prop="user_id" required
          ><el-input v-model="teamForm.user_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item :label="t('customerCollab.forms.role')"
          ><el-input
            v-model="teamForm.role"
            :placeholder="t('customerCollab.forms.rolePlaceholder')"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="teamVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" @click="onAddMember">{{ t('common.save') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="checkVisible"
      :title="t('customerCollab.messages.checkPermissionTitle')"
      width="460"
    >
      <el-form
        ref="checkFormRef"
        :model="checkForm"
        :rules="checkFormRules"
        label-width="110px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('customerCollab.forms.customerId')" prop="customer_id" required
          ><el-input v-model="checkForm.customer_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item :label="t('customerCollab.forms.userId')" prop="user_id" required
          ><el-input v-model="checkForm.user_id" inputmode="numeric" class="w-full"
        /></el-form-item>
        <el-form-item :label="t('customerCollab.messages.checkPermissionResultTitle')">
          <pre class="check-result">{{ checkResult }}</pre>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="checkVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="checkLoading" @click="onRunCheckSharePermission">
          {{ t('customerCollab.messages.checkPermissionRun') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { msg } from '@/utils/message';
import { computed, onMounted, reactive, ref } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import { numberInputRules } from '@/utils/number-input';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/utils/permissions';
import {
  addTeamMember,
  createCustomerShare,
  expireOverdueShares,
  getSharesByCustomer,
  getSharesByUser,
  checkSharePermission,
  isTeamMember,
  listUserTeams,
  listCustomerShares,
  listSignedContracts,
  listTeamMembers,
  removeTeamMember,
  revokeShare,
  revokeSignature,
  signContract,
  verifySignature,
} from '@/api/customer-share';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const userStore = useUserStore();
const isPhone = computed(() => width.value < 768);

const activeTab = ref('signature');
const unwrapList = <T,>(p: unknown): T[] => (p as { data: T[] }).data;

// 签署
const signatures = ref<Array<Record<string, unknown>>>([]);
// 列清单固定（合同签署返回 sales_contract 实体；客户共享为 customer_share::Model）：
// 列名固定而不按数据行推导：空数据时动态推导列集为空，表格只剩 ID 与操作列。
const SIGNATURE_COLUMNS = computed<ReadonlyArray<[string, string]>>(() => [
  ['contract_no', t('customerCollab.sigColumns.contractNo')],
  ['contract_name', t('customerCollab.sigColumns.contractName')],
  ['customer_name', t('customerCollab.sigColumns.customerName')],
  ['total_amount', t('customerCollab.sigColumns.totalAmount')],
  ['signed_date', t('customerCollab.sigColumns.signedDate')],
  ['effective_date', t('customerCollab.sigColumns.effectiveDate')],
  ['expiry_date', t('customerCollab.sigColumns.expiryDate')],
  ['status', t('customerCollab.sigColumns.status')],
]);
const SHARE_COLUMNS = computed<ReadonlyArray<[string, string]>>(() => [
  ['customer_id', t('customerCollab.shareColumns.customerId')],
  ['shared_by_user_name', t('customerCollab.shareColumns.sharedByUserName')],
  ['shared_to_user_name', t('customerCollab.shareColumns.sharedToUserName')],
  ['permission', t('customerCollab.shareColumns.permission')],
  ['status', t('customerCollab.shareColumns.status')],
  ['shared_at', t('customerCollab.shareColumns.sharedAt')],
]);
const loadingSig = ref(false);
const signVisible = ref(false);
// 手写录入文本模型（ID 为正整数，范围靠 numberInputRules 单源校验器，不靠步进按钮）；
// 提交前显式 Number() 归一为契约数值
const signForm = reactive({
  contract_type: 'sales_contract',
  contract_id: '',
  signer_id: '',
});
const signFormRef = ref<FormInstance>();
const signRules = computed<FormRules>(() => ({
  contract_id: numberInputRules({
    label: t('customerCollab.forms.contractId'),
    required: true,
    min: 1,
    integer: true,
  }),
  signer_id: numberInputRules({
    label: t('customerCollab.forms.signerId'),
    required: true,
    min: 1,
    integer: true,
  }),
}));

async function loadSignatures() {
  // 合同签署属辅助页签（/contract-signatures → contract-signatures:read），无读权不发请求
  if (!hasRoutePermission('contract-signatures:read', userStore.userInfo?.permissions || []))
    return;
  loadingSig.value = true;
  try {
    signatures.value = unwrapList(await listSignedContracts());
  } catch (e: unknown) {
    logAuxLoadFailure(t('customerCollab.messages.signatureLoadFailed'), e);
  } finally {
    loadingSig.value = false;
  }
}

async function onSign() {
  if (signForm.contract_id.trim() === '' || signForm.signer_id.trim() === '') {
    msg.warning('legacyNotice98');
    return;
  }
  let valid = false;
  await signFormRef.value?.validate(ok => {
    valid = ok;
  });
  if (!valid) return;
  await signContract({
    contract_type: signForm.contract_type,
    contract_id: Number(signForm.contract_id),
    signer_id: Number(signForm.signer_id),
  });
  msg.success('legacyNotice85');
  signVisible.value = false;
  await loadSignatures();
}

async function onVerify(row: Record<string, unknown>) {
  const res = await verifySignature(row.id as number);
  ElMessageBox.alert(
    JSON.stringify(res, null, 2),
    t('customerCollab.messages.verifyResultTitle', { id: row.id })
  );
}

async function onRevoke(row: Record<string, unknown>) {
  await ElMessageBox.confirm(
    t('customerCollab.messages.revokeSignatureConfirm'),
    t('common.confirm')
  );
  await revokeSignature(row.id as number);
  msg.success('legacyNotice59');
  await loadSignatures();
}

// 共享
const shares = ref<Array<Record<string, unknown>>>([]);
const loadingShare = ref(false);
const shareVisible = ref(false);
// 共享权限词表唯一真相 = 后端 validate_share_permission_type
// （services/crm/customer_team_share_service.rs，仅 view/edit/full；
//  旧值 read/write 必 422）。源保持 string 以便 el-select v-model 回写，
//  提交前用 isSharePermission 显式校验收窄为字面量联合，禁止裸断言。
const SHARE_PERMISSIONS = ['view', 'edit', 'full'] as const;
type SharePermission = (typeof SHARE_PERMISSIONS)[number];
const isSharePermission = (v: string): v is SharePermission =>
  (SHARE_PERMISSIONS as readonly string[]).includes(v);

// 手写录入文本模型（ID 为正整数，范围靠 numberInputRules 单源校验器）；提交前 Number() 归一
const shareForm = reactive({
  customer_id: '',
  // 后端 ShareCustomerRequest.shared_to_user_id（i32 非 Option，必填；
  //  customer_team_share_service.rs）；前端旧键名 target_user_id 不在契约内。
  shared_to_user_id: '',
  // 默认值须落在后端词表内（旧值 read 会被 422 拒绝）；后端缺省口径同为 view。
  permission: 'view',
});
const shareFormRef = ref<FormInstance>();
const shareRules = computed<FormRules>(() => ({
  customer_id: numberInputRules({
    label: t('customerCollab.forms.customerId'),
    required: true,
    min: 1,
    integer: true,
  }),
  shared_to_user_id: numberInputRules({
    label: t('crmCustomerShare.sharedToUserId'),
    required: true,
    min: 1,
    integer: true,
  }),
}));

async function loadShares() {
  // 客户共享属辅助页签（/customer-shares → customer-shares:read），无读权不发请求
  if (!hasRoutePermission('customer-shares:read', userStore.userInfo?.permissions || [])) return;
  loadingShare.value = true;
  try {
    shares.value = unwrapList(await listCustomerShares());
  } catch (e: unknown) {
    logAuxLoadFailure(t('customerCollab.messages.shareLoadFailed'), e);
  } finally {
    loadingShare.value = false;
  }
}

async function onShare() {
  if (shareForm.customer_id.trim() === '' || shareForm.shared_to_user_id.trim() === '') {
    ElMessage.warning(t('crmCustomerShare.fillCustomerAndUser'));
    return;
  }
  let valid = false;
  await shareFormRef.value?.validate(ok => {
    valid = ok;
  });
  if (!valid) return;
  // 权限经显式类型守卫收窄为 SharePermission 后再赋值，匹配 CreateCustomerShareInput，
  // 不做 as any/裸断言（后端 read/write 会 422）。
  const permission = shareForm.permission;
  if (!isSharePermission(permission)) {
    ElMessage.warning(t('crmCustomerShare.invalidPermission'));
    return;
  }
  try {
    await createCustomerShare({
      customer_id: Number(shareForm.customer_id),
      shared_to_user_id: Number(shareForm.shared_to_user_id),
      permission,
    });
    ElMessage.success(t('crmCustomerShare.shared'));
    shareVisible.value = false;
    await loadShares();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('common.failed'));
    }
  }
}

async function onRevokeShare(row: Record<string, unknown>) {
  await ElMessageBox.confirm(t('customerCollab.messages.revokeShareConfirm'), t('common.confirm'));
  await revokeShare(row.id as number);
  msg.success('legacyNotice59');
  await loadShares();
}

async function onExpireOverdue() {
  const res = await expireOverdueShares();
  ElMessage.success(
    t('customerCollab.messages.cleanupDone', { summary: JSON.stringify(res).slice(0, 60) })
  );
  await loadShares();
}

// 团队
const teamMembers = ref<Array<Record<string, unknown>>>([]);
// 列清单固定（与 backend/models/src/customer_team_member.rs 的 Model 字段对齐）：
// 列名固定而不按数据行推导：空数据时动态推导列集为空，表格只剩 ID 与操作列。
const TEAM_COLUMNS = computed<ReadonlyArray<[string, string]>>(() => [
  ['customer_id', t('customerCollab.teamColumns.customerId')],
  ['user_id', t('customerCollab.teamColumns.userId')],
  ['user_name', t('customerCollab.teamColumns.userName')],
  ['team_role', t('customerCollab.teamColumns.teamRole')],
  ['is_active', t('customerCollab.teamColumns.isActive')],
  ['joined_at', t('customerCollab.teamColumns.joinedAt')],
  ['left_at', t('customerCollab.teamColumns.leftAt')],
  ['notes', t('customerCollab.teamColumns.notes')],
]);
// 工具栏查询条件手写录入文本模型（正整数由 numberInputRules 单源校验，消费点 Number() 归一）
const teamQuery = reactive({ customer_id: '', user_id: '' });
const teamQueryRef = ref<FormInstance>();
const teamQueryRules = computed<FormRules>(() => ({
  customer_id: numberInputRules({
    label: t('customerCollab.forms.customerId'),
    min: 1,
    integer: true,
  }),
  user_id: numberInputRules({ label: t('customerCollab.forms.userId'), min: 1, integer: true }),
}));
const teamVisible = ref(false);
const teamForm = reactive({
  customer_id: '',
  user_id: '',
  role: 'member',
});
const teamFormRef = ref<FormInstance>();
const teamFormRules = computed<FormRules>(() => ({
  customer_id: numberInputRules({
    label: t('customerCollab.forms.customerId'),
    required: true,
    min: 1,
    integer: true,
  }),
  user_id: numberInputRules({
    label: t('customerCollab.forms.userId'),
    required: true,
    min: 1,
    integer: true,
  }),
}));

const checkVisible = ref(false);
const checkLoading = ref(false);
const checkResult = ref('');
const checkForm = reactive({
  customer_id: '',
  user_id: '',
});
const checkFormRef = ref<FormInstance>();
const checkFormRules = computed<FormRules>(() => ({
  customer_id: numberInputRules({
    label: t('customerCollab.forms.customerId'),
    required: true,
    min: 1,
    integer: true,
  }),
  user_id: numberInputRules({
    label: t('customerCollab.forms.userId'),
    required: true,
    min: 1,
    integer: true,
  }),
}));

/** 权限检查参数改为表单字段输入，结果按键值逐行展示 */
async function onCheckSharePermission() {
  checkForm.customer_id = '';
  checkForm.user_id = '';
  checkResult.value = '';
  checkVisible.value = true;
}

async function onRunCheckSharePermission() {
  let valid = false;
  await checkFormRef.value?.validate(ok => {
    valid = ok;
  });
  if (!valid) return;
  checkLoading.value = true;
  try {
    const res = await checkSharePermission({
      customer_id: Number(checkForm.customer_id),
      user_id: Number(checkForm.user_id),
    });
    const data = (res.data ?? res) as Record<string, unknown>;
    checkResult.value = Object.keys(data).length
      ? Object.entries(data)
          .map(([key, value]) => `${key}: ${value}`)
          .join('\n')
      : t('customerCollab.messages.checkPermissionResultEmpty');
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      if (!isDialogDismissal(e))
        ElMessage.error((e as Error).message || t('customerCollab.messages.checkFailed'));
    }
  } finally {
    checkLoading.value = false;
  }
}

async function onLoadTeam() {
  if (teamQuery.customer_id.trim() === '') {
    msg.warning('legacyNotice100');
    return;
  }
  const valid = await validateTeamQuery();
  if (!valid) return;
  teamMembers.value = unwrapList(await listTeamMembers(Number(teamQuery.customer_id)));
}

/** 工具栏查询表单级校验（数字范围与整数性由单源校验器判定），失败即拦截动作 */
async function validateTeamQuery(): Promise<boolean> {
  let ok = false;
  await teamQueryRef.value?.validate(valid => {
    ok = valid;
  });
  return ok;
}

async function onAddMember() {
  if (teamForm.customer_id.trim() === '' || teamForm.user_id.trim() === '') {
    msg.warning('legacyNotice102');
    return;
  }
  let valid = false;
  await teamFormRef.value?.validate(ok => {
    valid = ok;
  });
  if (!valid) return;
  await addTeamMember({
    customer_id: Number(teamForm.customer_id),
    user_id: Number(teamForm.user_id),
    role: teamForm.role,
  });
  msg.success('legacyNotice67');
  teamVisible.value = false;
  teamQuery.customer_id = teamForm.customer_id;
  await onLoadTeam();
}

async function onRemoveMember(row: Record<string, unknown>) {
  await ElMessageBox.confirm(t('customerCollab.messages.removeMemberConfirm'), t('common.confirm'));
  await removeTeamMember(row.id as number);
  msg.success('legacyNotice63');
  await onLoadTeam();
}

// ===== 共享/团队查询与校验工具（getSharesByCustomer/getSharesByUser/checkSharePermission/isTeamMember/listUserTeams） =====
async function onSharesByCustomer() {
  try {
    const { value } = await ElMessageBox.prompt(
      t('customerCollab.messages.promptCustomerId'),
      t('customerCollab.messages.queryByCustomerTitle'),
      {
        inputPattern: /^\d+$/,
        inputErrorMessage: t('customerCollab.messages.numericIdRequired'),
      }
    );
    const res = await getSharesByCustomer(Number(value));
    shares.value = unwrapList(res);
    ElMessage.success(t('customerCollab.messages.customerSharesLoaded', { id: value }));
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      if (!isDialogDismissal(e))
        ElMessage.error((e as Error).message || t('customerCollab.messages.queryFailed'));
    }
  }
}

async function onSharesByUser() {
  try {
    const { value } = await ElMessageBox.prompt(
      t('customerCollab.messages.promptUserId'),
      t('customerCollab.messages.queryByUserTitle'),
      {
        inputPattern: /^\d+$/,
        inputErrorMessage: t('customerCollab.messages.numericIdRequired'),
      }
    );
    const res = await getSharesByUser(Number(value));
    shares.value = unwrapList(res);
    ElMessage.success(t('customerCollab.messages.userSharesLoaded', { id: value }));
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      if (!isDialogDismissal(e))
        ElMessage.error((e as Error).message || t('customerCollab.messages.queryFailed'));
    }
  }
}

async function onListUserTeams() {
  if (teamQuery.user_id.trim() === '') {
    msg.warning('legacyNotice109');
    return;
  }
  const valid = await validateTeamQuery();
  if (!valid) return;
  try {
    const res = await listUserTeams(Number(teamQuery.user_id));
    teamMembers.value = unwrapList(res);
    ElMessage.success(t('customerCollab.messages.userTeamsLoaded', { id: teamQuery.user_id }));
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('customerCollab.messages.queryFailed'));
    }
  }
}

async function onCheckTeamMember() {
  if (teamQuery.customer_id.trim() === '' || teamQuery.user_id.trim() === '') {
    msg.warning('legacyNotice101');
    return;
  }
  const valid = await validateTeamQuery();
  if (!valid) return;
  try {
    const res = await isTeamMember({
      customer_id: Number(teamQuery.customer_id),
      user_id: Number(teamQuery.user_id),
    });
    const d = res.data as { is_member?: boolean } | undefined;
    ElMessageBox.alert(
      d?.is_member
        ? t('customerCollab.messages.memberCheckYes')
        : t('customerCollab.messages.memberCheckNo'),
      t('customerCollab.messages.memberCheckTitle')
    );
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('customerCollab.messages.verifyFailed'));
    }
  }
}

onMounted(() => {
  loadSignatures();
  loadShares();
});
</script>

<style scoped>
.mb {
  margin-bottom: 12px;
}
.toolbar {
  display: flex;
  gap: 8px;
}
.w-full {
  width: 100%;
}
.check-result {
  margin: 0;
  font-size: 12px;
  white-space: pre-wrap;
  word-break: break-all;
  color: var(--el-text-color-regular);
}
</style>
