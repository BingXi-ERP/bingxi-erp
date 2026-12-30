/**
 * 固定资产状态的单一映射源。
 *
 * 状态取值与后端 models/src/status/general.rs::master_data（active/inactive）
 * 及 models/src/status/finance.rs::fixed_asset（disposed）逐字符一致，全小写。
 * 列表筛选、表格标签与行操作门控统一引用此模块，禁止各自抄写状态字面量或回显英文 token。
 */
import { logger } from '@/utils/logger';

export const FIXED_ASSET_STATUSES = ['active', 'inactive', 'disposed'] as const;
export type FixedAssetStatus = (typeof FIXED_ASSET_STATUSES)[number];

export type FixedAssetStatusTagType = 'success' | 'warning' | 'info';

/** i18n 文案键（locales 的 fixedAssets.status.*） */
export const FIXED_ASSET_STATUS_LABEL_KEYS: Record<FixedAssetStatus, string> = {
  active: 'fixedAssets.status.active',
  inactive: 'fixedAssets.status.inactive',
  disposed: 'fixedAssets.status.disposed',
};

export const FIXED_ASSET_STATUS_TAG_TYPES: Record<FixedAssetStatus, FixedAssetStatusTagType> = {
  active: 'success',
  inactive: 'warning',
  disposed: 'info',
};

/** 可处置/可计提折旧资产的状态门控（对齐后端 fixed_asset_service.rs 的 master_data::ACTIVE） */
export const FIXED_ASSET_ACTIVE_STATUS: FixedAssetStatus = 'active';

/** 把后端返回的状态归一到已知枚举；未知取值记错并抛错，禁止回显裸英文枚举 */
export function normalizeFixedAssetStatus(status: string): FixedAssetStatus {
  if ((FIXED_ASSET_STATUSES as readonly string[]).includes(status)) {
    return status as FixedAssetStatus;
  }
  const message = `未识别的固定资产状态「${status}」，合法取值见后端 models/src/status/general.rs::master_data 与 finance.rs::fixed_asset`;
  logger.error(message, { status });
  throw new Error(message);
}

export function fixedAssetStatusLabelKey(status: string): string {
  return FIXED_ASSET_STATUS_LABEL_KEYS[normalizeFixedAssetStatus(status)];
}

export function fixedAssetStatusTagType(status: string): FixedAssetStatusTagType {
  return FIXED_ASSET_STATUS_TAG_TYPES[normalizeFixedAssetStatus(status)];
}
