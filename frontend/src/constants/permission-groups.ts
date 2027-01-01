/**
 * 权限资源三级分类（菜单 / 页签 / 数据范围 / 其他）静态分组映射——单源。
 *
 * 角色权限树此前只有 resource_type 一层分组，测试方要求「菜单/页签/数据范围」三级分组。
 * 分类口径（与后端 backend/src/services/init_service.rs::permission_resource_category 同源，
 * 后端在 /permissions 响应补 category 展示元数据，不改权限键与授予语义）：
 * - menu（菜单）：工作区主路径资源——每个工作区首个页签的权限资源，即工作区入口门控资源。
 * - tab（页签）：工作区页签权限资源——工作区内页签引用、但非该工作区入口的资源。
 * - data-scope（数据范围）：数据权限配置资源（data-permissions）。
 * - other（其他）：未分类资源，显式落「其他」分组，不丢项。
 *
 * 菜单/页签集合按既有工作区结构（frontend/src/config/workspaces.ts 的 WORKSPACES）静态映射：
 * 菜单 = 各工作区首个页签资源；页签 = 工作区页签引用的其余资源。工作区结构变化时本表与后端
 * 静态映射、语言包三处同步（无专用静态锁，靠 check-i18n 与人工核对）。
 */

/** 分组键 */
export type PermissionGroupKey = 'menu' | 'tab' | 'data-scope' | 'other';

/** 分组展示顺序（菜单 → 页签 → 数据范围 → 其他） */
export const PERMISSION_GROUP_ORDER: readonly PermissionGroupKey[] = [
  'menu',
  'tab',
  'data-scope',
  'other',
];

/** 数据权限配置资源 → 数据范围分组 */
export const DATA_SCOPE_RESOURCES: readonly string[] = ['data-permissions'];

/** 菜单资源：各工作区首个页签的权限资源（工作区入口门控） */
export const MENU_RESOURCES: readonly string[] = [
  'ap-invoices',
  'ar-invoices',
  'audit-logs',
  'bpm-tasks',
  'color-cards',
  'contract-templates',
  'customers',
  'dashboard',
  'dye-batches',
  'financial-analysis',
  'fixed-assets',
  'inventory',
  'logistics',
  'notifications',
  'orders',
  'production-orders',
  'products',
  'purchase-orders',
  'quality-standards',
  'quotations',
  'reports',
  'sales-analysis',
  'stock',
  'suppliers',
  'system-update-check',
  'users',
  'vouchers',
  'warehouses',
];

/** 页签资源：工作区页签引用、但非工作区入口的资源（菜单资源不重复登记） */
export const TAB_RESOURCES: readonly string[] = [
  'accounting-periods',
  'adjustments',
  'admin',
  'ap-aging',
  'ap-daily',
  'ap-monthly',
  'ap-payment-requests',
  'ap-payments',
  'ap-reconciliations',
  'ap-statistics',
  'ap-verifications',
  'ar-reconciliations',
  'assist-accounting',
  'bad-debts',
  'bpm-approvals',
  'bpm-definitions',
  'bpm-monitor',
  'bpm-templates',
  'budgets',
  'capacity',
  'chemicals',
  'color-prices',
  'cost-collections',
  'counts',
  'currencies',
  'custom-orders',
  'customer-credits',
  'dye-recipes',
  'export-inspections',
  'fabric-inspections',
  'flow-cards',
  'fund-management',
  'greige-fabrics',
  'lab-dip',
  'material-shortage',
  'number-rules',
  'oa-announcements',
  'outsourcing-orders',
  'outsourcing-receipts',
  'payment-channels',
  'payment-methods',
  'period-adjustments',
  'production-recipes',
  'purchase-contracts',
  'purchase-inspections',
  'purchase-prices',
  'purchase-receipts',
  'purchase-returns',
  'quality-inspections',
  'quality-issues',
  'sales-contracts',
  'sales-prices',
  'sales-returns',
  'scheduling',
  'sku-mappings',
  'subjects',
  'supplier-products',
  'textile-submissions',
  'textile-test-items',
  'transfers',
  'units',
];

const MENU_SET: ReadonlySet<string> = new Set(MENU_RESOURCES);
const TAB_SET: ReadonlySet<string> = new Set(TAB_RESOURCES);
const DATA_SCOPE_SET: ReadonlySet<string> = new Set(DATA_SCOPE_RESOURCES);

/**
 * 解析资源 token 的分组。
 * @param resourceType 权限资源 token（如 users、data-permissions）。
 * @param backendCategory 后端 /permissions 响应的 category 元数据（可选）；
 *   合法取值优先采用，缺失或非法时回退本地静态映射，保证前后端分类一致且旧后端不致退化。
 */
export function resolvePermissionCategory(
  resourceType: string,
  backendCategory?: string
): PermissionGroupKey {
  if (
    backendCategory === 'menu' ||
    backendCategory === 'tab' ||
    backendCategory === 'data-scope' ||
    backendCategory === 'other'
  ) {
    return backendCategory;
  }
  if (DATA_SCOPE_SET.has(resourceType)) return 'data-scope';
  if (MENU_SET.has(resourceType)) return 'menu';
  if (TAB_SET.has(resourceType)) return 'tab';
  return 'other';
}
