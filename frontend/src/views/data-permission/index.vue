<template>
  <div class="data-permission">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>{{ t('dataPermission.index.pageTitle') }}</span>
        </div>
      </template>

      <div class="layout">
        <div class="role-panel">
          <h3>{{ t('dataPermission.index.titleRoleList') }}</h3>
          <el-menu :default-active="selectedRoleId" class="role-menu" @select="handleSelectRole">
            <el-menu-item :index="ALL_ROLES_KEY">{{
              t('dataPermission.index.menuAllRoles')
            }}</el-menu-item>
            <el-menu-item v-for="role in roleList" :key="role.id" :index="String(role.id)">
              {{ role.name }}
            </el-menu-item>
          </el-menu>
        </div>

        <div class="permission-panel">
          <div class="panel-header">
            <h3 v-if="isOverview">{{ t('dataPermission.index.titleAllRoles') }}</h3>
            <h3 v-else>{{ currentRoleName }} - {{ t('dataPermission.index.titlePermission') }}</h3>
            <el-button v-if="isAdmin && !isOverview" type="primary" @click="handleAddPermission">{{
              t('dataPermission.index.buttonAddPermission')
            }}</el-button>
          </div>

          <p class="scope-note">{{ t('dataPermission.index.noteEnabledOnly') }}</p>

          <!-- 手机卡片（<768 与系统域列表同断点同范式） -->
          <section v-if="isPhone" v-loading="permissionLoading" class="data-permission-mobile">
            <ul
              v-if="permissionList.length > 0"
              class="order-list"
              :aria-label="t('dataPermission.index.ariaTable')"
            >
              <li v-for="row in permissionList" :key="row.id" class="order-card">
                <dl class="order-fields">
                  <div v-if="isOverview" class="order-number">
                    <dt>{{ t('dataPermission.index.colRole') }}</dt>
                    <dd>{{ row.role_name || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ t('dataPermission.index.colResourceType') }}</dt>
                    <dd>{{ resourceTypeLabel(row.resource_type) }}</dd>
                  </div>
                  <div>
                    <dt>{{ t('dataPermission.index.colScopeType') }}</dt>
                    <dd>
                      <el-tag v-if="row.scope_type === 'ALL'" type="success">{{
                        t('dataPermission.index.scopeAll')
                      }}</el-tag>
                      <el-tag v-else-if="row.scope_type === 'DEPT'" type="primary">{{
                        t('dataPermission.index.scopeDept')
                      }}</el-tag>
                      <el-tag v-else-if="row.scope_type === 'DEPT_AND_BELOW'" type="warning">{{
                        t('dataPermission.index.scopeDeptAndBelow')
                      }}</el-tag>
                      <el-tag v-else-if="row.scope_type === 'SELF'" type="info">{{
                        t('dataPermission.index.scopeSelf')
                      }}</el-tag>
                      <el-tag v-else type="danger">{{
                        t('dataPermission.index.scopeCustom')
                      }}</el-tag>
                    </dd>
                  </div>
                  <div>
                    <dt>{{ t('dataPermission.index.colStatus') }}</dt>
                    <dd>
                      <el-tag v-if="row.is_enabled" type="success">{{
                        t('dataPermission.index.statusEnabled')
                      }}</el-tag>
                      <el-tag v-else type="danger">{{
                        t('dataPermission.index.statusDisabled')
                      }}</el-tag>
                    </dd>
                  </div>
                  <div>
                    <dt>{{ t('dataPermission.index.colCreatedAt') }}</dt>
                    <dd>{{ formatDateTime(row.created_at) }}</dd>
                  </div>
                </dl>
                <div v-if="!isOverview && isAdmin" class="order-actions">
                  <el-button
                    link
                    type="primary"
                    @click="handleEditPermission(row as DataPermissionRow)"
                  >
                    {{ t('dataPermission.index.buttonEdit') }}
                  </el-button>
                  <el-button
                    link
                    type="danger"
                    @click="handleDeletePermission(row as DataPermissionRow)"
                  >
                    {{ t('dataPermission.index.buttonDelete') }}
                  </el-button>
                </div>
              </li>
            </ul>
            <el-empty v-else :description="t('dataPermission.index.mobileEmpty')" />
          </section>

          <el-table
            v-else
            :data="permissionList"
            border
            stripe
            :aria-label="t('dataPermission.index.ariaTable')"
          >
            <el-table-column
              v-if="isOverview"
              prop="role_name"
              :label="t('dataPermission.index.colRole')"
              width="140"
            />
            <el-table-column
              prop="resource_type"
              :label="t('dataPermission.index.colResourceType')"
            >
              <template #default="{ row }">{{ resourceTypeLabel(row.resource_type) }}</template>
            </el-table-column>
            <el-table-column prop="scope_type" :label="t('dataPermission.index.colScopeType')">
              <template #default="{ row }">
                <el-tag v-if="row.scope_type === 'ALL'" type="success">{{
                  t('dataPermission.index.scopeAll')
                }}</el-tag>
                <el-tag v-else-if="row.scope_type === 'DEPT'" type="primary">{{
                  t('dataPermission.index.scopeDept')
                }}</el-tag>
                <el-tag v-else-if="row.scope_type === 'DEPT_AND_BELOW'" type="warning">{{
                  t('dataPermission.index.scopeDeptAndBelow')
                }}</el-tag>
                <el-tag v-else-if="row.scope_type === 'SELF'" type="info">{{
                  t('dataPermission.index.scopeSelf')
                }}</el-tag>
                <el-tag v-else type="danger">{{ t('dataPermission.index.scopeCustom') }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="is_enabled"
              :label="t('dataPermission.index.colStatus')"
              width="100"
            >
              <template #default="{ row }">
                <el-tag v-if="row.is_enabled" type="success">{{
                  t('dataPermission.index.statusEnabled')
                }}</el-tag>
                <el-tag v-else type="danger">{{ t('dataPermission.index.statusDisabled') }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column :label="t('dataPermission.index.colCreatedAt')" width="180">
              <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
            </el-table-column>
            <el-table-column
              v-if="!isOverview"
              :label="t('dataPermission.index.colOperation')"
              width="150"
            >
              <template #default="{ row }">
                <el-button
                  v-if="isAdmin"
                  link
                  type="primary"
                  @click="handleEditPermission(row as DataPermissionRow)"
                  >{{ t('dataPermission.index.buttonEdit') }}</el-button
                >
                <el-button
                  v-if="isAdmin"
                  link
                  type="danger"
                  @click="handleDeletePermission(row as DataPermissionRow)"
                  >{{ t('dataPermission.index.buttonDelete') }}</el-button
                >
              </template>
            </el-table-column>
          </el-table>
        </div>
      </div>
    </el-card>

    <!-- 权限设置对话框 -->
    <el-dialog
      v-model="permissionDialogVisible"
      :title="isEdit ? t('dataPermission.index.titleEdit') : t('dataPermission.index.titleCreate')"
      width="600px"
      :aria-label="
        isEdit
          ? t('dataPermission.index.ariaEditDialog')
          : t('dataPermission.index.ariaCreateDialog')
      "
    >
      <el-form
        ref="permissionFormRef"
        :model="permissionForm"
        :rules="permissionRules"
        label-width="120px"
        :aria-label="t('dataPermission.index.ariaForm')"
      >
        <el-form-item :label="t('dataPermission.index.colResourceType')" prop="resource_type">
          <el-select
            v-model="permissionForm.resource_type"
            :placeholder="t('dataPermission.index.placeholderSelect')"
            style="width: 100%"
          >
            <el-option
              v-for="resourceType in resourceTypeOptions"
              :key="resourceType.value"
              :label="resourceType.label"
              :value="resourceType.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('dataPermission.index.colScopeType')" prop="scope_type">
          <el-select
            v-model="permissionForm.scope_type"
            :placeholder="t('dataPermission.index.placeholderSelect')"
            style="width: 100%"
          >
            <el-option
              v-for="scope in scopeTypeList"
              :key="scope.value"
              :label="scopeLabel(scope.value)"
              :value="scope.value"
            >
              <span>{{ scopeLabel(scope.value) }}</span>
              <span class="scope-option-desc">{{ scopeDescription(scope.value) }}</span>
            </el-option>
          </el-select>
        </el-form-item>
        <el-form-item
          v-if="permissionForm.scope_type === 'CUSTOM'"
          :label="t('dataPermission.index.labelCustomCondition')"
        >
          <div class="condition-editor">
            <div class="condition-toolbar">
              <el-button size="small" @click="addConditionRow">{{
                t('dataPermission.index.conditionAddRow')
              }}</el-button>
              <el-button size="small" @click="copyConditionRow">{{
                t('dataPermission.index.conditionCopyRow')
              }}</el-button>
              <span class="condition-hint">{{ t('dataPermission.index.conditionPasteHint') }}</span>
            </div>
            <el-table
              :data="customConditionRows"
              border
              size="small"
              :aria-label="t('dataPermission.index.conditionAria')"
            >
              <el-table-column type="index" label="#" width="48" align="center" />
              <el-table-column :label="t('dataPermission.index.conditionField')" min-width="150">
                <template #default="{ row }">
                  <el-select
                    v-model="row.field"
                    filterable
                    allow-create
                    default-first-option
                    :class="{ 'is-invalid': row.errors.field }"
                    @change="row.errors.field = ''"
                  >
                    <el-option
                      v-for="opt in fieldOptionList"
                      :key="opt.value"
                      :label="opt.label"
                      :value="opt.value"
                    />
                  </el-select>
                  <div v-if="row.errors.field" class="condition-error">
                    {{ row.errors.field }}
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="t('dataPermission.index.conditionValue')" min-width="160">
                <template #default="{ row }">
                  <el-input
                    v-model="row.value"
                    :class="{ 'is-invalid': row.errors.value }"
                    @input="row.errors.value = ''"
                  />
                  <div v-if="row.errors.value" class="condition-error">
                    {{ row.errors.value }}
                  </div>
                </template>
              </el-table-column>
              <el-table-column
                :label="t('dataPermission.index.conditionOperation')"
                width="76"
                align="center"
              >
                <template #default="{ $index }">
                  <el-button link type="danger" size="small" @click="removeConditionRow($index)">
                    {{ t('dataPermission.index.conditionDeleteRow') }}
                  </el-button>
                </template>
              </el-table-column>
            </el-table>
            <div v-if="conditionGeneralError" class="condition-error">
              {{ conditionGeneralError }}
            </div>
          </div>
        </el-form-item>
        <el-form-item :label="t('dataPermission.index.labelAllowedFields')" prop="allowed_fields">
          <el-select
            v-model="permissionForm.allowed_fields"
            multiple
            collapse-tags
            :placeholder="t('dataPermission.index.placeholderSelect')"
            :disabled="fieldOptionList.length === 0"
            style="width: 100%"
          >
            <el-option
              v-for="opt in fieldOptionList"
              :key="opt.value"
              :label="opt.label"
              :value="opt.value"
            />
          </el-select>
          <p v-if="fieldOptionList.length === 0" class="field-empty-hint">
            {{ t('dataPermission.index.messageNoFieldOptions') }}
          </p>
        </el-form-item>
        <el-form-item :label="t('dataPermission.index.labelHiddenFields')" prop="hidden_fields">
          <el-select
            v-model="permissionForm.hidden_fields"
            multiple
            collapse-tags
            :placeholder="t('dataPermission.index.placeholderSelect')"
            :disabled="fieldOptionList.length === 0"
            style="width: 100%"
          >
            <el-option
              v-for="opt in fieldOptionList"
              :key="opt.value"
              :label="opt.label"
              :value="opt.value"
            />
          </el-select>
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="permissionDialogVisible = false">{{
          t('dataPermission.index.buttonCancel')
        }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="handleSavePermission">{{
          t('dataPermission.index.buttonSave')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { ref, reactive, onMounted, computed } from 'vue';
import { logger } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { loadIfNot, createLazyLoader } from '@/utils/lazy-loader';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useUserStore } from '@/store/user';
import {
  getDataPermissionList,
  getRoleDataPermissionList,
  getDataPermission,
  setDataPermission,
  deleteDataPermission,
  getResourceTypes,
  getScopeTypeList,
  DEFAULT_SCOPE_TYPES,
  type DataPermissionRole,
  type ScopeType,
  type CustomCondition,
  type AllowedFields,
  type HiddenFields,
  type DataPermissionRow,
} from '@/api/data-permission';
import {
  FALLBACK_DATA_PERMISSION_RESOURCE_TYPES,
  dataPermissionResourceTypeLabelKey,
} from '@/constants/data-permission-resource';
import { dataPermissionFieldOptions } from '@/constants/data-permission-field';
import { getRoleList } from '@/api/role';

const { t } = useI18n({ useScope: 'global' });
const userStore = useUserStore();
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
const permissionLoading = ref(false);

// 数据权限写操作（列表/编辑/删除/新增）在后端 require_admin_role 门控下仅管理员可用。
// 前端据后端注入的 `*:*` 超级通配权限（管理员角色专属）判定 admin，与 admin-only 现实对齐，
// 不再用按角色的死权限键假装可授权；非 admin 隐藏入口，后端 fail-closed 403 时也不再误报为缺陷。
const isAdmin = computed(() =>
  (userStore.userInfo?.permissions || []).some(perm => perm === '*:*')
);

const roleList = ref<Array<{ id: number; name: string }>>([]);
// 左侧菜单首项为跨角色只读概览，用非数字哨兵与真实角色主键区分
const ALL_ROLES_KEY = 'all';
const selectedRoleId = ref('1');
const isOverview = computed(() => selectedRoleId.value === ALL_ROLES_KEY);
const permissionList = ref<DataPermissionRole[]>([]);
const scopeTypeList = ref<ScopeType[]>([]);
// resource_type 下拉候选，来自后端资源类型接口（失败时以兜底常量填充）
const resourceTypes = ref<string[]>([]);

const resourceTypeLabel = (value: string): string => {
  const labelKey = dataPermissionResourceTypeLabelKey(value);
  return labelKey ? t(labelKey) : value;
};

// 范围类型下拉的展示文案取前端 i18n（词表=后端 GET /data-permissions/scope-types 的
// value 集合，后端 label/description 为中文硬编码，不参与展示，避免英文界面露中文）。
// 后端词表若新增未映射取值，原样显示 token 并 warn 点名，不猜含义。
const SCOPE_LABEL_KEYS: Record<string, string> = {
  ALL: 'dataPermission.index.scopeAll',
  DEPT: 'dataPermission.index.scopeDept',
  DEPT_AND_BELOW: 'dataPermission.index.scopeDeptAndBelow',
  SELF: 'dataPermission.index.scopeSelf',
  CUSTOM: 'dataPermission.index.scopeCustom',
};
const SCOPE_DESC_KEYS: Record<string, string> = {
  ALL: 'dataPermission.index.descAll',
  DEPT: 'dataPermission.index.descDept',
  DEPT_AND_BELOW: 'dataPermission.index.descDeptAndBelow',
  SELF: 'dataPermission.index.descSelf',
  CUSTOM: 'dataPermission.index.descCustom',
};
const warnedScopeTokens = new Set<string>();
const scopeLabel = (value: string): string => {
  const key = SCOPE_LABEL_KEYS[value];
  if (!key && !warnedScopeTokens.has(value)) {
    warnedScopeTokens.add(value);
    logger.warn(`${t('dataPermission.index.messageUnknownScopeType')}${value}`);
  }
  return key ? t(key) : value;
};
const scopeDescription = (value: string): string => {
  const key = SCOPE_DESC_KEYS[value];
  return key ? t(key) : '';
};

const resourceTypeOptions = computed(() =>
  resourceTypes.value.map(value => ({ value, label: resourceTypeLabel(value) }))
);

// 字段清单回填：后端存 JSON 数组，旧数据可能是逗号串，统一归一为字符串数组
const fieldListFromValue = (value: unknown): string[] => {
  if (Array.isArray(value)) {
    return value.filter((item): item is string => typeof item === 'string' && item.length > 0);
  }
  if (typeof value === 'string') {
    return value
      .split(',')
      .map(item => item.trim())
      .filter(item => item.length > 0);
  }
  return [];
};

// 动态加载角色列表，避免硬编码
const fetchRoles = async () => {
  try {
    const res = await getRoleList();
    // 后端 list_roles 返回 RoleListResponse { roles, total }
    roleList.value = res.data.roles.map(r => ({ id: r.id, name: r.name }));
    if (roleList.value.length > 0) {
      selectedRoleId.value = String(roleList.value[0].id);
    }
  } catch (e) {
    const err = e as Error;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        `${t('dataPermission.index.messageLoadRolesFailed')}${err.message || t('dataPermission.index.messageUnknownError')}`
      );
    }
  }
};

const permissionDialogVisible = ref(false);
const isEdit = ref(false);
const submitLoading = ref(false);
const permissionFormRef = ref();

const permissionForm = reactive({
  id: undefined as number | undefined,
  role_id: undefined as number | undefined,
  resource_type: '',
  scope_type: '',
  allowed_fields: [] as string[],
  hidden_fields: [] as string[],
});

// 自定义条件改为键值表格：field 从字段清单下拉，value 提交时按 布尔/数字/字符串 归一为
// 后端 CustomCondition（Record<string, string | number | boolean | null>）值类型
interface ConditionRow {
  field: string;
  value: string;
  errors: { field?: string; value?: string };
}

const createConditionRow = (): ConditionRow => ({
  field: '',
  value: '',
  errors: {},
});

const customConditionRows = ref<ConditionRow[]>([createConditionRow()]);
const conditionGeneralError = ref('');

const normalizeConditionValue = (raw: unknown): CustomCondition[string] => {
  if (raw === null || raw === undefined || raw === '') return null;
  if (raw === 'true') return true;
  if (raw === 'false') return false;
  if (typeof raw === 'boolean') return raw;
  if (typeof raw === 'number') return raw;
  const text = String(raw).trim();
  if (text === '') return null;
  if (text === 'true') return true;
  if (text === 'false') return false;
  if (!Number.isNaN(Number(text))) return Number(text);
  return text;
};

const syncConditionRowsFromValue = (value: unknown) => {
  conditionGeneralError.value = '';
  if (value === null || value === undefined || value === '') {
    customConditionRows.value = [createConditionRow()];
    return;
  }
  if (typeof value !== 'object' || Array.isArray(value)) {
    customConditionRows.value = [createConditionRow()];
    return;
  }
  const entries = Object.entries(value as Record<string, unknown>);
  customConditionRows.value = entries.length
    ? entries.map(([key, val]) => ({
        field: key,
        value:
          val === null || val === undefined
            ? ''
            : typeof val === 'boolean'
              ? String(val)
              : String(val),
        errors: {},
      }))
    : [createConditionRow()];
};

const addConditionRow = () => {
  conditionGeneralError.value = '';
  customConditionRows.value = [...customConditionRows.value, createConditionRow()];
};

const copyConditionRow = () => {
  conditionGeneralError.value = '';
  const last =
    customConditionRows.value[customConditionRows.value.length - 1] ?? createConditionRow();
  customConditionRows.value = [
    ...customConditionRows.value,
    { field: last.field, value: last.value, errors: {} },
  ];
};

const removeConditionRow = (index: number) => {
  conditionGeneralError.value = '';
  const next = customConditionRows.value.filter((_, i) => i !== index);
  customConditionRows.value = next.length ? next : [createConditionRow()];
};

const validateConditionRows = (): boolean => {
  conditionGeneralError.value = '';
  const fields = new Set<string>();
  let valid = true;
  customConditionRows.value.forEach((row, index) => {
    row.errors = {};
    const field = row.field.trim();
    if (!field) {
      row.errors.field = t('dataPermission.index.conditionRowRequired', {
        row: index + 1,
        message: t('dataPermission.index.conditionFieldRequired'),
      });
      valid = false;
    } else if (fields.has(field)) {
      row.errors.field = t('dataPermission.index.conditionRowRequired', {
        row: index + 1,
        message: t('dataPermission.index.conditionDuplicateField'),
      });
      valid = false;
    } else {
      fields.add(field);
    }
    if (row.value.trim() === '') {
      row.errors.value = t('dataPermission.index.conditionRowRequired', {
        row: index + 1,
        message: t('dataPermission.index.conditionValueRequired'),
      });
      valid = false;
    }
  });
  if (!customConditionRows.value.length) {
    conditionGeneralError.value = t('dataPermission.index.conditionAtLeastOneRow');
    return false;
  }
  return valid;
};

// 字段候选清单按当前资源类型联动（用户口径：只能从清单选，不许自由手填）
const fieldOptionList = computed(() => dataPermissionFieldOptions(permissionForm.resource_type));

const permissionRules = {
  resource_type: [
    {
      required: true,
      message: t('dataPermission.index.ruleResourceTypeRequired'),
      trigger: 'change',
    },
  ],
  scope_type: [
    { required: true, message: t('dataPermission.index.ruleScopeTypeRequired'), trigger: 'change' },
  ],
};

const currentRoleName = computed(() => {
  const role = roleList.value.find(r => String(r.id) === selectedRoleId.value);
  return role ? role.name : '';
});

const fetchPermissions = async () => {
  permissionLoading.value = true;
  try {
    // 两个视图的后端出参都只含启用记录：概览走 GET /data-permissions（按 role_id LEFT JOIN 富化
    // role_name），单角色走 GET /data-permissions/roles/{id}（该端点不富化，role_name 恒为 null，
    // 归属由左侧选中项表达）。两端点都先过 require_admin_role，非管理员拿到的是 403。
    const res = isOverview.value
      ? await getDataPermissionList()
      : await getRoleDataPermissionList(parseInt(selectedRoleId.value));
    if (res.data) {
      // 两端点均返回裸数组载荷
      permissionList.value = res.data;
    }
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('dataPermission.index.messageLoadPermissionsFailed'));
    }
  } finally {
    permissionLoading.value = false;
  }
};

