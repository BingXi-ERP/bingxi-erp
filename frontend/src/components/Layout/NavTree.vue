<template>
  <template v-for="node in nodes" :key="node.kind === 'leaf' ? node.path : node.key">
    <el-menu-item v-if="isLeaf(node) && canAccess(node.path)" role="menuitem" :index="node.path">
      <el-icon v-if="mode === 'rail'"><component :is="icons.HomeFilled" /></el-icon>
      <span>{{ t(node.labelKey) }}</span>
    </el-menu-item>
    <!-- rail 模式：一级分组渲染为可点选项（不展开子树），点选切换当前组，二级菜单在顶部横排 -->
    <el-menu-item
      v-else-if="!isLeaf(node) && groupVisible(node) && mode === 'rail'"
      :index="`group::${node.key}`"
      role="menuitem"
      :aria-expanded="activeGroupKey === node.key"
    >
      <el-icon v-if="node.icon"><component :is="icons[node.icon]" /></el-icon>
      <span>{{ t(node.labelKey) }}</span>
    </el-menu-item>
    <el-sub-menu
      v-else-if="!isLeaf(node) && groupVisible(node)"
      :index="node.key"
      role="menuitem"
      aria-haspopup="true"
      :aria-expanded="isOpen ? isOpen(node.key) : false"
    >
      <template #title>
        <el-icon v-if="node.icon"><component :is="icons[node.icon]" /></el-icon>
        <span>{{ t(node.labelKey) }}</span>
      </template>
      <NavTree
        :nodes="node.children"
        :can-access="canAccess"
        :is-open="isOpen"
        :mode="mode"
        :active-group-key="activeGroupKey"
      />
    </el-sub-menu>
  </template>
</template>

<script setup lang="ts">
import type { Component } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElIcon, ElMenuItem, ElSubMenu } from 'element-plus';
import {
  Bell,
  Box,
  CircleCheck,
  Cpu,
  HomeFilled,
  MagicStick,
  Money,
  Sell,
  Setting,
  ShoppingCart,
} from '@element-plus/icons-vue';
import type { NavGroup, NavIcon, NavLeaf, NavNode } from '@/config/navigation';

/**
 * 递归渲染 `config/navigation.ts` 的导航树。
 * mode='tree'（默认）：深度不限的分组树（一级域→二级段→三级页面），供顶部二级导航带。
 * mode='rail'：左栏一级导航，只渲染顶层节点——叶子直达路由、分组渲染为可点选的一级项
 * （不展开子树，点选切换当前组，二级菜单在顶部横排），activeGroupKey 标记当前组。
 * 可见性一律回落路由 meta（canAccess），不自行推断权限。
 */
const props = withDefaults(
  defineProps<{
    nodes: NavNode[];
    canAccess: (path: string) => boolean;
    isOpen?: (key: string) => boolean;
    mode?: 'tree' | 'rail';
    activeGroupKey?: string;
  }>(),
  { mode: 'tree', activeGroupKey: '' }
);

const { t } = useI18n({ useScope: 'global' });

const icons: Record<NavIcon, Component> = {
  Bell,
  Box,
  CircleCheck,
  Cpu,
  HomeFilled,
  MagicStick,
  Money,
  Sell,
  Setting,
  ShoppingCart,
};

const isLeaf = (node: NavNode): node is NavLeaf => node.kind === 'leaf';

const accessibleLeaves = (node: NavGroup): number =>
  node.children.reduce(
    (acc, child) =>
      acc + (isLeaf(child) ? (props.canAccess(child.path) ? 1 : 0) : accessibleLeaves(child)),
    0
  );

const groupVisible = (node: NavGroup): boolean => accessibleLeaves(node) > 0;
</script>
