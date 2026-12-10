import { request } from './request';
import type { ApiResponse } from '@/types/api';

/**
 * 财务预警出参 = `finance_alert_handler::AlertInfo`（handler 用 serde 直接序列化，
 * 键 = DTO 字段名，无 rename_all）。
 * Decimal 列出参为十进制字符串，DateTime<Utc> 出参为 RFC3339 字符串。
 */
export interface FinanceAlert {
  id: number;
  alert_no: string;
  alert_type: string;
  alert_level: string;
  title: string;
  content: string;
  target_module: string | null;
  target_id: number | null;
  /** 阈值：后端 Option<Decimal>，出参十进制字符串或 null */
  threshold_value: string | null;
  /** 实际值：后端 Option<Decimal>，出参十进制字符串或 null */
  actual_value: string | null;
  value_unit: string | null;
  triggered_at: string;
  triggered_by: number | null;
  status: string;
  acknowledged_at: string | null;
  acknowledged_by: number | null;
  resolved_at: string | null;
  resolved_by: number | null;
  resolve_note: string | null;
  expired_at: string | null;
  notification_id: number | null;
  remark: string | null;
  created_at: string;
  updated_at: string;
}

/** 列表分页信封（后端 handler 直接构造 PagedResponse，键 = items/total/page/page_size） */
export interface FinanceAlertPage {
  items: FinanceAlert[];
  total: number;
  page: number;
  page_size: number;
}

/** 列表筛选：唯一真相 = models/finance_alert_dto.rs::ListAlertQuery，全 Option → 可选 */
export interface FinanceAlertQuery {
  alert_type?: string;
  alert_level?: string;
  status?: string;
  target_module?: string;
  page?: number;
  page_size?: number;
}

/** 创建入参：models/finance_alert_dto.rs::CreateAlertRequest（必填四项 + 可选上下文） */
export interface FinanceAlertCreateRequest {
  alert_type: string;
  alert_level: string;
  title: string;
  content: string;
  target_module?: string;
  target_id?: number;
  threshold_value?: string;
  actual_value?: string;
  value_unit?: string;
  remark?: string;
}

/** 确认入参：AcknowledgeAlertRequest（remark 可选） */
export interface FinanceAlertAcknowledgeRequest {
  remark?: string;
}

/** 解决入参：ResolveAlertRequest（resolve_note 必填） */
export interface FinanceAlertResolveRequest {
  resolve_note: string;
}

// GET /finance-alerts - 预警列表（后端 list_alerts 返回 PagedResponse）
export const getFinanceAlertList = (params?: FinanceAlertQuery) =>
  request.get<ApiResponse<FinanceAlertPage>>('/finance-alerts', { params });

// GET /finance-alerts/{id} - 预警详情
export const getFinanceAlert = (id: number) =>
  request.get<ApiResponse<FinanceAlert>>(`/finance-alerts/${id}`);

// POST /finance-alerts - 创建预警
export const createFinanceAlert = (data: FinanceAlertCreateRequest) =>
  request.post<ApiResponse<FinanceAlert>>('/finance-alerts', data);

// POST /finance-alerts/{id}/acknowledge - 确认预警
export const acknowledgeFinanceAlert = (id: number, data?: FinanceAlertAcknowledgeRequest) =>
  request.post<ApiResponse<FinanceAlert>>(`/finance-alerts/${id}/acknowledge`, data);

// POST /finance-alerts/{id}/resolve - 解决预警
export const resolveFinanceAlert = (id: number, data: FinanceAlertResolveRequest) =>
  request.post<ApiResponse<FinanceAlert>>(`/finance-alerts/${id}/resolve`, data);

// POST /finance-alerts/trigger-scan - 手动触发一次预警扫描
export const triggerFinanceAlertScan = () =>
  request.post<ApiResponse<unknown>>('/finance-alerts/trigger-scan');