// 后端 created_at 为 UTC RFC3339，概览按浏览器本地时区展示
const formatDateTime = (value: string): string => new Date(value).toLocaleString();

const fetchScopeTypes = async () => {
  try {
    const res = await getScopeTypeList();
    if (res.data && Array.isArray(res.data) && res.data.length > 0) {
      scopeTypeList.value = res.data;
    } else {
      scopeTypeList.value = DEFAULT_SCOPE_TYPES;
    }
  } catch (e) {
    // 接口不可用时用兜底常量，并告知用户
    scopeTypeList.value = DEFAULT_SCOPE_TYPES;
    const err = e as Error;
    ElMessage.warning(
      `${t('dataPermission.index.messageLoadScopeTypesFailed')}${err.message || t('dataPermission.index.messageUnknownError')}`
    );
  }
};

const fetchResourceTypes = async () => {
  try {
    const res = await getResourceTypes();
    if (Array.isArray(res.data) && res.data.length > 0) {
      resourceTypes.value = res.data;
    } else {
      // 接口返回空或非数组属契约异常，不静默当空下拉，用兜底常量并留痕
      resourceTypes.value = FALLBACK_DATA_PERMISSION_RESOURCE_TYPES;
      logger.warn(t('dataPermission.index.messageResourceTypesEmpty'));
    }
  } catch (e) {
    // 接口不可用时用兜底常量，避免下拉候选变空导致无法新增权限
    resourceTypes.value = FALLBACK_DATA_PERMISSION_RESOURCE_TYPES;
    const err = e as Error;
    logger.warn(
      `${t('dataPermission.index.messageLoadResourceTypesFailed')}${err.message || t('dataPermission.index.messageUnknownError')}`
    );
  }
  // 校验词表漂移：接口返回的 token 若不在文案映射内，原样显示并告警，不猜含义
  for (const value of resourceTypes.value) {
    if (!dataPermissionResourceTypeLabelKey(value)) {
      logger.warn(`${t('dataPermission.index.messageUnknownResourceType')}${value}`);
    }
  }
};

