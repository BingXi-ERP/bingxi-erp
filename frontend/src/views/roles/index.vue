<!--
  角色管理页（路由 /roles，门控 users:read）
  调用方：MainLayout 侧栏 组织与身份 分组下的 角色管理 菜单项
  职责：角色增改删，并按角色勾选提交权限集
-->
<template>
  <div class="role-tab">
    <div class="page-header">
      <h2 class="page-title">{{ t('system.role.title') }}</h2>
      <el-button type="primary" @click="openRoleDialog()">
        <el-icon><Plus /></el-icon> {{ t('system.role.button.create') }}
      </el-button>
    </div>
    <el-card shadow="hover">
      <el-table
        v-loading="roleLoading"
        :data="roles"
        stripe
        :aria-label="t('system.role.aria.list')"
      >
        <el-table-column prop="name" :label="t('system.role.column.name')" min-width="150" />
        <el-table-column prop="code" :label="t('system.role.column.code')" width="150" />
        <el-table-column
          prop="description"
          :label="t('system.role.column.description')"
          width="280"
          show-overflow-tooltip
        />
        <!-- 角色无启用/停用语义（后端 roles 表无 status 列），展示系统内置标识 -->
        <el-table-column
          prop="is_system"
          :label="t('system.role.column.status')"
          width="110"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="row.is_system ? 'success' : 'info'" size="small">
              {{ row.is_system ? t('system.role.status.system') : t('system.role.status.custom') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('system.role.column.createdAt')" width="160">
          <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
        </el-table-column>
        <el-table-column
          :label="t('system.role.column.action')"
          width="200"
          :fixed="isPhone ? undefined : 'right'"
        >
          <template #default="{ row }">
            <!-- 编辑与删除按钮由 users 域的 update 与 delete 权限键控可见性 -->
            <el-button
              v-permission="PERMISSIONS.ROLE_UPDATE"
              size="small"
              link
              @click="openRoleDialog(row as Role)"
              >{{ t('system.role.button.edit') }}</el-button
            >
            <el-button size="small" link @click="openPermissionDialog(row as Role)">{{
              t('system.role.button.permission')
            }}</el-button>
            <el-button
              v-permission="PERMISSIONS.ROLE_DELETE"
              size="small"
              link
              type="danger"
              @click="deleteRole(row as Role)"
              >{{ t('system.role.button.delete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <!-- 角色编辑对话框 -->
    <el-dialog
      v-model="roleDialogVisible"
      :title="roleForm.id ? t('system.role.dialog.editTitle') : t('system.role.dialog.createTitle')"
      :width="isPhone ? '95%' : '600px'"
      :aria-label="t('system.role.dialog.aria')"
    >
      <el-form
        ref="roleFormRef"
        :model="roleForm"
        :rules="roleRules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="t('system.role.form.aria')"
      >
        <el-form-item :label="t('system.role.form.label.name')" prop="name">
          <el-input v-model="roleForm.name" :disabled="!!roleForm.id" />
        </el-form-item>
        <el-form-item :label="t('system.role.form.label.code')" prop="code">
          <el-input
            v-model="roleForm.code"
            :disabled="!!roleForm.id"
            :placeholder="t('system.role.form.placeholder.code')"
          />
        </el-form-item>
        <el-form-item :label="t('system.role.form.label.description')" prop="description">
          <el-input v-model="roleForm.description" type="textarea" :rows="3" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="roleDialogVisible = false">{{
          t('system.role.form.button.cancel')
        }}</el-button>
        <el-button type="primary" :loading="roleSubmitLoading" @click="submitRole">{{
          t('system.role.form.button.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 权限配置对话框 -->
    <el-dialog
      v-model="permissionDialogVisible"
      :title="t('system.role.permissionDialog.title', { name: currentRoleName })"
      :width="isPhone ? '95%' : '900px'"
      top="5vh"
      :aria-label="t('system.role.permissionDialog.aria')"
    >
      <el-card v-loading="permissionLoading">
        <!-- 超管授予由后端系统维护，界面按后端同一规则只读展示，不留点了必被拒的入口 -->
        <el-alert
          v-if="isTargetRoleSuperAdmin"
          :title="t('system.role.permissionDialog.adminReadonlyHint')"
          type="info"
          :closable="false"
          class="permission-dialog-alert"
        />
        <el-input
          v-model="permissionFilterText"
          :placeholder="t('system.role.permissionDialog.filterPlaceholder')"
          clearable
          class="permission-dialog-filter"
        />
        <div class="permission-dialog-summary">
          <span>{{
            t('system.role.permissionDialog.totalCount', { total: permissionTotalCount })
          }}</span>
          <span>{{
            t('system.role.permissionDialog.selectedCount', { selected: checkedLeafCount })
          }}</span>
          <span class="permission-dialog-scope">
            {{ t('system.role.permissionDialog.dataScopeLabel') }}
            {{ dataScopeSummary }}
          </span>
        </div>
        <div class="permission-dialog-tree">
          <el-tree
            ref="permissionTreeRef"
            :data="permissionTree"
            :props="{ label: 'label', children: 'children' }"
            show-checkbox
            node-key="key"
            :default-checked-keys="checkedKeys"
            :filter-node-method="filterPermissionNode"
            @check="handlePermissionCheck"
          />
        </div>
      </el-card>
      <template #footer>
        <el-button @click="permissionDialogVisible = false">{{
          t('system.role.permissionDialog.button.cancel')
        }}</el-button>
        <!-- 整批替换端点仅管理员可用，且目标为超管角色时后端必拒（权限由系统维护）：
             两种情形都不渲染保存按钮，避免留下必然被拒的入口 -->
        <el-button
          v-if="canManageGrants && !isTargetRoleSuperAdmin"
          type="primary"
          :loading="permissionSubmitLoading"
          @click="submitPermissions"
          >{{ t('system.role.permissionDialog.button.save') }}</el-button
        >
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { PERMISSIONS } from '@/constants/permissions';
import {
  getRoleDataPermissionList,
  getScopeTypeList,
  type DataPermissionRole,
  type ScopeType,
} from '@/api/data-permission';
import { formatDateTime } from '@/utils';
import { ref, reactive, computed, watch, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus } from '@element-plus/icons-vue';
import type { FormInstance, FormRules } from 'element-plus';
import { logger } from '@/utils/logger';
import { useUserStore } from '@/store/user';
import { permissionResourceLabelKey } from '@/constants/permission-resource';
import { permissionActionLabelKey } from '@/constants/permission-action';
import {
  PERMISSION_GROUP_ORDER,
  resolvePermissionCategory,
  type PermissionGroupKey,
} from '@/constants/permission-groups';
import {
  getRoleList,
  createRole,
  updateRole,
  deleteRole as deleteRoleApi,
  getRolePermissions,
  getPermissionList,
  replaceRolePermissions,
  type Role,
  type Permission,
  type RolePermissionBatchEntry,
} from '@/api/role';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const roles = ref<Role[]>([]);
const roleLoading = ref(false);

const fetchRoles = async () => {
  roleLoading.value = true;
  try {
    const res = await getRoleList();
    // 后端 list_roles 真实结构为 data.roles[]（RoleListResponse { roles, total }）
    roles.value = res.data.roles;
  } catch (e: unknown) {
    // catch 参数按 unknown 处理并经类型守卫取消息，避免 any 掩盖异常形状
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('system.role.message.fetchFailed')
      );
    }
  } finally {
    roleLoading.value = false;
  }
};

defineExpose({ refresh: fetchRoles });

const roleDialogVisible = ref(false);
const roleFormRef = ref<FormInstance>();
const roleSubmitLoading = ref(false);
const roleForm = reactive({
  id: 0,
  name: '',
  code: '',
  description: '',
});

const ROLE_CODE_PATTERN = /^[A-Za-z]{3}[0-9]{6}$/;

const roleRules: FormRules = {
  name: [{ required: true, message: t('system.role.message.requiredName'), trigger: 'blur' }],
  code: [
    { required: true, message: t('system.role.message.requiredCode'), trigger: 'blur' },
    {
      pattern: ROLE_CODE_PATTERN,
      message: t('system.role.message.codeFormat'),
      trigger: 'blur',
    },
  ],
};

const openRoleDialog = (row?: Role) => {
  roleFormRef.value?.resetFields();
  if (row) {
    Object.assign(roleForm, {
      id: row.id,
      name: row.name,
      code: row.code,
      description: row.description || '',
    });
  } else {
    Object.assign(roleForm, {
      id: 0,
      name: '',
      code: '',
      description: '',
    });
  }
  roleDialogVisible.value = true;
};

const submitRole = async () => {
  const valid = await roleFormRef.value?.validate().catch(() => false);
  if (!valid) return;
  roleSubmitLoading.value = true;
  try {
    if (roleForm.id) {
      await updateRole(roleForm.id, {
        name: roleForm.name,
        description: roleForm.description,
      });
      ElMessage.success(t('system.role.message.updateSuccess'));
    } else {
      await createRole({
        name: roleForm.name,
        code: roleForm.code,
        description: roleForm.description,
      });
      ElMessage.success(t('system.role.message.createSuccess'));
    }
    roleDialogVisible.value = false;
    fetchRoles();
  } catch (e: unknown) {
    // catch 参数按 unknown 处理并经类型守卫取消息，避免 any 掩盖异常形状
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('system.role.message.operationFailed')
      );
    }
  } finally {
    roleSubmitLoading.value = false;
  }
};

const deleteRole = async (row: Role) => {
  try {
    await ElMessageBox.confirm(
      t('system.role.message.deleteConfirm', { name: row.name }),
      t('system.role.message.deleteTitle'),
      { type: 'warning' }
    );
    await deleteRoleApi(row.id);
    ElMessage.success(t('system.role.message.deleteSuccess'));
    fetchRoles();
  } catch (e: unknown) {
    // catch 参数按 unknown 处理并经类型守卫取消息，避免 any 掩盖异常形状
    if (!isDialogDismissal(e))
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          (e instanceof Error ? e.message : String(e)) || t('system.role.message.deleteFailed')
        );
      }
  }
};

// 权限配置。
// 后端契约（routes/iam.rs 的 roles 挂载 + handlers/role_handler.rs）：
// - GET  /permissions            → 权限目录（资源注册表 × 可授予动作派生的裸数组）
// - GET  /roles/{id}/permissions → 角色级授予行（resource_id IS NULL）裸数组
//                                  [{id(关联行主键),resource_type,resource_id,action,allowed}]
// - PUT  /roles/{id}/permissions → 整批替换角色级授予：请求体是期望的完整终集合
//                                  [{resource_type,action,allowed}] 裸数组（非对象包装），
//                                  服务端单事务做新增/更新/删除三态复算并在最终集合上复算
//                                  职责分离校验，出参为替换后的角色级授予全集
// - POST /roles/{id}/permissions、DELETE /roles/permissions/{id} 只服务记录级授权行，
//                                  不在角色级配置面内
// 树节点以 `${resource_type}::${action}` 为主键，保存时由「勾选集合 + 既有授予」算出目标
// 终集合，一次 PUT 提交，随后 GET 读回终集合并据实提示。
const permissionDialogVisible = ref(false);
const currentRoleId = ref(0);
const currentRoleName = ref('');
// 目标角色 code：超管（code=admin）授予由系统维护，界面按该口径只读；
// 其余内置角色（is_system=true）已开放配置——init 矩阵"已有跳过、缺失补齐"，界面写入
// 不会被升级覆盖，故与自定义角色一样可整批改授予。
const currentRoleCode = ref('');
const isTargetRoleSuperAdmin = computed(() => currentRoleCode.value === 'admin');
const permissionTree = ref<PermissionTreeNode[]>([]);
// el-tree 实例只用到 filter 方法；按结构类型声明，避免绑定 element-plus 的深路径类型漂移
const permissionTreeRef = ref<{
  filter: (value: string) => void;
  setCheckedKeys?: (keys: string[], leafOnly?: boolean) => void;
}>();
const permissionFilterText = ref('');
const roleDataPermissions = ref<DataPermissionRole[]>([]);
const scopeTypes = ref<ScopeType[]>([]);
// 权限总数按三级树最末层叶节点（资源×动作）计数，与后端 /permissions 目录条目数一致
const permissionTotalCount = computed(() =>
  permissionTree.value.reduce(
    (sum, category) =>
      sum + category.children.reduce((sub, group) => sub + group.children.length, 0),
    0
  )
);
const checkedLeafCount = computed(() => checkedKeys.value.length);
const dataScopeSummary = computed(() => {
  if (roleDataPermissions.value.length === 0) {
    return t('system.role.permissionDialog.dataScopeNone');
  }
  const scopeLabel = (code: string): string =>
    scopeTypes.value.find(s => s.value === code)?.label ?? code;
  return roleDataPermissions.value
    .map(row => `${resourceTypeLabel(row.resource_type)}(${scopeLabel(row.scope_type)})`)
    .join(', ');
});
// 勾选的树节点 key（`${rt}::${action}`），与既有授予一起算出整批替换的目标终集合
const checkedKeys = ref<string[]>([]);
// 角色当前的角色级授予（key → allowed）；GET 返回的每一行都在替换作用面内
const existingGrants = ref<Map<string, boolean>>(new Map());
const permissionLoading = ref(false);
const permissionSubmitLoading = ref(false);
// 角色级授予是否已读取成功：没读到现状就禁止提交，否则目标终集合会凭残缺状态算出，
// 整批替换会把未加载到的授予当"期望集外的行"删掉。
const grantsLoaded = ref(false);

const userStore = useUserStore();
// 整批替换端点在后端首行 require_admin_role，非管理员调用必返 403，因此按管理员身份决定
// 保存按钮是否渲染。判定口径与同域数据权限页一致：读后端为管理员角色注入的 `*:*` 超级
// 通配权限，不自造权限键。查看授予（GET 端点）不受该门限制，入口对本页可见的角色保持可用。
const canManageGrants = computed(() =>
  (userStore.userInfo?.permissions || []).some(perm => perm === '*:*')
);

const permKey = (rt: string, action: string): string => `${rt}::${action}`;

/**
 * 解析树节点主键为资源与动作。
 * 入参：`${resource_type}::${action}` 形态的键。
 * 出参：{resourceType, action}；缺分隔符或任一侧为空时返回 null，由调用方跳过该键。
 */
const splitPermKey = (key: string): { resourceType: string; action: string } | null => {
  const sep = key.indexOf('::');
  if (sep <= 0 || sep + 2 >= key.length) return null;
  return { resourceType: key.slice(0, sep), action: key.slice(sep + 2) };
};

const openPermissionDialog = (row: Role) => {
  currentRoleId.value = row.id;
  currentRoleName.value = row.name;
  currentRoleCode.value = row.code;
  // 每次打开都从空态开始：上一个角色的勾选/授予若残留，整批替换会把别的角色的授予
  // 当作本角色的现状提交（读回失败时终集合还会退化成空集，等于清空本角色权限）。
  permissionTree.value = [];
  checkedKeys.value = [];
  existingGrants.value = new Map();
  grantsLoaded.value = false;
  permissionFilterText.value = '';
  roleDataPermissions.value = [];
  fetchRolePermissions(row.id);
  permissionDialogVisible.value = true;
};

/**
 * 树过滤：按节点展示文案（分组/资源/动作的 i18n 标签）子串匹配，忽略大小写；
 * 命中任意后代节点时其祖先链随之露出，避免三级分组下搜"用户"只剩光杆分组。
 */
const filterPermissionNode = (value: string, data: PermissionTreeNode): boolean => {
  if (!value) return true;
  const needle = value.toLowerCase();
  const matches = (node: PermissionTreeNode): boolean =>
    node.label.toLowerCase().includes(needle) || node.children.some(matches);
  return matches(data);
};

watch(permissionFilterText, value => {
  permissionTreeRef.value?.filter(value);
});

const fetchRolePermissions = async (roleId: number) => {
  permissionLoading.value = true;
  try {
    const [treeRes, roleRes, scopeRes, dataPermRes] = await Promise.all([
      getPermissionList(),
      getRolePermissions(roleId),
      getScopeTypeList(),
      getRoleDataPermissionList(roleId),
    ]);
    permissionTree.value = buildPermissionTree(treeRes.data || []);
    scopeTypes.value = scopeRes.data || [];
    roleDataPermissions.value = Array.isArray(dataPermRes.data) ? dataPermRes.data : [];
    const grantRows = roleRes.data;
    if (!Array.isArray(grantRows)) {
      // 后端出参是裸数组，取不到数组即契约异常，显式失败而不是当空集合继续渲染
      throw new Error(t('system.role.message.permissionReadBackInvalid'));
    }
    const map = new Map<string, boolean>();
    const keys: string[] = [];
    let hasWildcard = false;
    grantRows.forEach(p => {
      if (p.resource_type === '*' && p.action === '*' && p.allowed) hasWildcard = true;
      const k = permKey(p.resource_type, p.action);
      map.set(k, p.allowed);
      if (p.allowed) keys.push(k);
    });
    existingGrants.value = map;
    // 超管持 *:* 通配：树按全权限展示（全部勾选），与管理员拥有全部权限的口径一致
    checkedKeys.value = hasWildcard
      ? permissionTree.value.flatMap(category =>
          category.children.flatMap(group => group.children.map(leaf => leaf.key))
        )
      : keys;
    grantsLoaded.value = true;
  } catch (e) {
    logger.error(`${t('system.role.message.fetchPermissionFailed')}:`, e);
  } finally {
    permissionLoading.value = false;
  }
};

interface PermissionTreeNode {
  key: string;
  label: string;
  children: PermissionTreeNode[];
}

// 权限目录按「菜单/页签/数据范围/其他」三级分组为树（后端 /permissions 无 parent_id 层级，
// 分类元数据由后端 category 字段与前端 constants/permission-groups.ts 同源提供）。
// 节点文案与权限管理页（views/permissions/index.vue）同源：资源 token 走
// constants/permission-resource 的词条映射（注册表词表优先、数据权限词表兜底）、
// 动作 token 走 constants/permission-action 的映射，词表外原样显示后端 token 并留 warn——
// 界面不再露出 `users::read` 这类原始键串。data-key 保持 `${rt}::${action}`/
// `group::${rt}`/`category::${cat}` 形态：资源分组与叶子键契约不变（e2e 与勾选集合计算按该键
// 契约定位），分类节点用 category:: 前缀，展示文案与主键解耦。
const warnedTreeTokens = new Set<string>();

/** 资源 token 展示文案：有词条走 i18n，无词条原样显示并同 token 只 warn 一次 */
const resourceTypeLabel = (value: string): string => {
  const labelKey = permissionResourceLabelKey(value);
  if (!labelKey && !warnedTreeTokens.has(`resource:${value}`)) {
    warnedTreeTokens.add(`resource:${value}`);
    logger.warn(`${t('system.role.message.unknownResourceType')}${value}`);
  }
  return labelKey ? t(labelKey) : value;
};

/** 动作 token 展示文案：取值域同源于 constants/permission-action */
const actionLabel = (value: string): string => {
  const labelKey = permissionActionLabelKey(value);
  if (!labelKey && !warnedTreeTokens.has(`action:${value}`)) {
    warnedTreeTokens.add(`action:${value}`);
    logger.warn(`${t('system.role.message.unknownActionType')}${value}`);
  }
  return labelKey ? t(labelKey) : value;
};

/** 三级分组标签 i18n 键映射 */
const PERMISSION_GROUP_LABEL_KEYS: Record<PermissionGroupKey, string> = {
  menu: 'system.role.permissionDialog.group.menu',
  tab: 'system.role.permissionDialog.group.tab',
  'data-scope': 'system.role.permissionDialog.group.dataScope',
  other: 'system.role.permissionDialog.group.other',
};

/** 分组节点展示文案 */
const permissionGroupLabel = (key: PermissionGroupKey): string =>
  t(PERMISSION_GROUP_LABEL_KEYS[key]);

/**
 * 由权限目录构建三级树：分类（菜单/页签/数据范围/其他）→ 资源分组 → 动作叶子。
 * 分类由 resolvePermissionCategory 同源给出（后端 category 元数据优先，前端静态映射兜底）；
 * 未分类资源显式落「其他」分组，目录条目不丢。空分类不渲染，避免光杆分组。
 */
const buildPermissionTree = (perms: Permission[]): PermissionTreeNode[] => {
  const byCategory = new Map<PermissionGroupKey, Map<string, PermissionTreeNode>>();
  perms.forEach(p => {
    if (!p.resource_type || !p.action) return;
    const category = resolvePermissionCategory(p.resource_type, p.category);
    let rtMap = byCategory.get(category);
    if (!rtMap) {
      rtMap = new Map<string, PermissionTreeNode>();
      byCategory.set(category, rtMap);
    }
    let g = rtMap.get(p.resource_type);
    if (!g) {
      g = {
        key: `group::${p.resource_type}`,
        label: resourceTypeLabel(p.resource_type),
        children: [],
      };
      rtMap.set(p.resource_type, g);
    }
    g.children.push({
      key: permKey(p.resource_type, p.action),
      label: actionLabel(p.action),
      children: [],
    });
  });
  return PERMISSION_GROUP_ORDER.filter(category => byCategory.has(category)).map(category => {
    const rtMap = byCategory.get(category) as Map<string, PermissionTreeNode>;
    const groups = Array.from(rtMap.values()).sort((a, b) =>
      resourceTypeLabel(a.key.slice('group::'.length)).localeCompare(
        resourceTypeLabel(b.key.slice('group::'.length))
      )
    );
    return {
      key: `category::${category}`,
      label: permissionGroupLabel(category),
      children: groups,
    };
  });
};

const WRITE_ACTIONS_REQUIRING_READ = new Set(['create', 'update', 'delete']);
const handlePermissionCheck = (_: unknown, { checkedKeys: keys }: { checkedKeys: unknown[] }) => {
  // 仅保留叶子键（资源×动作），排除分类节点（category::）与资源分组节点（group::）
  const raw = keys
    .map(k => String(k))
    .filter(k => !k.startsWith('group::') && !k.startsWith('category::'));
  // 读写语义：资源型 CRUD 写（create/update/delete）必须有同资源 read —— 无读权限的功能
  // 不可见，也不应可写。勾选写时自动补勾同资源 read；与后端批量终集合校验同一判据。
  const selected = new Set(raw);
  for (const key of [...raw]) {
    const parsed = splitPermKey(key);
    if (!parsed || !WRITE_ACTIONS_REQUIRING_READ.has(parsed.action)) continue;
    const readKey = permKey(parsed.resourceType, 'read');
    if (!selected.has(readKey)) {
      selected.add(readKey);
    }
  }
  checkedKeys.value = [...selected];
  // 把补勾的 read 同步回 el-tree 勾选态，避免界面显示与提交集合不一致
  if (permissionTreeRef.value?.setCheckedKeys) {
    permissionTreeRef.value.setCheckedKeys(checkedKeys.value, true);
  }
};

/**
 * 由勾选集合与既有角色级授予算出整批替换的目标终集合（后端批量授予项数组）。
 * 规则：勾选中的键一律以 allowed=true 入集；未勾选的既有行只在 allowed=false 时原样保留
 * （显式拒绝行不因取消勾选而消失）；未勾选且 allowed=true 的既有行不入集，由服务端按
 * 「期望集外的既有行」删除。同一键只出现一次，出参按 resource_type、action 稳定排序。
 */
const buildDesiredEntries = (
  checked: ReadonlySet<string>,
  existing: ReadonlyMap<string, boolean>
): RolePermissionBatchEntry[] => {
  const entries: RolePermissionBatchEntry[] = [];
  checked.forEach(key => {
    const parsed = splitPermKey(key);
    if (parsed)
      entries.push({ resource_type: parsed.resourceType, action: parsed.action, allowed: true });
  });
  existing.forEach((allowed, key) => {
    if (allowed || checked.has(key)) return;
    const parsed = splitPermKey(key);
    if (parsed)
      entries.push({ resource_type: parsed.resourceType, action: parsed.action, allowed: false });
  });
  return entries.sort(
    (a, b) => a.resource_type.localeCompare(b.resource_type) || a.action.localeCompare(b.action)
  );
};

/**
 * 按目标终集合找出同时持有「新建 + 审批」（或通配动作 * 与其中任一）的资源 token。
 * 与后端终集合职责分离校验同口径，只用于提交前把冲突点名给用户；服务端仍是权威：
 * 记录级授权行不在本对话框可见范围内，预检通过也必须照常提交并按读回结果提示。
 */
const findDutyConflicts = (entries: readonly RolePermissionBatchEntry[]): string[] => {
  const flags = new Map<string, { create: boolean; approve: boolean; wildcard: boolean }>();
  entries.forEach(entry => {
    if (!entry.allowed) return;
    const current = flags.get(entry.resource_type) ?? {
      create: false,
      approve: false,
      wildcard: false,
    };
    if (entry.action === 'create') current.create = true;
    if (entry.action === 'approve') current.approve = true;
    if (entry.action === '*') current.wildcard = true;
    flags.set(entry.resource_type, current);
  });
  return [...flags.entries()]
    .filter(([, f]) => (f.create && f.approve) || (f.wildcard && (f.create || f.approve)))
    .map(([resourceType]) => resourceType)
    .sort();
};

interface GrantSetDiff {
  missing: string[];
  extra: string[];
  mismatched: string[];
}

/**
 * 读回比对：把提交的目标终集合与 GET /roles/{id}/permissions 返回的授予行逐元素比对。
 * 出参：missing（期望有而库里没有）、extra（库里有而期望没有）、mismatched（allowed 不一致）
 * 三个键列表；三者皆空即两侧不多不少、逐项相同。
 */
const diffDesiredAgainstReadBack = (
  desired: readonly RolePermissionBatchEntry[],
  readBack: readonly Permission[]
): GrantSetDiff => {
  const expected = new Map<string, boolean>();
  desired.forEach(entry => expected.set(permKey(entry.resource_type, entry.action), entry.allowed));
  const actual = new Map<string, boolean>();
  readBack.forEach(row => actual.set(permKey(row.resource_type, row.action), row.allowed));
  const diff: GrantSetDiff = { missing: [], extra: [], mismatched: [] };
  expected.forEach((allowed, key) => {
    if (!actual.has(key)) diff.missing.push(key);
    else if (actual.get(key) !== allowed) diff.mismatched.push(key);
  });
  actual.forEach((_, key) => {
    if (!expected.has(key)) diff.extra.push(key);
  });
  return diff;
};

/**
 * 取后端失败信封的 message（失败体形状 `{code,message,trace_id,timestamp}`）。
 * 后端出参默认给脱敏常量、仅显式声明可外显时才是真实拒绝原因，这里原样透出，
 * 不用前端自造文案替换它。出参：字符串；响应体缺失或 message 非字符串时为空串。
 */
const backendMessageOf = (error: unknown): string => {
  const data = (error as { response?: { data?: { message?: unknown } } })?.response?.data;
  return typeof data?.message === 'string' ? data.message : '';
};

const submitPermissions = async () => {
  if (!grantsLoaded.value) {
    logger.warn(t('system.role.message.grantsNotLoadedLog', { roleId: currentRoleId.value }));
    ElMessage.error(t('system.role.message.permissionNotLoaded'));
    return;
  }
  const desired = buildDesiredEntries(new Set(checkedKeys.value), existingGrants.value);
  const conflicts = findDutyConflicts(desired);
  if (conflicts.length > 0) {
    ElMessage.warning(
      t('system.role.message.permissionDutyConflict', { resources: conflicts.join(', ') })
    );
    logger.warn(
      t('system.role.message.dutyPrecheckBlockedLog', {
        roleId: currentRoleId.value,
        conflicts: conflicts.join(','),
      })
    );
    return;
  }
  permissionSubmitLoading.value = true;
  try {
    await replaceRolePermissions(currentRoleId.value, desired);
    const readBack = await getRolePermissions(currentRoleId.value);
    if (!Array.isArray(readBack.data)) {
      throw new Error(t('system.role.message.permissionReadBackInvalid'));
    }
    const diff = diffDesiredAgainstReadBack(desired, readBack.data);
    if (diff.missing.length > 0 || diff.extra.length > 0 || diff.mismatched.length > 0) {
      logger.error(
        t('system.role.message.readBackMismatchLog', { roleId: currentRoleId.value }),
        `missing=${diff.missing.join('|')}`,
        `extra=${diff.extra.join('|')}`,
        `mismatched=${diff.mismatched.join('|')}`
      );
      ElMessage.error(t('system.role.message.permissionVerifyFailed'));
      return;
    }
    ElMessage.success(t('system.role.message.permissionSuccess'));
    permissionDialogVisible.value = false;
  } catch (e: unknown) {
    logger.error(
      t('system.role.message.replaceGrantsFailedLog', { roleId: currentRoleId.value }),
      e
    );
    const detail = backendMessageOf(e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        detail
          ? `${t('system.role.message.permissionSaveFailed')}: ${detail}`
          : t('system.role.message.permissionSaveFailed')
      );
    }
  } finally {
    permissionSubmitLoading.value = false;
  }
};

onMounted(() => {
  fetchRoles();
});
</script>

<style scoped>
.permission-dialog-summary {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin: 8px 0;
  font-size: 13px;
  color: var(--el-text-color-secondary);
}
.permission-dialog-scope {
  flex: 1 1 100%;
  word-break: break-all;
}
.permission-dialog-tree {
  max-height: 55vh;
  overflow: auto;
  border: 1px solid var(--el-border-color-lighter);
  border-radius: 4px;
  padding: 8px;
}
</style>
