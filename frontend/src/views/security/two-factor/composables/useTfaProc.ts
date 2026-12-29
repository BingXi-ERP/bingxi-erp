// TwoFactorSetup 业务流程 composable
// 拆分自 security/TwoFactorSetup.vue（P14 批 2 I-3 ）
// 业务领域：双因素认证（启动设置 / 上下步 / 复制密钥 / 验证并启用 / 生成恢复码 / 复制恢复码 / 完成）
// 注：Step 3 验证流程中通过 TwoFactorStep3 的 ref 调其 validate() 获取 token
// 行为完全保持一致（仅结构重构）
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ElMessage } from 'element-plus';
import { msg } from '@/utils/message';
import { useRouter } from 'vue-router';
import { setupTotp, enableTotp, generateRecoveryCodes } from '@/api/auth';
import { useUserStore } from '@/store/user';
import { logger } from '@/utils/logger';
import { i18n } from '@/i18n';

const t = i18n.global.t.bind(i18n.global);

/** TwoFactorStep3 子组件暴露的接口（defineExpose 提供的 validate/setError 方法） */
export interface TwoFactorStep3Instance {
  validate: () => Promise<{ valid: boolean; token: string }>;
  setError: (msg: string) => void;
  clearError: () => void;
}

/**   P2-1 修复：定义 TFA 主状态接口，替代 tfa: any */
export interface TfaState {
  currentStep: number;
  setupLoading: boolean;
  qrCodeDataUrl: string;
  secretText: string;
  enableLoading: boolean;
  recoveryCodes: string[];
  isEnabled: boolean;
  username: string;
}

/** TwoFactorSetup 业务流程 composable */
export const useTfaProc = () => {
  const router = useRouter();
  const userStore = useUserStore();

  // 启动设置：调 GET /auth/totp/setup
  const handleStartSetup = async (tfa: TfaState) => {
    tfa.setupLoading = true;
    try {
      const res = await setupTotp();
      if (res.data) {
        tfa.qrCodeDataUrl = res.data.qr_code;
        tfa.secretText = res.data.secret;
        tfa.currentStep = 1;
      } else {
        msg.error('loadTfaSettingsFailed');
      }
    } catch (error) {
      logger.error(t('security.message.logTfaSetupFailed'), error);
    } finally {
      tfa.setupLoading = false;
    }
  };

  // 上一步
  const handlePrevStep = (tfa: TfaState) => {
    if (tfa.currentStep > 0) {
      tfa.currentStep -= 1;
    }
  };

  // 下一步
  const handleNextStep = (tfa: TfaState) => {
    if (tfa.currentStep < 3) {
      tfa.currentStep += 1;
    }
  };

  // 复制密钥到剪贴板
  const handleCopySecret = async (tfa: TfaState) => {
    try {
      await navigator.clipboard.writeText(tfa.secretText);
      msg.success('secretKeyCopied');
    } catch (error) {
      if (!isGlobalErrorShown(error)) {
        msg.error('copyFailed');
      }
    }
  };

  // 验证并启用：调 POST /auth/totp/enable
  // 通过 tfaStep3Ref 调 TwoFactorStep3 的 validate 方法获取 token
  const handleVerifyAndEnable = async (
    tfa: TfaState,
    tfaStep3Ref?: TwoFactorStep3Instance | null
  ) => {
    if (!tfaStep3Ref) {
      msg.error('formNotReady');
      return;
    }
    const { valid, token } = await tfaStep3Ref.validate();
    if (!valid) return;
    tfa.enableLoading = true;
    try {
      const res = await enableTotp(token);
      if (res.code === 200 || res.code === 0) {
        ElMessage.success(res.message || msg.translate('tfaEnabledSuccess'));
        //  P2-12 修复：原客户端生成占位恢复码（Math.random 非密码学安全且服务端无记录），
        // 改为调用服务端 API 获取恢复码（服务端使用密码学安全随机源生成并存储哈希）
        try {
          const codesRes = await generateRecoveryCodes();
          tfa.recoveryCodes = codesRes.data || [];
        } catch (e) {
          logger.error(t('security.message.logRecoveryCodesFailed'), e);
          msg.warning('tfaEnabledButRecoveryCodesFailed');
          tfa.recoveryCodes = [];
        }
        // 刷新用户信息，确保 is_totp_enabled 同步
        try {
          await userStore.fetchUserInfo();
        } catch (e) {
          logger.warn(t('security.message.logRefreshUserFailed'), e);
        }
        tfa.currentStep = 3;
      } else {
        // 将错误传给 TwoFactorStep3（接口已扩展 setError，直接调用）
        if (tfaStep3Ref && typeof tfaStep3Ref.setError === 'function') {
          tfaStep3Ref.setError(res.message || msg.translate('verifyFailedRetry'));
        } else {
          ElMessage.error(res.message || msg.translate('verifyFailedRetry'));
        }
      }
    } catch (error: unknown) {
      //   P2-1 修复：catch (error: any) 改为 unknown + 类型守卫
      logger.error(t('security.message.logTotpVerifyFailed'), error);
      const errMsg = error instanceof Error ? error.message : String(error);
      if (tfaStep3Ref && typeof tfaStep3Ref.setError === 'function') {
        tfaStep3Ref.setError(errMsg || msg.translate('verifyFailedCheckToken'));
      } else {
        if (!isGlobalErrorShown(error)) {
          ElMessage.error(errMsg || msg.translate('verifyFailedCheckToken'));
        }
      }
    } finally {
      tfa.enableLoading = false;
    }
  };

  // 复制恢复码
  const handleCopyRecovery = async (tfa: TfaState) => {
    try {
      await navigator.clipboard.writeText(tfa.recoveryCodes.join('\n'));
      msg.success('recoveryCodesCopied');
    } catch (error) {
      if (!isGlobalErrorShown(error)) {
        msg.error('copyFailed');
      }
    }
  };

  // 完成：返回个人中心
  const handleFinish = () => {
    router.push('/system/profile');
  };

  // 页面加载时若用户已启用 2FA，停留在 Step 1 展示状态
  const initOnMount = () => {
    if (!userStore.userInfo) {
      // 触发一次获取，确保 is_totp_enabled 字段存在
      userStore
        .fetchUserInfo()
        .catch(e => logger.warn(t('security.message.logFetchUserFailed'), e));
    }
  };

  return {
    handleStartSetup,
    handlePrevStep,
    handleNextStep,
    handleCopySecret,
    handleVerifyAndEnable,
    handleCopyRecovery,
    handleFinish,
    initOnMount,
  };
};