const handleSelectRole = (roleId: string) => {
  selectedRoleId.value = roleId;
  fetchPermissions();
};

const handleAddPermission = () => {
  isEdit.value = false;
  // 新增复位为 snake_case（与 permissionForm 声明一致），并清空主键避免先编辑后新增时残留上次记录
  Object.assign(permissionForm, {
    id: undefined,
    role_id: parseInt(selectedRoleId.value),
    resource_type: '',
    scope_type: '',
    allowed_fields: [],
    hidden_fields: [],
  });
  syncConditionRowsFromValue(null);
  permissionDialogVisible.value = true;
};

const handleEditPermission = async (row: DataPermissionRow) => {
  isEdit.value = true;
  let source: DataPermissionRole = row;
  try {
    // 编辑前按主键回源最新权限配置；不可见与缺行都是 404，reject 后落到 catch 用列表行数据回显
    const res = await getDataPermission(row.id);
    source = res.data;
  } catch (error) {
    logger.error(t('dataPermission.index.messageDetailFailed'), error);
  }
  Object.assign(permissionForm, {
    id: source.id,
    role_id: source.role_id,
    resource_type: source.resource_type,
    scope_type: source.scope_type,
    allowed_fields: fieldListFromValue(source.allowed_fields),
    hidden_fields: fieldListFromValue(source.hidden_fields),
  });
  syncConditionRowsFromValue(source.custom_condition);
  permissionDialogVisible.value = true;
};

