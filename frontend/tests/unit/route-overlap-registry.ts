/**
 * 功能重叠入口登记册（重复入口债务的唯一账）
 *
 * 功能：登记"两条在册入口承担同一或高度重叠功能"的每一组事实，并记录其处置状态与裁定人。
 * 为什么要登记册而不是自动判定：机器只能判可形式化的部分（标题词干相同的组），
 *   语义重复判不了。实测把标题词干当唯一判据会既误报（财务管理 与 财务分析 是两个功能）
 *   又漏报（凭证管理 与 财务管理下的凭证 Tab 标题完全不同却各自建单）。
 *   用启发式当判据会把"没被抓到"当成"没有重复"，是假安心，因此这里改成人工声明加机器核验。
 * 调用方：frontend/tests/unit/route-overlap-registry.test.ts（vitest 与 CI ci-frontend-test job）。
 * 入参：无，纯静态声明。
 * 传给谁：只被登记册锁测消费，不进应用打包面（tests 目录不在 tsconfig include 内）。
 * 存什么：组标识、成员路径、机器可判来源、处置状态、默认建议、裁定人、依据说明。
 * 存哪里：只在本文件，新增或改状态必须同批改登记册锁测的棘轮基线，二者一起走评审。
 *
 * 处置状态取值含义：
 *   distinct-after-review   逐条看过，确认是两个不同功能，不构成重复入口
 *   pending-sign-off        疑似重复，保留哪个待产品裁定，裁定前不得单方面删入口
 *   resolved-by-redirect    已收口：其中一条改重定向或隐藏，账留着防止有人再把它加回来
 */

/** 一条重叠入口的登记项 */
export interface RouteOverlapEntry {
  /** 组标识，登记册内唯一 */
  id: string;
  /** 成员路径，至少两条 */
  members: string[];
  /** 该组是怎么进来的：机器判出的词干碰撞，还是人工声明的语义重叠 */
  detectedBy: 'title-stem' | 'declared';
  /** 处置状态 */
  disposition: 'distinct-after-review' | 'pending-sign-off' | 'resolved-by-redirect';
  /** 待裁项给出的默认建议，供裁定时直接采纳或改 */
  proposal?: string;
  /** 裁定或复核人 */
  decidedBy: string;
  /** 依据与影响面说明，必须写清"为什么这样判" */
  note: string;
  /** 已收口项的存活成员（重定向目标），仅 resolved-by-redirect 使用 */
  survivor?: string;
}

export const ROUTE_OVERLAPS: RouteOverlapEntry[] = [
  {
    id: 'finance-container-vs-financial-analysis',
    members: ['/finance', '/financial-analysis'],
    detectedBy: 'title-stem',
    disposition: 'resolved-by-redirect',
    decidedBy: '57231307',
    note: '财务分析已并入财务报表工作台的分析页签，旧路径改为隐藏重定向。',
    survivor: '/finance-report',
  },
  {
    id: 'sales-container-vs-sales-analysis',
    members: ['/sales', '/sales-analysis'],
    detectedBy: 'title-stem',
    disposition: 'distinct-after-review',
    decidedBy: '57231307',
    note: '销售管理是订单列表与建单入口，销售分析是只读统计页，端点与用途不同。',
  },
  {
    id: 'budget-draft-vs-approval',
    members: ['/budget', '/budgets'],
    detectedBy: 'title-stem',
    disposition: 'resolved-by-redirect',
    decidedBy: '57231307',
    note: '预算编制与预算审批已并入固定资产工作台的预算及预算审批页签。',
    survivor: '/fixed-assets',
  },
  {
    id: 'supplier-management-vs-supplier-360',
    members: ['/supplier', '/supplier-enhanced'],
    detectedBy: 'title-stem',
    disposition: 'resolved-by-redirect',
    decidedBy: '57231307',
    note: '供应商 360 已并入供应商工作台的 360 页签，旧路径改为隐藏重定向。',
    survivor: '/supplier',
  },
  {
    id: 'voucher-entry-duplication',
    members: ['/voucher', '/finance'],
    detectedBy: 'declared',
    disposition: 'distinct-after-review',
    decidedBy: '57231307',
    note: '财务管理仅保留财务概览，凭证管理是独立工作台，两者不再承载重复入口。',
  },
  {
    id: 'crm-vs-crm-enhanced',
    members: ['/crm', '/crm-enhanced'],
    detectedBy: 'declared',
    disposition: 'resolved-by-redirect',
    survivor: '/customer',
    decidedBy: '57231307',
    note: '客户列表与 CRM 高级分析已并入客户工作台，旧 /crm 与 /crm-enhanced 均改为隐藏重定向。',
  },
  {
    id: 'supplier-evaluation-vs-supplier-enhanced',
    members: ['/supplier-evaluation', '/supplier-enhanced'],
    detectedBy: 'declared',
    disposition: 'resolved-by-redirect',
    decidedBy: '57231307',
    note: '供应商评估已并入供应商工作台的评估页签，旧路径改为隐藏重定向。',
    survivor: '/supplier',
  },
  {
    id: 'sales-analysis-vs-bi-sales-analysis',
    members: ['/sales-analysis', '/bi/sales-analysis'],
    detectedBy: 'declared',
    disposition: 'resolved-by-redirect',
    survivor: '/sales-analysis',
    decidedBy: '57231307',
    note:
      '裁定为同页双页签合一：/sales-analysis 保留经营分析与多维分析两个页签，页签态以' +
      ' route.query.tab 为唯一真相，/bi/sales-analysis 带 tab 重定向；两侧不再各出一数。',
  },
  {
    id: 'ar-reconciliation-vs-enhanced',
    members: ['/ar-reconciliation', '/ar-reconciliation/enhanced'],
    detectedBy: 'declared',
    disposition: 'resolved-by-redirect',
    survivor: '/ar',
    decidedBy: '57231307',
    note: '应收对账已并入应收工作台，标准与增强旧地址均通过重定向收敛到 /ar。',
  },
  {
    id: 'accounting-period-entry-collapse',
    members: ['/periods', '/accounting-period'],
    detectedBy: 'title-stem',
    disposition: 'resolved-by-redirect',
    survivor: '/voucher',
    decidedBy: '57231307',
    note: '会计期间已并入凭证工作台的会计期间页签，旧路径通过重定向链收敛到 /voucher。',
  },
];
