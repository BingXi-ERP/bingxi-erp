/**
 * 全量遍历配置——全部视图模块数据驱动框架（完整版）
 *
 * 清单来源：frontend/src/router/index.ts 真实路由（120+ 条）逐模块登记
 * 分层策略：Tier A（简单 CRUD，visit+新建+填表+保存+回读）
 *           Tier B（复杂单据，显式 spec 逐个真实业务链）
 *           Tier C（只读/报表/仪表盘，visit+白屏+表头渲染断言）
 *
 * uniqueKey：幂等清理依据（跑完按 API DELETE 回收，删不掉标记 skip-cleanup）
 * formFields：必填字段安全合成值（名称带时间戳、金额 1、数量 1、下拉选首项）
 */

export interface ModuleFormField {
  selector: string;
  value: string | number;
}

export interface TraversalModule {
  id: string;
  route: string;
  domain: string;
  tier: 'A' | 'B' | 'C';
  /**
   * 集合列表 GET 路径（/api/v1/erp 之后、以 route-snapshot.txt 为准）。
   * 消费语义：凡配置了 listApi 的模块（不分 tier）都由 42a-42d 经
   * ./list-api-probe.ts 的 strict 健康判据真实探测（2xx 判绿，401/403/404/
   * 其它 4xx/5xx 一律判红）——没有"配了但不发请求"的死配置档位。
   */
  listApi?: string;
  uniqueKey?: string;
  noCreate?: boolean;
}

const WORKSPACE_TAB_KEYS: Readonly<Record<string, readonly string[]>> = {
  '/dashboard': ['main'],
  '/customer': [
    'profile',
    'credit',
    'pool',
    'assignment',
    'leads',
    'opportunities',
    'collaboration',
    'analytics',
  ],
  '/quotations': ['main'],
  '/sales': ['orders', 'returns', 'contracts', 'custom'],
  '/color-cards/list': ['cards', 'issues', 'color-prices', 'batch-adjust', 'sales-price'],
  '/sales-analysis': ['main'],
  '/supplier': ['profile', 'evaluation', '360'],
  '/purchase': [
    'orders',
    'receipts',
    'inspections',
    'returns',
    'contracts',
    'prices',
    'outsourcing',
  ],
  '/product': ['products', 'sku-mapping', 'supplier-products', 'greige'],
  '/production': ['plan', 'capacity', 'shortage', 'scheduling', 'gantt'],
  '/dye-batch': [
    'batches',
    'recipes',
    'lab-dip',
    'bulk-approval',
    'production-recipes',
    'flow-cards',
    'chemicals',
  ],
  '/wage': ['main', 'labor-contracts', 'social-insurance', 'occupational-health'],
  '/inventory': ['main', 'batches', 'five-dimension'],
  '/warehouse': ['main', 'count', 'transfer', 'adjustment'],
  '/logistics': ['main', 'scanner'],
  '/finance': ['main'],
  '/ar': ['main', 'reconciliation', 'bad-debts', 'invoices'],
  '/ap': ['main'],
  '/voucher': ['vouchers', 'subjects', 'periods', 'adjustments', 'assist'],
  '/fixed-assets': ['assets', 'fund', 'budget', 'budget-approvals', 'cost', 'currency'],
  '/finance-report': ['reports', 'templates', 'analysis', 'subscriptions'],
  '/quality': ['main', '8d', 'fabric-inspections'],
  '/business-trace': ['trace', 'export', 'environmental', 'textile-safety', 'textile-master'],
  '/bpm': ['main', 'definitions', 'templates', 'approval'],
  '/ai-extend': ['overview', 'process-optimization', 'quality-prediction'],
  '/omni-audit': ['omni', 'logs', 'slow-query'],
  '/users': ['users', 'roles', 'departments', 'company', 'security'],
  '/permissions': ['permissions', 'fields', 'data', 'payment-methods', 'governance'],
  '/print-templates': ['templates', 'targets', 'export-approvals'],
  '/contract-templates': ['main'],
  '/notification': [
    'notifications',
    'oa',
    'email',
    'webhooks',
    'api-gateway',
    'payment-channels',
    'import',
  ],
  '/system-update': ['main', 'failover', 'number-rules'],
  '/advanced': ['main'],
};

