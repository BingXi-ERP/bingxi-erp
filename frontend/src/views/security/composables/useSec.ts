// security 主业务 composable
// 拆分自 security/index.vue（P14 批 2 I-3 ）
// 业务领域：登录安全（stats + loginLogs + lockedAccounts + securityAlerts + 过滤/分页）
// ：loginLogs 接入 useTableApi，lockedAccounts/securityAlerts 保持原样（无分页）
import { reactive, ref } from 'vue';
import { getSecurityStats, getLockedAccountList, getSecurityAlertList } from '@/api/security';
import type { LoginLog, LockedAccount, SecurityAlert } from '@/api/security';
import { logAuxLoadFailure } from '@/utils/logger';
import { useTableApi } from '@/composables/useTableApi';
import { i18n } from '@/i18n';

const t = i18n.global.t.bind(i18n.global);

/**
 * 统计卡视图模型：由三个端点装配。锁定与告警两卡是各自端点返回数组的条数，
 * /security/stats 只出登录口径的四个键，不含这两个键。
 */
export interface SecurityStatCards {
  todayLogins: number;
  todayFailures: number;
  lockedAccounts: number;
  securityAlerts: number;
}

/** security 主业务 composable（返回 reactive 包装的字段，父组件可直接 .字段 解包） */
export const useSec = () => {
  // 统计数据：键名逐字面对齐 /security/stats 出参，卡片文案按登录口径取数。
  // 锁定/告警两卡是各自端点返回数组的条数，stats 端点不产出这两个键。
  const stats = reactive<SecurityStatCards>({
    todayLogins: 0,
    todayFailures: 0,
    lockedAccounts: 0,
    securityAlerts: 0,
  });

  // 登录日志 - 接入 useTableApi（）
  const {
    data: loginLogs,
    total,
    loading,
    page,
    pageSize,
    queryParams,
    refresh: getLoginLogs,
  } = useTableApi<LoginLog>({
    url: '/login-logs',
    // 后端该端点以 json! 手拼 {items,total,page,page_size}，键集与统一
    // PaginatedResponse 一致，故显式钉 listKey 取 items。
    listKey: 'items',
    // LoginLogQuery 仅 {user_id,username,status,page,page_size}：原 date_range 后端不读
    // （时间范围过滤属后端缺口，已登记串行清单），筛选控件与参数一并移除
    defaultParams: { username: '', status: '' },
    onError: (err: unknown) => logAuxLoadFailure(t('security.message.logLoginLogsFailed'), err),
  });

  // 锁定账户
  const lockLoading = ref(false);
  const lockedAccounts = ref<LockedAccount[]>([]);

  // 安全告警
  const alertLoading = ref(false);
  const securityAlerts = ref<SecurityAlert[]>([]);

  /**
   * 获取统计数据：/security/stats 出 total_login_attempts/successful_logins/
   * failed_logins/success_rate。卡面「今日登录次数」取成功登录数——失败的几次
   * 已计入「今日失败次数」，若两卡都取尝试数就会把失败重复计数。
   */
  const getStats = async () => {
    try {
      const res = await getSecurityStats();
      if (res.data) {
        stats.todayLogins = res.data.successful_logins;
        stats.todayFailures = res.data.failed_logins;
      }
    } catch (error) {
      logAuxLoadFailure(t('security.message.logStatsFailed'), error);
    }
  };

  // 获取锁定账户
  const getLockedAccounts = async () => {
    lockLoading.value = true;
    try {
      const res = await getLockedAccountList();
      lockedAccounts.value = res.data || [];
      stats.lockedAccounts = lockedAccounts.value.length;
    } catch (error) {
      logAuxLoadFailure(t('security.message.logLockedAccountsFailed'), error);
    } finally {
      lockLoading.value = false;
    }
  };

  // 获取安全告警
  const getSecurityAlerts = async () => {
    alertLoading.value = true;
    try {
      const res = await getSecurityAlertList();
      securityAlerts.value = res.data || [];
      stats.securityAlerts = securityAlerts.value.length;
    } catch (error) {
      logAuxLoadFailure(t('security.message.logAlertsFailed'), error);
    } finally {
      alertLoading.value = false;
    }
  };

  return reactive({
    stats,
    // 登录日志（useTableApi 管理）
    loginLogs,
    total,
    loading,
    page,
    pageSize,
    queryParams,
    getLoginLogs,
    // 锁定账户
    lockLoading,
    lockedAccounts,
    // 安全告警
    alertLoading,
    securityAlerts,
    // 方法
    getStats,
    getLockedAccounts,
    getSecurityAlerts,
  });
};
