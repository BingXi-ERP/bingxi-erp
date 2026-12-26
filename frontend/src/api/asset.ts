import { request } from './request';
import type { ApiResponse } from '@/types/api';

// GET /fixed-assets 序列化 FixedAssetDto（services/fixed_asset_service.rs）：实体全列 +
// LEFT JOIN 富化 use_department_name（departments.name）、responsible_person_name
// （users.real_name）。金额键 rust_decimal 出参十进制字符串。
export interface FixedAsset {
  id: number;
  asset_no: string;
  asset_name: string;
  asset_category: string | null;
  asset_category_id: number | null;
  specification: string | null;
  model: string | null;
  use_department_id: number | null;
  /** 使用部门名：LEFT JOIN departments，缺失为 null（不造假名） */
  use_department_name: string | null;
  use_location: string | null;
  responsible_person_id: number | null;
  /** 管理人姓名：LEFT JOIN users.real_name，缺失为 null */
  responsible_person_name: string | null;
  /** 原值：后端 original_value 为 Decimal，出参十进制字符串 */
  original_value: string;
  /** 残值：后端 salvage_value 为 Option<Decimal>，出参十进制字符串或 null */
  salvage_value: string | null;
  /** 残值率：后端 salvage_rate 为 Option<Decimal>，出参十进制字符串或 null */
  salvage_rate: string | null;
  /** 应计折旧基数：后端 depreciable_value 为 Option<Decimal>，出参十进制字符串或 null */
  depreciable_value: string | null;
  /** 月折旧额：后端 monthly_depreciation 为 Option<Decimal>，出参十进制字符串或 null */
  monthly_depreciation: string | null;
  /** 使用年限（年）：后端 useful_life 为 Option<i32>，单位是年不是月 */
  useful_life: number | null;
  /** 累计折旧：后端 accumulated_depreciation 为 Decimal NOT NULL，出参十进制字符串 */
  accumulated_depreciation: string;
  /** 净值：后端 net_value 为 Option<Decimal>，出参十进制字符串或 null */
  net_value: string | null;
  depreciation_method: string | null;
  status: string;
  purchase_date: string | null;
  /** 投入使用日期：后端 in_service_date 为 Option<NaiveDate>，出参 YYYY-MM-DD 或 null */
  in_service_date: string | null;
  /** 折旧起始日期：后端 depreciation_start_date 为 Option<NaiveDate>，出参 YYYY-MM-DD 或 null */
  depreciation_start_date: string | null;
  /** 处置日期：后端 disposal_date 为 Option<NaiveDate>，出参 YYYY-MM-DD 或 null */
  disposal_date: string | null;
  /** 供应商 ID：后端 supplier_id 为 Option<i32>，无供应商为 null */
  supplier_id: number | null;
  /** 供应商名称：后端 supplier_name 为 Option<String>，无供应商为 null（不造假名） */
  supplier_name: string | null;
  created_at: string;
  updated_at: string;
}

// 创建固定资产请求：字段集对齐后端 fixed_asset_handler::CreateAssetRequestDto。
// 说明：后端该 DTO 无 department_id / custodian / salvage_value 入参（残值仅从 DB 读），
// 故请求侧不再收集这些字段。useful_life 单位为“年”（后端直线法 (原值-残值)/(useful_life*12)）。
export interface FixedAssetCreateRequest {
  asset_no?: string;
  asset_name: string;
  asset_category?: string;
  specification?: string;
  location?: string;
  /**
   * 后端 CreateAssetRequestDto.original_value 为 Option<rust_decimal>
   * （handlers/fixed_asset_handler.rs）；rust_decimal 未启 serde-floats
   * （backend/Cargo.toml:60），JSON 浮点字面量在反序列化层即被拒绝，
   * 金额以两位小数十进制字符串下发。
   */
  original_value: string;
  /** 后端 useful_life 为 Option<i32>（handlers/fixed_asset_handler.rs，单位为年），JSON number */
  useful_life: number;
  depreciation_method: string;
  purchase_date: string;
  put_in_date?: string;
  supplier_id?: number;
  remark?: string;
}

