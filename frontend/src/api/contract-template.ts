import { request } from './request';
import type { ApiResponse } from '@/types/api';

/**
 * 合同模板体系 API（对应后端 routes/contract_template.rs，14 端点）。
 * 模板正文条款由 clause_library 提供，模板下的条款项由 contract_template_clauses 维护；
 * 所有写操作经后端词表校验（contract_type/party_side/clause_code 全小写下划线闭合集）。
 */

export interface ContractTemplate {
  id: number;
  template_code: string;
  contract_type: string;
  party_side: string;
  version: number;
  title: string;
  status: string;
  effective_from: string | null;
  created_by: number;
  approved_by: number | null;
  approved_at: string | null;
  remark: string | null;
  created_at: string;
  updated_at: string;
}

/** 条款项：模板行全字段 + 引用的条款库正文（自带 body 的行此列为 null） */
export interface ContractTemplateClause {
  id: number;
  template_id: number;
  clause_code: string;
  title: string;
  body: string | null;
  library_clause_id: number | null;
  library_body: string | null;
  required: boolean;
  sort: number;
  applies_when: string | null;
  legal_review_status: string;
  legal_reviewed_by: number | null;
  legal_reviewed_at: string | null;
  legal_review_remark: string | null;
}

export interface TemplateListQuery {
  template_code?: string;
  contract_type?: string;
  party_side?: string;
  status?: string;
  page?: number;
  page_size?: number;
}

export interface TemplateListResult {
  items: ContractTemplate[];
  total: number;
  page: number;
  page_size: number;
}

export interface UpsertClausePayload {
  clause_code: string;
  title: string;
  body?: string | null;
  library_clause_id?: number | null;
  required?: boolean;
  sort: number;
  applies_when?: string | null;
}

export interface CreateTemplatePayload {
  template_code: string;
  title: string;
  contract_type: string;
  party_side: string;
  effective_from?: string | null;
  remark?: string | null;
  clauses?: UpsertClausePayload[];
}

export interface UpdateTemplateHeaderPayload {
  title?: string | null;
  effective_from?: string | null;
  remark?: string | null;
}

export interface ReviewClausePayload {
  legal_review_status: string;
  legal_review_remark?: string | null;
}

export const getContractTemplates = (params?: TemplateListQuery) =>
  request.get<ApiResponse<TemplateListResult>>('/contract-templates', { params });

/** 已生效的销售合同模板（签约选择用） */
export const listActiveSalesContractTemplates = () =>
  getContractTemplates({ party_side: 'sales', status: 'active', page_size: 100 });

export const getContractTemplate = (id: number) =>
  request.get<ApiResponse<ContractTemplate>>(`/contract-templates/${id}`);

export const createContractTemplate = (data: CreateTemplatePayload) =>
  request.post<ApiResponse<ContractTemplate>>('/contract-templates', data);

export const updateContractTemplateHeader = (id: number, data: UpdateTemplateHeaderPayload) =>
  request.put<ApiResponse<ContractTemplate>>(`/contract-templates/${id}`, data);

export const deleteContractTemplate = (id: number) =>
  request.delete<ApiResponse<void>>(`/contract-templates/${id}`);

export const reviseContractTemplate = (id: number) =>
  request.post<ApiResponse<ContractTemplate>>(`/contract-templates/${id}/revise`);

export const approveContractTemplate = (id: number) =>
  request.post<ApiResponse<ContractTemplate>>(`/contract-templates/${id}/approve`);

export const activateContractTemplate = (id: number) =>
  request.put<ApiResponse<ContractTemplate>>(`/contract-templates/${id}/activate`);

export const retireContractTemplate = (id: number) =>
  request.put<ApiResponse<ContractTemplate>>(`/contract-templates/${id}/retire`);

export const getContractTemplateClauses = (id: number) =>
  request.get<ApiResponse<ContractTemplateClause[]>>(`/contract-templates/${id}/clauses`);

export const addContractTemplateClause = (id: number, data: UpsertClausePayload) =>
  request.post<ApiResponse<ContractTemplateClause>>(`/contract-templates/${id}/clauses`, data);

export const updateContractTemplateClause = (
  id: number,
  clauseId: number,
  data: UpsertClausePayload
) =>
  request.put<ApiResponse<ContractTemplateClause>>(
    `/contract-templates/${id}/clauses/${clauseId}`,
    data
  );

export const deleteContractTemplateClause = (id: number, clauseId: number) =>
  request.delete<ApiResponse<void>>(`/contract-templates/${id}/clauses/${clauseId}`);

export const reviewContractTemplateClause = (
  id: number,
  clauseId: number,
  data: ReviewClausePayload
) =>
  request.put<ApiResponse<ContractTemplateClause>>(
    `/contract-templates/${id}/clauses/${clauseId}/review`,
    data
  );
