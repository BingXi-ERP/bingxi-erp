import { apiUrl } from '@/api/base-url';
import { createRouter, createWebHistory } from 'vue-router';
import type { RouteRecordRaw } from 'vue-router';
import { watchEffect } from 'vue';
import MainLayout from '@/components/Layout/MainLayout.vue';
import WorkspaceShell from '@/components/WorkspaceShell.vue';
import { WORKSPACES, workspaceEntryPermissions } from '@/config/workspaces';
import { legacyRouteRedirect } from '@/config/route-retirement';
import { useUserStore } from '@/store/user';
import { logger } from '@/utils/logger';
// 公司档案服务端化：document.title 品牌段读共享档案（无则回退 i18n 字面量）。
// 与既有 store→api→request→router 同构：request 仅在运行时惰性用 router，模块求值期不触达，循环安全。
import { i18n } from '@/i18n';
import { useCompanyProfile } from '@/composables/useCompanyProfile';

/**
 * 路由元信息类型扩展（批次 3：前端路由 meta 补齐）
 *
 * - icon：Element Plus 图标组件名（与 MainLayout 菜单 icon 对齐）
 * - permission：访问该路由所需权限码（格式 "{resource}:{action}"，如 "inventory:read"）
 *   批次 22 v5 P0-6 修复后为严格模式：admin 角色绕过；空权限码用户不再放行；支持 "*" 通配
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
    meta: { title: '登录' },
  },
  {
    path: '/terms',
    name: 'Terms',
    component: () => import('@/views/legal/TermsView.vue'),
    meta: { title: '用户协议', public: true },
  },
  {
    path: '/privacy',
    name: 'Privacy',
    component: () => import('@/views/legal/PrivacyView.vue'),
    meta: { title: '隐私政策', public: true },
  },
  {
    path: '/setup',
    name: 'Setup',
    component: () => import('@/views/Setup.vue'),
    meta: { title: '系统初始化' },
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
          title: '仪表盘',
          icon: 'HomeFilled',
          permission: workspaceEntryPermissions(WORKSPACES['/dashboard']),
          requiresAuth: true,
        },
      },
      {
        // 旧聚合入口只留重定向：系统管理域的功能已各自成页并挂在导航树对应二级段下
        path: 'system',
        name: 'SystemLegacy',
        redirect: '/users',
        meta: { title: '系统管理', requiresAuth: true, hidden: true },
      },
      {
        path: 'users',
        name: 'Users',
        component: WorkspaceShell,
        meta: {
          title: '用户管理',
          icon: 'User',
          permission: workspaceEntryPermissions(WORKSPACES['/users']),
          requiresAuth: true,
        },
      },
      {
        path: 'roles',
        name: 'Roles',
        redirect: legacyRouteRedirect('/users?workspace_tab=roles'),
        meta: {
          title: '角色管理',
          icon: 'UserFilled',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'company',
        name: 'CompanyProfile',
        redirect: legacyRouteRedirect('/users?workspace_tab=company'),
        meta: {
          title: '公司信息',
          icon: 'OfficeBuilding',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'permissions',
        name: 'RolePermissions',
        component: WorkspaceShell,
        meta: {
          title: '权限管理',
          icon: 'Key',
          permission: workspaceEntryPermissions(WORKSPACES['/permissions']),
          requiresAuth: true,
        },
      },
      {
        path: 'field-permissions',
        name: 'FieldPermissions',
        redirect: legacyRouteRedirect('/permissions?workspace_tab=fields'),
        meta: {
          title: '字段权限',
          icon: 'Lock',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'webhooks',
        name: 'Webhooks',
        redirect: legacyRouteRedirect('/notification?workspace_tab=webhooks'),
        meta: {
          title: 'Webhook 配置',
          icon: 'Connection',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system/oa-announcements',
        name: 'SystemOaAnnouncements',
        redirect: legacyRouteRedirect('/notification?workspace_tab=oa'),
        meta: {
          title: 'OA公告管理',
          icon: 'Bell',
          permission: 'oa-announcements:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system/audit-log',
        name: 'SystemAuditLog',
        redirect: legacyRouteRedirect('/omni-audit?workspace_tab=logs'),
        meta: {
          title: '审计日志',
          icon: 'Setting',
          permission: 'audit-logs:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system/number-rules',
        name: 'SystemNumberRules',
        redirect: legacyRouteRedirect('/system-update?workspace_tab=number-rules'),
        meta: {
          title: i18n.global.t('system.numberRules.title'),
          icon: 'SetUp',
          permission: 'number-rules:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system/export-approvals',
        name: 'SystemExportApprovals',
        redirect: legacyRouteRedirect('/print-templates?workspace_tab=export-approvals'),
        meta: {
          title: '导出审批',
          icon: 'Lock',
          permission: 'audit-logs:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system/slow-query',
        name: 'SystemSlowQuery',
        redirect: legacyRouteRedirect('/omni-audit?workspace_tab=slow-query'),
        meta: {
          title: '慢查询审计',
          icon: 'Histogram',
          permission: 'audit-logs:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'finance',
        name: 'Finance',
        component: () => import('@/views/finance/index.vue'),
        meta: {
          title: '财务管理',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/finance']),
          requiresAuth: true,
        },
      },
      {
        path: 'period-adjustments',
        name: 'PeriodAdjustments',
        redirect: legacyRouteRedirect('/voucher?workspace_tab=adjustments'),
        meta: {
          title: '期末调整',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'budgets',
        name: 'BudgetApprovals',
        redirect: legacyRouteRedirect('/fixed-assets?workspace_tab=budget-approvals'),
        meta: {
          title: '预算审批',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'invoice-details',
        name: 'InvoiceDetails',
        redirect: legacyRouteRedirect('/ar?workspace_tab=invoices'),
        meta: {
          title: '发票审批',
          icon: 'Tickets',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        // 旧会计期间页已由 /accounting-period 取代，保留路径做书签与旧链接重定向。
        path: 'periods',
        name: 'AccountingPeriods',
        redirect: '/accounting-period',
        meta: {
          title: '会计期间',
          icon: 'Calendar',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'ap',
        name: 'AP',
        component: () => import('@/views/ap/index.vue'),
        // 应付域壳页门控：只认后端 PERMISSION_RESOURCES 在册的应付族细键（九枚 = 六个页签
        // 各自入口判据的并集），不再用粗域键 finance:read——后者经 COARSE_DOMAIN_RESOURCES
        // 展开为整个财务域 51 枚细资源的并集，只持凭证/工资/汇率/成本读权的岗位（含出纳）
        // 也能打开应付壳页，属跨域越权入口。
        // 本数组与 constants/permissions.ts 的 AP_SHELL_ENTRY_PERMISSIONS 由静态锁
        // tests/unit/ap-shell-permission-lock.test.ts 逐字互锁，因此保留单引号字面量数组。
        meta: {
          title: '应付管理',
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
          title: '应收管理',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/ar']),
          requiresAuth: true,
        },
      },
      // 面料三域各自以独立页为权威入口（坯布/染色批次/染色配方），旧容器 /fabric 与
      // 深链 /fabric/greige 一律收敛到坯布页；坯布页同时承接原容器的入库出库操作。
      {
        path: 'fabric',
        redirect: '/greige-fabrics',
      },
      {
        path: 'fabric/greige',
        redirect: '/greige-fabrics',
      },
      {
        path: 'inventory',
        name: 'Inventory',
        component: WorkspaceShell,
        meta: {
          title: '库存管理',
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
          title: '销售管理',
          icon: 'ShoppingCart',
          permission: workspaceEntryPermissions(WORKSPACES['/sales']),
          requiresAuth: true,
        },
      },
      {
        path: 'sales/orders/:id',
        name: 'SalesOrderDetail',
        component: () => import('@/views/sales/OrderDetail.vue'),
        meta: {
          title: '销售订单详情',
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
          title: '采购管理',
          icon: 'ShoppingCart',
          permission: workspaceEntryPermissions(WORKSPACES['/purchase']),
          requiresAuth: true,
        },
      },
      {
        path: 'purchase/sku-mapping',
        name: 'SkuMapping',
        redirect: legacyRouteRedirect('/product?workspace_tab=sku-mapping'),
        meta: {
          title: 'SKU对照表',
          icon: 'Link',
          permission: 'sku-mappings:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'purchase/supplier-product',
        name: 'SupplierProduct',
        redirect: legacyRouteRedirect('/product?workspace_tab=supplier-products'),
        meta: {
          title: '供应商商品',
          icon: 'Goods',
          permission: 'supplier-products:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'customer',
        name: 'Customer',
        component: WorkspaceShell,
        meta: {
          title: '客户管理',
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
          title: '供应商管理',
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
          title: '产品管理',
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
          title: '仓库管理',
          icon: 'Box',
          permission: workspaceEntryPermissions(WORKSPACES['/warehouse']),
          requiresAuth: true,
        },
      },
      {
        path: 'departments',
        name: 'Departments',
        redirect: legacyRouteRedirect('/users?workspace_tab=departments'),
        meta: {
          title: '部门管理',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'greige-fabrics',
        name: 'GreigeFabrics',
        redirect: legacyRouteRedirect('/product?workspace_tab=greige'),
        meta: {
          title: '坯布管理',
          icon: 'Goods',
          permission: ['greige-fabrics:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'sales-returns',
        name: 'SalesReturns',
        redirect: legacyRouteRedirect('/sales?workspace_tab=returns'),
        meta: {
          title: '销售退货管理',
          icon: 'ShoppingCart',
          permission: 'sales:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'supplier-evaluation',
        name: 'SupplierEvaluation',
        redirect: legacyRouteRedirect('/supplier?workspace_tab=evaluation'),
        meta: { title: '供应商评估', requiresAuth: true, hidden: true },
      },
      {
        path: 'customer-credit',
        name: 'CustomerCredit',
        redirect: legacyRouteRedirect('/customer?workspace_tab=credit'),
        meta: {
          title: '客户信用管理',
          icon: 'User',
          // 进入键与本列表请求派生键同源，防止持粗键进页而列表被后端按细键拒绝
          permission: 'customer-credits:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'inventory-count',
        name: 'InventoryCount',
        redirect: legacyRouteRedirect('/warehouse?workspace_tab=count'),
        meta: {
          title: '库存盘点',
          icon: 'Box',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'inventory-transfer',
        name: 'InventoryTransfer',
        redirect: legacyRouteRedirect('/warehouse?workspace_tab=transfer'),
        meta: {
          title: '库存调拨',
          icon: 'Box',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'inventory-adjustment',
        name: 'InventoryAdjustment',
        redirect: legacyRouteRedirect('/warehouse?workspace_tab=adjustment'),
        meta: {
          title: '库存调整',
          icon: 'Box',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'ar-reconciliation',
        name: 'ArReconciliation',
        redirect: legacyRouteRedirect('/ar?workspace_tab=reconciliation'),
        meta: {
          title: '应收对账',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'finance-report',
        name: 'FinanceReport',
        component: WorkspaceShell,
        meta: {
          title: '财务报表',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/finance-report']),
          requiresAuth: true,
        },
      },
      {
        path: 'purchase-receipt',
        name: 'PurchaseReceipt',
        redirect: legacyRouteRedirect('/purchase?workspace_tab=receipts'),
        meta: {
          title: '采购入库',
          icon: 'ShoppingCart',
          permission: 'purchases:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'fixed-assets',
        name: 'FixedAssets',
        component: WorkspaceShell,
        meta: {
          title: '固定资产管理',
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
          title: '审批管理',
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
          title: '质量管理',
          icon: 'Cpu',
          permission: workspaceEntryPermissions(WORKSPACES['/quality']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        // 客户列表唯一入口为 /customer（标签与负责人列已并入）；旧 /crm 保留字面量重定向，
        // 不 404 也不保留第二份列表实现。原客户分级页签迁入 /customer 工作台。
        path: 'crm',
        redirect: '/customer',
      },
      {
        path: 'crm/pool',
        name: 'CRMPool',
        redirect: legacyRouteRedirect('/customer?workspace_tab=pool'),
        meta: {
          title: '公海客户池',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'crm/assignment',
        name: 'CRMAssignment',
        redirect: legacyRouteRedirect('/customer?workspace_tab=assignment'),
        meta: {
          title: '客户分配',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'crm/detail/:id',
        name: 'CRMDetail',
        component: () => import('@/views/crm/detail.vue'),
        meta: {
          title: '客户360视图',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - CRM线索管理
      {
        path: 'crm/leads',
        name: 'CRMLeads',
        redirect: legacyRouteRedirect('/customer?workspace_tab=leads'),
        meta: {
          title: '线索管理',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - CRM商机管理
      {
        path: 'crm/opportunities',
        name: 'CRMOpportunities',
        redirect: legacyRouteRedirect('/customer?workspace_tab=opportunities'),
        meta: {
          title: '商机管理',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'advanced',
        name: 'Advanced',
        component: () => import('@/views/advanced/index.vue'),
        meta: {
          title: '高级功能',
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
          title: '生产计划',
          icon: 'Cpu',
          permission: workspaceEntryPermissions(WORKSPACES['/production']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'customer-collab',
        name: 'CustomerCollab',
        redirect: legacyRouteRedirect('/customer?workspace_tab=collaboration'),
        meta: {
          title: '合同签署与客户协作',
          icon: 'Stamp',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'labor-contracts',
        name: 'LaborContracts',
        redirect: legacyRouteRedirect('/wage?workspace_tab=labor-contracts'),
        meta: {
          title: '劳动合同',
          icon: 'Postcard',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'social-insurance',
        name: 'SocialInsurance',
        redirect: legacyRouteRedirect('/wage?workspace_tab=social-insurance'),
        meta: {
          title: '社保管理',
          icon: 'Umbrella',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'environmental-compliance',
        name: 'EnvironmentalCompliance',
        redirect: legacyRouteRedirect('/business-trace?workspace_tab=environmental'),
        meta: {
          title: '环保合规',
          icon: 'Leaf',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'occupational-health',
        name: 'OccupationalHealth',
        redirect: legacyRouteRedirect('/wage?workspace_tab=occupational-health'),
        meta: {
          title: '职业健康',
          icon: 'FirstAidKit',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system-governance',
        name: 'SystemGovernance',
        redirect: legacyRouteRedirect('/permissions?workspace_tab=governance'),
        meta: {
          title: '系统治理中心',
          icon: 'Setting',
          permission: 'admin:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'export-compliance',
        name: 'ExportCompliance',
        redirect: legacyRouteRedirect('/business-trace?workspace_tab=export'),
        meta: {
          title: '外贸合规中心',
          icon: 'Ship',
          permission: 'sales:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'textile-safety',
        name: 'TextileSafety',
        redirect: legacyRouteRedirect('/business-trace?workspace_tab=textile-safety'),
        meta: {
          title: '纺织品安全送检',
          icon: 'CircleCheck',
          permission: ['textile-submissions:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'textile-safety-master',
        name: 'TextileSafetyMaster',
        redirect: legacyRouteRedirect('/business-trace?workspace_tab=textile-master'),
        meta: {
          title: '纺织品安全判定主数据',
          icon: 'SetUp',
          permission: ['textile-test-items:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'wage',
        name: 'Wage',
        component: WorkspaceShell,
        meta: {
          title: '产量工资',
          icon: 'Coin',
          permission: workspaceEntryPermissions(WORKSPACES['/wage']),
          requiresAuth: true,
        },
      },
      {
        path: 'chemicals',
        name: 'Chemicals',
        redirect: legacyRouteRedirect('/dye-batch?workspace_tab=chemicals'),
        meta: {
          title: '染化料管理',
          icon: 'Connection',
          permission: ['chemicals:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'fabric-inspections',
        name: 'FabricInspections',
        redirect: legacyRouteRedirect('/quality?workspace_tab=fabric-inspections'),
        meta: {
          title: '验布管理',
          icon: 'Search',
          permission: ['fabric-inspections:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'quality-8d',
        name: 'Quality8d',
        redirect: legacyRouteRedirect('/quality?workspace_tab=8d'),
        meta: {
          title: '质量 8D',
          icon: 'Checked',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'bad-debts',
        name: 'BadDebts',
        redirect: legacyRouteRedirect('/ar?workspace_tab=bad-debts'),
        meta: {
          title: '坏账管理',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'outsourcing',
        name: 'Outsourcing',
        redirect: legacyRouteRedirect('/purchase?workspace_tab=outsourcing'),
        meta: {
          title: '委外管理',
          icon: 'Box',
          permission: ['outsourcing-orders:read', 'outsourcing-receipts:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'flow-cards',
        name: 'FlowCards',
        redirect: legacyRouteRedirect('/dye-batch?workspace_tab=flow-cards'),
        meta: {
          title: '流转卡管理',
          icon: 'Tickets',
          permission: ['flow-cards:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'lab-dip',
        name: 'LabDip',
        redirect: legacyRouteRedirect('/dye-batch?workspace_tab=lab-dip'),
        meta: {
          title: '打样管理',
          icon: 'Brush',
          permission: ['lab-dip:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'bulk-color-approval',
        name: 'BulkColorApproval',
        redirect: legacyRouteRedirect('/dye-batch?workspace_tab=bulk-approval'),
        meta: {
          title: '大货批色审批',
          icon: 'Checked',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'production-recipes',
        name: 'ProductionRecipes',
        redirect: legacyRouteRedirect('/dye-batch?workspace_tab=production-recipes'),
        meta: {
          title: '生产配方',
          icon: 'Document',
          permission: ['production-recipes:read'],
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'capacity',
        name: 'Capacity',
        redirect: legacyRouteRedirect('/production?workspace_tab=capacity'),
        meta: {
          title: '产能分析',
          icon: 'Cpu',
          permission: ['capacity:read'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'material-shortage',
        name: 'MaterialShortage',
        redirect: legacyRouteRedirect('/production?workspace_tab=shortage'),
        meta: {
          title: '缺料预警',
          icon: 'Cpu',
          permission: ['material-shortage:read'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'cost',
        name: 'Cost',
        redirect: legacyRouteRedirect('/fixed-assets?workspace_tab=cost'),
        meta: {
          title: '成本归集',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'budget',
        name: 'Budget',
        redirect: legacyRouteRedirect('/fixed-assets?workspace_tab=budget'),
        meta: {
          title: '预算管理',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'fund',
        name: 'Fund',
        redirect: legacyRouteRedirect('/fixed-assets?workspace_tab=fund'),
        meta: {
          title: '资金管理',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'financial-analysis',
        name: 'FinancialAnalysis',
        redirect: legacyRouteRedirect('/finance-report?workspace_tab=analysis'),
        meta: {
          title: '财务分析',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'currency',
        name: 'Currency',
        redirect: legacyRouteRedirect('/fixed-assets?workspace_tab=currency'),
        meta: {
          title: '多币种管理',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'notification',
        name: 'Notification',
        component: WorkspaceShell,
        meta: {
          title: '通知中心',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/notification']),
          requiresAuth: true,
        }, // 通知中心读面端点 GET /notifications 的鉴权键即 notifications:read，路由入口与读面同源
      },
      {
        path: 'data-permission',
        name: 'DataPermission',
        redirect: legacyRouteRedirect('/permissions?workspace_tab=data'),
        meta: {
          title: '数据权限管理',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'inventory-batch',
        name: 'InventoryBatch',
        redirect: legacyRouteRedirect('/inventory?workspace_tab=batches'),
        meta: {
          title: '批次管理',
          icon: 'Box',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'five-dimension',
        name: 'FiveDimension',
        redirect: legacyRouteRedirect('/inventory?workspace_tab=five-dimension'),
        meta: {
          title: '五维管理',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'assist-accounting',
        name: 'AssistAccounting',
        redirect: legacyRouteRedirect('/voucher?workspace_tab=assist'),
        meta: {
          title: '辅助核算',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'business-trace',
        name: 'BusinessTrace',
        component: WorkspaceShell,
        meta: {
          title: '业务追溯',
          icon: 'List',
          permission: workspaceEntryPermissions(WORKSPACES['/business-trace']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'barcode-scanner',
        name: 'BarcodeScanner',
        redirect: legacyRouteRedirect('/logistics?workspace_tab=scanner'),
        meta: {
          title: '扫码功能',
          icon: 'List',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'omni-audit',
        name: 'OmniAudit',
        component: WorkspaceShell,
        meta: {
          title: '全量审计',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/omni-audit']),
          requiresAuth: true,
        },
      },
      {
        path: 'scheduling',
        name: 'Scheduling',
        redirect: legacyRouteRedirect('/production?workspace_tab=scheduling'),
        meta: {
          title: '生产排程',
          icon: 'Cpu',
          permission: ['scheduling:read'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'scheduling/gantt',
        name: 'SchedulingGantt',
        redirect: legacyRouteRedirect('/production?workspace_tab=gantt'),
        meta: {
          title: '排程甘特图',
          icon: 'Cpu',
          permission: ['scheduling:read'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'components-demo',
        name: 'ComponentsDemo',
        component: () => import('@/views/components-demo/index.vue'),
        meta: {
          title: '组件示例',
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
          title: '凭证管理',
          icon: 'Money',
          permission: workspaceEntryPermissions(WORKSPACES['/voucher']),
          requiresAuth: true,
        },
      },
      // 新增路由 - 会计科目管理
      {
        path: 'account-subject',
        name: 'AccountSubject',
        redirect: legacyRouteRedirect('/voucher?workspace_tab=subjects'),
        meta: {
          title: '会计科目管理',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 新增路由 - 会计期间管理
      {
        path: 'accounting-period',
        name: 'AccountingPeriod',
        redirect: legacyRouteRedirect('/voucher?workspace_tab=periods'),
        meta: {
          title: '会计期间管理',
          icon: 'Money',
          permission: 'finance:read',
          requiresAuth: true,
          hidden: true,
        },
      },

      // 新增路由 - 报表模板
      {
        path: 'report-templates',
        name: 'ReportTemplates',
        redirect: legacyRouteRedirect('/finance-report?workspace_tab=templates'),
        meta: {
          title: '报表中心',
          icon: 'Setting',
          permission: 'audit-logs:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - BPM流程定义
      {
        path: 'bpm/definitions',
        name: 'BPMDefinitions',
        redirect: legacyRouteRedirect('/bpm?workspace_tab=definitions'),
        meta: {
          title: '流程定义管理',
          icon: 'List',
          // 页面数据面是 GET /bpm/definitions，资源段消歧后为 bpm-definitions
          permission: 'bpm-definitions:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - BPM流程模板
      {
        path: 'bpm/templates',
        name: 'BPMTemplates',
        redirect: legacyRouteRedirect('/bpm?workspace_tab=templates'),
        meta: {
          title: '流程模板管理',
          icon: 'List',
          // 页面数据面是 GET /bpm/templates，资源段消歧后为 bpm-templates
          permission: 'bpm-templates:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - BPM审批中心
      {
        path: 'bpm/approval',
        name: 'BPMApproval',
        redirect: legacyRouteRedirect('/bpm?workspace_tab=approval'),
        meta: {
          title: '审批中心',
          icon: 'List',
          // 本页两个数据面：待办/已办列表（GET /bpm/tasks/pending、/completed →
          // bpm-tasks:read）与审批执行入口（POST /bpm/approval/execute → bpm-approvals:create，
          // 该面只有 POST，没有 read 形态的派生键）
          permission: ['bpm-tasks:read', 'bpm-approvals:create'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 增强版应收对账
      {
        // 增强对账并入应收工作台的对账页签，并保留该页内 enhanced 状态
        path: 'ar-reconciliation/enhanced',
        redirect: legacyRouteRedirect('/ar?workspace_tab=reconciliation&tab=enhanced'),
      },
      // 新增路由 - CRM 高级分析
      {
        path: 'crm-enhanced',
        name: 'CrmEnhanced',
        redirect: legacyRouteRedirect('/customer?workspace_tab=analytics'),
        meta: {
          title: 'CRM 高级分析',
          icon: 'User',
          permission: 'customers:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 新增路由 - 供应商 360
      {
        path: 'supplier-enhanced',
        name: 'SupplierEnhanced',
        redirect: legacyRouteRedirect('/supplier?workspace_tab=360'),
        meta: { title: '供应商 360', requiresAuth: true, hidden: true },
      },
      // 新增路由 - 销售分析
      {
        path: 'sales-analysis',
        name: 'SalesAnalysis',
        component: () => import('@/views/sales-analysis/index.vue'),
        meta: {
          title: '销售分析',
          icon: 'ShoppingCart',
          permission: workspaceEntryPermissions(WORKSPACES['/sales-analysis']),
          requiresAuth: true,
        },
      },
      // 新增路由 - 安全管理
      {
        path: 'security',
        name: 'Security',
        redirect: legacyRouteRedirect('/users?workspace_tab=security'),
        meta: {
          title: '安全管理',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 双因素认证(修复 user-profile 死链)
      {
        path: 'security/two-factor-setup',
        name: 'SecurityTwoFactorSetup',
        component: () => import('@/views/security/TwoFactorSetup.vue'),
        meta: {
          title: '双因素认证',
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
          title: '修改密码',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'dye-recipe',
        name: 'DyeRecipe',
        redirect: legacyRouteRedirect('/dye-batch?workspace_tab=recipes'),
        meta: {
          title: '染色配方',
          icon: 'Cpu',
          permission: ['dye-recipes:read'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'dye-batch',
        name: 'DyeBatch',
        component: WorkspaceShell,
        meta: {
          title: '染色批次',
          icon: 'Cpu',
          permission: workspaceEntryPermissions(WORKSPACES['/dye-batch']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'purchase-contract',
        name: 'PurchaseContract',
        redirect: legacyRouteRedirect('/purchase?workspace_tab=contracts'),
        meta: {
          title: '采购合同',
          icon: 'ShoppingCart',
          permission: 'purchases:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'sales-contract',
        name: 'SalesContract',
        redirect: legacyRouteRedirect('/sales?workspace_tab=contracts'),
        meta: {
          title: '销售合同',
          icon: 'ShoppingCart',
          permission: 'sales:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'purchase-price',
        name: 'PurchasePrice',
        redirect: legacyRouteRedirect('/purchase?workspace_tab=prices'),
        meta: {
          title: '采购价格',
          icon: 'ShoppingCart',
          permission: 'purchases:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'sales-price',
        name: 'SalesPrice',
        redirect: legacyRouteRedirect('/color-cards/list?workspace_tab=sales-price'),
        meta: {
          title: '销售价格',
          icon: 'ShoppingCart',
          permission: 'sales:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 新增路由 - 邮件管理
      {
        path: 'email',
        name: 'Email',
        redirect: legacyRouteRedirect('/notification?workspace_tab=email'),
        meta: {
          title: '邮件管理',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 主备隔离监控
      {
        path: 'admin/failover',
        name: 'AdminFailover',
        redirect: legacyRouteRedirect('/system-update?workspace_tab=failover'),
        meta: {
          title: '主备隔离监控',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      // 新增路由 - 采购检验
      {
        path: 'purchase-inspection',
        name: 'PurchaseInspection',
        redirect: legacyRouteRedirect('/purchase?workspace_tab=inspections'),
        meta: {
          title: '采购检验',
          icon: 'ShoppingCart',
          permission: 'purchases:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 新增路由 - 采购退货
      {
        path: 'purchase-return',
        name: 'PurchaseReturn',
        redirect: legacyRouteRedirect('/purchase?workspace_tab=returns'),
        meta: {
          title: '采购退货',
          icon: 'ShoppingCart',
          permission: 'purchases:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 新增路由 - 物流管理
      {
        path: 'logistics',
        name: 'Logistics',
        component: WorkspaceShell,
        meta: {
          title: '物流管理',
          icon: 'Box',
          permission: workspaceEntryPermissions(WORKSPACES['/logistics']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'quality-standards',
        name: 'QualityStandards',
        redirect: legacyRouteRedirect('/quality'),
        meta: {
          title: '质量标准',
          icon: 'Cpu',
          permission: ['quality-standards:read'],
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'data-import',
        name: 'DataImport',
        redirect: legacyRouteRedirect('/notification?workspace_tab=import'),
        meta: {
          title: '数据导入',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'print-templates',
        name: 'PrintTemplates',
        component: WorkspaceShell,
        meta: {
          title: '打印模板',
          icon: 'Setting',
          permission: workspaceEntryPermissions(WORKSPACES['/print-templates']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'print-targets',
        name: 'PrintTargets',
        redirect: legacyRouteRedirect('/print-templates?workspace_tab=targets'),
        meta: {
          title: '打印目标',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'api-gateway',
        name: 'ApiGateway',
        redirect: legacyRouteRedirect('/notification?workspace_tab=api-gateway'),
        meta: {
          title: 'API网关',
          icon: 'Setting',
          permission: 'users:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'system/payment-channels',
        name: 'PaymentChannels',
        redirect: legacyRouteRedirect('/notification?workspace_tab=payment-channels'),
        meta: {
          title: i18n.global.t('paymentChannels.title'),
          icon: 'Setting',
          permission: 'payment-channels:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      {
        path: 'system-update',
        name: 'SystemUpdate',
        component: WorkspaceShell,
        meta: {
          title: '系统更新',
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
          title: '个人信息',
          icon: 'Setting',
          permission: 'users:read',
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
          title: '报价单管理',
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
          title: '新建报价单',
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
          title: '报价单详情',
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
          title: '编辑报价单',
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
          title: '报价单审批',
          icon: 'ShoppingCart',
          permission: 'quotations:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 定制订单模块 - 列表 + 新建 + 详情 + 跟踪
      {
        path: 'custom-orders',
        name: 'CustomOrderList',
        redirect: legacyRouteRedirect('/sales?workspace_tab=custom'),
        meta: {
          title: '定制订单管理',
          icon: 'Cpu',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'custom-orders/new',
        name: 'CustomOrderCreate',
        component: () => import('@/views/custom-orders/create.vue'),
        meta: {
          title: '新建定制订单',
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
          title: '定制订单详情',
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
          title: '定制订单编辑',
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
          title: '工艺跟踪',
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
          title: '色卡列表',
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
          title: '新建色卡',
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
          title: '色卡详情',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'color-cards/issues',
        name: 'ColorCardIssue',
        redirect: legacyRouteRedirect('/color-cards/list?workspace_tab=issues'),
        // V15 P1 10.6-5：路由权限改为 color_card_issue:read（与 init_admin_permissions.sql 一致）
        meta: {
          title: '色卡发放管理',
          icon: 'Goods',
          permission: 'color_card_issue:read',
          requiresAuth: true,
          hidden: true,
        },
      },
      // 面料多色号定价扩展模块（P0-5）
      {
        path: 'color-prices/list',
        name: 'ColorPriceList',
        redirect: legacyRouteRedirect('/color-cards/list?workspace_tab=color-prices'),
        meta: {
          title: '色号价格列表',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'color-prices/create',
        name: 'ColorPriceCreate',
        // 修复：原指向 list.vue（错配）→ 改为专用 create.vue
        component: () => import('@/views/color-prices/create.vue'),
        meta: {
          title: '新建色号价格',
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
          title: '色号价格详情',
          icon: 'Goods',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'color-prices/batch-adjust',
        name: 'ColorPriceBatchAdjust',
        redirect: legacyRouteRedirect('/color-cards/list?workspace_tab=batch-adjust'),
        meta: {
          title: '批量调价',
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
          title: 'AI 分析深化',
          icon: 'MagicStick',
          permission: workspaceEntryPermissions(WORKSPACES['/ai-extend']),
          requiresAuth: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'ai-extend/process-optimization',
        name: 'AiExtendProcessOptimization',
        redirect: legacyRouteRedirect('/ai-extend?workspace_tab=process-optimization'),
        meta: {
          title: 'AI 工艺优化',
          icon: 'MagicStick',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'ai-extend/process-detail/:id',
        name: 'AiExtendProcessDetail',
        component: () => import('@/views/ai-extend/process-detail.vue'),
        meta: {
          title: '工艺优化详情',
          icon: 'MagicStick',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        path: 'ai-extend/quality-prediction',
        name: 'AiExtendQualityPrediction',
        redirect: legacyRouteRedirect('/ai-extend?workspace_tab=quality-prediction'),
        meta: {
          title: 'AI 质量预测',
          icon: 'MagicStick',
          permission: 'inventory:read',
          requiresAuth: true,
          hidden: true,
        }, // 该入口要求下方 meta.permission 列出的模块读权限键
      },
      {
        // BI 多维分析并入 /sales-analysis 的第二页签（?tab=bi），旧地址保留重定向
        path: 'bi/sales-analysis',
        redirect: '/sales-analysis?tab=bi',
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
    meta: { title: '无权限', hidden: true, public: true },
  },
  {
    path: '/404',
    name: '404',
    component: () => import('@/views/404.vue'),
    // P3 4-6 修复：补全 meta，标识为公开路由免初始化检查
    meta: { title: '页面不存在', hidden: true, public: true },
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

let initStatus: boolean | null = null;

/**
 * 批次 22 v5 P0-8 修复：checkInitStatus 错误时默认 false（保守）
 *
 * 原实现 HTTP 错误或 catch 时默认 true，会导致后端 5xx/网络故障时
 * 守卫放行 /setup 检查，未初始化系统被误判为已初始化，跳过 setup 流程。
 * 现改为：仅 response.ok=true 且解析成功时设 true；否则保持 false，
 * 由守卫将用户引导至 /setup 完成初始化（失败安全）。
 */
