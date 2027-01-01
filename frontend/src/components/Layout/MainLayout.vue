<template>
  <el-container class="main-layout" :aria-label="t('layout.main.pageAriaLabel')">
    <!-- V15 P1-20-2 响应式侧边栏：桌面 el-aside 固定 / 移动 el-drawer 抽屉化 -->
    <component
      :is="isMobile ? ElDrawer : ElAside"
      v-bind="sidebarAttrs"
      :class="isMobile ? 'mobile-sidebar' : 'aside'"
    >
      <div
        class="drawer-touch-area"
        @touchstart.passive="onDrawerTouchStart"
        @touchmove.passive="onDrawerTouchMove"
      >
        <div class="logo">
          <img class="logo-mark" :src="brandLogo" alt="" />
          <h2>{{ brandName }}</h2>
          <el-button
            v-if="isMobile"
            class="drawer-close-btn"
            size="large"
            text
            :aria-label="t('layout.main.closeSidebar')"
            :title="t('layout.main.closeSidebar')"
            @click="drawerVisible = false"
          >
            ×
          </el-button>
        </div>
        <el-menu
          :default-active="activeMenu"
          class="menu"
          background-color="var(--bx-aside-bg)"
          text-color="var(--bx-text-secondary)"
          active-text-color="var(--bx-color-primary)"
          role="menubar"
          :unique-opened="isMobile"
          :aria-label="t('layout.menuAriaLabel')"
          @select="handleRailSelect"
        >
          <NavTree
            :nodes="isMobile ? mobileNavTree : navTree"
            :can-access="canAccessMenu"
            :is-open="isMenuOpen"
            :mode="isMobile ? 'tree' : 'rail'"
            :active-group-key="activeGroupKey"
          />
        </el-menu>
      </div>
    </component>

    <el-container>
      <el-header class="header">
        <div class="header-left">
          <!-- V15 P1-20-2 移动端汉堡按钮（触屏尺寸 ≥ 44px，WCAG 2.5.5） -->
          <el-button
            v-if="isMobile"
            class="hamburger-btn"
            size="large"
            :aria-label="t('layout.main.toggleSidebarAriaLabel')"
            :title="t('layout.main.toggleSidebar')"
            text
            @click="openDrawer"
          >
            <el-icon :size="22"><Expand /></el-icon>
          </el-button>
          <el-breadcrumb
            v-if="!isMobile"
            separator="/"
            :aria-label="t('layout.main.breadcrumbAriaLabel')"
          >
            <el-breadcrumb-item :to="{ path: '/' }">{{
              t('layout.breadcrumb.home')
            }}</el-breadcrumb-item>
            <el-breadcrumb-item :title="currentTitle">{{ currentTitle }}</el-breadcrumb-item>
          </el-breadcrumb>
          <GlobalSearch v-if="!isMobile" class="header-search" />
          <el-button
            v-else
            class="mobile-search-btn"
            text
            :title="t('layout.main.openSearch')"
            :aria-label="t('layout.main.openSearch')"
            :aria-expanded="searchVisible"
            aria-haspopup="dialog"
            @click="openSearch"
          >
            <el-icon :size="22"><Search /></el-icon>
          </el-button>
        </div>
        <div class="header-right">
          <!-- V15 P1-20-16 暗黑模式切换按钮（触屏尺寸 ≥ 44px，WCAG 2.5.5） -->
          <!-- 通知实时推送：未读数徽标（WS 断连时自动回退轮询间隔由 unread poller 承担） -->
          <el-tooltip :content="t('layout.main.notifications')" placement="bottom">
            <span class="notification-badge" :class="{ 'has-unread': unreadCount > 0 }">
              <el-button
                size="large"
                text
                :aria-label="t('layout.main.notifications')"
                :title="t('layout.main.notifications')"
                @click="$router.push('/notification')"
              >
                <el-icon :size="18"><Bell /></el-icon>
              </el-button>
            </span>
          </el-tooltip>
          <el-button
            class="theme-toggle-btn"
            size="large"
            text
            :aria-label="isDark ? t('layout.main.lightMode') : t('layout.main.darkMode')"
            :title="isDark ? t('layout.main.lightMode') : t('layout.main.darkMode')"
            @click="toggleTheme"
          >
            <el-icon :size="18">
              <Sunny v-if="isDark" />
              <Moon v-else />
            </el-icon>
          </el-button>
          <el-dropdown :aria-label="t('layout.main.switchLanguageAriaLabel')">
            <span class="lang-switcher" role="button" tabindex="0">
              <el-icon :size="18"><Flag /></el-icon>
              <span class="lang-code">{{ localeCurrent.toUpperCase() }}</span>
            </span>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item
                  v-for="opt in localeOptions"
                  :key="opt.code"
                  :class="{ 'is-active-locale': opt.code === localeCurrent }"
                  @click="switchLocale(opt.code)"
                >
                  {{ opt.nativeName }}
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
          <el-dropdown :aria-label="t('layout.main.userMenuAriaLabel')">
            <span class="user-info" role="button" tabindex="0">
              <span class="user-name">{{
                userStore.userInfo?.username || t('layout.user.defaultName')
              }}</span>
              <el-icon><ArrowDown /></el-icon>
            </span>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item @click="$router.push('/system/profile')">{{
                  t('layout.user.profile')
                }}</el-dropdown-item>
                <el-dropdown-item divided @click="handleLogout">{{
                  t('layout.user.logout')
                }}</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
        <span v-if="isMobile" class="mobile-current-title">{{ currentTitle }}</span>
      </el-header>

      <!-- 顶部二级导航带：横排当前一级分组的二级菜单（复用 NavTree 的 tree 模式渲染子树） -->
      <el-menu
        v-if="!isMobile && currentGroupChildren.length > 0"
        :default-active="activeMenu"
        class="secondary-nav"
        mode="horizontal"
        :ellipsis="true"
        role="menubar"
        :aria-label="t('layout.menuAriaLabel')"
        @select="handleRailSelect"
        @open="handleMenuOpen"
        @close="handleMenuClose"
      >
        <NavTree :nodes="currentGroupChildren" :can-access="canAccessMenu" :is-open="isMenuOpen" />
      </el-menu>

      <el-dialog
        v-model="searchVisible"
        class="mobile-search-dialog"
        :title="t('layout.main.searchTitle')"
        append-to-body
        destroy-on-close
        :close-on-press-escape="true"
      >
        <GlobalSearch
          v-if="searchVisible"
          class="mobile-search-input"
          @select="searchVisible = false"
        />
      </el-dialog>

      <el-main class="main-content">
        <OfflineBanner />
        <router-view v-slot="{ Component, route }">
          <ErrorBoundary :key="route.path">
            <Transition name="page" mode="out-in">
              <keep-alive :include="cachedViewNames">
                <component :is="Component" :key="route.path" />
              </keep-alive>
            </Transition>
          </ErrorBoundary>
        </router-view>
      </el-main>
      <!-- 手机端底部固定 5 个常用入口：仪表盘/销售订单/库存/生产/我的（个人中心），
           按角色权限过滤显示，1 步直达；通知入口保留右上角铃铛 -->
      <nav
        v-if="isMobile"
        class="mobile-bottom-nav"
        role="navigation"
        :aria-label="t('layout.main.mobileBottomNavAriaLabel')"
      >
        <button
          v-for="item in mobileBottomItems"
          :key="item.path"
          type="button"
          class="mobile-bottom-item"
          :class="{ 'is-active': activeMenu === item.path }"
          :aria-current="activeMenu === item.path ? 'page' : undefined"
          @click="router.push(item.path)"
        >
          <el-icon :size="20" :class="{ 'mobile-bell-unread': item.badge && unreadCount > 0 }">
            <component :is="item.icon" />
          </el-icon>
          <span>{{ t(item.labelKey) }}</span>
        </button>
      </nav>
    </el-container>
  </el-container>
