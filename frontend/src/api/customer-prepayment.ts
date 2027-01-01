import { request } from './request';
import type { ApiResponse } from '@/types/api';

/** 客户现金/银行卡转账预收款入账：入账多少即有多少可用额度 */
export interface CustomerPrepayment {
  id: number;
  customer_id: number;
  amount: string;
  payment_method: 'cash' | 'bank_transfer';
  bank_reference: string | null;
  received_at: string;
  status: 'active' | 'void';
  remark: string | null;
  created_by: number | null;
  created_at: string;
}

export function getCustomerPrepayments(params?: { customer_id?: number }) {
  return request.get<ApiResponse<CustomerPrepayment[]>>('/crm/customer-prepayments', { params });
}

export function createCustomerPrepayment(data: {
  customer_id: number;
  amount: string;
  payment_method: 'cash' | 'bank_transfer';
  bank_reference?: string;
  remark?: string;
}) {
  return request.post<ApiResponse<CustomerPrepayment>>('/crm/customer-prepayments', data);
}

export function voidCustomerPrepayment(id: number) {
  return request.post<ApiResponse<CustomerPrepayment>>(`/crm/customer-prepayments/${id}/void`);
}
