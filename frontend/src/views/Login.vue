<!--
  登录页
  - 支持登录失败后展示账号锁定信息（红色 alert + 倒计时）
  - 用户名输入框失焦时可预检查账号锁定状态
  - 调 GET /security/lock-status?username=xxx
-->
<template>
  <div class="login-container">
    <div class="login-backdrop" aria-hidden="true">
      <span class="backdrop-orb backdrop-orb--a"></span>
      <span class="backdrop-orb backdrop-orb--b"></span>
      <span class="backdrop-orb backdrop-orb--c"></span>
      <span class="backdrop-grid"></span>
    </div>
    <div class="login-card">
      <div class="login-head">
        <span class="login-logo-wrap">
          <img class="login-brand" :src="brandLogo" alt="" />
        </span>
        <!-- 产品标题，文案走 i18n，与品牌 logo 同属登录头部 -->
        <h2 class="login-title">{{ $t('login.subtitle') }}</h2>
      </div>

      <!-- 账号锁定提示（红色 alert + 倒计时） -->
      <el-alert
        v-if="lockInfo.isLocked"
        :title="$t('login.lockedAlert', { minutes: lockInfo.remainingMinutes })"
        type="error"
        :closable="false"
        show-icon
        class="lock-alert"
      >
        <template #default>
          <div class="lock-content">
            <div>{{ $t('login.failedAttempts', { count: lockInfo.failedAttempts }) }}</div>
            <div v-if="lockInfo.remainingMinutes > 0" class="lock-countdown">
              {{
                $t('login.remainingTime', {
                  minutes: lockInfo.remainingMinutes,
                  seconds: lockInfo.remainingSeconds,
                })
              }}
            </div>
          </div>
        </template>
      </el-alert>

      <!-- 表单可访问性：role=form 与 aria-label 供屏幕阅读器识别表单用途 -->
      <el-form
        ref="formRef"
        :model="loginForm"
        :rules="rules"
        role="form"
        :aria-label="$t('login.formLabel')"
        @submit.prevent="handleLogin"
      >
        <!-- 字段级 aria-label：无可见 label 时屏幕阅读器仍可朗读字段用途 -->
        <el-form-item prop="username" :aria-label="$t('login.username')">
          <el-input
            v-model="loginForm.username"
            :placeholder="$t('login.username')"
            :aria-label="$t('login.username')"
            prefix-icon="User"
            size="large"
            @blur="handleUsernameBlur"
          />
        </el-form-item>
        <el-form-item prop="password" :aria-label="$t('login.password')">
          <el-input
            v-model="loginForm.password"
            type="password"
            :placeholder="$t('login.password')"
            :aria-label="$t('login.password')"
            prefix-icon="Lock"
            size="large"
            show-password
            @keyup.enter="handleLogin"
          />
        </el-form-item>
        <!-- P1-08-1 修复：用户协议与隐私政策勾选，满足《个人信息保护法》第 14 条同意要求 -->
        <el-form-item prop="agreedToTerms">
          <el-checkbox v-model="loginForm.agreedToTerms" size="default">
            <span class="terms-text">
              {{ $t('login.agreeTo') }}
              <router-link to="/terms" target="_blank" class="terms-link">{{
                $t('login.userAgreement')
              }}</router-link>
              {{ $t('login.and') }}
              <router-link to="/privacy" target="_blank" class="terms-link">{{
                $t('login.privacyPolicy')
              }}</router-link>
            </span>
          </el-checkbox>
        </el-form-item>
        <el-form-item class="submit-item">
          <el-button
            class="submit-btn"
            type="primary"
            size="large"
            :loading="loading"
            :disabled="lockInfo.isLocked"
            @click="handleLogin"
          >
            {{ $t('login.submit') }}
          </el-button>
        </el-form-item>
      </el-form>
    </div>
  </div>
</template>

<script setup lang="ts">
import { reactive, ref, onUnmounted } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import { useUserStore } from '@/store/user';
import { checkLockStatus } from '@/api/security';
import { logger } from '@/utils/logger';
// 品牌图形资产（透明版，登录卡片底色随主题变，白底图会露出方块）
import brandLogo from '@/assets/logo.png';
// 移动端首装免配置，连续凭证失败计数与壳内回弹判定单点收在 utils/login-failure.ts
import {
  clearLoginFailure,
  invokeReopenGateway,
  recordLoginFailure,
  shouldReopenGateway,
} from '@/utils/login-failure';

const router = useRouter();
const route = useRoute();
const userStore = useUserStore();
/* 批次 23 v5 P0-1：useScope: 'global' 确保读取根 i18n messages（资源在 i18n/index.ts 全局注册） */
const { t } = useI18n({ useScope: 'global' });

const formRef = ref<FormInstance>();
const loading = ref(false);