const handleSavePermission = async () => {
  if (!permissionFormRef.value || submitLoading.value) return;

  // 锁必须先于异步校验：校验本身要等一拍，连点时第二次调用会绕过回调内的状态位
  submitLoading.value = true;
  try {
    const valid = await permissionFormRef.value.validate().catch(() => false);
    if (!valid) return;

    // role_id 无对话框内选择器（角色取自左侧菜单），在提交边界强制校验，杜绝空值上送
    const roleId = Number(selectedRoleId.value);
    if (!Number.isInteger(roleId) || roleId <= 0) {
      logger.error(t('dataPermission.index.messageRoleNotSelected'));
      ElMessage.error(t('dataPermission.index.messageRoleNotSelected'));
      return;
    }

    // 字段清单来自下拉多选（值即后端字段 token），空选即不限制（undefined）；
    // 自定义条件来自键值表格，提交前逐行校验并按字段键组装成后端 CustomCondition
    let customCondition: CustomCondition | undefined;
    let allowedFields: AllowedFields | undefined;
    let hiddenFields: HiddenFields | undefined;
    if (permissionForm.scope_type === 'CUSTOM') {
      if (!validateConditionRows()) return;
      customCondition = Object.fromEntries(
        customConditionRows.value.map(row => [row.field.trim(), normalizeConditionValue(row.value)])
      ) as CustomCondition;
    }
    allowedFields =
      permissionForm.allowed_fields.length > 0 ? permissionForm.allowed_fields : undefined;
    hiddenFields =
      permissionForm.hidden_fields.length > 0 ? permissionForm.hidden_fields : undefined;

    // set_data_permission 为 upsert（按 role_id + resource_type 幂等），编辑与新增同走 POST
    await setDataPermission({
      role_id: roleId,
      resource_type: permissionForm.resource_type,
      scope_type: permissionForm.scope_type,
      custom_condition: customCondition,
      allowed_fields: allowedFields,
      hidden_fields: hiddenFields,
    });
    ElMessage.success(
      isEdit.value
        ? t('dataPermission.index.messageUpdateSuccess')
        : t('dataPermission.index.messageSaveSuccess')
    );
    permissionDialogVisible.value = false;
    fetchPermissions();
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) ||
          (isEdit.value
            ? t('dataPermission.index.messageUpdateFailed')
            : t('dataPermission.index.messageSaveFailed'))
      );
    }
  } finally {
    submitLoading.value = false;
  }
};

