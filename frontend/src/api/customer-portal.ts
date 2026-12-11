import { request } from './request';
import type { ApiResponse } from '@/types/api';

/**
 * 客户门户读端点封装。
 *
 * 出参键名 = `backend/src/handlers/customer_portal.rs` 各 `Portal*View` 的 serde 字段名
 * （snake_case，handler 直接序列化视图，无 rename_all）；查询键名 = 各 `Portal*ListQuery`
 * 字段名。Decimal 出参为十进制字符串，禁止在前端 Number 化（精度丢失）。
 *
 * 归属由服务端账号绑定决定：这些端点不接受 customer_id 入参（`require_portal_customer`
 * 从 users.customer_id 取），因此本层不提供任何 customer_id 形参。
 * 仅 customer 角色可达，员工账号调用恒 403。
 */

/** 后端分页信封（utils/response.rs::PaginatedResponse） */
export interface PortalPage<T> {
  items: T[];
  total: number;
  page: number;
  page_size: number;
}

/** PortalOrderView：审批链与内部人员字段后端已在白名单外剔除，前端不得声明 */
export interface PortalOrder {
  id: number;
  customer_id: number;
  order_no: string;
  order_date: string;
  required_date: string | null;
  ship_date: string | null;
  status: string;
  subtotal: string;
  tax_amount: string;
  discount_amount: string;
  shipping_cost: string;
  total_amount: string;
  paid_amount: string;
  balance_amount: string;
  batch_no: string | null;
  color_no: string | null;
  dye_lot_no: string | null;
  grade: string | null;
}

/** PortalReturnView */
export interface PortalReturn {
  id: number;
  customer_id: number;
  return_no: string;
  sales_order_id: number | null;
  sales_order_no: string | null;
  customer_name: string | null;
  return_date: string;
  reason: string;
  status: string;
  total_amount: string;
  created_at: string;
}

/** PortalPaymentView（收款记录，实体 ar_collection） */
export interface PortalPayment {
  id: number;
  customer_id: number;
  collection_no: string;
  collection_date: string;
  collection_amount: string;
  collection_method: string | null;
  status: string;
  created_at: string;
}

/** PortalReconciliationView */
export interface PortalReconciliation {
  id: number;
  customer_id: number;
  reconciliation_no: string;
  period_start: string;
  period_end: string;
  opening_balance: string;
  total_invoices: string;
  total_collections: string;
  closing_balance: string;
  reconciliation_status: string | null;
  created_at: string;
}

/** PortalProductView */
export interface PortalProduct {
  id: number;
  code: string;
  name: string;
  specification: string | null;
  unit: string;
  product_type: string;
  fabric_composition: string | null;
  yarn_count: string | null;
  density: string | null;
  width: string | null;
  gram_weight: string | null;
  structure: string | null;
  finish: string | null;
  usage: string | null;
  product_grade: string | null;
  status: string;
  description: string | null;
}

/** PortalColorCardView */
export interface PortalColorCard {
  id: number;
  card_no: string;
  card_name: string;
  card_type: string;
  season: string | null;
  brand: string | null;
  total_colors: number;
  status: string;
  description: string | null;
  cover_image_url: string | null;
  dyeing_capability: string | null;
  printing_capability: string | null;
  color_fastness_grade: string | null;
}

/** PortalDashboardView */
export interface PortalDashboard {
  order_count: number;
  in_transit_count: number;
  receivable_balance: string;
}

export interface PortalOrderQuery {
  page?: number;
  page_size?: number;
  status?: string;
  order_no?: string;
  start_date?: string;
  end_date?: string;
}

export interface PortalReturnQuery {
  page?: number;
  page_size?: number;
  status?: string;
  return_no?: string;
}

export interface PortalPaymentQuery {
  page?: number;
  page_size?: number;
  status?: string;
  payment_no?: string;
}

export interface PortalReconciliationQuery {
  page?: number;
  page_size?: number;
  start_date?: string;
  end_date?: string;
}

export interface PortalProductQuery {
  page?: number;
  page_size?: number;
  status?: string;
  search?: string;
}

export interface PortalColorCardQuery {
  page?: number;
  page_size?: number;
  keyword?: string;
}

/** GET /customer-portal/orders - 我的销售订单列表 */
export const getPortalOrders = (params?: PortalOrderQuery) =>
  request.get<ApiResponse<PortalPage<PortalOrder>>>('/customer-portal/orders', { params });

/** GET /customer-portal/sales-orders/{id} - 我的订单详情（非本客户 404） */
export const getPortalOrder = (id: number) =>
  request.get<ApiResponse<PortalOrder>>(`/customer-portal/sales-orders/${id}`);

/** GET /customer-portal/sales-returns - 我的退货单列表 */
export const getPortalReturns = (params?: PortalReturnQuery) =>
  request.get<ApiResponse<PortalPage<PortalReturn>>>('/customer-portal/sales-returns', {
    params,
  });

/** GET /customer-portal/payments - 我的收款记录列表 */
export const getPortalPayments = (params?: PortalPaymentQuery) =>
  request.get<ApiResponse<PortalPage<PortalPayment>>>('/customer-portal/payments', { params });

/**
 * GET /customer-portal/reconciliations - 我的应收对账单列表。
 * 不暴露 status 筛选：ar_reconciliations.reconciliation_status 由 sales_crm 迁移以可空列加入、
 * AR 域无任何写入点，恒为 NULL；带 status 的条件过滤（recon_ops/crud.rs 的
 * Column::ReconciliationStatus.eq）只会命中 0 行，是个永远筛不出数据的假控件。
 */
export const getPortalReconciliations = (params?: PortalReconciliationQuery) =>
  request.get<ApiResponse<PortalPage<PortalReconciliation>>>('/customer-portal/reconciliations', {
    params,
  });

/** GET /customer-portal/products - 客户可见商品档案 */
export const getPortalProducts = (params?: PortalProductQuery) =>
  request.get<ApiResponse<PortalPage<PortalProduct>>>('/customer-portal/products', { params });

/** GET /customer-portal/color-cards - 已发放给绑定客户的色卡 */
export const getPortalColorCards = (params?: PortalColorCardQuery) =>
  request.get<ApiResponse<PortalPage<PortalColorCard>>>('/customer-portal/color-cards', {
    params,
  });

/** GET /customer-portal/dashboard - 客户视角订单数与应收汇总 */
export const getPortalDashboard = () =>
  request.get<ApiResponse<PortalDashboard>>('/customer-portal/dashboard');
