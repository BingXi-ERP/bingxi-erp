/**
 * 付款方式业务字典 API（后台维护 + 单据下拉同步）。
 * 后端：handlers/payment_method_handler.rs，路由 /api/v1/erp/payment-methods。
 */
import { request } from './request';
import type { ApiResponse } from '@/types/api-response';

export interface PaymentMethod {
  id: number;
  method_code: string;
  method_name: string;
  enabled: boolean;
  sort_order: number;
  is_default: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreatePaymentMethodPayload {
  method_code: string;
  method_name: string;
  enabled?: boolean;
  sort_order?: number;
  is_default?: boolean;
}

export interface UpdatePaymentMethodPayload {
  method_name?: string;
  enabled?: boolean;
  sort_order?: number;
  is_default?: boolean;
}

export function getPaymentMethodList(): Promise<ApiResponse<PaymentMethod[]>> {
  return request.get('/payment-methods');
}

export function getPaymentMethodOptions(): Promise<ApiResponse<PaymentMethod[]>> {
  return request.get('/payment-methods/options');
}

export function getPaymentMethod(id: number): Promise<ApiResponse<PaymentMethod>> {
  return request.get(`/payment-methods/${id}`);
}

export function createPaymentMethod(
  data: CreatePaymentMethodPayload
): Promise<ApiResponse<PaymentMethod>> {
  return request.post('/payment-methods', data);
}

export function updatePaymentMethod(
  id: number,
  data: UpdatePaymentMethodPayload
): Promise<ApiResponse<PaymentMethod>> {
  return request.put(`/payment-methods/${id}`, data);
}

export function togglePaymentMethod(
  id: number,
  enabled: boolean
): Promise<ApiResponse<PaymentMethod>> {
  return request.post(`/payment-methods/${id}/toggle`, { enabled });
}
