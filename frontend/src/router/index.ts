import { apiUrl } from '@/api/base-url';
import { createRouter, createWebHistory } from 'vue-router';
import type { RouteRecordRaw } from 'vue-router';
import { watchEffect } from 'vue';
import MainLayout from '@/components/Layout/MainLayout.vue';
import WorkspaceShell from '@/components/WorkspaceShell.vue';
import { WORKSPACES, workspaceEntryPermissions } from '@/config/workspaces';
import { useUserStore } from '@/store/user';
import { logger } from '@/utils/logger';
// 公司档案服务端化：document.title 品牌段读共享档案（无则回退 i18n 字面量）。
// 与既有 store→api→request→router 同构：request 仅在运行时惰性用 router，模块求值期不触达，循环安全。
import { i18n } from '@/i18n';
import { useCompanyProfile } from '@/composables/useCompanyProfile';
import { ElMessage } from 'element-plus';

/**
 * 路由元信息类型扩展（：前端路由 meta 补齐）
 *
 * - icon：Element Plus 图标组件名（与 MainLayout 菜单 icon 对齐）
 * - permission：访问该路由所需权限码（格式 "{resource}:{action}"，如 "inventory:read"）
 *    v5 P0-6 修复后为严格模式：admin 角色绕过；空权限码用户不再放行；支持 "*" 通配
 * - hidden：是否在菜单中隐藏（子页面如 detail/edit/create 等设为 true）
 */
