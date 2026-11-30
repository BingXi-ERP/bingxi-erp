import type { RouteLocation, RouteLocationRaw } from 'vue-router';

export type LegacyRouteRetirementStatus = 'migrating' | 'retired';

export interface LegacyRouteRetirement {
  from: string;
  to: string;
  batch: string;
  retireVersion: string;
  status: LegacyRouteRetirementStatus;
}

/** 保留旧深链的业务查询参数，并用迁移目标的工作台/内层页签参数覆盖冲突值。 */
export function legacyRouteRedirect(target: string): (to: RouteLocation) => RouteLocationRaw {
  const destination = new URL(target, 'https://workspace.invalid');
  const targetQuery = Object.fromEntries(destination.searchParams.entries());
  return to => ({
    path: destination.pathname,
    query: { ...to.query, ...targetQuery },
    hash: destination.hash || to.hash,
  });
}

function consolidatedRoute(from: string, to: string): LegacyRouteRetirement {
  return {
    from,
    to,
    batch: 'workspace-menu-consolidation',
    retireVersion: '2026.12',
    status: 'migrating',
  };
}

export const LEGACY_ROUTE_RETIREMENTS: readonly LegacyRouteRetirement[] = [
  {
    from: '/supplier-evaluation',
    to: '/supplier?workspace_tab=evaluation',
    batch: 'workspace-phase-1',
    retireVersion: '2026.12',
    status: 'migrating',
  },
  {
    from: '/supplier-enhanced',
    to: '/supplier?workspace_tab=360',
    batch: 'workspace-phase-1',
    retireVersion: '2026.12',
    status: 'migrating',
  },
  consolidatedRoute('/customer-credit', '/customer?workspace_tab=credit'),
  consolidatedRoute('/crm/pool', '/customer?workspace_tab=pool'),
  consolidatedRoute('/crm/assignment', '/customer?workspace_tab=assignment'),
  consolidatedRoute('/crm/leads', '/customer?workspace_tab=leads'),
  consolidatedRoute('/crm/opportunities', '/customer?workspace_tab=opportunities'),
  consolidatedRoute('/crm-enhanced', '/customer?workspace_tab=analytics'),
  consolidatedRoute('/customer-collab', '/customer?workspace_tab=collaboration'),
  consolidatedRoute('/sales-returns', '/sales?workspace_tab=returns'),
  consolidatedRoute('/sales-contract', '/sales?workspace_tab=contracts'),
  consolidatedRoute('/custom-orders', '/sales?workspace_tab=custom'),
  consolidatedRoute('/sales-price', '/color-cards/list?workspace_tab=sales-price'),
  consolidatedRoute('/color-cards/issues', '/color-cards/list?workspace_tab=issues'),
  consolidatedRoute('/color-prices/list', '/color-cards/list?workspace_tab=color-prices'),
  consolidatedRoute('/color-prices/batch-adjust', '/color-cards/list?workspace_tab=batch-adjust'),
  consolidatedRoute('/purchase-receipt', '/purchase?workspace_tab=receipts'),
  consolidatedRoute('/purchase-inspection', '/purchase?workspace_tab=inspections'),
  consolidatedRoute('/purchase-return', '/purchase?workspace_tab=returns'),
  consolidatedRoute('/purchase-contract', '/purchase?workspace_tab=contracts'),
  consolidatedRoute('/purchase-price', '/purchase?workspace_tab=prices'),
  consolidatedRoute('/outsourcing', '/purchase?workspace_tab=outsourcing'),
  consolidatedRoute('/purchase/sku-mapping', '/product?workspace_tab=sku-mapping'),
  consolidatedRoute('/purchase/supplier-product', '/product?workspace_tab=supplier-products'),
  consolidatedRoute('/greige-fabrics', '/product?workspace_tab=greige'),
  consolidatedRoute('/capacity', '/production?workspace_tab=capacity'),
  consolidatedRoute('/material-shortage', '/production?workspace_tab=shortage'),
  consolidatedRoute('/scheduling', '/production?workspace_tab=scheduling'),
  consolidatedRoute('/scheduling/gantt', '/production?workspace_tab=gantt'),
  consolidatedRoute('/dye-recipe', '/dye-batch?workspace_tab=recipes'),
  consolidatedRoute('/lab-dip', '/dye-batch?workspace_tab=lab-dip'),
  consolidatedRoute('/bulk-color-approval', '/dye-batch?workspace_tab=bulk-approval'),
  consolidatedRoute('/production-recipes', '/dye-batch?workspace_tab=production-recipes'),
  consolidatedRoute('/flow-cards', '/dye-batch?workspace_tab=flow-cards'),
  consolidatedRoute('/chemicals', '/dye-batch?workspace_tab=chemicals'),
  consolidatedRoute('/labor-contracts', '/wage?workspace_tab=labor-contracts'),
  consolidatedRoute('/social-insurance', '/wage?workspace_tab=social-insurance'),
  consolidatedRoute('/occupational-health', '/wage?workspace_tab=occupational-health'),
  consolidatedRoute('/inventory-batch', '/inventory?workspace_tab=batches'),
  consolidatedRoute('/inventory-count', '/warehouse?workspace_tab=count'),
  consolidatedRoute('/inventory-transfer', '/warehouse?workspace_tab=transfer'),
  consolidatedRoute('/inventory-adjustment', '/warehouse?workspace_tab=adjustment'),
  consolidatedRoute('/barcode-scanner', '/logistics?workspace_tab=scanner'),
  consolidatedRoute('/five-dimension', '/inventory?workspace_tab=five-dimension'),
  consolidatedRoute('/account-subject', '/voucher?workspace_tab=subjects'),
  consolidatedRoute('/accounting-period', '/voucher?workspace_tab=periods'),
  consolidatedRoute('/period-adjustments', '/voucher?workspace_tab=adjustments'),
  consolidatedRoute('/assist-accounting', '/voucher?workspace_tab=assist'),
  consolidatedRoute('/ar-reconciliation', '/ar?workspace_tab=reconciliation'),
  consolidatedRoute('/bad-debts', '/ar?workspace_tab=bad-debts'),
  consolidatedRoute('/invoice-details', '/ar?workspace_tab=invoices'),
  consolidatedRoute('/fund', '/fixed-assets?workspace_tab=fund'),
  consolidatedRoute('/budget', '/fixed-assets?workspace_tab=budget'),
  consolidatedRoute('/budgets', '/fixed-assets?workspace_tab=budget-approvals'),
  consolidatedRoute('/cost', '/fixed-assets?workspace_tab=cost'),
  consolidatedRoute('/currency', '/fixed-assets?workspace_tab=currency'),
  consolidatedRoute('/report-templates', '/finance-report?workspace_tab=templates'),
  consolidatedRoute('/financial-analysis', '/finance-report?workspace_tab=analysis'),
  consolidatedRoute('/quality-8d', '/quality?workspace_tab=8d'),
  consolidatedRoute('/quality-standards', '/quality'),
  consolidatedRoute('/fabric-inspections', '/quality?workspace_tab=fabric-inspections'),
  consolidatedRoute('/export-compliance', '/business-trace?workspace_tab=export'),
  consolidatedRoute('/environmental-compliance', '/business-trace?workspace_tab=environmental'),
  consolidatedRoute('/textile-safety', '/business-trace?workspace_tab=textile-safety'),
  consolidatedRoute('/textile-safety-master', '/business-trace?workspace_tab=textile-master'),
  consolidatedRoute('/bpm/definitions', '/bpm?workspace_tab=definitions'),
  consolidatedRoute('/bpm/templates', '/bpm?workspace_tab=templates'),
  consolidatedRoute('/bpm/approval', '/bpm?workspace_tab=approval'),
  consolidatedRoute(
    '/ai-extend/process-optimization',
    '/ai-extend?workspace_tab=process-optimization'
  ),
  consolidatedRoute('/ai-extend/quality-prediction', '/ai-extend?workspace_tab=quality-prediction'),
  consolidatedRoute('/roles', '/users?workspace_tab=roles'),
  consolidatedRoute('/departments', '/users?workspace_tab=departments'),
  consolidatedRoute('/company', '/users?workspace_tab=company'),
  consolidatedRoute('/security', '/users?workspace_tab=security'),
  consolidatedRoute('/field-permissions', '/permissions?workspace_tab=fields'),
  consolidatedRoute('/data-permission', '/permissions?workspace_tab=data'),
  consolidatedRoute('/system-governance', '/permissions?workspace_tab=governance'),
  consolidatedRoute('/print-targets', '/print-templates?workspace_tab=targets'),
  consolidatedRoute('/system/export-approvals', '/print-templates?workspace_tab=export-approvals'),
  consolidatedRoute('/api-gateway', '/notification?workspace_tab=api-gateway'),
  consolidatedRoute('/webhooks', '/notification?workspace_tab=webhooks'),
  consolidatedRoute('/data-import', '/notification?workspace_tab=import'),
  consolidatedRoute('/system/oa-announcements', '/notification?workspace_tab=oa'),
  consolidatedRoute('/system/payment-channels', '/notification?workspace_tab=payment-channels'),
  consolidatedRoute('/system/number-rules', '/system-update?workspace_tab=number-rules'),
  consolidatedRoute('/email', '/notification?workspace_tab=email'),
  consolidatedRoute('/admin/failover', '/system-update?workspace_tab=failover'),
  consolidatedRoute('/system/audit-log', '/omni-audit?workspace_tab=logs'),
  consolidatedRoute('/system/slow-query', '/omni-audit?workspace_tab=slow-query'),
];
