import { defineAsyncComponent, type AsyncComponentLoader, type Component } from 'vue';
import WorkspaceTabLoading from '@/components/WorkspaceTabLoading.vue';
import WorkspaceTabError from '@/components/WorkspaceTabError.vue';

export interface WorkspaceTabDefinition {
  key: string;
  labelKey: string;
  component: Component;
  permissions: string | string[];
}

export interface WorkspaceDefinition {
  path: string;
  titleKey: string;
  tabs: WorkspaceTabDefinition[];
  /** 显式入口门控：与页签细粒度权限解耦，用于收敛控制台入口可见性（缺省取页签并集） */
  entryPermissions?: string[];
}

export type WorkspacePermissionPredicate = (permission: string | string[]) => boolean;

const MENU_LABEL_KEYS = {
  accountSubject: 'layout.menu.accountSubject',
  accountingPeriod: 'layout.menu.accountingPeriod',
  advanced: 'layout.menu.advanced',
  aiExtend: 'layout.menu.aiExtend',
  aiProcessOptimization: 'layout.menu.aiProcessOptimization',
  aiQualityPrediction: 'layout.menu.aiQualityPrediction',
  ap: 'layout.menu.ap',
  apiGateway: 'layout.menu.apiGateway',
  ar: 'layout.menu.ar',
  arReconciliation: 'layout.menu.arReconciliation',
  assistAccounting: 'layout.menu.assistAccounting',
  auditLog: 'layout.menu.auditLog',
  badDebts: 'layout.menu.badDebts',
  barcodeScanner: 'layout.menu.barcodeScanner',
  bpm: 'layout.menu.bpm',
  bpmApproval: 'layout.menu.bpmApproval',
  bpmDefinitions: 'layout.menu.bpmDefinitions',
  bpmTemplates: 'layout.menu.bpmTemplates',
  budget: 'layout.menu.budget',
  budgetApprovals: 'layout.menu.budgetApprovals',
  bulkColorApproval: 'layout.menu.bulkColorApproval',
  businessTrace: 'layout.menu.businessTrace',
  capacity: 'layout.menu.capacity',
  chemicals: 'layout.menu.chemicals',
  colorCardsIssue: 'layout.menu.colorCardsIssue',
  colorCardsList: 'layout.menu.colorCardsList',
  colorPricesBatchAdjust: 'layout.menu.colorPricesBatchAdjust',
  colorPricesList: 'layout.menu.colorPricesList',
  companyProfile: 'layout.menu.companyProfile',
  cost: 'layout.menu.cost',
  crmAssignment: 'layout.menu.crmAssignment',
  crmEnhanced: 'layout.menu.crmEnhanced',
  crmLeads: 'layout.menu.crmLeads',
  crmOpportunities: 'layout.menu.crmOpportunities',
  crmPool: 'layout.menu.crmPool',
  currency: 'layout.menu.currency',
  customOrders: 'layout.menu.customOrders',
  customer: 'layout.menu.customer',
  customerCollab: 'layout.menu.customerCollab',
  customerCredit: 'layout.menu.customerCredit',
  dashboard: 'layout.menu.dashboard',
  dataImport: 'layout.menu.dataImport',
  dataPermission: 'layout.menu.dataPermission',
  departments: 'layout.menu.departments',
  dyeBatch: 'layout.menu.dyeBatch',
  dyeRecipe: 'layout.menu.dyeRecipe',
  email: 'layout.menu.email',
  environmentalCompliance: 'layout.menu.environmentalCompliance',
  exportApprovals: 'layout.menu.exportApprovals',
  exportCompliance: 'layout.menu.exportCompliance',
  fabricInspections: 'layout.menu.fabricInspections',
  failover: 'layout.menu.failover',
  fieldPermissions: 'layout.menu.fieldPermissions',
  financeManagement: 'layout.menu.financeManagement',
  financeReport: 'layout.menu.financeReport',
  financialAnalysis: 'layout.menu.financialAnalysis',
  fiveDimension: 'layout.menu.fiveDimension',
  fixedAssets: 'layout.menu.fixedAssets',
  flowCards: 'layout.menu.flowCards',
  fund: 'layout.menu.fund',
  gantt: 'layout.menu.gantt',
  greigeFabrics: 'layout.menu.greigeFabrics',
  inventoryAdjustment: 'layout.menu.inventoryAdjustment',
  inventoryBatch: 'layout.menu.inventoryBatch',
  inventoryCount: 'layout.menu.inventoryCount',
  inventoryList: 'layout.menu.inventoryList',
  inventoryTransfer: 'layout.menu.inventoryTransfer',
  invoiceDetails: 'layout.menu.invoiceDetails',
  labDip: 'layout.menu.labDip',
  laborContracts: 'layout.menu.laborContracts',
  contractTemplates: 'layout.menu.contractTemplates',
  logistics: 'layout.menu.logistics',
  materialShortage: 'layout.menu.materialShortage',
  notification: 'layout.menu.notification',
  numberRules: 'layout.menu.numberRules',
  oaAnnouncements: 'layout.menu.oaAnnouncements',
  occupationalHealth: 'layout.menu.occupationalHealth',
  omniAudit: 'layout.menu.omniAudit',
  outsourcing: 'layout.menu.outsourcing',
  paymentChannels: 'layout.menu.paymentChannels',
  periodAdjustments: 'layout.menu.periodAdjustments',
  printTargets: 'layout.menu.printTargets',
  printTemplates: 'layout.menu.printTemplates',
  product: 'layout.menu.product',
  productionPlan: 'layout.menu.productionPlan',
  productionRecipes: 'layout.menu.productionRecipes',
  purchaseContract: 'layout.menu.purchaseContract',
  purchaseInspection: 'layout.menu.purchaseInspection',
  purchaseOrder: 'layout.menu.purchaseOrder',
  purchasePrice: 'layout.menu.purchasePrice',
  purchaseReceipt: 'layout.menu.purchaseReceipt',
  purchaseReturn: 'layout.menu.purchaseReturn',
  quality: 'layout.menu.quality',
  quality8d: 'layout.menu.quality8d',
  quotations: 'layout.menu.quotations',
  reportTemplates: 'layout.menu.reportTemplates',
  reportSubscription: 'layout.menu.reportSubscription',
  rolePermissions: 'layout.menu.rolePermissions',
  paymentMethods: 'layout.menu.paymentMethods',
  measurementUnits: 'layout.menu.measurementUnits',
  roles: 'layout.menu.roles',
  salesAnalysis: 'layout.menu.salesAnalysis',
  salesContract: 'layout.menu.salesContract',
  salesOrder: 'layout.menu.salesOrder',
  salesPrice: 'layout.menu.salesPrice',
  salesReturns: 'layout.menu.salesReturns',
  security: 'layout.menu.security',
  skuMapping: 'layout.menu.skuMapping',
  slowQuery: 'layout.menu.slowQuery',
  socialInsurance: 'layout.menu.socialInsurance',
  supplier: 'layout.menu.supplier',
  supplierEnhanced: 'layout.menu.supplierEnhanced',
  supplierEvaluation: 'layout.menu.supplierEvaluation',
  supplierProduct: 'layout.menu.supplierProduct',
  systemGovernance: 'layout.menu.systemGovernance',
  systemUpdate: 'layout.menu.systemUpdate',
  textileSafety: 'layout.menu.textileSafety',
  textileSafetyMaster: 'layout.menu.textileSafetyMaster',
  users: 'layout.menu.users',
  voucher: 'layout.menu.voucher',
  wage: 'layout.menu.wage',
  warehouse: 'layout.menu.warehouse',
  webhooks: 'layout.menu.webhooks',
} as const;