const loginForm = reactive({
  username: '',
  password: '',
  agreedToTerms: false,
});

const rules: FormRules = {
  /* 批次 23 v5 P0-1：校验提示走 i18n。注意 rules 在 setup 初始化时一次性求值，切换语言后不会自动刷新；
     如需动态响应语言切换，可将 message 改为函数形式，留作后续迭代优化。 */
  username: [{ required: true, message: t('login.usernameRequired'), trigger: 'blur' }],
  password: [{ required: true, message: t('login.passwordRequired'), trigger: 'blur' }],
  // P1-08-1：用户协议勾选校验
  agreedToTerms: [
    {
      validator: (_rule, value, callback) => {
        if (!value) {
          callback(new Error(t('login.pleaseAgreeToTerms')));
        } else {
          callback();
        }
      },
      trigger: 'change',
    },
  ],
};

/** 账号锁定信息 */
const lockInfo = reactive({
  isLocked: false,
  failedAttempts: 0,
  remainingMinutes: 0,
  remainingSeconds: 0,
  maxAttempts: 5,
  lockEndAt: 0, // 时间戳
});

/** 倒计时定时器 */
let countdownTimer: number | null = null;

/**
 * 处理账号锁定状态：设置 isLocked + 启动倒计时
 */
const applyLockStatus = (status: {
  is_locked: boolean;
  failed_attempts: number;
  locked_until: string | null;
  max_attempts: number;
}) => {
  if (status.is_locked && status.locked_until) {
    const endTime = new Date(status.locked_until).getTime();
    const now = Date.now();
    if (endTime > now) {
      lockInfo.isLocked = true;
      lockInfo.failedAttempts = status.failed_attempts;
      lockInfo.maxAttempts = status.max_attempts;
      lockInfo.lockEndAt = endTime;
      startCountdown();
    } else {
      // 已过期，清空锁定状态
      clearLockInfo();
    }
  } else {
    clearLockInfo();
  }
};

/** 清空锁定信息 */
const clearLockInfo = () => {
  lockInfo.isLocked = false;
  lockInfo.failedAttempts = 0;
  lockInfo.remainingMinutes = 0;
  lockInfo.remainingSeconds = 0;
  lockInfo.lockEndAt = 0;
  if (countdownTimer !== null) {
    window.clearInterval(countdownTimer);
    countdownTimer = null;
  }
};

/** 启动倒计时 */
const startCountdown = () => {
  if (countdownTimer !== null) {
    window.clearInterval(countdownTimer);
  }
  const update = () => {
    const remainMs = lockInfo.lockEndAt - Date.now();
    if (remainMs <= 0) {
      clearLockInfo();
      ElMessage.info(t('login.unlocked'));
      return;
    }
    lockInfo.remainingMinutes = Math.floor(remainMs / 60000);
    lockInfo.remainingSeconds = Math.floor((remainMs % 60000) / 1000);
  };
  update();
  countdownTimer = window.setInterval(update, 1000);
};

/**
 * 用户名输入框失焦：预检查账号是否已被锁定
 */
const handleUsernameBlur = async () => {
  if (!loginForm.username || loginForm.username.length < 3) return;
  try {
    const res = await checkLockStatus(loginForm.username);
    if (res.data) {
      applyLockStatus(res.data);
    }
  } catch (error) {
    // 检查失败不影响主流程
    logger.warn(`${t('login.precheckLockStatusFailed')}:`, error);
  }
};

/**
 * 批次 22 v5 P0-2 修复：安全重定向白名单校验
 *
 * 防止 Open Redirect 漏洞：登录跳转参数 redirect 若被攻击者构造为
 * 外部站点（如 //evil.com）或 javascript: 协议，可在登录后被引导至恶意站点。
 * 本函数仅允许以单个 / 开头的相对路径，拒绝绝对 URL、协议相对 URL、反斜杠路径。
 *
 * @param raw 原始 redirect 参数（通常来自 route.query.redirect）
 * @returns 安全的内部跳转路径
 */
