import { request } from './request';
import type { ApiResponse } from '@/types/api';

// 批次 98 P2-D 修复（v5 复审）：原 type: any 改为 Element Plus Tag type 联合类型
export type FundAccountStatusType = 'success' | 'info' | 'warning' | 'danger' | 'primary';

export const FUND_ACCOUNT_STATUS: Record<string, { label: string; type: FundAccountStatusType }> = {
  active: { label: '正常', type: 'success' },
  inactive: { label: '停用', type: 'info' },
  frozen: { label: '冻结', type: 'warning' },
};

export interface FundAccount {
  id: number;
  /** 账户编号：后端 fund_management.account_no（NOT NULL） */
  account_no: string;
  account_name: string;
  account_type: string;
  // 后端 fund_management::Model 的三个金额列均为 rust_decimal::Decimal，
  // 经 serde 序列化为十进制字符串；前端按字符串消费，数值运算前显式 Number() 归一。
  balance?: string;
  frozen_balance?: string;
  available_balance?: string;
  status: string;
  bank_name?: string;
  currency: string;
  opened_date?: string | null;
  remark?: string;
  created_at?: string;
}

/** 创建资金账户请求：字段集对齐后端 CreateFundAccountRequest（无 account_code/bank_account）。 */
export interface CreateFundAccountRequest {
  account_name: string;
  account_no: string;
  account_type: string;
  bank_name?: string;
  currency: string;
  opened_date?: string;
  remark?: string;
}

export interface FundTransferRecord {
  id: number;
  transfer_no: string;
  from_account_id: number | null;
  /** 调出账户名：后端 LEFT JOIN fund_accounts 富化，缺失为 null */
  from_account_name?: string | null;
  to_account_id: number | null;
  /** 调入账户名：后端 LEFT JOIN fund_accounts 富化，缺失为 null */
  to_account_name?: string | null;
  /** 金额：后端 rust_decimal 出参十进制字符串 */
  amount: string;
  transfer_type: string;
  transfer_date: string;
  purpose?: string | null;
  status: string | null;
  remark?: string | null;
  created_at: string;
}

// 资金账户列表查询参数：字段集严格对齐后端 FundAccountQuery（handlers/fund_management_handler.rs）
export interface FundAccountListQuery {
  account_type?: string;
  status?: string;
  page?: number;
  page_size?: number;
}

export function getFundAccountList(
  params?: FundAccountListQuery
  // 后端 fund_management_handler::list_accounts 返回 ApiResponse<Vec<Model>> ⇒ 裸数组
): Promise<ApiResponse<FundAccount[]>> {
  return request.get('/fund-management/accounts', { params });
}

export function getFundAccount(id: number): Promise<ApiResponse<FundAccount>> {
  return request.get(`/fund-management/accounts/${id}`);
}

export function createFundAccount(
  data: CreateFundAccountRequest
): Promise<ApiResponse<FundAccount>> {
  return request.post('/fund-management/accounts', data);
}

export function updateFundAccount(
  id: number,
  data: Partial<FundAccount>
): Promise<ApiResponse<FundAccount>> {
  return request.put(`/fund-management/accounts/${id}`, data);
}

export function depositFund(
  id: number,
  amount: number,
  remark?: string
): Promise<ApiResponse<void>> {
  return request.post(`/fund-management/accounts/${id}/deposit`, { amount, remark });
}

export function withdrawFund(
  id: number,
  amount: number,
  remark?: string
): Promise<ApiResponse<void>> {
  return request.post(`/fund-management/accounts/${id}/withdraw`, { amount, remark });
}

export function freezeFund(id: number, amount: number, reason: string): Promise<ApiResponse<void>> {
  return request.post(`/fund-management/accounts/${id}/freeze`, { amount, reason });
}

export function unfreezeFund(id: number, amount: number): Promise<ApiResponse<void>> {
  return request.post(`/fund-management/accounts/${id}/unfreeze`, { amount });
}

export function deleteFundAccount(id: number): Promise<ApiResponse<void>> {
  return request.delete(`/fund-management/accounts/${id}`);
}

// 资金调拨请求：字段集严格对齐后端 TransferFundRequest（models/dto/fund_dto.rs），
// wire 为 snake_case。大额门控：amount 超过后端 large_transfer_threshold 时
// confirm_large 必须为 true 才放行，确认交互由视图发起（阈值取 constants/large-transfer.ts
// 单一来源），备注落后端 reason 键（此前发 remark 键被静默丢弃）。
export interface FundTransferPayload {
  from_account_id: number;
  to_account_id: number;
  amount: number;
  fee?: number;
  reason?: string;
  confirm_large?: boolean;
}

export function transferFund(data: FundTransferPayload): Promise<ApiResponse<void>> {
  return request.post('/fund-management/transfer', data);
}

// 资金转账记录列表查询参数：字段集严格对齐后端 FundTransferQuery（handlers/fund_management_handler.rs）
export interface FundTransferListQuery {
  from_account_id?: number;
  to_account_id?: number;
  status?: string;
  page?: number;
  page_size?: number;
}

export function getFundTransferList(
  params?: FundTransferListQuery
): Promise<ApiResponse<FundTransferRecord[]>> {
  return request.get('/fund-management/transfers', { params });
}

export function getFundTransfer(id: number): Promise<ApiResponse<FundTransferRecord>> {
  return request.get(`/fund-management/transfers/${id}`);
}