const handleDeletePermission = async (row: DataPermissionRow) => {
  if (!row.id) {
    logger.error(t('dataPermission.index.messageDeleteNoId'));
    ElMessage.error(t('dataPermission.index.messageDeleteNoId'));
    return;
  }

  try {
    await ElMessageBox.confirm(
      t('dataPermission.index.messageConfirmDelete'),
      t('dataPermission.index.titleConfirm'),
      {
        confirmButtonText: t('dataPermission.index.buttonConfirm'),
        cancelButtonText: t('dataPermission.index.buttonCancel'),
        type: 'warning',
      }
    );

    // 按主键删除（by-id 端点）
    await deleteDataPermission(row.id);
    ElMessage.success(t('dataPermission.index.messageDeleteSuccess'));
    fetchPermissions();
  } catch (e: unknown) {
    if (!isDialogDismissal(e)) {
      logger.error(t('dataPermission.index.messageDeleteFailed'), e);
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          (e instanceof Error ? e.message : String(e)) ||
            t('dataPermission.index.messageDeleteFailed')
        );
      }
    }
  }
};

const hasLoaded = createLazyLoader();

onMounted(async () => {
  // 先加载角色列表（fetchRoles 会更新 selectedRoleId），再加载权限、范围类型与资源类型
  await fetchRoles();
  fetchPermissions();
  loadIfNot('scopeTypes', fetchScopeTypes, hasLoaded);
  loadIfNot('resourceTypes', fetchResourceTypes, hasLoaded);
});
</script>

