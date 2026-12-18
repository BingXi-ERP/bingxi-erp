/** 拆分权限码 `"{resource}:{action}"` 为资源段与动作段（无冒号时动作段为空串） */
function splitPermissionCode(code: string): { resource: string; action: string } {
  const sepIdx = code.indexOf(':');
  return sepIdx > 0
    ? { resource: code.slice(0, sepIdx), action: code.slice(sepIdx + 1) }
    : { resource: code, action: '' };
}

/** 动作等价匹配（后端 action 命名不统一：read/view 等价，update/edit 等价） */
function actionEquivalent(userAction: string, requiredAction: string): boolean {
  if (userAction === '*' || userAction === requiredAction) return true;
  if (
    (userAction === 'read' && requiredAction === 'view') ||
    (userAction === 'view' && requiredAction === 'read')
  )
    return true;
  if (
    (userAction === 'update' && requiredAction === 'edit') ||
    (userAction === 'edit' && requiredAction === 'update')
  )
    return true;
  return false;
}

/**
 * 粗域键到该域后端细资源段集的映射。
 *
 * 名源（两处同词，逐字对齐，不得自造）：
 * - 后端权限种子 init_service_ops 里 permission 文件的各 role resources 域分组函数；
 * - 后端 utils/path_utils.rs 的 RESOURCE_NAME_MAP 消歧目标与 init_service.rs 的
 *   PERMISSION_RESOURCES 在册资源名。
 *
 * 仅 finance、sales、purchases、production 这 4 个域在后端无同名 resource 段（实测种子零命中），
 * 需据此把粗键解释为细资源集任一读命中即放行。customers、users、inventory 等本身是真实资源段，
 * 不列入，走原等值匹配。
 *
 * 财务域随域改名后，ap、ar、gl、fund-transfers 这些旧段名既不在注册表也不可被 URL 段派生，
 * 留在本表只会成为永不命中的死名；应付/应收/总账报表三族的细名一律取消歧目标原名逐字登记，
 * 尚未播种的细名同样在册（种子补授后即按并集放行，无需再改本表）。
 */
const COARSE_DOMAIN_RESOURCES: Record<string, string[]> = {
  finance: [
    'vouchers',
    'subjects',
    'fixed-assets',
    'budgets',
    'cost-collections',
    'financial-analysis',
    'fund-management',
    'currencies',
    'exchange-rates',
    'ar-reconciliations',
    'ar-reconciliations-enhanced',
    'accounting-periods',
    'period-adjustments',
    'period-report-snapshots',
    'aging-alert-rules',
    'aging-grades',
    'asset-categories',
    'industry-benchmarks',
    'wages',
    // reports 是报表引擎（/reports/templates、/reports/execute），不属财务域；
    // 原先列在本域会让只持 reports:read 的操作员经粗域展开打开财务壳页
    // （第三方工单 BUG-012/013）。销售/采购/生产三域仍各自登记 reports。
    // 应付域细资源：URL 段在 ap 前缀下随域改名（发票/付款/核销/请款/对账/账龄与报表维度）
    'ap-invoices',
    'ap-payments',
    'ap-verifications',
    'ap-payment-requests',
    'ap-reconciliations',
    'ap-aging',
    'ap-daily',
    'ap-monthly',
    'ap-statistics',
    // 应收域细资源：URL 段在 ar 前缀下随域改名（收款/催收同族）
    'ar-invoices',
    'ar-payments',
    'ar-verifications',
    'ar-collections',
    'ar-aging',
    'ar-daily',
    'ar-monthly',
    'ar-statistics',
    // 总账与财务报表域细资源：URL 段在 finance 前缀下随域改名
    'finance-invoices',
    'finance-payments',
    'finance-audit',
    'finance-balance-sheet',
    'finance-cash-flow',
    'finance-general-ledger',
    'finance-income-statement',
    'finance-subsidiary-ledger',
    'finance-trial-balance',
    'finance-drill-down',
    // 根级挂载的财务族直接资源：第四段是同一资源下的查询维度或动作，URL 段即权威资源名
    'bad-debts',
    'collection-tasks',
    'finance-alerts',
    'assist-accounting',
  ],
  sales: [
    'orders',
    'quotations',
    'sales-returns',
    'sales-contracts',
    'sales-prices',
    'sales-analysis',
    'custom-orders',
    'fabric-orders',
    'customers',
    'color-cards',
    'color-prices',
    'export-inspections',
    'pieces',
    'reports',
  ],
  purchases: [
    'purchase-orders',
    'purchase-contracts',
    'purchase-prices',
    'purchase-receipts',
    'purchase-returns',
    'suppliers',
    'supplier-products',
    'supplier-qualifications',
    'supplier-evaluations',
    'supplier-product-colors',
    'sku-mappings',
    'products',
    'product-categories',
    'inventory',
    'reports',
  ],
  production: [
    'production-orders',
    'process-routes',
    'production-recipes',
    'dye-batches',
    'dye-recipes',
    'lab-dip',
    'greige-fabrics',
    'fabric-inspections',
    'flow-cards',
    'capacity',
    'scheduling',
    'outsourcing-orders',
    'outsourcing-receipts',
    'outsourcing-vouchers',
    'material-shortage',
    'business-modes',
    'chemicals',
    'chemical-lots',
    'chemical-requisitions',
    'chemical-categories',
    'energy-meters',
    'energy-consumptions',
    'equipment',
    'maintenance-records',
    'dye-batch-lifecycle-logs',
    'dye-batch-operations',
    'dye-batch-reworks',
    'dye-batch-state-rules',
    'color-cards',
    'color-prices',
    'pieces',
    'inventory',
    'stock',
    'suppliers',
    'purchase-orders',
    'reports',
  ],
};

/**
 * 详情/编辑（`/{id}`）可访问性判定——与后端 `matches_permission` 同源。
 * 登录与 `/auth/me` 只序列化 `"{resource}:{action}"`，不携带 resource_id；
 * 前端可见权限码均为角色级授权，覆盖该资源全部实例。
 */
export function canAccessDetailPermission(
  resourceType: string,
  action: string,
  userPermissions: readonly string[]
): boolean {
  return userPermissions.some(up => {
    const { resource, action: userAction } = splitPermissionCode(up);
    const resourceMatch = resource === resourceType || resource === '*' || resourceType === '*';
    if (!resourceMatch) return false;
    return actionEquivalent(userAction, action);
  });
}

/**
 * 路由与列表入口的权限码匹配：支持 `*:*`、`resource:*`、read/view 与 update/edit 等价。
 * 粗域键按 COARSE_DOMAIN_RESOURCES 展开为该域任一细资源命中。
 */
export function hasRoutePermission(
  required: string | string[] | undefined,
  userPermissions: readonly string[]
): boolean {
  if (!required) return true;
  const requiredList = Array.isArray(required) ? required : [required];
  return requiredList.some(req => {
    const { resource: reqResource, action: reqAction } = splitPermissionCode(req);
    const domain = COARSE_DOMAIN_RESOURCES[reqResource];
    return userPermissions.some(up => {
      const { resource: upResource, action: upAction } = splitPermissionCode(up);
      if (upResource === '*' && upAction === '*') return true;
      if (domain ? !domain.includes(upResource) : upResource !== reqResource) return false;
      return actionEquivalent(upAction, reqAction);
    });
  });
}
