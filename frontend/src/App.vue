<template>
  <el-config-provider :locale="elementLocale">
    <ErrorBoundary :report="true">
      <router-view :aria-label="t('app.pageAriaLabel')" />
    </ErrorBoundary>
  </el-config-provider>
</template>

<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import zhCn from 'element-plus/es/locale/lang/zh-cn';
import en from 'element-plus/es/locale/lang/en';
import ErrorBoundary from '@/components/ErrorBoundary.vue';
import { getCurrentLocale } from '@/i18n';

const { t } = useI18n({ useScope: 'global' });
// Element Plus locale 跟随 i18n 切换（原 main.ts 只在启动时设一次，语言切换后不更新）
const elementLocale = computed(() => (getCurrentLocale() === 'en-US' ? en : zhCn));

// V15 P2 20.12-C：浏览器空闲时预加载常用页面 chunk，减少路由切换延迟
onMounted(() => {
  const preload = () => {
    // 常用路由懒加载模块预取（失败静默忽略）
    import('./views/Dashboard.vue').catch(e =>
      console.warn('[App] 预热 import 失败:', String(e).slice(0, 120))
    );
    import('./views/custom-orders/list.vue').catch(e =>
      console.warn('[App] 预热 import 失败:', String(e).slice(0, 120))
    );
    import('./views/sales-contract/index.vue').catch(e =>
      console.warn('[App] 预热 import 失败:', String(e).slice(0, 120))
    );
  };
  if (typeof requestIdleCallback === 'function') {
    requestIdleCallback(preload, { timeout: 3000 });
  } else {
    setTimeout(preload, 1000);
  }
});
</script>

<style>
body {
  margin: 0;
  padding: 0;
  font-family: var(--bx-font-family);
  font-size: var(--bx-font-size-sm);
  line-height: var(--bx-line-height-base);
  color: var(--bx-text-primary);
  background: var(--bx-bg-page);
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}

/* V15 P3 Touch targets: 移动端按钮最小点击区域 ≥ 44px（WCAG 2.5.5） */
@media (pointer: coarse) {
  .el-button--small {
    min-height: 44px;
    min-width: 44px;
  }
}
</style>
