<!--
  SecurityLogTable.vue - 登录日志表（含过滤栏 + 分页）
  拆分自 security/index.vue（P14 批 2 I-3 ）
  P9-3 批次 F 重构：移除 vue/no-mutating-props 抑制，改用本地 ref 镜像 + watch 防循环
  ：接入 useTableApi 模式（page/pageSize props + handleSearch 同步筛选条件）
  批次 D05 B4：接入 useI18n
-->
<template>
  <el-card shadow="hover" class="table-card">
    <template #header>
      <div class="card-header">
        <span>{{ t('security.logTable.title') }}</span>
        <el-form
          :inline="true"
          :model="localQuery"
          class="filter-form"
          :aria-label="t('security.logTable.ariaLabel.filterForm')"
        >
          <el-form-item :label="t('security.logTable.filter.username')">
            <el-input
              v-model="localQuery.username"
              :placeholder="t('security.logTable.placeholder.username')"
              clearable
              @clear="handleSearch"
            />
          </el-form-item>
          <el-form-item :label="t('security.logTable.filter.status')">
            <el-select
              v-model="localQuery.status"
              :placeholder="t('security.logTable.placeholder.status')"
              clearable
              @change="handleSearch"
            >
              <el-option :label="t('security.logTable.status.SUCCESS')" value="SUCCESS" />
              <el-option :label="t('security.logTable.status.FAILED')" value="FAILED" />
            </el-select>
          </el-form-item>
          <!-- 日期区间筛选已移除：后端 LoginLogQuery 无日期字段，date_range 发送即被
               Axum 静默丢弃=假筛选（时间范围过滤属后端缺口，已登记串行清单，补齐后恢复） -->
          <el-form-item>
            <el-button type="primary" @click="handleSearch">
              <el-icon><Search /></el-icon>
              {{ t('security.logTable.button.search') }}
            </el-button>
          </el-form-item>
        </el-form>
      </div>
    </template>

    <!-- 手机端：登录日志单列卡片 -->
    <section v-if="isPhone" v-loading="loading" class="security-table-mobile">
      <ul class="card-list" :aria-label="t('security.logTable.ariaLabel.table')">
        <li v-for="(row, index) in data" :key="index" class="card-item">
          <dl class="card-fields">
            <div class="field field-emphasis">
              <dt>{{ t('security.logTable.column.username') }}</dt>
              <dd>{{ row.username }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('security.logTable.column.loginType') }}</dt>
              <dd>
                <el-tag>{{ getTypeLabel(row.login_type) }}</el-tag>
              </dd>
            </div>
            <div class="field">
              <dt>{{ t('security.logTable.column.ipAddress') }}</dt>
              <dd>{{ row.ip_address }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('security.logTable.column.userAgent') }}</dt>
              <dd>{{ row.user_agent }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('security.logTable.column.status') }}</dt>
              <dd>
                <el-tag :type="getStatusType(row.status)">{{ getStatusLabel(row.status) }}</el-tag>
              </dd>
            </div>
            <div class="field">
              <dt>{{ t('security.logTable.column.failReason') }}</dt>
              <dd>{{ row.fail_reason }}</dd>
            </div>
            <div class="field">
              <dt>{{ t('security.logTable.column.loginTime') }}</dt>
              <dd>{{ row.login_time }}</dd>
            </div>
          </dl>
        </li>
      </ul>
    </section>

    <el-table
      v-if="!isPhone"
      v-loading="loading"
      :data="data"
      border
      stripe
      :aria-label="t('security.logTable.ariaLabel.table')"
    >
      <el-table-column
        type="index"
        :label="t('security.logTable.column.index')"
        width="60"
        align="center"
      />
      <el-table-column
        prop="username"
        :label="t('security.logTable.column.username')"
        width="120"
        show-overflow-tooltip
      />
      <el-table-column
        prop="login_type"
        :label="t('security.logTable.column.loginType')"
        width="100"
        align="center"
      >
        <template #default="{ row }">
          <el-tag>{{ getTypeLabel(row.login_type) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="ip_address"
        :label="t('security.logTable.column.ipAddress')"
        width="150"
        show-overflow-tooltip
      />
      <el-table-column
        prop="user_agent"
        :label="t('security.logTable.column.userAgent')"
        min-width="200"
        show-overflow-tooltip
      />
      <el-table-column
        prop="status"
        :label="t('security.logTable.column.status')"
        width="100"
        align="center"
      >
        <template #default="{ row }">
          <el-tag :type="getStatusType(row.status)">{{ getStatusLabel(row.status) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column
        prop="fail_reason"
        :label="t('security.logTable.column.failReason')"
        width="150"
        show-overflow-tooltip
      />
      <el-table-column
        prop="login_time"
        :label="t('security.logTable.column.loginTime')"
        width="180"
        align="center"
      />
    </el-table>

    <div class="pagination-container">
      <el-pagination
        v-if="!loading"
        :current-page="page"
        :page-size="pageSize"
        :total="total"
        :page-sizes="[10, 20, 50, 100]"
        layout="total, sizes, prev, pager, next, jumper"
        :aria-label="t('security.logTable.ariaLabel.pagination')"
        @update:current-page="(v: number) => emit('update:page', v)"
        @update:page-size="(v: number) => emit('update:page-size', v)"
      />
    </div>
  </el-card>
</template>

<script setup lang="ts">
import { reactive, computed } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import {
  SECURITY_LOGIN_STATUS_LABELS,
  SECURITY_LOGIN_TYPE_LABELS,
  labelKeyOf,
  type SecurityCodeLabel,
} from '@/constants/security-code-labels';
import { Search } from '@element-plus/icons-vue';
import type { LoginLog } from '@/api/security';
import { getStatusType } from '../composables/secFmts';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// ：queryParams 类型放宽为 Record<string, unknown>（兼容 useTableApi）
const props = defineProps<{
  data: LoginLog[];
  loading: boolean;
  total: number;
  page: number;
  pageSize: number;
  queryParams: Record<string, unknown>;
}>();

const emit = defineEmits<{
  fetch: [];
  'update:page': [value: number];
  'update:page-size': [value: number];
  'update:queryParams': [value: Record<string, unknown>];
}>();

// 本地查询条件（筛选字段，不含分页参数；date_range 已随后端契约核实移除）
const localQuery = reactive<{
  username: string;
  status: string;
}>({
  username: (props.queryParams.username as string) ?? '',
  status: (props.queryParams.status as string) ?? '',
});

// 登录类型/状态码 → 本地化标签。词表在 constants/security-code-labels（键路径字面量登记，
// 动态拼接会被 check-i18n 判成孤儿键）；未登记码值回落显示原码，不把整串键名抛给用户。
const localizeOrCode = (table: readonly SecurityCodeLabel[], code: string) => {
  const key = labelKeyOf(table, code);
  return key ? t(key) : code || '—';
};
const getTypeLabel = (type: string) => localizeOrCode(SECURITY_LOGIN_TYPE_LABELS, type);
const getStatusLabel = (status: string) => localizeOrCode(SECURITY_LOGIN_STATUS_LABELS, status);

/** 搜索：先同步筛选条件到父组件，再触发加载 */
const handleSearch = () => {
  emit('update:queryParams', { ...localQuery });
  emit('fetch');
};
</script>

<style scoped>
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.filter-form {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.pagination-container {
  display: flex;
  justify-content: flex-end;
  margin-top: 20px;
}

.security-table-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.security-table-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.security-table-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.security-table-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.security-table-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.security-table-mobile .field-emphasis dd {
  font-weight: 500;
}

.security-table-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.security-table-mobile .card-actions .el-button {
  margin: 0;
}
</style>
