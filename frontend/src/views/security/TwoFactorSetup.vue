<!--
  security/TwoFactorSetup.vue - 双因素认证（拆分重构版）
  任务编号: P14 批 2 I-3 第 6 批
  拆分：540 行 → ~110 行 + 5 子组件（步骤条 + 4 步） + 2 composable + 1 工具
  行为完全保持一致（仅结构重构）
  注：路由直接引用 views/security/TwoFactorSetup.vue，组件放在子目录 two-factor/
  批次 D05 B4：接入 useI18n
-->
<template>
  <div class="two-factor-page">
    <div class="page-header">
      <h1 class="page-title">{{ t('security.twoFactorSetup.title') }}</h1>
      <el-breadcrumb separator="/">
        <el-breadcrumb-item :to="{ path: '/' }">{{
          t('security.twoFactorSetup.breadcrumb.home')
        }}</el-breadcrumb-item>
        <el-breadcrumb-item>{{
          t('security.twoFactorSetup.breadcrumb.system')
        }}</el-breadcrumb-item>
        <el-breadcrumb-item>{{
          t('security.twoFactorSetup.breadcrumb.current')
        }}</el-breadcrumb-item>
      </el-breadcrumb>
    </div>

    <el-card shadow="hover" :class="{ 'two-factor-mobile': isPhone }">
      <TwoFactorStepBar :current-step="tfa.currentStep" />

      <div class="step-wrapper">
        <TwoFactorStep1
          v-show="tfa.currentStep === 0"
          :is-enabled="tfa.isEnabled"
          :username="tfa.username"
          :setup-loading="tfa.setupLoading"
          @start-setup="tfaProc.handleStartSetup(tfa)"
        />
        <TwoFactorStep2
          v-show="tfa.currentStep === 1"
          :qr-code-data-url="tfa.qrCodeDataUrl"
          :secret-text="tfa.secretText"
          :username="tfa.username"
          @copy-secret="tfaProc.handleCopySecret(tfa)"
        />
        <TwoFactorStep3 v-show="tfa.currentStep === 2" ref="tfaStep3Ref" />
        <TwoFactorStep4
          v-show="tfa.currentStep === 3"
          :recovery-codes="tfa.recoveryCodes"
          @copy-recovery="tfaProc.handleCopyRecovery(tfa)"
          @finish="tfaProc.handleFinish"
        />
      </div>

      <div
        v-if="tfa.currentStep > 0 && tfa.currentStep < 3"
        class="step-actions"
        :class="{ 'step-actions-mobile': isPhone }"
      >
        <el-button @click="tfaProc.handlePrevStep(tfa)">
          <el-icon><ArrowLeft /></el-icon>
          {{ t('security.twoFactorSetup.button.prev') }}
        </el-button>
        <el-button v-if="tfa.currentStep < 2" type="primary" @click="tfaProc.handleNextStep(tfa)">
          {{ t('security.twoFactorSetup.button.next') }}
          <el-icon><ArrowRight /></el-icon>
        </el-button>
        <el-button v-else type="primary" :loading="tfa.enableLoading" @click="onVerify">
          {{ t('security.twoFactorSetup.button.verifyAndEnable') }}
          <el-icon><Check /></el-icon>
        </el-button>
      </div>

      <div
        v-if="tfa.currentStep === 3"
        class="step-actions"
        :class="{ 'step-actions-mobile': isPhone }"
      >
        <el-button type="primary" @click="tfaProc.handleFinish">
          {{ t('security.twoFactorSetup.button.finish') }}
          <el-icon><Check /></el-icon>
        </el-button>
      </div>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { ArrowLeft, ArrowRight, Check } from '@element-plus/icons-vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useTfa } from './two-factor/composables/useTfa';
import { useTfaProc, type TwoFactorStep3Instance } from './two-factor/composables/useTfaProc';
import TwoFactorStepBar from './two-factor/components/TwoFactorStepBar.vue';
import TwoFactorStep1 from './two-factor/components/TwoFactorStep1.vue';
import TwoFactorStep2 from './two-factor/components/TwoFactorStep2.vue';
import TwoFactorStep3 from './two-factor/components/TwoFactorStep3.vue';
import TwoFactorStep4 from './two-factor/components/TwoFactorStep4.vue';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// 业务状态
const tfa = useTfa();
const tfaProc = useTfaProc();

// TwoFactorStep3 子组件 ref（用于调其 validate() 和 setError() 方法）
const tfaStep3Ref = ref<TwoFactorStep3Instance | null>(null);

// Step 3 验证事件
const onVerify = () => tfaProc.handleVerifyAndEnable(tfa, tfaStep3Ref.value);

onMounted(() => {
  tfaProc.initOnMount();
});
</script>

<style scoped>
.two-factor-page {
  padding: 20px;
}

.page-header {
  margin-bottom: 20px;
}

.page-title {
  margin: 0 0 8px 0;
  font-size: 28px;
  font-weight: 600;
}

.step-wrapper {
  margin-top: 30px;
  min-height: 300px;
}

.step-actions {
  display: flex;
  justify-content: center;
  gap: 12px;
  margin-top: 24px;
  padding-top: 20px;
  border-top: 1px solid var(--bx-border-lighter);
}

@media (max-width: 767px) {
  .two-factor-page {
    padding: 12px;
  }
}

.two-factor-mobile :deep(.step-content) {
  padding: 20px 12px;
}

.two-factor-mobile :deep(.step-title) {
  font-size: 20px;
}

.two-factor-mobile :deep(.el-form-item) {
  display: flex;
  flex-direction: column;
  align-items: stretch;
}

.two-factor-mobile :deep(.el-form-item__content) {
  margin-left: 0 !important;
  width: 100%;
}

.two-factor-mobile :deep(.el-input),
.two-factor-mobile :deep(.el-select) {
  width: 100%;
}

.two-factor-mobile :deep(.info-row) {
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
}

.two-factor-mobile :deep(.qr-image) {
  width: 100%;
  height: auto;
  max-width: 200px;
}

.two-factor-mobile .step-actions,
.step-actions-mobile {
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 16px;
  padding-top: 16px;
}

.two-factor-mobile :deep(.step-actions .el-button),
.two-factor-mobile :deep(.action-row .el-button),
.two-factor-mobile :deep(.recovery-codes .el-button) {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
}
</style>
