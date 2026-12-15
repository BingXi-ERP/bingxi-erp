<template>
  <el-tag
    :class="colorKey ? `bx-state-${colorKey}` : undefined"
    :type="type"
    :size="size"
    :effect="effect"
  >
    <slot />
  </el-tag>
</template>

<script setup lang="ts">
/**
 * 状态标签：Element Plus 原生 5 种 type 不足以区分同域多状态，
 * 通过 colorKey 绑定 --bx-state-* token 实现每状态独立色。
 * 未传 colorKey 时退化为原生 el-tag（兼容既有调用）。
 */
withDefaults(
  defineProps<{
    colorKey?: string;
    type?: 'success' | 'warning' | 'info' | 'primary' | 'danger' | '';
    size?: 'large' | 'default' | 'small';
    effect?: 'light' | 'dark' | 'plain';
  }>(),
  { type: 'info', size: 'small', effect: 'light' }
);
</script>
