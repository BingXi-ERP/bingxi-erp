import { dictionaries } from '../../shared/i18n'

/**
 * 中文业务 token（商品类型 / 产品等级）的官方值常量。
 *
 * 单一事实来源是 backend/src/models/status/general.rs 的写入方词表（中文 token 表禁止英文化，
 * 比较点必须与写入值逐字符相同，落库与入参都必须是这些字面量本身）。
 * CI 源码扫描门禁（scripts/ci/miniapp-source-scan.mjs）禁止 miniapp 业务代码出现裸中文字符串
 * 字面量、豁免区只有 i18n 字典与 pages.json，因此 token 值登记在 zh-CN 字典的 tokens 节，
 * 本文件把它再导出为带字面量类型的常量（恒取 zh 词表，与当前显示语言无关）：
 * 业务代码从这里取落库值，展示标签走 t() 与 catalog.*Label 键，值与标签两轨不混。
 * 与 frontend/src/constants/product-type.ts 的同名常量集合保持逐字符一致。
 */
const zhTokens = dictionaries['zh-CN'].tokens

export const FABRIC_TYPE_TOKENS = {
  greige: zhTokens.typeGreige,
  finished: zhTokens.typeFinished,
  accessory: zhTokens.typeAccessory,
} as const

export const PRODUCT_GRADE_TOKENS = {
  top: zhTokens.gradeTop,
  first: zhTokens.gradeFirst,
  qualified: zhTokens.gradeQualified,
} as const

/** 安全类别的落库值是 ASCII 码（A/B/C），展示标签（A类等）才走 i18n。 */
export const SAFETY_CLASSES = ['A', 'B', 'C'] as const
export type SafetyClass = (typeof SAFETY_CLASSES)[number]

export const COLOR_FASTNESS_GRADES = ['1', '1-2', '2', '2-3', '3', '3-4', '4', '4-5', '5'] as const
export type ColorFastnessGrade = (typeof COLOR_FASTNESS_GRADES)[number]