type MenuLabel = keyof typeof MENU_LABEL_KEYS;

const tab = (
  key: string,
  label: MenuLabel,
  component: AsyncComponentLoader,
  permissions: string | string[]
): WorkspaceTabDefinition => ({
  key,
  labelKey: MENU_LABEL_KEYS[label],
  // 骨架与失败态：懒加载 chunk 在途不再纯白闪烁；发版后旧 chunk 被删导致的加载失败
  // 不再永久白屏（页签级失败不走 router.onError 的刷新恢复，只能就地给重试入口）
  component: defineAsyncComponent({
    loader: component,
    loadingComponent: WorkspaceTabLoading,
    errorComponent: WorkspaceTabError,
  }),
  permissions,
});

const workspace = (
  path: string,
  title: MenuLabel,
  tabs: WorkspaceTabDefinition[],
  entryPermissions?: string[]
): WorkspaceDefinition => ({ path, titleKey: MENU_LABEL_KEYS[title], tabs, entryPermissions });

export const WORKSPACES: Readonly<Record<string, WorkspaceDefinition>> = {
  '/dashboard': workspace('/dashboard', 'dashboard', [
    tab('main', 'dashboard', () => import('@/views/Dashboard.vue'), 'dashboard:read'),
  ]),
  '/customer': workspace('/customer', 'customer', [
    tab('profile', 'customer', () => import('@/views/customer/index.vue'), 'customers:read'),
    tab(
      'credit',
      'customerCredit',
      () => import('@/views/customer-credit/index.vue'),
      'customer-credits:read'
    ),
    tab('pool', 'crmPool', () => import('@/views/crm/pool.vue'), 'customers:read'),
    tab(
      'assignment',
      'crmAssignment',
      () => import('@/views/crm/assignment.vue'),
      'customers:read'
    ),
    tab('leads', 'crmLeads', () => import('@/views/crm/leads/index.vue'), 'customers:read'),
    tab(
      'opportunities',
      'crmOpportunities',
      () => import('@/views/crm/opportunities/index.vue'),
      'customers:read'
    ),
    tab(
      'collaboration',
      'customerCollab',
      () => import('@/views/customer-collab/index.vue'),
      'customers:read'
    ),
    tab(
      'analytics',
      'crmEnhanced',
      () => import('@/views/crm/enhanced/index.vue'),
      'customers:read'
    ),
  ]),
  '/quotations': workspace('/quotations', 'quotations', [
    tab('main', 'quotations', () => import('@/views/quotations/list.vue'), 'quotations:read'),
  ]),
  '/sales': workspace('/sales', 'salesOrder', [
    // 页签可见键须与各页签数据 API 的派生键同源：sales:read 粗域展开含 orders，
    // 会让持 orders:read 的仓管命中全部页签，却在退货/合同数据面被细键 403。
    tab('orders', 'salesOrder', () => import('@/views/sales/index.vue'), 'orders:read'),
    tab(
      'returns',
      'salesReturns',
      () => import('@/views/sales-returns/index.vue'),
      'sales-returns:read'
    ),
    tab(
      'contracts',
      'salesContract',
      () => import('@/views/sales-contract/index.vue'),
      'sales-contracts:read'
    ),
    tab(
      'custom',
      'customOrders',
      () => import('@/views/custom-orders/list.vue'),
      'custom-orders:read'
    ),
  ]),
  '/color-cards/list': workspace('/color-cards/list', 'colorCardsList', [
    tab(
      'cards',
      'colorCardsList',
      () => import('@/views/color-cards/list.vue'),
      'color-cards:read'
    ),
    tab(
      'issues',
      'colorCardsIssue',
      () => import('@/views/color-cards/issues.vue'),
      'color-cards:read'
    ),
    tab(
      'color-prices',
      'colorPricesList',
      () => import('@/views/color-prices/list.vue'),
      'color-prices:read'
    ),
    tab(
      'batch-adjust',
      'colorPricesBatchAdjust',
      () => import('@/views/color-prices/batch-adjust.vue'),
      'color-prices:read'
    ),
    tab(
      'sales-price',
      'salesPrice',
      () => import('@/views/sales-price/index.vue'),
      'sales-prices:read'
    ),
  ]),
  '/sales-analysis': workspace('/sales-analysis', 'salesAnalysis', [
    tab(
      'main',
      'salesAnalysis',
      () => import('@/views/sales-analysis/index.vue'),
      'sales-analysis:read'
    ),
  ]),
  '/supplier': workspace('/supplier', 'supplier', [
    tab('profile', 'supplier', () => import('@/views/supplier/index.vue'), 'suppliers:read'),
    tab(
      'evaluation',
      'supplierEvaluation',
      () => import('@/views/supplier-evaluation/index.vue'),
      'suppliers:read'
    ),
    tab(
      '360',
      'supplierEnhanced',
      () => import('@/views/supplier/enhanced/index.vue'),
      'suppliers:read'
    ),
  ]),
  '/purchase': workspace('/purchase', 'purchaseOrder', [
    tab(
      'orders',
      'purchaseOrder',
      () => import('@/views/purchase/index.vue'),
      'purchase-orders:read'
    ),
    tab(
      'receipts',
      'purchaseReceipt',
      () => import('@/views/purchase-receipt/index.vue'),
      'purchase-receipts:read'
    ),
    tab(
      'inspections',
      'purchaseInspection',
      () => import('@/views/purchase-inspection/index.vue'),
      'purchase-inspections:read'
    ),
    tab(
      'returns',
      'purchaseReturn',
      () => import('@/views/purchase-return/index.vue'),
      'purchase-returns:read'
    ),
    tab(
      'contracts',
      'purchaseContract',
      () => import('@/views/purchase-contract/index.vue'),
      'purchase-contracts:read'
    ),
    tab(
      'prices',
      'purchasePrice',
      () => import('@/views/purchase-price/index.vue'),
      'purchase-prices:read'
    ),
    tab('outsourcing', 'outsourcing', () => import('@/views/outsourcing/index.vue'), [
      'outsourcing-orders:read',
      'outsourcing-receipts:read',
    ]),
  ]),
  '/product': workspace('/product', 'product', [
    tab('products', 'product', () => import('@/views/product/index.vue'), 'products:read'),
    tab(
      'sku-mapping',
      'skuMapping',
      () => import('@/views/sku-mapping/index.vue'),
      'sku-mappings:read'
    ),
    tab(
      'supplier-products',
      'supplierProduct',
      () => import('@/views/supplier-product/index.vue'),
      'supplier-products:read'
    ),
    tab('greige', 'greigeFabrics', () => import('@/views/greige-fabrics/index.vue'), [
      'greige-fabrics:read',
    ]),
  ]),
  '/production': workspace('/production', 'productionPlan', [
    tab('plan', 'productionPlan', () => import('@/views/production/index.vue'), [
      'production-orders:read',
    ]),
    tab('capacity', 'capacity', () => import('@/views/capacity/index.vue'), ['capacity:read']),
    tab(
      'shortage',
      'materialShortage',
      () => import('@/views/material-shortage/index.vue'),
      'material-shortage:read'
    ),
    tab('gantt', 'gantt', () => import('@/views/scheduling/gantt.vue'), ['scheduling:read']),
    tab('outsourcing', 'outsourcing', () => import('@/views/outsourcing/index.vue'), [
      'outsourcing-orders:read',
      'outsourcing-receipts:read',
    ]),
  ]),
  '/dye-batch': workspace('/dye-batch', 'dyeBatch', [
    tab('batches', 'dyeBatch', () => import('@/views/dye-batch/index.vue'), ['dye-batches:read']),
    tab('recipes', 'dyeRecipe', () => import('@/views/dye-recipe/index.vue'), ['dye-recipes:read']),
    tab('lab-dip', 'labDip', () => import('@/views/lab-dip/index.vue'), ['lab-dip:read']),
    tab(
      'bulk-approval',
      'bulkColorApproval',
      () => import('@/views/bulk-color-approval/index.vue'),
      'inventory:read'
    ),
    tab(
      'production-recipes',
      'productionRecipes',
      () => import('@/views/production-recipes/index.vue'),
      ['production-recipes:read']
    ),
    tab('flow-cards', 'flowCards', () => import('@/views/flow-cards/index.vue'), [
      'flow-cards:read',
    ]),
    tab('chemicals', 'chemicals', () => import('@/views/chemicals/index.vue'), ['chemicals:read']),
  ]),
  '/contract-templates': workspace('/contract-templates', 'contractTemplates', [
    tab(
      'main',
      'contractTemplates',
      () => import('@/views/contract-templates/index.vue'),
      'contract-templates:read'
    ),
  ]),
  '/wage': workspace('/wage', 'wage', [
    tab(
      'labor-contracts',
      'laborContracts',
      () => import('@/views/labor-contracts/index.vue'),
      'labor-contracts:read'
    ),
    tab(
      'social-insurance',
      'socialInsurance',
      () => import('@/views/social-insurance/index.vue'),
      'social-insurance:read'
    ),
    tab(
      'occupational-health',
      'occupationalHealth',
      () => import('@/views/occupational-health/index.vue'),
      'occupational-health:read'
    ),
  ]),
  '/inventory': workspace('/inventory', 'inventoryList', [
    tab('main', 'inventoryList', () => import('@/views/inventory/index.vue'), 'stock:read'),
    tab(
      'batches',
      'inventoryBatch',
      () => import('@/views/inventory-batch/index.vue'),
      'stock:read'
    ),
    tab(
      'five-dimension',
      'fiveDimension',
      () => import('@/views/five-dimension/index.vue'),
      'users:read'
    ),
  ]),
  '/warehouse': workspace('/warehouse', 'warehouse', [
    tab('main', 'warehouse', () => import('@/views/warehouse/index.vue'), 'warehouses:read'),
    tab(
      'count',
      'inventoryCount',
      () => import('@/views/inventory-count/index.vue'),
      'counts:read'
    ),
    tab(
      'transfer',
      'inventoryTransfer',
      () => import('@/views/inventory-transfer/index.vue'),
      'transfers:read'
    ),
    tab(
      'adjustment',
      'inventoryAdjustment',
      () => import('@/views/inventory-adjustment/index.vue'),
      'adjustments:read'
    ),
  ]),
  '/logistics': workspace('/logistics', 'logistics', [
    tab('main', 'logistics', () => import('@/views/logistics/index.vue'), 'logistics:read'),
    tab(
      'scanner',
      'barcodeScanner',
      () => import('@/views/barcode-scanner/index.vue'),
      'logistics:read'
    ),
  ]),
  '/finance': workspace('/finance', 'financeManagement', [
    tab(
      'main',
      'financeManagement',
      () => import('@/views/finance/index.vue'),
      'financial-analysis:read'
    ),
  ]),
  '/ar': workspace('/ar', 'ar', [
    tab('main', 'ar', () => import('@/views/ar/index.vue'), 'ar-invoices:read'),
    tab(
      'reconciliation',
      'arReconciliation',
      () => import('@/views/ar-reconciliation/index.vue'),
      'ar-reconciliations:read'
    ),
    tab('bad-debts', 'badDebts', () => import('@/views/bad-debts/index.vue'), 'bad-debts:read'),
    tab(
      'invoices',
      'invoiceDetails',
      () => import('@/views/invoice-details/index.vue'),
      'ar-invoices:read'
    ),
  ]),
  '/ap': workspace('/ap', 'ap', [
    tab('main', 'ap', () => import('@/views/ap/index.vue'), [
      'ap-invoices:read',
      'ap-payments:read',
      'ap-payment-requests:read',
      'ap-verifications:read',
      'ap-reconciliations:read',
      'ap-aging:read',
      'ap-daily:read',
      'ap-monthly:read',
      'ap-statistics:read',
    ]),
  ]),
  '/voucher': workspace('/voucher', 'voucher', [
    tab('vouchers', 'voucher', () => import('@/views/voucher/index.vue'), 'vouchers:read'),
    tab(
      'subjects',
      'accountSubject',
      () => import('@/views/account-subject/index.vue'),
      'subjects:read'
    ),
    tab(
      'periods',
      'accountingPeriod',
      () => import('@/views/accounting-period/index.vue'),
      'accounting-periods:read'
    ),
    tab(
      'adjustments',
      'periodAdjustments',
      () => import('@/views/period-adjustments/index.vue'),
      'period-adjustments:read'
    ),
    tab(
      'assist',
      'assistAccounting',
      () => import('@/views/assist-accounting/index.vue'),
      'assist-accounting:read'
    ),
  ]),
  '/fixed-assets': workspace('/fixed-assets', 'fixedAssets', [
    tab(
      'assets',
      'fixedAssets',
      () => import('@/views/fixed-assets/index.vue'),
      'fixed-assets:read'
    ),
    tab('fund', 'fund', () => import('@/views/fund/index.vue'), 'fund-management:read'),
    tab('budget', 'budget', () => import('@/views/budget/index.vue'), 'budgets:read'),
    tab(
      'budget-approvals',
      'budgetApprovals',
      () => import('@/views/budgets/index.vue'),
      'budgets:read'
    ),
    tab('cost', 'cost', () => import('@/views/cost/index.vue'), 'cost-collections:read'),
    tab('currency', 'currency', () => import('@/views/currency/index.vue'), 'currencies:read'),
  ]),
  '/finance-report': workspace('/finance-report', 'financeReport', [
    tab(
      'reports',
      'financeReport',
      () => import('@/views/finance-report/index.vue'),
      'reports:read'
    ),
    tab(
      'templates',
      'reportTemplates',
      () => import('@/views/report-templates/index.vue'),
      'audit-logs:read'
    ),
    tab(
      'analysis',
      'financialAnalysis',
      () => import('@/views/financial-analysis/index.vue'),
      'financial-analysis:read'
    ),
    tab(
      'subscriptions',
      'reportSubscription',
      () => import('@/views/advanced/components/SubscriptionPanel.vue'),
      'reports:read'
    ),
  ]),
  '/quality': workspace('/quality', 'quality', [
    tab('main', 'quality', () => import('@/views/quality/index.vue'), [
      'quality-standards:read',
      'quality-inspections:read',
    ]),
    tab('8d', 'quality8d', () => import('@/views/quality-8d/index.vue'), 'quality-issues:read'),
    tab(
      'fabric-inspections',
      'fabricInspections',
      () => import('@/views/fabric-inspections/index.vue'),
      ['fabric-inspections:read']
    ),
  ]),
  '/business-trace': workspace('/business-trace', 'businessTrace', [
    tab('trace', 'businessTrace', () => import('@/views/business-trace/index.vue'), [
      'audit-logs:read',
      'orders:read',
    ]),
    tab(
      'export',
      'exportCompliance',
      () => import('@/views/export-compliance/index.vue'),
      'export-inspections:read'
    ),
    tab(
      'environmental',
      'environmentalCompliance',
      () => import('@/views/environmental-compliance/index.vue'),
      'users:read'
    ),
    tab('textile-safety', 'textileSafety', () => import('@/views/textile-safety/index.vue'), [
      'textile-submissions:read',
    ]),
    tab(
      'textile-master',
      'textileSafetyMaster',
      () => import('@/views/textile-safety/master.vue'),
      ['textile-test-items:read']
    ),
  ]),
  '/bpm': workspace('/bpm', 'bpm', [
    tab('main', 'bpm', () => import('@/views/bpm/index.vue'), [
      'bpm-tasks:read',
      'bpm-monitor:read',
    ]),
    tab(
      'definitions',
      'bpmDefinitions',
      () => import('@/views/bpm/definitions.vue'),
      'bpm-definitions:read'
    ),
    tab(
      'templates',
      'bpmTemplates',
      () => import('@/views/bpm/templates.vue'),
      'bpm-templates:read'
    ),
    tab('approval', 'bpmApproval', () => import('@/views/bpm/approval/index.vue'), [
      'bpm-tasks:read',
      'bpm-approvals:create',
    ]),
  ]),
  '/ai-extend': workspace('/ai-extend', 'aiExtend', [
    tab('overview', 'aiExtend', () => import('@/views/ai-extend/index.vue'), 'inventory:read'),
    tab(
      'process-optimization',
      'aiProcessOptimization',
      () => import('@/views/ai-extend/process-optimization.vue'),
      'inventory:read'
    ),
    tab(
      'quality-prediction',
      'aiQualityPrediction',
      () => import('@/views/ai-extend/quality-prediction.vue'),
      'inventory:read'
    ),
  ]),
  '/omni-audit': workspace('/omni-audit', 'omniAudit', [
    tab('omni', 'omniAudit', () => import('@/views/omni-audit/index.vue'), 'audit-logs:read'),
    tab('logs', 'auditLog', () => import('@/views/system/audit-log/index.vue'), 'audit-logs:read'),
    tab(
      'slow-query',
      'slowQuery',
      () => import('@/views/system/slow-query/index.vue'),
      'audit-logs:read'
    ),
  ]),
  // 入口门与页签门解耦：operator 保留 users:read/departments:read 供辅助人名与部门筛选，
  // 但无 roles:read、audit-logs:read、system-update-check:read，因此 /users、/permissions、
  // /print-templates、/system-update 四个管理入口不显示、直访被路由守卫拦截；
  // 四门分别为 roles:read / roles:read / audit-logs:read / system-update-check:read，
  // 页签仍按各自模块键过滤（gm 补 company-profile:read，security 页签仅超管通配可达）。
  '/users': workspace(
    '/users',
    'users',
    [
      tab('users', 'users', () => import('@/views/users/index.vue'), 'users:read'),
      tab('roles', 'roles', () => import('@/views/roles/index.vue'), 'roles:read'),
      tab(
        'departments',
        'departments',
        () => import('@/views/departments/index.vue'),
        'departments:read'
      ),
      tab(
        'company',
        'companyProfile',
        () => import('@/views/company/index.vue'),
        'company-profile:read'
      ),
      tab('security', 'security', () => import('@/views/security/index.vue'), 'login-logs:read'),
    ],
    ['roles:read']
  ),
  '/permissions': workspace(
    '/permissions',
    'rolePermissions',
    [
      tab(
        'permissions',
        'rolePermissions',
        () => import('@/views/permissions/index.vue'),
        'users:read'
      ),
      tab(
        'fields',
        'fieldPermissions',
        () => import('@/views/field-permissions/index.vue'),
        'users:read'
      ),
      tab(
        'data',
        'dataPermission',
        () => import('@/views/data-permission/index.vue'),
        'users:read'
      ),
      tab(
        'payment-methods',
        'paymentMethods',
        () => import('@/views/payment-methods/index.vue'),
        'payment-methods:read'
      ),
      tab('units', 'measurementUnits', () => import('@/views/units/index.vue'), 'units:read'),
      tab(
        'governance',
        'systemGovernance',
        () => import('@/views/system-governance/index.vue'),
        'admin:read'
      ),
    ],
    ['roles:read']
  ),
  '/print-templates': workspace(
    '/print-templates',
    'printTemplates',
    [
      tab(
        'templates',
        'printTemplates',
        () => import('@/views/print-templates/index.vue'),
        'users:read'
      ),
      tab('targets', 'printTargets', () => import('@/views/print-targets/index.vue'), 'users:read'),
      tab(
        'export-approvals',
        'exportApprovals',
        () => import('@/views/system/ExportApprovals.vue'),
        'audit-logs:read'
      ),
    ],
    ['audit-logs:read']
  ),
  '/notification': workspace('/notification', 'notification', [
    tab(
      'notifications',
      'notification',
      () => import('@/views/notification/index.vue'),
      'notifications:read'
    ),
    tab(
      'oa',
      'oaAnnouncements',
      () => import('@/views/system/oa-announcements/index.vue'),
      'oa-announcements:read'
    ),
    tab('email', 'email', () => import('@/views/email/index.vue'), 'users:read'),
    tab('webhooks', 'webhooks', () => import('@/views/webhooks/index.vue'), 'users:read'),
    tab(
      'payment-channels',
      'paymentChannels',
      () => import('@/views/system/payment-channels/index.vue'),
      'payment-channels:read'
    ),
    tab('import', 'dataImport', () => import('@/views/data-import/index.vue'), 'users:read'),
  ]),
  '/system-update': workspace(
    '/system-update',
    'systemUpdate',
    [
      tab(
        'main',
        'systemUpdate',
        () => import('@/views/system-update/index.vue'),
        'system-update-check:read'
      ),
      tab('failover', 'failover', () => import('@/views/admin/failover.vue'), 'users:read'),
      tab(
        'number-rules',
        'numberRules',
        () => import('@/views/system/number-rules/index.vue'),
        'number-rules:read'
      ),
    ],
    ['system-update-check:read']
  ),
  '/advanced': workspace('/advanced', 'advanced', [
    tab('main', 'advanced', () => import('@/views/advanced/index.vue'), 'users:read'),
  ]),
};

export function getVisibleWorkspaceTabs(
  workspace: WorkspaceDefinition,
  canAccess: WorkspacePermissionPredicate
): WorkspaceTabDefinition[] {
  return workspace.tabs.filter(tab => canAccess(tab.permissions));
}

export function resolveWorkspaceTab(
  workspace: WorkspaceDefinition,
  requestedKey: unknown,
  canAccess: WorkspacePermissionPredicate
): WorkspaceTabDefinition | undefined {
  const visibleTabs = getVisibleWorkspaceTabs(workspace, canAccess);
  if (visibleTabs.length === 0) return undefined;
  if (typeof requestedKey !== 'string') return visibleTabs[0];
  return visibleTabs.find(tab => tab.key === requestedKey) ?? visibleTabs[0];
}

export function workspaceEntryPermissions(workspace: WorkspaceDefinition): string[] {
  // 显式入口门优先；缺省保持原有「所属页签权限去重并集」口径。
  if (workspace.entryPermissions) return [...new Set(workspace.entryPermissions)];
  return [
    ...new Set(
      workspace.tabs.flatMap(tab =>
        Array.isArray(tab.permissions) ? tab.permissions : [tab.permissions]
      )
    ),
  ];
}