/**
 * 全量模块清单（router/index.ts 真实路由映射）
 */
const BASE_TRAVERSAL_MODULES: TraversalModule[] = [
  // ===== 核心域（router 根级）=====
  { id: 'dashboard', route: '/dashboard', domain: 'core', tier: 'C', noCreate: true },
  // 系统管理域的功能页：原 /system 聚合 Tab 已拆成独立路由，遍历面按页面逐条登记。
  // 一律 tier C 且 noCreate：与拆分前唯一的 /system 条目保持同等遍历强度，不新增写侧断言。
  { id: 'users', route: '/users', domain: 'core', tier: 'C', noCreate: true },
  { id: 'permissions', route: '/permissions', domain: 'core', tier: 'C', noCreate: true },
  { id: 'notification', route: '/notification', domain: 'core', tier: 'C', noCreate: true },
  { id: 'omni-audit', route: '/omni-audit', domain: 'core', tier: 'C', noCreate: true },
  { id: 'business-trace', route: '/business-trace', domain: 'core', tier: 'C', noCreate: true },
  { id: 'components-demo', route: '/components-demo', domain: 'core', tier: 'C', noCreate: true },
  { id: 'workflow', route: '/workflow', domain: 'core', tier: 'C', noCreate: true },
  // print-templates 为内置模板只读展示（后端无创建端点），新建断言跳过
  {
    id: 'print-templates',
    route: '/print-templates',
    domain: 'system',
    tier: 'A',
    listApi: '/print-templates',
    noCreate: true,
  },
  { id: 'system-update', route: '/system-update', domain: 'system', tier: 'C', noCreate: true },
  { id: 'system-profile', route: '/system/profile', domain: 'system', tier: 'C', noCreate: true },
  {
    id: 'security-two-factor',
    route: '/security/two-factor-setup',
    domain: 'system',
    tier: 'C',
    noCreate: true,
  },
  {
    id: 'security-change-password',
    route: '/security/change-password',
    domain: 'system',
    tier: 'C',
    noCreate: true,
  },

  // ===== finance 域 =====
  { id: 'finance', route: '/finance', domain: 'finance', tier: 'C', noCreate: true },
  { id: 'wage', route: '/wage', domain: 'finance', tier: 'C', noCreate: true },
  { id: 'voucher', route: '/voucher', domain: 'finance', tier: 'B', listApi: '/vouchers' },
  { id: 'finance-report', route: '/finance-report', domain: 'finance', tier: 'C', noCreate: true },
  {
    id: 'fixed-assets',
    route: '/fixed-assets',
    domain: 'finance',
    tier: 'B',
    listApi: '/fixed-assets',
  },
  { id: 'ap', route: '/ap', domain: 'finance', tier: 'B', listApi: '/ap/invoices' },
  { id: 'ar', route: '/ar', domain: 'finance', tier: 'B', listApi: '/ar/invoices' },

  // ===== sales 域 =====
  { id: 'sales', route: '/sales', domain: 'sales', tier: 'C', noCreate: true },
  // 经营分析与 BI 多维分析合并为单入口双页签，登记唯一入口（旧 /bi/sales-analysis 为重定向）
  { id: 'sales-analysis', route: '/sales-analysis', domain: 'sales', tier: 'C', noCreate: true },
  { id: 'quotations', route: '/quotations', domain: 'sales', tier: 'B', listApi: '/quotations' },
  { id: 'quotations-new', route: '/quotations/new', domain: 'sales', tier: 'B', noCreate: true },
  // 合同模板为法务条款复核与启用的只读管理页，新建断言跳过
  {
    id: 'contract-templates',
    route: '/contract-templates',
    domain: 'sales',
    tier: 'A',
    listApi: '/contract-templates',
    noCreate: true,
  },
  // 本清单不登记 after-sales 模块：src/router/index.ts 无 /after-sales 路由，
  // 直达该地址人人 404。售后业务面真实入口是 /sales-returns 页面与
  // /custom-orders/{id}/after-sales/* 后端端点（打印族见 endpoints.config）。
  { id: 'logistics', route: '/logistics', domain: 'sales', tier: 'C', noCreate: true },

  // ===== purchase 域 =====
  { id: 'purchase', route: '/purchase', domain: 'purchase', tier: 'C', noCreate: true },
  // 客户集合 GET 在 /crm 组下（mod.rs nest /api/v1/erp/crm）：route-snapshot.txt:359
  {
    id: 'customer',
    route: '/customer',
    domain: 'crm',
    tier: 'A',
    listApi: '/crm/customers',
    uniqueKey: 'name',
  },

  // ===== supplier 域 =====
  // 供应商集合 GET 在 /purchase 组下（route-snapshot.txt:834）；根级只注册了
  // /suppliers/select 别名（snapshot:934），不存在根级集合 GET——不带前缀的 /suppliers
  // 打 GET 落 404，且 seg3 "suppliers" 虽在白名单（path_utils 词表）也无 GET 契约可寻。
  {
    id: 'supplier',
    route: '/supplier',
    domain: 'supplier',
    tier: 'A',
    listApi: '/purchase/suppliers',
    uniqueKey: 'name',
  },

  // ===== product/fabric 域 =====
  {
    id: 'product',
    route: '/product',
    domain: 'product',
    tier: 'A',
    listApi: '/products',
    uniqueKey: 'name',
  },
  {
    id: 'color-cards-list',
    route: '/color-cards/list',
    domain: 'fabric',
    tier: 'B',
    listApi: '/color-cards',
  },
  {
    id: 'dye-batch',
    route: '/dye-batch',
    domain: 'fabric',
    tier: 'B',
    listApi: '/production/dye-batches',
  },

  // ===== inventory 域 =====
  { id: 'inventory', route: '/inventory', domain: 'inventory', tier: 'C', noCreate: true },
  { id: 'warehouse', route: '/warehouse', domain: 'inventory', tier: 'A', listApi: '/warehouses' },

  // ===== production 域 =====
  { id: 'production', route: '/production', domain: 'production', tier: 'C', noCreate: true },
  // process-routes 不在本清单：前端 router/index.ts 无 /process-routes 路由、src/views
  // 下亦无对应页面组件，page.goto('/process-routes') 落到 catch-all/空白路由，
  // Tier A 的「新建」按钮断言必然 waitFor 超时。
  // 后端 /production/process-routes 端点确实存在（production.rs），属"有后端、
  // 无管理 UI"，不是可遍历的前端页面。

  // ===== quality 域 =====
  { id: 'quality', route: '/quality', domain: 'quality', tier: 'C', noCreate: true },

  // ===== bpm 域 =====
  { id: 'bpm', route: '/bpm', domain: 'bpm', tier: 'C', noCreate: true },

  // ===== advanced/ai 域 =====
  { id: 'advanced', route: '/advanced', domain: 'advanced', tier: 'C', noCreate: true },
  { id: 'ai-extend', route: '/ai-extend', domain: 'advanced', tier: 'C', noCreate: true },
];

function workspaceTabModules(): TraversalModule[] {
  return Object.entries(WORKSPACE_TAB_KEYS).flatMap(([workspacePath, tabKeys]) => {
    const base = BASE_TRAVERSAL_MODULES.find(module => module.route === workspacePath);
    if (!base) {
      throw new Error(`工作台 ${workspacePath} 缺少遍历基线，禁止静默跳过页签`);
    }
    return tabKeys.map(tabKey => ({
      id: `${base.id}-tab-${tabKey}`,
      route: `${workspacePath}?workspace_tab=${tabKey}`,
      domain: base.domain,
      tier: 'C',
      noCreate: true,
    }));
  });
}

export const TRAVERSAL_MODULES: TraversalModule[] = [
  ...BASE_TRAVERSAL_MODULES,
  ...workspaceTabModules(),
];

/**
 * 端点矩阵配置见 ./endpoints.config.ts（print 58 / export 50 / approve 48 全量）
 */
export {
  PRINT_ENDPOINTS,
  SENSITIVE_EXPORT_ENDPOINTS,
  NON_SENSITIVE_EXPORT_ENDPOINTS,
  APPROVE_ENDPOINTS,
} from './endpoints.config';