<style scoped>
.data-permission .card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.data-permission .layout {
  display: flex;
  gap: 20px;
}

.data-permission .layout .role-panel {
  width: 240px;
  flex-shrink: 0;
}

.data-permission .layout .role-panel h3 {
  margin-bottom: 12px;
  font-size: 16px;
}

.data-permission .layout .role-panel .role-menu {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
}

.data-permission .layout .permission-panel {
  flex: 1;
}

.data-permission .layout .permission-panel .panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}

.data-permission .layout .permission-panel .panel-header h3 {
  font-size: 16px;
  margin: 0;
}

.data-permission .layout .permission-panel .scope-note {
  margin: 0 0 12px;
  font-size: 12px;
  color: var(--bx-text-secondary);
}

.data-permission-mobile {
  min-width: 0;
}

.data-permission-mobile .order-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0 0 16px;
  list-style: none;
}

.data-permission-mobile .order-card {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}

.data-permission-mobile .order-fields {
  display: grid;
  gap: 12px;
  margin: 0;
}

.data-permission-mobile .order-fields > div {
  min-width: 0;
}

.data-permission-mobile .order-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}

.data-permission-mobile .order-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.data-permission-mobile .order-number dd {
  font-weight: 600;
}

.data-permission-mobile .order-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
  margin-top: 12px;
}

.data-permission-mobile .order-actions .el-button {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
  justify-content: center;
}

.condition-editor {
  width: 100%;
}
.condition-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.condition-hint {
  font-size: 12px;
  color: var(--el-text-color-secondary);
}
.condition-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
.condition-editor :deep(.el-select.is-invalid .el-input__wrapper),
.condition-editor :deep(.el-input.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}

@media (max-width: 768px) {
  /* 固定 240 像素的角色栏在竖屏把权限表格压到无法阅读，改为上下堆叠 */
  .data-permission .layout {
    flex-direction: column;
    gap: 12px;
  }

  .data-permission .layout .role-panel {
    width: auto;
  }

  .data-permission .layout .permission-panel .panel-header {
    flex-wrap: wrap;
    gap: 8px;
  }
}
</style>
