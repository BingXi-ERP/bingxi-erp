/**
 * 计量单位全局字典 API（后台维护 + 业务单位下拉同步）。
 * 后端：handlers/unit_handler.rs，路由 /api/v1/erp/units。
 * 码位为 ASCII 小写 token；kg/m 与存量业务行同源（公斤/米），新增单位后各业务下拉自动跟随，
 * 停用单位不出现在 options（新单不可选），存量业务行保留原码原值。
 */
import { request } from './request';
import type { ApiResponse } from '@/types/api-response';

export interface Unit {
  id: number;
  unit_code: string;
  unit_name: string;
  enabled: boolean;
  sort_order: number;
  is_default: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateUnitPayload {
  unit_code: string;
  unit_name: string;
  enabled?: boolean;
  sort_order?: number;
  is_default?: boolean;
}

export interface UpdateUnitPayload {
  unit_name?: string;
  enabled?: boolean;
  sort_order?: number;
  is_default?: boolean;
}

export function getUnitList(): Promise<ApiResponse<Unit[]>> {
  return request.get('/units');
}

export function getUnitOptions(): Promise<ApiResponse<Unit[]>> {
  return request.get('/units/options');
}

export function getUnit(id: number): Promise<ApiResponse<Unit>> {
  return request.get(`/units/${id}`);
}

export function createUnit(data: CreateUnitPayload): Promise<ApiResponse<Unit>> {
  return request.post('/units', data);
}

export function updateUnit(id: number, data: UpdateUnitPayload): Promise<ApiResponse<Unit>> {
  return request.put(`/units/${id}`, data);
}

export function deleteUnit(id: number): Promise<ApiResponse<null>> {
  return request.delete(`/units/${id}`);
}

export function toggleUnit(id: number, enabled: boolean): Promise<ApiResponse<Unit>> {
  return request.post(`/units/${id}/toggle`, { enabled });
}