declare module 'vue-router' {
  interface RouteMeta {
    title?: string;
    requiresAuth?: boolean;
    icon?: string;
    permission?: string | string[];
    hidden?: boolean;
    // P3 4-6 修复：新增 public 标识，公开路由免登录/初始化检查（如 /403 /404 /login）
    public?: boolean;
    /** 客户门户面：仅 role.code = customer 的账号可达，与员工端权限码体系无关 */
    portal?: boolean;
  }
}

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    redirect: '/dashboard',
  },
  {
    path: '/login',
    name: 'Login',
    component: () => import('@/views/Login.vue'),
    meta: { titleKey: 'pageTitle.login' },
  },
  {
    path: '/terms',
    name: 'Terms',
    component: () => import('@/views/legal/TermsView.vue'),
    meta: { titleKey: 'pageTitle.userAgreement', public: true },
  },
  {
    path: '/privacy',
    name: 'Privacy',
    component: () => import('@/views/legal/PrivacyView.vue'),
    meta: { titleKey: 'pageTitle.privacyPolicy', public: true },
  },
  {
    path: '/setup',
    name: 'Setup',
    component: () => import('@/views/Setup.vue'),
    meta: { titleKey: 'pageTitle.setup' },
  },
  {
    // 客户门户：后端 /customer-portal/* 由 is_customer_portal_read_path 精确豁免 RBAC，
    // 行级归属取 users.customer_id，员工账号调用恒 403，因此这里挂在 MainLayout 之外，
    // 不参与员工菜单树与权限码判定，准入由路由守卫按 role_name 把关。
    path: '/portal',
    component: () => import('@/components/Layout/PortalLayout.vue'),
    meta: { requiresAuth: true, portal: true },
    children: [
      {
        path: '',
        name: 'PortalDashboard',
        component: () => import('@/views/portal/PortalDashboard.vue'),
        meta: { titleKey: 'pageTitle.customerPortal', requiresAuth: true, portal: true },
      },
      {
        path: 'orders',
        name: 'PortalOrders',
        component: () => import('@/views/portal/PortalOrders.vue'),
        meta: { titleKey: 'pageTitle.myOrders', requiresAuth: true, portal: true },
      },
      {
        path: 'orders/:id',
        name: 'PortalOrderDetail',
        component: () => import('@/views/portal/PortalOrderDetail.vue'),
        meta: { titleKey: 'pageTitle.orderDetail', requiresAuth: true, portal: true },
      },
      {
        path: 'returns',
        name: 'PortalReturns',
        component: () => import('@/views/portal/PortalReturns.vue'),
        meta: { titleKey: 'pageTitle.myReturns', requiresAuth: true, portal: true },
      },
      {
        path: 'payments',
        name: 'PortalPayments',
        component: () => import('@/views/portal/PortalPayments.vue'),
        meta: { titleKey: 'pageTitle.myCollections', requiresAuth: true, portal: true },
      },
      {
        path: 'reconciliations',
        name: 'PortalReconciliations',
        component: () => import('@/views/portal/PortalReconciliations.vue'),
        meta: { titleKey: 'pageTitle.myStatements', requiresAuth: true, portal: true },
      },
      {
        path: 'products',
        name: 'PortalProducts',
        component: () => import('@/views/portal/PortalProducts.vue'),
        meta: { titleKey: 'pageTitle.productCatalog', requiresAuth: true, portal: true },
      },
      {
        path: 'color-cards',
        name: 'PortalColorCards',
        component: () => import('@/views/portal/PortalColorCards.vue'),
        meta: { titleKey: 'pageTitle.myColorCards', requiresAuth: true, portal: true },
      },
    ],
  },
  {
    path: '/',
    component: MainLayout,
    meta: { requiresAuth: true },
    children: [
      {
        path: 'dashboard',
        name: 'Dashboard',
        component: () => import('@/views/Dashboard.vue'),
        meta: {
          titleKey: 'pageTitle.dashboard',
          icon: 'HomeFilled',
          permission: workspaceEntryPermissions(WORKSPACES['/dashboard']),
          requiresAuth: true,
        },
      },
      {
        path: 'users',
        name: 'Users',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.users',
          icon: 'User',
          permission: workspaceEntryPermissions(WORKSPACES['/users']),
          requiresAuth: true,
        },
      },
      {
        path: 'permissions',
        name: 'RolePermissions',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.role_permissions',
          icon: 'Key',
          permission: workspaceEntryPermissions(WORKSPACES['/permissions']),
          requiresAuth: true,
        },
      },
      {
        path: 'finance',
        name: 'Finance',
        component: () => import('@/views/finance/index.vue'),
        meta: {
          titleKey: 'pageTitle.finance',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/finance']),
          requiresAuth: true,
        },
      },
      {
        path: 'ap',
        name: 'AP',
        component: () => import('@/views/ap/index.vue'),
        // 应付域壳页门控：只认后端 PERMISSION_RESOURCES 在册的应付族细键（九枚 = 六个页签
        // 各自入口判据的并集），不再用粗域键 finance:read——粗域键按细资源精确匹配后不再放行
        // 展开为整个财务域 51 枚细资源的并集，只持凭证/工资/汇率/成本读权的岗位（含出纳）
        // 也能打开应付壳页，属跨域越权入口。
        // 本数组与 constants/permissions.ts 的 AP_SHELL_ENTRY_PERMISSIONS 由静态锁
        // tests/unit/ap-shell-permission-lock.test.ts 逐字互锁，因此保留单引号字面量数组。
        meta: {
          titleKey: 'pageTitle.ap',
          icon: 'Money',
          permission: [
            'ap-invoices:read',
            'ap-payments:read',
            'ap-payment-requests:read',
            'ap-verifications:read',
            'ap-reconciliations:read',
            'ap-aging:read',
            'ap-daily:read',
            'ap-monthly:read',
            'ap-statistics:read',
          ],
          requiresAuth: true,
        },
      },
      {
        path: 'ar',
        name: 'AR',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.ar',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/ar']),
          requiresAuth: true,
        },
      },
      // 面料三域各自以独立页为权威入口（坯布/染色批次/染色配方），旧容器 /fabric 与
      // 深链 /fabric/greige 一律收敛到坯布页；坯布页同时承接原容器的入库出库操作。
      {
        path: 'inventory',
        name: 'Inventory',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.inventory',
          icon: 'Box',
          permission: workspaceEntryPermissions(WORKSPACES['/inventory']),
          requiresAuth: true,
        },
      },
      {
        path: 'sales',
        name: 'Sales',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.sales',
          icon: 'ShoppingCart',
          // 入口门控取页签权限并集：workspaces.ts 已把页签键与数据 API 派生键对齐，
          // 持 orders:read 的仓管进得来但只看得到有权页签，退货/合同细键不再误放行。
          permission: workspaceEntryPermissions(WORKSPACES['/sales']),
          requiresAuth: true,
        },
      },
      {
        path: 'sales/orders/:id',
        name: 'SalesOrderDetail',
        component: () => import('@/views/sales/OrderDetail.vue'),
        meta: {
          titleKey: 'pageTitle.sales_order_detail',
          permission: 'sales:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'purchase',
        name: 'Purchase',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.purchase',
          icon: 'ShoppingCart',
          permission: workspaceEntryPermissions(WORKSPACES['/purchase']),
          requiresAuth: true,
        },
      },
      {
        path: 'customer',
        name: 'Customer',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.customers',
          icon: 'User',
          permission: workspaceEntryPermissions(WORKSPACES['/customer']),
          requiresAuth: true,
        },
      },
      {
        path: 'supplier',
        name: 'Supplier',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.suppliers',
          icon: 'User',
          permission: workspaceEntryPermissions(WORKSPACES['/supplier']),
          requiresAuth: true,
        },
      },
      {
        path: 'product',
        name: 'Product',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.products',
          icon: 'Goods',
          permission: workspaceEntryPermissions(WORKSPACES['/product']),
          requiresAuth: true,
        },
      },
      {
        path: 'warehouse',
        name: 'Warehouse',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.warehouses',
          icon: 'Box',
          permission: workspaceEntryPermissions(WORKSPACES['/warehouse']),
          requiresAuth: true,
        },
      },
      {
        path: 'finance-report',
        name: 'FinanceReport',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.finance_report',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/finance-report']),
          requiresAuth: true,
        },
      },
      {
        path: 'fixed-assets',
        name: 'FixedAssets',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.fixed_assets',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/fixed-assets']),
          requiresAuth: true,
        },
      },
      {
        path: 'bpm',
        name: 'BPM',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.bpm',
          icon: 'List',
          // 本页两个数据面：待办/已办列表（GET /bpm/tasks → bpm-tasks:read）与
          // 顶部统计卡+流程实例页签（GET /bpm/monitor/* → bpm-monitor:read，全局未收窄面）。
          // 任一可读即可进页面，页面内监控面按 bpm-monitor:read 显隐，避免无该键的角色开页即 403。
          permission: workspaceEntryPermissions(WORKSPACES['/bpm']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'quality',
        name: 'Quality',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.quality',
          icon: 'Cpu',
          permission: workspaceEntryPermissions(WORKSPACES['/quality']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'crm/detail/:id',
        name: 'CRMDetail',
        component: () => import('@/views/crm/detail.vue'),
        meta: {
          titleKey: 'pageTitle.crm_detail',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - CRM线索管理
      // 新增路由 - CRM商机管理
      {
        path: 'advanced',
        name: 'Advanced',
        component: () => import('@/views/advanced/index.vue'),
        meta: {
          titleKey: 'pageTitle.advanced',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/advanced']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'production',
        name: 'Production',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.production',
          icon: 'Cpu',
          permission: workspaceEntryPermissions(WORKSPACES['/production']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'wage',
        name: 'Wage',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.wage',
          icon: 'Coin',
          permission: workspaceEntryPermissions(WORKSPACES['/wage']),
          requiresAuth: true,
        },
      },
      {
        path: 'notification',
        name: 'Notification',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.notification',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/notification']),
          requiresAuth: true,
        }, // 通知中心读面端点 GET /notifications 的鉴权键即 notifications:read，路由入口与读面同源
      },
      {
        path: 'business-trace',
        name: 'BusinessTrace',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.business_trace',
          icon: 'List',
          permission: workspaceEntryPermissions(WORKSPACES['/business-trace']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'omni-audit',
        name: 'OmniAudit',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.omni_audit',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/omni-audit']),
          requiresAuth: true,
        },
      },
      {
        path: 'components-demo',
        name: 'ComponentsDemo',
        component: () => import('@/views/components-demo/index.vue'),
        meta: {
          titleKey: 'pageTitle.components_demo',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 凭证管理
      {
        path: 'voucher',
        name: 'Voucher',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.vouchers',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/voucher']),
          requiresAuth: true,
        },
      },
      // 新增路由 - 会计科目管理
      // 新增路由 - 会计期间管理
      // 新增路由 - 报表模板
      // 新增路由 - BPM流程定义
      // 新增路由 - BPM流程模板
      // 新增路由 - BPM审批中心
      // 新增路由 - 增强版应收对账
      // 新增路由 - CRM 高级分析
      // 新增路由 - 供应商 360
      // 新增路由 - 销售分析
      {
        path: 'sales-analysis',
        name: 'SalesAnalysis',
        component: () => import('@/views/sales-analysis/index.vue'),
        meta: {
          titleKey: 'pageTitle.sales_analysis',
          icon: 'ShoppingCart',
          permission: workspaceEntryPermissions(WORKSPACES['/sales-analysis']),
          requiresAuth: true,
        },
      },
      // 新增路由 - 安全管理
      // 新增路由 - 双因素认证(修复 user-profile 死链)
      {
        path: 'security/two-factor-setup',
        name: 'SecurityTwoFactorSetup',
        component: () => import('@/views/security/TwoFactorSetup.vue'),
        meta: {
          titleKey: 'pageTitle.security_two_factor_setup',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 修改密码(修复 user-profile 死链)
      {
        path: 'security/change-password',
        name: 'SecurityChangePassword',
        component: () => import('@/views/security/ChangePassword.vue'),
        meta: {
          titleKey: 'pageTitle.security_change_password',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'dye-batch',
        name: 'DyeBatch',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.dye_batch',
          icon: 'Cpu',
          permission: workspaceEntryPermissions(WORKSPACES['/dye-batch']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 邮件管理
      // 新增路由 - 主备隔离监控
      // 新增路由 - 采购检验
      // 新增路由 - 采购退货
      // 新增路由 - 物流管理
      {
        path: 'logistics',
        name: 'Logistics',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.logistics',
          icon: 'Box',
          permission: workspaceEntryPermissions(WORKSPACES['/logistics']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'print-templates',
        name: 'PrintTemplates',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.print_templates',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/print-templates']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'contract-templates',
        name: 'ContractTemplates',
        component: () => import('@/views/contract-templates/index.vue'),
        meta: {
          titleKey: 'pageTitle.contract_templates',
          icon: 'Document',
          permission: workspaceEntryPermissions(WORKSPACES['/contract-templates']),
          requiresAuth: true,
        },
      },
      {
        path: 'system-update',
        name: 'SystemUpdate',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.system_update',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/system-update']),
          requiresAuth: true,
        }, // 页面可见性与守卫按系统更新读键门控（ops 岗播种此键、admin 通配覆盖）
      },
      {
        path: 'system/profile',
        name: 'UserProfile',
        component: () => import('@/views/user-profile/index.vue'),
        meta: {
          titleKey: 'pageTitle.user_profile',
          icon: 'Setting',
          // 个人中心仅需认证：后端 GET/PUT /user/profile 已在 SELF_SERVICE_PATHS 免 RBAC，
          // 只操作 auth.user_id 自身；前端若再挂 users:read 会把非管理角色挡在 /403。
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 报价单模块 - 列表 + 新建
      // 键取细资源 quotations：后端把本族端点挂在 /api/v1/erp/quotations 下，派生鉴权键即
      // quotations 加动作；此前写粗域键 sales:read 会让持 sales 域任一细资源读权的岗位
      // （如只持 pieces 与 reports 读权的仓储岗）在侧栏看见报价单入口，而点进去必被后端
      // 鉴权判 403，属展示面与鉴权面口径不一致，不是放宽权限。
      {
        path: 'quotations',
        name: 'QuotationList',
        component: () => import('@/views/quotations/list.vue'),
        meta: {
          titleKey: 'pageTitle.quotation_list',
          icon: 'ShoppingCart',
          permission: workspaceEntryPermissions(WORKSPACES['/quotations']),
          requiresAuth: true,
        },
      },
      {
        path: 'quotations/new',
        name: 'QuotationCreate',
        component: () => import('@/views/quotations/create.vue'),
        meta: {
          titleKey: 'pageTitle.quotation_create',
          icon: 'ShoppingCart',
          permission: 'quotations:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'quotations/:id',
        name: 'QuotationDetail',
        component: () => import('@/views/quotations/detail.vue'),
        meta: {
          titleKey: 'pageTitle.quotation_detail',
          icon: 'ShoppingCart',
          permission: 'quotations:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'quotations/:id/edit',
        name: 'QuotationEdit',
        component: () => import('@/views/quotations/edit.vue'),
        meta: {
          titleKey: 'pageTitle.quotation_edit',
          icon: 'ShoppingCart',
          permission: 'quotations:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'quotations/:id/approval',
        name: 'QuotationApproval',
        component: () => import('@/views/quotations/approval.vue'),
        meta: {
          titleKey: 'pageTitle.quotation_approval',
          icon: 'ShoppingCart',
          permission: 'quotations:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 定制订单模块 - 列表 + 新建 + 详情 + 跟踪
      {
        path: 'custom-orders/new',
        name: 'CustomOrderCreate',
        component: () => import('@/views/custom-orders/create.vue'),
        meta: {
          titleKey: 'pageTitle.custom_order_create',
          icon: 'Cpu',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'custom-orders/:id',
        name: 'CustomOrderDetail',
        component: () => import('@/views/custom-orders/detail.vue'),
        meta: {
          titleKey: 'pageTitle.custom_order_detail',
          icon: 'Cpu',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'custom-orders/:id/edit',
        name: 'CustomOrderEdit',
        component: () => import('@/views/custom-orders/edit.vue'),
        meta: {
          titleKey: 'pageTitle.custom_order_edit',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'custom-orders/:id/track',
        name: 'CustomOrderTracking',
        component: () => import('@/views/custom-orders/tracking.vue'),
        meta: {
          titleKey: 'pageTitle.custom_order_tracking',
          icon: 'Cpu',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 色卡仓储管理模块（P0-4）
      {
        path: 'color-cards/list',
        name: 'ColorCardList',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.color_card_list',
          icon: 'Goods',
          permission: workspaceEntryPermissions(WORKSPACES['/color-cards/list']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'color-cards/create',
        name: 'ColorCardCreate',
        component: () => import('@/views/color-cards/create.vue'),
        meta: {
          titleKey: 'pageTitle.color_card_create',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'color-cards/detail/:id',
        name: 'ColorCardDetail',
        component: () => import('@/views/color-cards/detail.vue'),
        meta: {
          titleKey: 'pageTitle.color_card_detail',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 面料多色号定价扩展模块（P0-5）
      {
        path: 'color-prices/create',
        name: 'ColorPriceCreate',
        // 修复：原指向 list.vue（错配）→ 改为专用 create.vue
        component: () => import('@/views/color-prices/create.vue'),
        meta: {
          titleKey: 'pageTitle.color_price_create',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'color-prices/detail/:id',
        name: 'ColorPriceDetail',
        component: () => import('@/views/color-prices/detail.vue'),
        meta: {
          titleKey: 'pageTitle.color_price_detail',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // P2-4 AI 分析深化（工艺优化 + 质量预测）
      {
        path: 'ai-extend',
        name: 'AiExtendOverview',
        component: WorkspaceShell,
        meta: {
          titleKey: 'pageTitle.ai_extend_overview',
          icon: 'MagicStick',
          permission: workspaceEntryPermissions(WORKSPACES['/ai-extend']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'ai-extend/process-detail/:id',
        name: 'AiExtendProcessDetail',
        component: () => import('@/views/ai-extend/process-detail.vue'),
        meta: {
          titleKey: 'pageTitle.ai_extend_process_detail',
          icon: 'MagicStick',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
    ],
  },
  {
    path: '/workflow',
    redirect: '/bpm',
  },
  {
    path: '/403',
    name: '403',
    component: () => import('@/views/403.vue'),
    // P3 4-6 修复：补全 meta，标识为公开路由免初始化检查
    meta: { titleKey: 'pageTitle.forbidden', hidden: true, public: true },
  },
  {
    path: '/404',
    name: '404',
    component: () => import('@/views/404.vue'),
    // P3 4-6 修复：补全 meta，标识为公开路由免初始化检查
    meta: { titleKey: 'pageTitle.notFound', hidden: true, public: true },
  },
  {
    path: '/:pathMatch(.*)*',
    redirect: '/404',
  },
];

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes,
});

/**
 * 动态导入 chunk 失败恢复：新版本发布后旧 index.html 引用的旧 chunk 已被删除，
 * 导航到懒加载页面会报「Failed to fetch dynamically imported module」。
 * 刷新页面会拉到新 index.html 与新 chunk 清单，故自动刷新一次；
 * sessionStorage 标记防止「后端/网络真不可用」时刷新死循环。
 */
const CHUNK_RECOVERY_FLAG = 'bx-erp-chunk-recovery';
router.onError?.((error, to) => {
  const message = error instanceof Error ? error.message : String(error);
  const isChunkLoadError =
    /Failed to fetch dynamically imported module|Importing a module script failed|error loading dynamically imported module|Loading chunk/i.test(
      message
    );
  if (!isChunkLoadError) {
    logger.error('路由导航错误:', error);
    return;
  }
  if (sessionStorage.getItem(CHUNK_RECOVERY_FLAG) === to.fullPath) {
    logger.error('动态导入失败且已尝试刷新恢复，停止重试:', error);
    return;
  }
  sessionStorage.setItem(CHUNK_RECOVERY_FLAG, to.fullPath);
  logger.warn('动态导入 chunk 失败，刷新页面加载最新版本:', error);
  window.location.assign(to.fullPath);
});

let initStatus: boolean | null = null;

/**
 *  v5 P0-8 修复：checkInitStatus 错误时默认 false（保守）
 *
 * 原实现 HTTP 错误或 catch 时默认 true，会导致后端 5xx/网络故障时
 * 守卫放行 /setup 检查，未初始化系统被误判为已初始化，跳过 setup 流程。
 * 现改为：仅 response.ok=true 且解析成功时设 true；否则保持 false，
 * 由守卫将用户引导至 /setup 完成初始化（失败安全）。
 */
async function checkInitStatus(): Promise<boolean> {
  if (initStatus !== null) return initStatus;
  //  v5 P0-8：默认 false（保守），仅明确成功才置 true
  let result = false;
  // CI/E2E 16+ 分片并发时后端响应显著变慢：不设本地 abort 硬超时（3s 超时会
  // 把"慢"误判为"未初始化"→ 守卫跳 /setup → 页面白屏连锁失败），
  // 交由浏览器默认网络超时；重试 3 次共 3 次机会，间隔递增
  for (let attempt = 0; attempt < 3 && !result; attempt++) {
    if (attempt > 0) await new Promise(r => setTimeout(r, 1000 * attempt));
    try {
      const response = await fetch(apiUrl('/init/status'), {
        method: 'GET',
        headers: { Accept: 'application/json' },
      });
      if (response.ok) {
        const data = await response.json();
        // 兼容两种格式：
        // 1. setup 模式：返回 { initialized: false, message: "..." }
        // 2. 正常模式：返回 { code: 200, data: { initialized: true, ... } }
        if (data.code === 200 && data.data !== undefined) {
          result = !!data.data.initialized;
        } else {
          result = !!data.initialized;
        }
      } else {
        //  v5 P0-8：HTTP 错误保持 false，记录日志
        logger.error(`检查系统初始化状态失败：HTTP ${response.status}（attempt ${attempt + 1}/3）`);
      }
    } catch (error) {
      //  v5 P0-8：catch 时保持 false，记录日志
      logger.error(`检查系统初始化状态失败（attempt ${attempt + 1}/3）:`, error);
    }
  }
  // 失败不缓存：初始化成功后后端自重启切换完整模式，重启窗口内刷新页面
  // 会探测全失败——若缓存 false 会把用户锁死在 /setup（模块级缓存只在整页
  // 刷新时清空），后端恢复后仍需再手动刷新才能逃出。仅成功结果缓存，
  // 失败保持 null 让下一次导航重查（每次重试 3 次共约 3s，开销可接受）。
  if (result) initStatus = true;
  return result;
}

/**
 * 重置前端缓存的初始化状态。
 *
 * 场景：用户在 setup 页面完成 `initialize-with-db` 之后，
 * 路由跳转过程中 `checkInitStatus()` 由于模块级缓存仍为 `false`
 * 会被路由守卫再次拉回 /setup。此函数用于在 Setup.vue 安装成功后
 * 主动将缓存置为 `true`，让守卫放行。
 */
export function resetInitStatus(initialized: boolean = true) {
  initStatus = initialized ? true : null;
}

export { canAccessDetailPermission, hasRoutePermission } from '@/utils/permissions';
import { hasRoutePermission } from '@/utils/permissions';

// 品牌后缀：读模块级共享公司档案的 short_name||name，档案为空/未加载时回退 i18n 品牌字面量。
// 回退发生在展示层（构造 title 字符串），非用 `?? / ||` 掩盖后端缺键；档案读失败由 composable 显式留痕。
const { company } = useCompanyProfile();
function resolveBrandSuffix(): string {
  return company.value?.short_name || company.value?.name || i18n.global.t('layout.brand');
}

// 路由标题：优先按 i18n 键解析（titleKey），未登记键的路由回退历史 title 字面量。
// locale 是 ref，watchEffect 内在 i18n.global.t 调用时读取即自动追踪，语言切换会重算 document.title。
function resolveRouteTitle(meta: Record<string, unknown>): string {
  const key = meta.titleKey as string | undefined;
  return key ? i18n.global.t(key) : ((meta.title as string) ?? '');
}

// 档案晚于首屏导航到达时，重算并回写 document.title 的品牌段（watchEffect 追踪 company 与 currentRoute）。
watchEffect(() => {
  const brand = resolveBrandSuffix();
  // currentRoute 在模块初始化期/无路由解析的测试环境下可能尚未就绪，取值前显式判空，
  // 不吞后端缺键——导航态标题由 router.beforeEach 负责，本 effect 仅响应档案晚到。
  const currentRoute = router.currentRoute;
  const routeTitle = currentRoute ? resolveRouteTitle(currentRoute.value.meta) : '';
  document.title = routeTitle ? `${routeTitle} - ${brand}` : brand;
});

router.beforeEach(async (to, _from, next) => {
  const title = resolveRouteTitle(to.meta);
  if (title) {
    document.title = `${title} - ${resolveBrandSuffix()}`;
  }

  if (to.path === '/setup') {
    next();
    return;
  }

  // P3 4-6 修复：用 meta.public 替代字符串硬编码列表，公开路由免初始化检查
  if (!to.meta.public && to.path !== '/login') {
    const initialized = await checkInitStatus();
    if (!initialized) {
      next({ path: '/setup' });
      return;
    }
  }

  if (to.meta.requiresAuth) {
    // access_token 存于 httpOnly Cookie，JS 不可读。
    // 以 userStore.userInfo 是否「完整」作为已登录判据；后端 getCurrentUser 失败则跳转登录。
    const userStore = useUserStore();
    // 缓存权限态（store 初始化自 localStorage，id=0/username=''）只够首屏权限渲染，
    // 缺有效 id 时不可信，必须照常 fetchUserInfo 拉全；缺 id 即「不完整」，触发补全。
    if (!userStore.userInfo?.id) {
      try {
        await userStore.fetchUserInfo();
      } catch (error) {
        logger.error('获取用户信息失败（未登录或会话已过期）:', error);
        // 401 已被 request.ts 拦截器处理并跳转登录，这里仅作为兜底
        next({ path: '/login', query: { redirect: to.fullPath } });
        return;
      }
    }

    // 客户门户准入必须先于权限码校验：门户面只向 role.code = customer 开放
    // （后端 require_portal_customer 是角色门 + 绑定门双闸，这里只是把越权与"进错面"
    // 在前端引导掉，不替代后端判定）。
    // 顺序很关键——员工路由带 meta.permission，而 customer 账号**没有任何员工权限码**，
    // 若先跑权限校验，customer 会被 /dashboard 弹到 /403，永远进不了门户。
    const roleCode = userStore.userInfo?.role_name;
    if (to.meta.portal && roleCode !== 'customer') {
      logger.warn(`客户门户仅向 customer 角色开放，当前角色=${roleCode ?? '未分配'}，跳转 /403`);
      next({ path: '/403' });
      return;
    }
    if (!to.meta.portal && roleCode === 'customer') {
      logger.info(`检测到 customer 角色账号访问员工面 ${to.path}，引导至 /portal`);
      next({ path: '/portal' });
      return;
    }

    // ：路由 meta.permission 权限码校验
    //  v5 P0-6 修复：移除"空权限放行"，空权限码用户应被拒绝（保守安全）
    // P2 1-12 修复：删除 role_name !== 'admin' 字符串硬编码绕过，
    // 改为后端为 system 角色注入 *:* 通配权限，统一走 hasRoutePermission 权限码校验
    // - 权限码匹配支持通配符（*:* 超级通配 / resource:* 资源通配）与 read/view 等价
    if (to.meta.permission && userStore.userInfo) {
      const user = userStore.userInfo;
      const userPerms = user.permissions || [];
      if (!hasRoutePermission(to.meta.permission, userPerms)) {
        logger.warn(
          `权限不足：访问 ${to.path} 需要权限码 ${JSON.stringify(to.meta.permission)}，用户持有 ${JSON.stringify(userPerms)}`
        );
        // C4 角色直访守卫：无权限直访先给单条中文无权限提示，再跳转 /403 结果页，
        // 保证不白屏（/403 为 public 路由必渲染）也不半开（本次导航被中止，目标页不挂载）。
        ElMessage.error(i18n.global.t('error.forbidden.routeMessage'));
        next({ path: '/403' });
        return;
      }
    }
  }

  next();
});

// V15 P2 20.2-C：路由切换后将焦点移到主内容区，确保键盘/屏幕阅读器用户不被留在已离开的区域
router.afterEach(to => {
  // 导航成功说明新 chunk 已加载，清除恢复标记，允许下次再失败时恢复
  if (sessionStorage.getItem(CHUNK_RECOVERY_FLAG) === to.fullPath) {
    sessionStorage.removeItem(CHUNK_RECOVERY_FLAG);
  }
  const main = document.querySelector('main, [role="main"], .main-content, #app');
  if (main instanceof HTMLElement) {
    main.setAttribute('tabindex', '-1');
    main.focus({ preventScroll: true });
  }
});

export default router;
