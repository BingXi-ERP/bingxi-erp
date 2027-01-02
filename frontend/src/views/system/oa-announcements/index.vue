<!--
  OA 公告管理页面
  - 路由：/system/oa-announcements
  - 权限：oa-announcements:read
  - 功能：列表、创建、编辑、删除、发布（联动站内通知）、归档
-->
<template>
  <div class="oa-announcement-page">
    <div class="page-header">
      <h2 class="page-title">{{ t('system.oaAnnouncement.title') }}</h2>
      <el-button
        v-permission="PERMISSIONS.OA_ANNOUNCEMENT_CREATE"
        type="primary"
        @click="openDialog()"
      >
        <el-icon><Plus /></el-icon> {{ t('system.oaAnnouncement.button.create') }}
      </el-button>
    </div>

    <el-card shadow="hover">
      <div style="margin-bottom: 16px">
        <el-select
          v-model="query.status"
          :placeholder="t('system.oaAnnouncement.placeholder.status')"
          clearable
          style="width: 140px"
          @change="fetchList"
        >
          <el-option :label="t('system.oaAnnouncement.option.statusDraft')" value="DRAFT" />
          <el-option :label="t('system.oaAnnouncement.option.statusPublished')" value="PUBLISHED" />
          <el-option :label="t('system.oaAnnouncement.option.statusArchived')" value="ARCHIVED" />
        </el-select>
        <el-select
          v-model="query.announcement_type"
          :placeholder="t('system.oaAnnouncement.placeholder.type')"
          clearable
          style="width: 140px; margin-left: 10px"
          @change="fetchList"
        >
          <el-option :label="t('system.oaAnnouncement.option.typeNotice')" value="NOTICE" />
          <el-option
            :label="t('system.oaAnnouncement.option.typeAnnouncement')"
            value="ANNOUNCEMENT"
          />
          <el-option :label="t('system.oaAnnouncement.option.typeNews')" value="NEWS" />
        </el-select>
      </div>

      <!-- 手机端：公告单列卡片 -->
      <section v-if="isPhone" v-loading="loading" class="oa-mobile">
        <ul class="card-list" :aria-label="t('system.oaAnnouncement.column.title')">
          <li v-for="(row, index) in list" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('system.oaAnnouncement.column.title') }}</dt>
                <dd>{{ row.title }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.oaAnnouncement.column.type') }}</dt>
                <dd>
                  <el-tag size="small">{{ row.announcement_type }}</el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('system.oaAnnouncement.column.status') }}</dt>
                <dd>
                  <el-tag :type="statusTagType(row.status)" size="small">
                    {{ statusLabel(row.status) }}
                  </el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('system.oaAnnouncement.column.scope') }}</dt>
                <dd>{{ row.visibility_scope }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.oaAnnouncement.column.publishDate') }}</dt>
                <dd>{{ formatDateOnly(String(row.publish_date ?? '')) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.oaAnnouncement.column.createdAt') }}</dt>
                <dd>{{ formatDateTime(String(row.created_at ?? '')) }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button
                v-if="row.status === 'DRAFT'"
                v-permission="PERMISSIONS.OA_ANNOUNCEMENT_UPDATE"
                type="primary"
                @click="openDialog(row as OaAnnouncement)"
              >
                {{ t('system.oaAnnouncement.button.edit') }}
              </el-button>
              <el-button
                v-if="row.status === 'DRAFT'"
                v-permission="PERMISSIONS.OA_ANNOUNCEMENT_UPDATE"
                type="success"
                @click="handlePublish(row as OaAnnouncement)"
              >
                {{ t('system.oaAnnouncement.button.publish') }}
              </el-button>
              <el-button
                v-if="row.status === 'PUBLISHED'"
                v-permission="PERMISSIONS.OA_ANNOUNCEMENT_UPDATE"
                type="warning"
                @click="handleArchive(row as OaAnnouncement)"
              >
                {{ t('system.oaAnnouncement.button.archive') }}
              </el-button>
              <el-button
                v-if="row.status === 'DRAFT'"
                v-permission="PERMISSIONS.OA_ANNOUNCEMENT_DELETE"
                type="danger"
                @click="handleDelete(row as OaAnnouncement)"
              >
                {{ t('system.oaAnnouncement.button.delete') }}
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table v-if="!isPhone" v-loading="loading" :data="list" stripe>
        <el-table-column
          prop="title"
          :label="t('system.oaAnnouncement.column.title')"
          min-width="180"
        />
        <el-table-column
          prop="announcement_type"
          :label="t('system.oaAnnouncement.column.type')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag size="small">{{ row.announcement_type }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('system.oaAnnouncement.column.status')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="statusTagType(row.status)" size="small">{{
              statusLabel(row.status)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="visibility_scope"
          :label="t('system.oaAnnouncement.column.scope')"
          width="100"
          align="center"
        />
        <el-table-column
          prop="publish_date"
          :label="t('system.oaAnnouncement.column.publishDate')"
          width="130"
        />
        <el-table-column
          prop="created_at"
          :label="t('system.oaAnnouncement.column.createdAt')"
          width="160"
        />
        <el-table-column
          :label="t('system.oaAnnouncement.column.action')"
          width="260"
          fixed="right"
        >
          <template #default="{ row }">
            <el-button
              v-if="row.status === 'DRAFT'"
              v-permission="PERMISSIONS.OA_ANNOUNCEMENT_UPDATE"
              size="small"
              link
              @click="openDialog(row as OaAnnouncement)"
              >{{ t('system.oaAnnouncement.button.edit') }}</el-button
            >
            <el-button
              v-if="row.status === 'DRAFT'"
              v-permission="PERMISSIONS.OA_ANNOUNCEMENT_UPDATE"
              size="small"
              link
              type="success"
              @click="handlePublish(row as OaAnnouncement)"
              >{{ t('system.oaAnnouncement.button.publish') }}</el-button
            >
            <el-button
              v-if="row.status === 'PUBLISHED'"
              v-permission="PERMISSIONS.OA_ANNOUNCEMENT_UPDATE"
              size="small"
              link
              type="warning"
              @click="handleArchive(row as OaAnnouncement)"
              >{{ t('system.oaAnnouncement.button.archive') }}</el-button
            >
            <el-button
              v-if="row.status === 'DRAFT'"
              v-permission="PERMISSIONS.OA_ANNOUNCEMENT_DELETE"
              size="small"
              link
              type="danger"
              @click="handleDelete(row as OaAnnouncement)"
              >{{ t('system.oaAnnouncement.button.delete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        v-model:current-page="query.page"
        v-model:page-size="query.page_size"
        :total="total"
        :page-sizes="[10, 20, 50]"
        layout="total, sizes, prev, pager, next"
        style="margin-top: 16px; justify-content: flex-end"
        @size-change="fetchList"
        @current-change="fetchList"
      />
    </el-card>

    <!-- 编辑弹窗 -->
    <el-dialog
      v-model="dialogVisible"
      :title="
        form.id
          ? t('system.oaAnnouncement.dialog.editTitle')
          : t('system.oaAnnouncement.dialog.createTitle')
      "
      :width="isPhone ? '95%' : '650px'"
    >
      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('system.oaAnnouncement.form.label.title')" prop="title">
          <el-input v-model="form.title" :maxlength="200" />
        </el-form-item>
        <el-form-item :label="t('system.oaAnnouncement.form.label.type')" prop="announcement_type">
          <el-select v-model="form.announcement_type" style="width: 100%">
            <el-option :label="t('system.oaAnnouncement.option.typeNotice')" value="NOTICE" />
            <el-option
              :label="t('system.oaAnnouncement.option.typeAnnouncement')"
              value="ANNOUNCEMENT"
            />
            <el-option :label="t('system.oaAnnouncement.option.typeNews')" value="NEWS" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('system.oaAnnouncement.form.label.content')" prop="content">
          <el-input v-model="form.content" type="textarea" :rows="6" :maxlength="5000" />
        </el-form-item>
        <el-form-item
          :label="t('system.oaAnnouncement.form.label.publishDate')"
          prop="publish_date"
        >
          <el-date-picker
            v-model="form.publish_date"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item
          :label="t('system.oaAnnouncement.form.label.effectiveDate')"
          prop="effective_date"
        >
          <el-date-picker
            v-model="form.effective_date"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="t('system.oaAnnouncement.form.label.expiryDate')">
          <el-date-picker
            v-model="form.expiry_date"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="t('system.oaAnnouncement.form.label.scope')" prop="visibility_scope">
          <el-select v-model="form.visibility_scope" style="width: 100%" @change="onScopeChange">
            <el-option :label="t('system.oaAnnouncement.option.scopeAll')" value="ALL" />
            <el-option :label="t('system.oaAnnouncement.option.scopeDept')" value="DEPT" />
            <el-option :label="t('system.oaAnnouncement.option.scopeRole')" value="ROLE" />
            <el-option :label="t('system.oaAnnouncement.option.scopeCustom')" value="CUSTOM" />
          </el-select>
        </el-form-item>
        <el-form-item
          v-if="form.visibility_scope === 'CUSTOM'"
          :label="t('system.oaAnnouncement.form.label.targetUser')"
        >
          <el-select
            v-model="customUserIds"
            multiple
            filterable
            :placeholder="t('system.oaAnnouncement.form.label.targetUser')"
            style="width: 100%"
          >
            <el-option v-for="u in userOptions" :key="u.id" :label="u.username" :value="u.id" />
          </el-select>
        </el-form-item>
        <el-form-item
          v-if="form.visibility_scope === 'DEPT'"
          :label="t('system.oaAnnouncement.form.label.targetDept')"
        >
          <el-select
            v-model="customDeptIds"
            multiple
            filterable
            :placeholder="t('system.oaAnnouncement.form.label.targetDept')"
            style="width: 100%"
          >
            <el-option v-for="d in deptOptions" :key="d.id" :label="d.name" :value="d.id" />
          </el-select>
        </el-form-item>
        <el-form-item
          v-if="form.visibility_scope === 'ROLE'"
          :label="t('system.oaAnnouncement.form.label.targetRole')"
        >
          <el-select
            v-model="customRoleIds"
            multiple
            filterable
            :placeholder="t('system.oaAnnouncement.form.label.targetRole')"
            style="width: 100%"
          >
            <el-option v-for="r in roleOptions" :key="r.id" :label="r.name" :value="r.id" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('system.oaAnnouncement.form.label.remarks')">
          <el-input v-model="form.remarks" type="textarea" :rows="2" />
        </el-form-item>
        <el-form-item :label="t('system.oaAnnouncement.form.label.isTop')">
          <el-switch v-model="form.is_top" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{
          t('system.oaAnnouncement.button.cancel')
        }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="submitForm">{{
          t('system.oaAnnouncement.button.confirm')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { PERMISSIONS } from '@/constants/permissions';
import { toLocalDateString, formatDateOnly, formatDateTime } from '@/utils';
import { msg } from '@/utils/message';
import { isDialogDismissal } from '@/utils/monitor';
import { ref, reactive, computed, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus } from '@element-plus/icons-vue';
import type { FormInstance, FormRules } from 'element-plus';
import {
  listOaAnnouncements,
  createOaAnnouncement,
  updateOaAnnouncement,
  deleteOaAnnouncement,
  publishOaAnnouncement,
  archiveOaAnnouncement,
  type OaAnnouncement,
} from '@/api/oa-announcement';
import { getUserList, type User } from '@/api/user';
import { getRoleList, type Role } from '@/api/role';
import { request } from '@/api/request';
import type { ApiResponse, PaginatedResponse } from '@/types/api';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/utils/permissions';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const userStore = useUserStore();
const isPhone = computed(() => width.value < 768);

const list = ref<OaAnnouncement[]>([]);
const total = ref(0);
const loading = ref(false);
const query = reactive({ page: 1, page_size: 20, status: '', announcement_type: '' });

const fetchList = async () => {
  loading.value = true;
  try {
    const res = await listOaAnnouncements({
      page: query.page,
      page_size: query.page_size,
      status: query.status || undefined,
      announcement_type: query.announcement_type || undefined,
    });
    list.value = res.data.items;
    total.value = res.data.total;
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('system.oaAnnouncement.message.fetchFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const statusTagType = (s: string) =>
  ({ DRAFT: 'info', PUBLISHED: 'success', ARCHIVED: 'warning' })[s] || 'info';
const statusLabel = (s: string) =>
  ({
    DRAFT: t('system.oaAnnouncement.option.statusDraft'),
    PUBLISHED: t('system.oaAnnouncement.option.statusPublished'),
    ARCHIVED: t('system.oaAnnouncement.option.statusArchived'),
  })[s] || s;

// ===== 弹窗 =====
const dialogVisible = ref(false);
const formRef = ref<FormInstance>();
const submitLoading = ref(false);
const form = reactive({
  id: 0,
  title: '',
  content: '',
  announcement_type: 'NOTICE',
  // 本地时区日期（避免 toISOString 取 UTC 日期在东八区凌晨错一天）
  publish_date: toLocalDateString(),
  effective_date: toLocalDateString(),
  expiry_date: '',
  remarks: '',
  is_top: false,
  visibility_scope: 'ALL',
});
const customUserIds = ref<number[]>([]);
const customDeptIds = ref<number[]>([]);
const customRoleIds = ref<number[]>([]);
const userOptions = ref<User[]>([]);
const deptOptions = ref<{ id: number; name: string }[]>([]);
const roleOptions = ref<Role[]>([]);

const rules: FormRules = {
  title: [
    { required: true, message: t('system.oaAnnouncement.message.titleRequired'), trigger: 'blur' },
  ],
  content: [
    {
      required: true,
      message: t('system.oaAnnouncement.message.contentRequired'),
      trigger: 'blur',
    },
  ],
  announcement_type: [
    { required: true, message: t('system.oaAnnouncement.message.typeRequired'), trigger: 'change' },
  ],
  publish_date: [
    {
      required: true,
      message: t('system.oaAnnouncement.message.publishDateRequired'),
      trigger: 'change',
    },
  ],
  effective_date: [
    {
      required: true,
      message: t('system.oaAnnouncement.message.effectiveDateRequired'),
      trigger: 'change',
    },
  ],
  visibility_scope: [
    {
      required: true,
      message: t('system.oaAnnouncement.message.visibilityRequired'),
      trigger: 'change',
    },
  ],
};

const openDialog = (row?: OaAnnouncement) => {
  formRef.value?.resetFields();
  customUserIds.value = [];
  customDeptIds.value = [];
  customRoleIds.value = [];
  if (row) {
    Object.assign(form, {
      id: row.id ?? 0,
      title: row.title,
      content: row.content,
      announcement_type: row.announcement_type,
      publish_date: row.publish_date,
      effective_date: row.effective_date,
      expiry_date: row.expiry_date || '',
      remarks: row.remarks || '',
      is_top: row.is_top,
      visibility_scope: row.visibility_scope,
    });
    const cfg = row.visible_scope_config;
    if (cfg?.user_ids) customUserIds.value = [...cfg.user_ids];
    if (cfg?.department_ids) customDeptIds.value = [...cfg.department_ids];
    if (cfg?.role_ids) customRoleIds.value = [...cfg.role_ids];
  } else {
    Object.assign(form, {
      id: 0,
      title: '',
      content: '',
      announcement_type: 'NOTICE',
      publish_date: toLocalDateString(),
      effective_date: toLocalDateString(),
      expiry_date: '',
      remarks: '',
      is_top: false,
      visibility_scope: 'ALL',
    });
  }
  dialogVisible.value = true;
};

const onScopeChange = () => {
  customUserIds.value = [];
  customDeptIds.value = [];
  customRoleIds.value = [];
};

const buildVisibleScopeConfig = () => {
  switch (form.visibility_scope) {
    case 'CUSTOM':
      return { user_ids: customUserIds.value };
    case 'DEPT':
      return { department_ids: customDeptIds.value };
    case 'ROLE':
      return { role_ids: customRoleIds.value };
    default:
      return null;
  }
};

const submitForm = async () => {
  const valid = await formRef.value?.validate().catch(() => false);
  if (!valid) return;
  submitLoading.value = true;
  const payload = {
    title: form.title,
    content: form.content,
    announcement_type: form.announcement_type,
    publish_date: form.publish_date,
    effective_date: form.effective_date,
    expiry_date: form.expiry_date || undefined,
    remarks: form.remarks || undefined,
    is_top: form.is_top,
    visibility_scope: form.visibility_scope,
    visible_scope_config: buildVisibleScopeConfig(),
  };
  try {
    if (form.id) {
      await updateOaAnnouncement(form.id, payload);
      ElMessage.success(t('system.oaAnnouncement.message.updateSuccess'));
    } else {
      await createOaAnnouncement(payload);
      ElMessage.success(t('system.oaAnnouncement.message.createSuccess'));
    }
    dialogVisible.value = false;
    fetchList();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('system.oaAnnouncement.message.operationFailed'));
    }
  } finally {
    submitLoading.value = false;
  }
};

const handlePublish = async (row: OaAnnouncement) => {
  try {
    await ElMessageBox.confirm(
      t('system.oaAnnouncement.message.publishConfirm'),
      t('system.oaAnnouncement.message.publishTitle'),
      {
        type: 'warning',
      }
    );
    const res = await publishOaAnnouncement(row.id!);
    const count = (res.data as { notified_count?: number })?.notified_count ?? 0;
    ElMessage.success(
      count > 0
        ? t('system.oaAnnouncement.message.publishSuccessWithCount', { count })
        : t('system.oaAnnouncement.message.publishSuccess')
    );
    fetchList();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      if (!isDialogDismissal(e))
        ElMessage.error((e as Error).message || t('system.oaAnnouncement.message.publishFailed'));
    }
  }
};

const handleArchive = async (row: OaAnnouncement) => {
  try {
    await ElMessageBox.confirm(
      t('system.oaAnnouncement.message.archiveConfirm'),
      t('system.oaAnnouncement.message.archiveTitle'),
      { type: 'warning' }
    );
    await archiveOaAnnouncement(row.id!);
    msg.success('legacyNotice10');
    fetchList();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      if (!isDialogDismissal(e))
        ElMessage.error((e as Error).message || t('system.oaAnnouncement.message.archiveFailed'));
    }
  }
};

const handleDelete = async (row: OaAnnouncement) => {
  try {
    await ElMessageBox.confirm(
      t('system.oaAnnouncement.message.deleteConfirm'),
      t('system.oaAnnouncement.message.deleteTitle'),
      {
        type: 'warning',
      }
    );
    await deleteOaAnnouncement(row.id!);
    msg.deleteOk();
    fetchList();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      if (!isDialogDismissal(e))
        ElMessage.error((e as Error).message || t('system.oaAnnouncement.message.deleteFailed'));
    }
  }
};

const fetchOptions = async () => {
  // 用户候选（/users → users:read）属辅助取数，无读权不发请求
  if (hasRoutePermission('users:read', userStore.userInfo?.permissions || [])) {
    try {
      const ures = await getUserList({ page: 1, page_size: 200 });
      userOptions.value = ures.data.users;
    } catch (error) {
      logAuxLoadFailure(t('system.oaAnnouncement.message.loadUsersFailed'), error);
    }
  }
  try {
    const rres = await getRoleList();
    // 后端 list_roles 返回 RoleListResponse { roles, total }
    roleOptions.value = rres.data.roles;
  } catch (error) {
    logAuxLoadFailure(t('system.oaAnnouncement.message.loadRolesFailed'), error);
  }
  try {
    const dres = await request.get<ApiResponse<PaginatedResponse<{ id: number; name: string }>>>(
      '/departments',
      {
        params: { page: 1, page_size: 200 },
      }
    );
    // /departments 走 define_crud_handlers! list → ApiResponse<PaginatedResponse>，数组在 data.items
    deptOptions.value = dres.data.items;
  } catch (error) {
    logAuxLoadFailure(t('system.oaAnnouncement.message.loadDeptsFailed'), error);
  }
};

onMounted(() => {
  fetchList();
  fetchOptions();
});
</script>

<style scoped>
.oa-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.oa-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.oa-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.oa-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.oa-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.oa-mobile .field-emphasis dd {
  font-weight: 500;
}

.oa-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.oa-mobile .card-actions .el-button {
  margin: 0;
}
</style>