// 更新固定资产请求：字段集对齐后端 fixed_asset_handler::UpdateAssetDto
// （department_id / location / custodian / status 均不被该 DTO 反序列化，已移除）。
export interface FixedAssetUpdateRequest {
  asset_name?: string;
  asset_category?: string;
  specification?: string;
  use_location?: string;
}

// 资产列表查询参数：字段集严格对齐后端 AssetQuery（handlers/fixed_asset_handler.rs）。
// keyword 匹配资产编码/名称；后端无 order_by/order_dir/supplier_name/customer_name 等通用键。
export interface FixedAssetListQuery {
  keyword?: string;
  status?: string;
  asset_category?: string;
  page?: number;
  page_size?: number;
}

export function getAssetList(params?: FixedAssetListQuery): Promise<ApiResponse<FixedAsset[]>> {
  return request.get('/fixed-assets', { params });
}

/**
 * 固定资产汇总卡片出参，对齐后端 services/fixed_asset_service.rs::FixedAssetSummary。
 * 口径与资产列表同源（同一筛选构造，缺省不过滤=全量资产）：卡片所统计的行恒等于
 * 列表默认能列出的行。金额为 rust_decimal，出参十进制字符串。
 */
export interface FixedAssetSummary {
  /** 折旧总额：SUM(accumulated_depreciation)，十进制字符串 */
  total_depreciation: string;
  /** 总成本（原值合计）：SUM(original_value)，十进制字符串 */
  total_original_value: string;
}

/**
 * 固定资产汇总卡片：与列表同源的筛选条件（keyword/status/asset_category）下发，
 * 后端单次标量聚合返回折旧总额与总成本。
 */
export function getAssetSummary(
  params?: Pick<FixedAssetListQuery, 'keyword' | 'status' | 'asset_category'>
): Promise<ApiResponse<FixedAssetSummary>> {
  return request.get('/fixed-assets/summary', { params });
}

export function getAsset(id: number): Promise<ApiResponse<FixedAsset>> {
  return request.get(`/fixed-assets/${id}`);
}

export function createAsset(data: FixedAssetCreateRequest): Promise<ApiResponse<FixedAsset>> {
  return request.post('/fixed-assets', data);
}

export function updateAsset(
  id: number,
  data: FixedAssetUpdateRequest
): Promise<ApiResponse<FixedAsset>> {
  return request.put(`/fixed-assets/${id}`, data);
}

export function deleteAsset(id: number): Promise<ApiResponse<void>> {
  return request.delete(`/fixed-assets/${id}`);
}

export function depreciateAsset(id: number, period: string): Promise<ApiResponse<FixedAsset>> {
  // period（YYYY-MM 格式）为后端 DepreciateRequest 必填字段
  return request.post(`/fixed-assets/${id}/depreciate`, { period });
}

// 资产处置请求（对齐后端 fixed_asset_handler::DisposalRequestDto）
// disposal_type：SALE 出售 / SCRAP 报废 / TRANSFER 转移
// 资产处置：支持出售/报废/转移
export interface DisposalRequest {
  disposal_type: string;
  /**
   * 后端 DisposalRequestDto.disposal_value 为 rust_decimal 非 Option
   * （handlers/fixed_asset_handler.rs）；serde-floats 未启用（backend/Cargo.toml:60），
   * 浮点字面量反序列化即拒，处置金额以两位小数十进制字符串下发。
   */
  disposal_value: string;
  disposal_date: string;
  reason: string;
  buyer_info?: string;
}

// 资产处置：将指定资产标记为已处置并记录处置信息
export function disposeAsset(id: number, data: DisposalRequest): Promise<ApiResponse<string>> {
  return request.post(`/fixed-assets/${id}/dispose`, data);
}

export const batchDepreciateAssets = (data: { asset_ids: number[]; calculation_date: string }) =>
  request.post('/fixed-assets/batch-depreciate', data);

// ===== 预算审批：统一出口 =====
export {
  getBudgetList,
  deleteBudget,
  approveBudget,
  approveBudgetAdjustment,
  rejectBudgetAdjustment,
} from './budget';
