/** 侧边栏唯一导航声明：8 个一级业务组、32 个工作台入口。 */
export interface NavLeaf {
  kind: 'leaf';
  path: string;
  labelKey: string;
}

export interface NavGroup {
  kind: 'group';
  key: string;
  labelKey: string;
  icon?: string;
  children: NavNode[];
}

export type NavNode = NavLeaf | NavGroup;

const L = (path: string, labelKey: string): NavLeaf => ({ kind: 'leaf', path, labelKey });
const G = (key: string, labelKey: string, children: NavNode[], icon?: string): NavGroup => ({
  kind: 'group',
  key,
  labelKey,
  ...(icon ? { icon } : {}),
  children,
});

/** 二级段：不带图标，仅做归类。 */
const S = (key: string, labelKey: string, children: NavNode[]): NavGroup => ({
  kind: 'group',
  key,
  labelKey,
  children,
});

export const NAV_TREE: NavNode[] = [
  L('/dashboard', 'layout.menu.dashboard'),
  G(
    'marketing',
    'layout.group.marketing',
    [
      L('/customer', 'layout.menu.customer'),
      L('/quotations', 'layout.menu.quotations'),
      L('/sales', 'layout.menu.salesOrder'),
      L('/color-cards/list', 'layout.menu.colorCardsList'),
      L('/sales-analysis', 'layout.menu.salesAnalysis'),
      L('/contract-templates', 'layout.menu.contractTemplates'),
    ],
    'ShoppingCart'
  ),
  G(
    'supplychain',
    'layout.group.supplychain',
    [
      L('/supplier', 'layout.menu.supplier'),
      L('/purchase', 'layout.menu.purchaseOrder'),
      L('/product', 'layout.menu.product'),
    ],
    'Sell'
  ),
  G(
    'production',
    'layout.group.production',
    [
      L('/production', 'layout.menu.productionPlan'),
      L('/dye-batch', 'layout.menu.dyeBatch'),
      L('/wage', 'layout.menu.wage'),
    ],
    'Cpu'
  ),
  G(
    'inventory',
    'layout.group.inventory',
    [
      L('/inventory', 'layout.menu.inventoryList'),
      L('/warehouse', 'layout.menu.warehouse'),
      L('/logistics', 'layout.menu.logistics'),
    ],
    'Box'
  ),
  G(
    'finance',
    'layout.group.finance',
    [
      L('/finance', 'layout.menu.financeManagement'),
      L('/ar', 'layout.menu.ar'),
      L('/ap', 'layout.menu.ap'),
      L('/voucher', 'layout.menu.voucher'),
      L('/fixed-assets', 'layout.menu.fixedAssets'),
      L('/finance-report', 'layout.menu.financeReport'),
    ],
    'Money'
  ),
  G(
    'qualityCompliance',
    'layout.group.qualityCompliance',
    [L('/quality', 'layout.menu.quality'), L('/business-trace', 'layout.menu.businessTrace')],
    'CircleCheck'
  ),
  G(
    'workflowIntelligence',
    'layout.group.workflowIntelligence',
    [
      L('/bpm', 'layout.menu.bpm'),
      L('/ai-extend', 'layout.menu.aiExtend'),
      L('/omni-audit', 'layout.menu.omniAudit'),
    ],
    'MagicStick'
  ),
  G(
    'system',
    'layout.group.system',
    [
      S('organization', 'layout.section.organization', [L('/users', 'layout.menu.users')]),
      S('governance', 'layout.section.governance', [
        L('/permissions', 'layout.menu.rolePermissions'),
      ]),
      S('printExport', 'layout.section.printExport', [
        L('/print-templates', 'layout.menu.printTemplates'),
      ]),
      S('integration', 'layout.section.integration', [
        L('/notification', 'layout.menu.notification'),
      ]),
      S('ops', 'layout.section.ops', [
        L('/system-update', 'layout.menu.systemUpdate'),
        L('/advanced', 'layout.menu.advanced'),
      ]),
    ],
    'Setting'
  ),
];
