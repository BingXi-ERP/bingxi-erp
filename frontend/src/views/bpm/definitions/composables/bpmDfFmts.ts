/**
 * bpmDfFmts.ts - BPM 流程定义格式化工具
 * 包含状态类型、状态文本、分类文本、版本状态文本等映射
 * 文本映射函数接收 t 函数做响应式求值
 */

/** 翻译函数类型 */
type TFunc = (key: string) => string;

/**
 * 流程状态到 el-tag 类型（非文本，无需翻译）
 */
export const STATUS_TYPE_MAP: Record<string, string> = {
  DRAFT: 'info',
  ACTIVE: 'success',
  INACTIVE: 'info',
};

/**
 * 流程状态到 i18n key 映射
 */
// 键对齐后端 models/status/bpm_crm_contract.rs::bpm_process_definition_status
// （DRAFT/ACTIVE/INACTIVE，大写；词表外取值原样展示并打日志由调用方负责）
const STATUS_TEXT_KEY_MAP: Record<string, string> = {
  DRAFT: 'bpm.definitions.status.draft',
  ACTIVE: 'bpm.definitions.status.active',
  INACTIVE: 'bpm.definitions.status.inactive',
};

/**
 * 分类到 i18n key 映射
 */
const CATEGORY_TEXT_KEY_MAP: Record<string, string> = {
  finance: 'bpm.definitions.category.finance',
  hr: 'bpm.definitions.category.hr',
  purchase: 'bpm.definitions.category.purchase',
  sales: 'bpm.definitions.category.sales',
  production: 'bpm.definitions.category.production',
  inventory: 'bpm.definitions.category.inventory',
  other: 'bpm.definitions.category.other',
};

/**
 * 版本状态到 i18n key 映射
 */
const VERSION_STATUS_TEXT_KEY_MAP: Record<string, string> = {
  DRAFT: 'bpm.definitions.versionStatus.draft',
  ACTIVE: 'bpm.definitions.versionStatus.active',
  INACTIVE: 'bpm.definitions.versionStatus.inactive',
};

/**
 * 获取状态类型（非文本，无需翻译）
 */
export function getStatusType(status: string): string {
  return STATUS_TYPE_MAP[status] || 'info';
}

/**
 * 获取状态文本（响应式求值）
 */
export function getStatusText(status: string, t: TFunc): string {
  const key = STATUS_TEXT_KEY_MAP[status];
  return key ? t(key) : status;
}

/**
 * 获取分类文本（响应式求值）
 */
export function getCategoryText(category: string, t: TFunc): string {
  const key = CATEGORY_TEXT_KEY_MAP[category];
  return key ? t(key) : category;
}

/**
 * 获取版本状态文本（响应式求值）
 */
export function getVersionStatusText(status: string, t: TFunc): string {
  const key = VERSION_STATUS_TEXT_KEY_MAP[status];
  return key ? t(key) : status;
}