function safeRedirect(raw: unknown): string {
  if (typeof raw !== 'string' || !raw) return '/';
  if (/^(https?:)?\/\//i.test(raw)) return '/';
  if (/^\\\\/i.test(raw)) return '/';
  if (!raw.startsWith('/')) return '/';
  if (raw.startsWith('//') || raw.startsWith('/\\')) return '/';
  return raw;
}

async function handleLogin() {
  const form = formRef.value;
  if (!form) return;

  await form.validate(async valid => {
    if (!valid) return;
    if (lockInfo.isLocked) {
      ElMessage.warning(t('login.lockedAlert', { minutes: lockInfo.remainingMinutes }));
      return;
    }

    loading.value = true;
    try {
      const loginResult = await userStore.login(loginForm);

      // FE-P-2 修复（2026-06-26 第二次审计第二优先级）：
      // permissions 已在 userStore.login() 中合并到 userInfo，
      // v-permission 指令直接从 userStore.userInfo.permissions 读取字符串数组判断。
      // 原 permissionStore 写入路径是死代码（无读取方），已移除。

      // 登录成功清空锁定提示与连续失败计数（计数口径见 utils/login-failure.ts）
      clearLockInfo();
      clearLoginFailure();
      ElMessage.success(t('login.success'));

      // 批次 198 P0-2：密码过期引导改密（后端 password_expired=true 表示超过 90 天未修改）
      // 批次 389 FE-P2-3：密码过期文案改用 i18n（passwordExpired* 系列 key）
      if (loginResult?.password_expired) {
        ElMessageBox.confirm(t('login.passwordExpiredMessage'), t('login.passwordExpiredTitle'), {
          confirmButtonText: t('login.passwordExpiredConfirm'),
          cancelButtonText: t('login.passwordExpiredLater'),
          type: 'warning',
        })
          .then(() => {
            router.push({ path: '/system/security' });
          })
          .catch(() => {
            // 用户选择稍后提醒，仍允许进入系统（不阻塞业务），但日志已记录
            const redirect = safeRedirect(route.query.redirect);
            router.push(redirect);
          });
        return;
      }

      // 批次 22 v5 P0-2：使用 safeRedirect 校验跳转目标，防止 Open Redirect
      const redirect = safeRedirect(route.query.redirect);
      router.push(redirect);
    } catch (error: unknown) {
      // 批次 98 P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
      // 登录凭证错误统一呈现为友好中文：后端 401 不泄露用户名是否存在，也绝不显示 axios 裸串。
      // 其余错误（429 账号锁定 / 网络 / 5xx）已由 request.ts 拦截器按后端文案提示，此处不重复弹窗。
      const status = (error as { response?: { status?: number } }).response?.status;
      if (status === 401 || status === undefined || status === 0) {
        // 凭证不对与服务器不可达都算一次连接失败，同 host 计满 5 次才回卡页重填地址，
        // 一次失败不催用户重配。401 在此给友好文案，无响应与网络错的提示由请求层统一给，
        // 此处不重复弹窗。Web 端无壳桥时只计数不跳转。
        if (status === 401) {
          ElMessage.error(t('login.failed'));
        }
        const record = recordLoginFailure(window.location.origin);
        if (shouldReopenGateway(record)) {
          clearLoginFailure();
          invokeReopenGateway();
        }
      }
      // 登录瀑布修复：删除 catch 内 refreshLockStatus 调用
      // 原因：login 401 → catch → refreshLockStatus → lock-status 401 → refreshLockStatus 循环
      // lock-status 匿名预检已由后端 P1.2 修复，blur 预检保留即可
    } finally {
      loading.value = false;
    }
  });
}

/** 组件卸载时清理定时器 */
onUnmounted(() => {
  if (countdownTimer !== null) {
    window.clearInterval(countdownTimer);
    countdownTimer = null;
  }
});
</script>

<style scoped>
.login-container {
  /* 整屏容器按安全区避让，沉浸布局下登录卡不被状态栏与导航条压住，
     vh 行在前兜底旧内核，dvh 行在后在认识它的内核上生效，变量口径见 theme.css */
  box-sizing: border-box;
  position: relative;
  overflow: hidden;
  height: 100vh;
  height: 100dvh;
  padding: var(--bx-safe-top) var(--bx-safe-right) var(--bx-safe-bottom) var(--bx-safe-left);
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
}

/* 氛围背景层：冷暖光斑缓慢漂移 + 呼吸 + 细网格平移，纯装饰、不参与交互与可达性。
   年轻化动效讲究「克制的有生命感」——时长 18~26s、低幅度、交错相位，不抢表单焦点；
   全程用 transform（GPU 合成），并遵循 prefers-reduced-motion 降级为静态。 */
.login-backdrop {
  position: absolute;
  inset: 0;
  pointer-events: none;
  overflow: hidden;
}
.backdrop-orb {
  position: absolute;
  border-radius: 50%;
  /* 光斑与紫蓝底拉开冷暖对比才看得见；blur 56px + opacity 0.7 留住色块边界。 */
  filter: blur(56px);
  opacity: 0.7;
  will-change: transform;
}
.backdrop-orb--a {
  width: 420px;
  height: 420px;
  top: -120px;
  left: -80px;
  /* 暖粉（互补色） */
  background: var(--bx-gradient-warm-start);
  animation: orb-drift-a 22s ease-in-out infinite alternate;
}
.backdrop-orb--b {
  width: 520px;
  height: 520px;
  right: -140px;
  bottom: -160px;
  /* 青色（互补色） */
  background: var(--bx-gradient-cool-end);
  animation: orb-drift-b 26s ease-in-out infinite alternate;
}
.backdrop-orb--c {
  width: 280px;
  height: 280px;
  top: 8%;
  right: 12%;
  /* 青绿小光斑：三点构图，打破对角单调 */
  background: var(--bx-gradient-success-start);
  opacity: 0.45;
  animation: orb-drift-c 18s ease-in-out infinite alternate;
}
.backdrop-grid {
  position: absolute;
  inset: -48px;
  background-image:
    linear-gradient(to right, rgba(255, 255, 255, 0.08) 1px, transparent 1px),
    linear-gradient(to bottom, rgba(255, 255, 255, 0.08) 1px, transparent 1px);
  background-size: 48px 48px;
  mask-image: radial-gradient(ellipse at center, #000 30%, transparent 75%);
  animation: grid-pan 30s linear infinite;
}

/* 光斑漂移：小幅位移 + 轻微缩放（呼吸），alternate 往返避免跳帧。 */
@keyframes orb-drift-a {
  0% {
    transform: translate3d(0, 0, 0) scale(1);
  }
  100% {
    transform: translate3d(60px, 40px, 0) scale(1.12);
  }
}
@keyframes orb-drift-b {
  0% {
    transform: translate3d(0, 0, 0) scale(1);
  }
  100% {
    transform: translate3d(-70px, -50px, 0) scale(1.08);
  }
}
@keyframes orb-drift-c {
  0% {
    transform: translate3d(0, 0, 0) scale(1);
  }
  100% {
    transform: translate3d(-40px, 60px, 0) scale(1.15);
  }
}
/* 网格缓慢平移，制造空间流动感；inset -48px 保证平移中不露边。 */
@keyframes grid-pan {
  0% {
    transform: translate3d(0, 0, 0);
  }
  100% {
    transform: translate3d(-48px, -48px, 0);
  }
}

/* 无障碍：减少动效偏好下全部静止，保留静态背景层次。 */
@media (prefers-reduced-motion: reduce) {
  .backdrop-orb,
  .backdrop-grid {
    animation: none !important;
  }
}

.login-card {
  position: relative;
  width: 420px;
  /* 手机竖屏自适应：max-width 防止溢出小屏 */
  max-width: calc(100vw - 32px);
  padding: 40px 36px 32px;
  background: rgba(255, 255, 255, 0.92);
  backdrop-filter: blur(18px) saturate(140%);
  border: 1px solid rgba(255, 255, 255, 0.6);
  border-radius: 20px;
  box-shadow:
    0 24px 60px -16px rgba(15, 23, 42, 0.35),
    0 2px 8px rgba(15, 23, 42, 0.08);
}

/* 窄屏收缩卡片留白，保证表单可用 */
@media (max-width: 480px) {
  .login-card {
    padding: 28px 20px 24px;
    border-radius: 16px;
  }
}

.login-head {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  margin-bottom: 28px;
}
.login-logo-wrap {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 64px;
  height: 64px;
  border-radius: 18px;
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
  box-shadow: 0 8px 20px -6px var(--bx-gradient-end);
}
.login-brand {
  display: block;
  width: 40px;
  height: 40px;
}
.login-title {
  margin: 0;
  text-align: center;
  font-size: var(--bx-font-size-lg);
  font-weight: 600;
  letter-spacing: 0.01em;
  color: var(--bx-text-primary);
}

.lock-alert {
  margin-bottom: 16px;
}
.lock-content {
  font-size: var(--bx-font-size-sm);
  line-height: 1.6;
}
.lock-countdown {
  margin-top: 4px;
  color: var(--bx-color-danger);
  font-weight: 500;
}

.submit-item {
  margin-bottom: 0;
}
.submit-btn {
  width: 100%;
  height: 44px;
  border-radius: 10px;
  font-size: var(--bx-font-size-md);
  font-weight: 600;
  letter-spacing: 0.02em;
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
  border: none;
  box-shadow: 0 8px 18px -8px var(--bx-gradient-end);
  transition:
    transform 0.15s ease,
    box-shadow 0.15s ease,
    filter 0.15s ease;
}
.submit-btn:not(.is-disabled):hover {
  filter: brightness(1.06);
  box-shadow: 0 12px 22px -8px var(--bx-gradient-end);
  transform: translateY(-1px);
}
.submit-btn:not(.is-disabled):active {
  transform: translateY(0);
}

.terms-text {
  font-size: var(--bx-font-size-sm);
  color: var(--bx-text-regular);
}
.terms-link {
  color: var(--bx-color-primary);
  text-decoration: none;
}
.terms-link:hover {
  text-decoration: underline;
}
</style>
