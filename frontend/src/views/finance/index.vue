<!--
  finance/index.vue - 财务管理主入口（容器组件）
  ----------------------------------------------------------------
  拆分说明（2026-06-15 B3-2）：
  原 867 行"上帝组件"已拆分为以下 2 个独立 Tab 子组件，
  位于 views/finance/tabs/ 目录：

  | Tab       | 子组件                              |
  | --------- | ----------------------------------- |
  | 科目管理  | tabs/SubjectTab.vue                 |
  | 凭证管理  | tabs/VoucherTab.vue                 |

  本主入口仅承担：Tab 切换 + 公共样式。
-->
<template>
  <div class="finance-page">
    <el-tabs v-model="activeTab" @tab-change="(tab: string | number) => (activeTab = String(tab))">
      <el-tab-pane lazy :label="t('finance.index.tabSubject')" name="subject">
        <SubjectTab />
      </el-tab-pane>
      <el-tab-pane lazy :label="t('finance.index.tabVoucher')" name="voucher">
        <VoucherTab />
      </el-tab-pane>
      <el-tab-pane v-if="canReadAlertTab" lazy :label="t('finance.index.tabAlert')" name="alert">
        <FinanceAlertTab />
      </el-tab-pane>
    </el-tabs>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { hasRoutePermission } from '@/utils/permissions';
import { PERMISSIONS } from '@/constants/permissions';
import { useUserStore } from '@/store/user';
import SubjectTab from './tabs/SubjectTab.vue';
import VoucherTab from './tabs/VoucherTab.vue';
import FinanceAlertTab from './tabs/FinanceAlertTab.vue';

const { t } = useI18n({ useScope: 'global' });

const userStore = useUserStore();

// 财务预警 tab 的挂载门控（照抄 bpm/index.vue canReadMonitorFace 先例）：
// finance-alerts:read 只授财务岗，其余角色（qc_manager 等）访问 /finance 时
// 若 tab 无门控，onMounted 的 fetchAlerts 开页即 403，控制台 error 触发
// 44-role-matrix 的页面健康断言判红。
const canReadAlertTab = computed(() =>
  hasRoutePermission(PERMISSIONS.FINANCE_ALERT_READ, userStore.userInfo?.permissions || [])
);

// 当前激活的 Tab；数据懒加载由各子组件 onMounted 内部处理
const activeTab = ref('subject');
</script>

<style scoped>
.finance-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
:deep(.page-header) {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}
:deep(.page-title) {
  font-size: 20px;
  font-weight: 600;
  color: var(--bx-text-primary);
  margin: 0;
}
:deep(.filter-card) {
  margin-bottom: 20px;
}
:deep(.entry-footer) {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-top: 16px;
}
:deep(.entry-summary) {
  display: flex;
  gap: 24px;
  font-weight: 500;
}
:deep(.text-red) {
  color: var(--bx-color-danger);
}

@media (max-width: 767px) {
  .finance-page {
    padding: 12px;
  }
}
</style>