async function checkInitStatus(): Promise<boolean> {
  if (initStatus !== null) return initStatus;
  // 批次 22 v5 P0-8：默认 false（保守），仅明确成功才置 true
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
        // 批次 22 v5 P0-8：HTTP 错误保持 false，记录日志
        logger.error(`检查系统初始化状态失败：HTTP ${response.status}（attempt ${attempt + 1}/3）`);
      }
    } catch (error) {
      // 批次 22 v5 P0-8：catch 时保持 false，记录日志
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

// 档案晚于首屏导航到达时，重算并回写 document.title 的品牌段（watchEffect 追踪 company 与 currentRoute）。
watchEffect(() => {
  const brand = resolveBrandSuffix();
  // currentRoute 在模块初始化期/无路由解析的测试环境下可能尚未就绪，取值前显式判空，
  // 不吞后端缺键——导航态标题由 router.beforeEach 负责，本 effect 仅响应档案晚到。
  const currentRoute = router.currentRoute;
  const routeTitle = currentRoute ? (currentRoute.value.meta.title as string) || '' : '';
  document.title = routeTitle ? `${routeTitle} - ${brand}` : brand;
});

router.beforeEach(async (to, _from, next) => {
  const title = to.meta.title as string;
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

    // 批次 3：路由 meta.permission 权限码校验
    // 批次 22 v5 P0-6 修复：移除"空权限放行"，空权限码用户应被拒绝（保守安全）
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
        next({ path: '/403' });
        return;
      }
    }
  }

  next();
});

// V15 P2 20.2-C：路由切换后将焦点移到主内容区，确保键盘/屏幕阅读器用户不被留在已离开的区域
router.afterEach(() => {
  const main = document.querySelector('main, [role="main"], .main-content, #app');
  if (main instanceof HTMLElement) {
    main.setAttribute('tabindex', '-1');
    main.focus({ preventScroll: true });
  }
});

export default router;