</template>

<script setup lang="ts">
import {
  onNewNotification,
  startNotificationWs,
  stopNotificationWs,
} from '@/composables/useNotificationWs';
import { onBeforeUnmount } from 'vue';
import { useNotificationUnread } from '@/composables/useNotificationUnread';
import { Bell } from '@element-plus/icons-vue';

import GlobalSearch from './GlobalSearch.vue';
import NavTree from './NavTree.vue';
import { NAV_TREE } from '@/config/navigation';
import type { NavGroup, NavLeaf, NavNode } from '@/config/navigation';
import { computed, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
// V15 P1-20-2 响应式侧边栏：动态组件切换需要显式导入 ElDrawer/ElAside
import { ElDrawer, ElAside } from 'element-plus';
import {
  ArrowDown,
  Expand,
  Sunny,
  Moon,
  Search,
  Flag,
  HomeFilled,
  ShoppingCart,
  Box,
  Cpu,
} from '@element-plus/icons-vue';
import { useUserStore } from '@/store/user';
import ErrorBoundary from '@/components/ErrorBoundary.vue';
//  修复（2026-06-28）：MainLayout 菜单按 permission 过滤（审计  完整修复）
// 复用 router 守卫同款宽松匹配函数，保证菜单可见性与路由可达性一致。
import { hasRoutePermission } from '@/router';
// V15 P1-20-2 响应式断点 composable（md 以下视为移动端，侧边栏抽屉化）
import { useBreakpoint } from '@/composables/useBreakpoint';
// V15 P1-20-16 暗黑模式切换 composable（持久化用户偏好到 localStorage）
import { useTheme } from '@/composables/useTheme';
import { useLocale } from '@/composables/useLocale';
// V15 P1-20-8 键盘导航焦点管理（Tab/Shift+Tab/Esc 焦点陷阱 + 路由切换后重置焦点）
import { useKeyboardNavigation } from '@/composables/useKeyboardNavigation';
// 公司档案服务端化：头部品牌名读共享档案（空/未加载回退 i18n 字面量）
import { useCompanyProfile } from '@/composables/useCompanyProfile';
// 品牌图形资产（已抠掉白底的透明版，深色侧栏上不会带出白方块）
import brandLogo from '@/assets/logo.png';
// 安卓系统返回手势：弹层打开时先消费返回（关弹层），无弹层才走默认后退
import { pushAndroidBackHandler } from '@/composables/useAndroidBack';
// 断网提示条（弱网恢复前端面）
import OfflineBanner from '@/components/mobile/OfflineBanner.vue';

const { t } = useI18n({ useScope: 'global' });
const route = useRoute();
const router = useRouter();
const userStore = useUserStore();

// V15 P1-20-2 响应式断点：md 以下（< 992px）视为移动端，侧边栏改用 el-drawer 抽屉化
const { isMobile } = useBreakpoint();
// V15 P1-20-16 暗黑模式：isDark 派生当前主题，toggleTheme 切换亮/暗
const { isDark, toggleTheme } = useTheme();
// 界面语言切换入口（header 右侧，紧邻主题切换）
const { current: localeCurrent, options: localeOptions, apply: switchLocale } = useLocale();
// V15 P1-20-8 键盘导航：路由切换后重置焦点到主内容区，模态框内 Tab 焦点陷阱
useKeyboardNavigation();
// 公司档案服务端化：读取模块级共享的对外硬投影，头部品牌优先显示公司名。
const { company, load: loadCompanyProfile } = useCompanyProfile();
// 展示层回退（非兜底掩盖）：档案为空或未加载时显示 i18n 品牌字面量；
// 档案加载失败由 composable 显式 logger.error 留痕，此处仅按 null 走展示回退。
const brandName = computed(() => company.value?.name || t('layout.brand'));
// 移动端抽屉可见性状态
const drawerVisible = ref(false);
const searchVisible = ref(false);

const activeMenu = computed(() => route.path);
// 语言一致性：router meta.title 是中文硬编码，meta.titleKey 存在时按当前语言
// 渲染 i18n 文案（侧栏已英文而面包屑中文的根因）；未登记 titleKey 的路由保持原样。
const currentTitle = computed(() => {
  const key = route.meta.titleKey as string | undefined;
  return (key ? t(key) : (route.meta.title as string)) || '';
});

// V15 P1-20-14 keep-alive 状态保留：缓存高频切换页面（列表页 + 工作台）
// 仅缓存需要保留状态（搜索条件/分页/滚动位置）的页面，详情/编辑页不缓存
const cachedViewNames = computed<string[]>(() => [
  'Dashboard',
  'InventoryList',
  'SalesList',
  'PurchaseList',
  'CustomerList',
  'SupplierList',
  'FinanceOverview',
]);

// ：用户权限与角色响应式派生
//  v5 P0-5：permissions 为 readonly string[]，computed 类型同步
const userPermissions = computed<readonly string[]>(() => userStore.userInfo?.permissions || []);
// P2 1-12 修复：删除 isAdmin computed（role_name === 'admin' 硬编码），统一走 *:* 通配权限

// P0 4-3 修复：维护子菜单展开状态供 aria-expanded 使用（WCAG 无障碍）
const openedMenus = ref<string[]>([]);
const handleMenuOpen = (index: string) => {
  if (!openedMenus.value.includes(index)) {
    openedMenus.value.push(index);
  }
};
const handleMenuClose = (index: string) => {
  openedMenus.value = openedMenus.value.filter(i => i !== index);
};

// 导航树可见性：单项取路由 meta.permission，分组取子树内任一可达单项；不再维护第二份清单
const navTree = NAV_TREE;

/** 手机端设置三级直达：system 组下的二级分组（S 组）扁平化为其叶子，不再组下套一层 */
const mobileNavTree = computed<NavNode[]>(() => {
  const walk = (nodes: NavNode[]): NavNode[] =>
    nodes.map(n => {
      if (isLeafNode(n)) return n;
      if (n.key === 'system') {
        // 只保留设置组内可达叶子，扁平成一层列表（三级直达）
        const leaves = flattenLeaves(n.children);
        return { ...n, children: leaves } as NavGroup;
      }
      return { ...n, children: walk(n.children) } as NavGroup;
    });
  return walk(navTree);
});

function flattenLeaves(nodes: NavNode[]): NavLeaf[] {
  const out: NavLeaf[] = [];
  for (const n of nodes) {
    if (isLeafNode(n)) {
      if (canAccessMenu(n.path)) out.push(n);
    } else {
      out.push(...flattenLeaves(n.children));
    }
  }
  return out;
}

/** 手机端底部固定 5 个常用入口（仪表盘/销售订单/库存/生产/我的），按角色权限过滤 */
const mobileBottomItems = computed(() => {
  const all = [
    { path: '/dashboard', labelKey: 'layout.menu.dashboard', icon: HomeFilled },
    { path: '/sales', labelKey: 'layout.menu.salesOrder', icon: ShoppingCart },
    { path: '/inventory', labelKey: 'layout.group.inventory', icon: Box },
    { path: '/production', labelKey: 'layout.group.production', icon: Cpu },
    {
      path: '/notification',
      labelKey: 'layout.main.mobileMyNotification',
      icon: Bell,
      badge: true,
    },
  ];
  return all.filter(i => canAccessMenu(i.path));
});

const isMenuOpen = (key: string) => openedMenus.value.includes(key);

const isLeafNode = (node: NavNode): node is NavLeaf => node.kind === 'leaf';

/** 当前路由归属的一级分组 key：取顶层节点里子树包含 route.path 的分组 */
const activeGroupKey = computed<string>(() => {
  const path = route.path;
  for (const node of navTree) {
    if (isLeafNode(node)) continue;
    const hit = (n: NavNode): boolean => (isLeafNode(n) ? n.path === path : n.children.some(hit));
    if (hit(node)) return node.key;
  }
  return '';
});

/** 顶部二级导航带节点：只渲染当前一级分组（activeGroupKey）的可达子树。
 *  落点未归属任何分组（如仪表盘）时为空，不铺平全部组的二级入口。 */
const currentGroupChildren = computed<NavNode[]>(() => {
  const group = navTree.find(
    (n): n is NavGroup => !isLeafNode(n) && n.key === activeGroupKey.value
  );
  if (!group) return [];
  return group.children.filter(n => (isLeafNode(n) ? canAccessMenu(n.path) : accessibleGroup(n)));
});

/** 二级段是否含可达叶子（复用 NavTree 的可见性口径） */
const accessibleGroup = (node: NavNode): boolean => {
  if (isLeafNode(node)) return canAccessMenu(node.path);
  return node.children.some(accessibleGroup);
};

/** 组内首个可达叶子路径（点分组时跳转到该组首页） */
const firstLeafPath = (group: NavGroup): string | null => {
  const walk = (n: NavNode): string | null => {
    if (isLeafNode(n)) return canAccessMenu(n.path) ? n.path : null;
    for (const child of n.children) {
      const p = walk(child);
      if (p) return p;
    }
    return null;
  };
  return walk(group);
};

/**
 * 左栏一级导航点选：叶子直接路由跳转；`group::<key>` 切到该组首页。
 * 复用一个入口同时覆盖"点 dashboard"与"点业务分组"两类一级项。
 */
const handleRailSelect = (index: string) => {
  if (index.startsWith('group::')) {
    const key = index.slice('group::'.length);
    const group = navTree.find((n): n is NavGroup => !isLeafNode(n) && n.key === key);
    if (!group) return;
    const target = firstLeafPath(group);
    if (target && target !== route.path) router.push(target);
    return;
  }
  if (index !== route.path) router.push(index);
  // 移动端抽屉里点二级叶子后收起抽屉，避免遮罩挡住目标页面
  if (isMobile.value) drawerVisible.value = false;
};

/**
 * V15 P1-20-2 侧边栏动态属性
 *
 * 桌面端（md 及以上）：使用 ElAside 固定侧边栏，width=220px
 * 移动端（md 以下）：使用 ElDrawer 抽屉化，direction=ltr，size=260px，
 *   withHeader=false（logo 在内容中渲染保持品牌一致），modal=true（点击遮罩关闭），
 *   appendToBody=true（避免 z-index 层级问题）
 */
const sidebarAttrs = computed<Record<string, unknown>>(() => {
  if (isMobile.value) {
    return {
      modelValue: drawerVisible.value,
      'onUpdate:modelValue': (v: boolean) => {
        drawerVisible.value = v;
      },
      title: t('layout.main.sidebarDrawerTitle'),
      direction: 'ltr' as const,
      size: '260px',
      withHeader: false,
      modal: true,
      appendToBody: true,
      destroyOnClose: false,
      closeOnPressEscape: true,
    };
  }
  return {
    width: '220px',
  };
});

// 移动端导航和搜索互斥，避免叠加模态层。
const openDrawer = () => {
  searchVisible.value = false;
  drawerVisible.value = true;
};
let drawerTouchStartX = 0;
const onDrawerTouchStart = (e: TouchEvent) => {
  drawerTouchStartX = e.touches[0]?.clientX ?? 0;
};
const onDrawerTouchMove = (e: TouchEvent) => {
  const currentX = e.touches[0]?.clientX ?? drawerTouchStartX;
  // 左滑超过 60px 关闭抽屉（滑动关闭）
  if (drawerTouchStartX - currentX > 60) drawerVisible.value = false;
};
const openSearch = () => {
  drawerVisible.value = false;
  searchVisible.value = true;
};

// 查询参数变化也属于导航，应收起移动端弹层。
watch(
  () => route.fullPath,
  () => {
    drawerVisible.value = false;
    searchVisible.value = false;
  }
);

watch(isMobile, mobile => {
  if (!mobile) {
    drawerVisible.value = false;
    searchVisible.value = false;
  }
});

// 安卓返回手势接线：仅安卓壳内生效（isAndroidClient 门控在 composable 内）。
// 弹层打开才注册处理器（返回 true 消费手势并关弹层）；关闭即 dispose。
// 两层注册次序决定栈顶：后注册者先消费——搜索面板比抽屉更"上层"，故后注册。
watch([searchVisible, drawerVisible], ([search, drawer]) => {
  androidBackDisposers.forEach(d => d());
  androidBackDisposers = [];
  if (search) {
    androidBackDisposers.push(
      pushAndroidBackHandler(() => {
        searchVisible.value = false;
        return true;
      })
    );
  }
  if (drawer) {
    androidBackDisposers.push(
      pushAndroidBackHandler(() => {
        drawerVisible.value = false;
        return true;
      })
    );
  }
});

onBeforeUnmount(() => {
  androidBackDisposers.forEach(d => d());
  androidBackDisposers = [];
});

let androidBackDisposers: (() => void)[] = [];

/**
 * （2026-06-28）：菜单项可见性判定
 *
 *  v5 P0-7 修复：与守卫 P0-6 严格化保持一致，移除"空权限放行"。
 * - admin 角色直接通过
 * - 路由 meta.permission 不存在 → 放行（菜单 path 未配置 permission）
 * - 通过 hasRoutePermission 匹配（支持通配符、read/view 等价）
 * - 空权限码用户不再放行，与 router.beforeEach 守卫行为一致
 *
 * @param menuItemPath 菜单项 index（即路由 path，如 '/inventory'）
 * @returns 是否在菜单中显示
 */

// ===== 通知实时推送（WS）与未读数 =====
const { unreadCount, refreshUnread } = useNotificationUnread();
let unreadPollTimer: ReturnType<typeof setInterval> | null = null;
const onVisibilityChange = () => {
  if (document.visibilityState === 'visible') void refreshUnread();
};

onNewNotification(() => {
  void refreshUnread();
});

onMounted(() => {
  // MainLayout 挂载于已鉴权外壳内，此时登录态成立：拉取共享公司档案一次并缓存。
  void loadCompanyProfile();
  // 首屏未读数与 WS 必须无条件触发：setup 期 userStore.userInfo 可能尚未异步就绪，
  // 挂在 `if (userStore.userInfo)` 内会把首拉整段跳过，角标一直显示 0，
  // 直到 30s 轮询或 WS 事件才补上。
  void refreshUnread();
  startNotificationWs();
  // WS 断连期间靠定时轮询兑现注释中的回退口径，避免角标停留在旧未读数
  unreadPollTimer = setInterval(() => void refreshUnread(), 30000);
  document.addEventListener('visibilitychange', onVisibilityChange);
});

onBeforeUnmount(() => {
  stopNotificationWs();
  if (unreadPollTimer) clearInterval(unreadPollTimer);
  document.removeEventListener('visibilitychange', onVisibilityChange);
});

function canAccessMenu(menuItemPath: string): boolean {
  // 通过 router.resolve 找到匹配的叶子路由 record
  const resolved = router.resolve(menuItemPath);
  const leafRecord = resolved.matched[resolved.matched.length - 1];
  // P1 4-1 修复（）：路由不存在 → 保守隐藏（return false）
  // 原实现 return true，菜单 path 配置错误或路由未注册时放行，菜单可见性泄露
  if (!leafRecord) return false;
  // P0 4-2 修复：hidden 路由不在菜单显示（详情/编辑/创建等子页面）
  // 必须在 admin 判断之前，否则 admin 仍会看到 hidden 路由
  if (leafRecord.meta?.hidden) return false;
  // 以下保持原权限校验逻辑
  // P2 1-12 修复：删除 isAdmin 硬编码绕过，统一走 hasRoutePermission
  // 后端为 system 角色注入 *:* 通配权限，hasRoutePermission 自动放行
  const required = leafRecord.meta?.permission as string | string[] | undefined;
  return hasRoutePermission(required, userPermissions.value);
}

async function handleLogout() {
  await userStore.logout();
  router.push('/login');
}
</script>

<style scoped>
/* V15 P1-20-15 使用 CSS 变量替代硬编码颜色，支持主题切换与暗黑模式 */
.main-layout {
  --layout-aside-bg: var(--bx-aside-bg);
  --layout-aside-logo-bg: var(--bx-aside-logo-bg);
  --layout-header-bg: var(--bx-header-bg);
  --layout-content-bg: var(--bx-content-bg);
  --layout-header-shadow: var(--bx-header-shadow);
  --layout-text-light: var(--bx-text-light);
  --layout-shadow-blur: var(--bx-shadow-blur);
  /* dvh 跟随可视区收展动态取值，沉浸式布局下 vh 会把底部顶出屏幕，vh 行在前，
     留给不认识 dvh 的旧内核兜底，安全区变量的口径见 theme.css */
  height: 100vh;
  height: 100dvh;
}
.aside {
  background-color: var(--layout-aside-bg);
  /* 侧栏滚到底的最后一项要避开系统导航条 */
  padding-bottom: var(--bx-safe-bottom);
}
.logo {
  /* 高度与安全区相加而不是覆盖，沉浸布局下 logo 文字才不被状态栏压住 */
  height: calc(60px + var(--bx-safe-top));
  padding-top: var(--bx-safe-top);
  padding-left: 12px;
  padding-right: 12px;
  display: flex;
  align-items: center;
  /* 左对齐排布：标志图、品牌字、（移动端）关闭键同行；品牌字用 flex 收缩占满
     剩余宽度，关闭键 margin-left:auto 推到最右，窄屏下文字不再被关闭键挤出截断 */
  justify-content: flex-start;
  overflow: visible;
  background-color: var(--layout-aside-logo-bg);
}
/* 未读通知不显示数字角标：铃铛改红色并轻微左右晃动，读完（unreadCount=0）自动恢复静态 */
.notification-badge.has-unread :deep(.el-icon) {
  color: var(--el-color-danger);
  animation: notification-bell-shake 1.6s ease-in-out infinite;
  transform-origin: 50% 10%;
}
.mobile-bell-unread {
  color: var(--el-color-danger);
  animation: notification-bell-shake 1.6s ease-in-out infinite;
  transform-origin: 50% 10%;
}
@keyframes notification-bell-shake {
  0%,
  100% {
    transform: rotate(0deg);
  }
  20% {
    transform: rotate(-12deg);
  }
  40% {
    transform: rotate(10deg);
  }
  60% {
    transform: rotate(-8deg);
  }
  80% {
    transform: rotate(6deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .notification-badge.has-unread :deep(.el-icon),
  .mobile-bell-unread {
    animation: none;
  }
}
.logo h2 {
  color: var(--layout-text-light);
  font-size: 16px;
  line-height: 1.25;
  margin: 0;
  /* flex 收缩占满标志图与关闭键之间的剩余宽度，min-width:0 允许在窄屏下被压缩，
     不再依赖固定 max-width 导致文字被挤出截断 */
  flex: 1 1 auto;
  min-width: 0;
  max-width: none;
  white-space: normal;
  word-break: break-word;
  overflow: visible;
  text-overflow: clip;
}
.logo-mark {
  /* 图形按行高取方，flex:none 保证窄屏文字省略时不被压扁 */
  height: 34px;
  width: 34px;
  flex: none;
  margin-right: 8px;
}
.menu {
  border-right: none;
}
/* 顶部二级导航带：当前一级分组的二级菜单横排，横向溢出时 Element Plus 自动折叠为「更多」 */
.secondary-nav {
  border-right: none;
  border-bottom: 1px solid var(--el-border-color-lighter);
  background: var(--bx-bg-base);
  /* flex item 默认 min-width:auto 不收缩，平铺的二级菜单会撑破页面造成横向溢出；
     显式限宽并把横向滚动放进本带内部，页面 documentElement 不溢出。 */
  width: 100%;
  min-width: 0;
  max-width: 100vw;
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: thin;
}
.secondary-nav :deep(.el-menu) {
  width: max-content;
  min-width: 100%;
  border-bottom: none;
}
.secondary-nav :deep(.el-menu-item),
.secondary-nav :deep(.el-sub-menu__title) {
  height: 48px;
  line-height: 48px;
}
.header {
  /* 顶栏总高为内容高 60 像素加安全区，避让量落在 padding 上，
     沉浸布局下面包屑与按钮整体下移到状态栏之下仍可点，桌面取 0 无变化 */
  --el-header-height: calc(60px + var(--bx-safe-top));
  padding-top: var(--bx-safe-top);
  padding-left: calc(20px + var(--bx-safe-left));
  padding-right: calc(20px + var(--bx-safe-right));
  display: flex;
  align-items: center;
  justify-content: space-between;
  column-gap: 12px;
  background: var(--layout-header-bg);
  box-shadow: 0 1px var(--layout-shadow-blur) var(--layout-header-shadow);
}
.header-left {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.header-left :deep(.el-breadcrumb) {
  display: flex;
  flex: 1;
  align-items: center;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
}

.header-left :deep(.el-breadcrumb__item) {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  float: none;
}

.header-left :deep(.el-breadcrumb__item:last-child) {
  flex-shrink: 1;
  min-width: 0;
}

.header-left :deep(.el-breadcrumb__inner) {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.header-search {
  flex: 0 1 260px;
  min-width: 0;
}

.header-right {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 8px;
}

.header-right :deep(.el-dropdown),
.header-right .notification-badge {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  line-height: 1.2;
}

.notification-badge :deep(.el-button) {
  width: 44px;
  height: 44px;
  padding: 0;
}

.header-right .user-info {
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 44px;
  line-height: 1.2;
  white-space: nowrap;
}

.header-right .el-icon {
  flex-shrink: 0;
}
.main-content {
  background: var(--layout-content-bg);
  padding: 20px;
  /* 左右 4px + 页面容器 20px = 24px 页面边距；底部与左右避让系统条带与切口 */
  padding-left: calc(4px + var(--bx-safe-left));
  padding-right: calc(4px + var(--bx-safe-right));
  padding-bottom: calc(20px + var(--bx-safe-bottom));
}

/* V15 P1-20-2 移动端汉堡按钮：触屏目标尺寸 ≥ 44x44px（WCAG 2.5.5 Target Size） */
.hamburger-btn {
  min-height: 44px;
  min-width: 44px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

/* V15 P1-20-2 移动端抽屉内部样式：与桌面 aside 背景色保持一致 */
/* 抽屉是铺满整屏的固定层，左右与底部要避让切口与导航条，顶部避让由抽屉内 logo 条自带 */
.mobile-sidebar :deep(.el-drawer__body) {
  padding: 0 var(--bx-safe-left) var(--bx-safe-bottom) var(--bx-safe-right);
  background-color: var(--layout-aside-bg);
  overflow-y: auto;
}

/* V15 P1-20-2 移动端响应式适配（max-width: 991px，与 md 断点一致） */
@media (max-width: 991px) {
  /* 操作入口与当前页标题分行，标题不参与按钮行的空间竞争。 */
  .header {
    --el-header-height: auto;
    display: grid;
    grid-template-columns: 92px minmax(0, 1fr);
    grid-template-rows: minmax(52px, auto) auto;
    padding-left: calc(8px + var(--bx-safe-left));
    padding-right: calc(8px + var(--bx-safe-right));
  }

  .mobile-current-title {
    grid-column: 1 / -1;
    min-width: 0;
    padding-bottom: 8px;
    font-size: 14px;
    line-height: 20px;
    overflow-wrap: anywhere;
  }

  /* 窄屏 logo 条同步降档，品牌字从 18 像素收到 15 像素，与 14 像素面包屑保持一档层级差 */
  .logo {
    height: calc(52px + var(--bx-safe-top));
  }
  .logo h2 {
    font-size: 16px;
  }
  .logo-mark {
    height: 26px;
    width: 26px;
    margin-right: 6px;
  }

  /* 移动端主内容区减小内边距，释放更多内容空间，底部与左右仍要加安全区 */
  .main-content {
    padding: 12px calc(12px + var(--bx-safe-right)) calc(12px + var(--bx-safe-bottom))
      calc(12px + var(--bx-safe-left));
  }

  .header-right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    min-width: 0;
  }

  .header-right .notification-badge,
  .header-right .theme-toggle-btn {
    flex: 0 0 44px;
  }
  .header-right .notification-badge {
    margin-right: 10px;
    overflow: visible;
  }

  .header-right :deep(.el-button) {
    width: 44px;
    padding: 0;
    margin-left: 0;
  }

  .header-right :deep(.el-dropdown) {
    min-width: 0;
  }

  /* 用户名让出按钮空间，长名称不撑破窄屏。 */
  .header-right .user-info {
    min-height: 44px;
    min-width: 0;
    max-width: 96px;
    padding: 0 4px;
  }

  .user-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .user-info .el-icon {
    flex-shrink: 0;
  }

  .header-left {
    gap: 4px;
    min-width: 92px;
  }

  .hamburger-btn,
  .mobile-search-btn {
    flex: 0 0 44px;
    width: 44px;
    height: 44px;
    margin-left: 0;
    padding: 0;
  }
}

/* V15 P1-20-2 触屏按钮全局最小尺寸（移动端所有 el-button 至少 44x44px） */
@media (max-width: 991px) {
  .header :deep(.el-button) {
    min-height: 44px;
    min-width: 44px;
  }
}

/* V15 P1-20-16 暗黑模式切换按钮：触屏目标尺寸 ≥ 44x44px */
.theme-toggle-btn {
  min-height: 44px;
  min-width: 44px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

/* 语言切换控件：触屏目标 ≥ 44px，与主题按钮并排 */
.lang-switcher {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 44px;
  min-width: 44px;
  padding: 0 4px;
  line-height: 1.2;
  cursor: pointer;
}
.lang-code {
  font-size: 12px;
  letter-spacing: 0.5px;
}
.drawer-close-btn {
  margin-left: auto;
  font-size: 22px;
  color: var(--bx-text-secondary);
}
.mobile-sidebar :deep(.el-menu-item),
.mobile-sidebar :deep(.el-sub-menu__title) {
  min-height: 48px;
  height: auto;
  line-height: 1.4;
}
.mobile-bottom-nav {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 1000;
  display: flex;
  background: var(--bx-bg-base);
  border-top: 1px solid var(--bx-border-lighter);
  padding-bottom: var(--bx-safe-bottom);
}
.mobile-bottom-item {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  min-height: 56px;
  padding: 6px 2px;
  border: 0;
  background: transparent;
  color: var(--bx-text-secondary);
  font-size: 12px;
  cursor: pointer;
}
.mobile-bottom-item.is-active {
  color: var(--bx-color-primary);
  font-weight: 600;
}
</style>

<style>
/* 弹层挂到 body，使用组件专属类限定宽度，不影响其他对话框。 */
.el-dialog.mobile-search-dialog {
  --search-available-width: calc(100vw - 32px - var(--bx-safe-left) - var(--bx-safe-right));
  /* 剩余空间均分到各自安全边距之外，在安全矩形内居中而非视口居中。 */
  --search-centering-space: max(0px, calc((var(--search-available-width) - 480px) / 2));
  box-sizing: border-box;
  width: auto !important;
  max-width: min(480px, var(--search-available-width)) !important;
  margin-left: calc(16px + var(--bx-safe-left) + var(--search-centering-space)) !important;
  margin-right: calc(16px + var(--bx-safe-right) + var(--search-centering-space)) !important;
}
.mobile-search-dialog .mobile-search-input {
  width: 100%;
  min-width: 0;
}

/* 页面切换动效：克制淡入 + 微上移，尊重 prefers-reduced-motion */
.page-enter-active,
.page-leave-active {
  transition:
    opacity var(--bx-motion-base) var(--bx-ease),
    transform var(--bx-motion-base) var(--bx-ease);
}
.page-enter-from {
  opacity: 0;
  transform: translateY(6px);
}
.page-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}
@media (prefers-reduced-motion: reduce) {
  .page-enter-active,
  .page-leave-active {
    transition: none;
  }
  .page-enter-from,
  .page-leave-to {
    transform: none;
  }
}
</style>
