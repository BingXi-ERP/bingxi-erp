import { t, type MessageKey } from '../../shared/i18n'
import { normalizeProductStatus } from '../../shared/trade'
import type { WSelectOption } from '../../shared/ui/wot/types'
import {
  FABRIC_TYPE_TOKENS,
  PRODUCT_GRADE_TOKENS,
  SAFETY_CLASSES,
  type SafetyClass,
} from './constants'
import type {
  FabricTypeToken,
  Product,
  ProductCreateInput,
  ProductGradeToken,
  ProductUpdateInput,
} from './types'

/**
 * 商品新建/编辑表单的纯逻辑层：状态形状、出站载荷构造、编辑快照与本地校验。
 * 契约事实来源是 backend/src/handlers/product_handler.rs 的两个 DTO 与
 * services/product_service.rs 的创建校验，逐字段对齐；类型与长度防线在 types.ts 的输入 schema。
 */

/**
 * 出参键与 backend/src/handlers/product_handler.rs 逐一对齐：列表与详情都直接序列化实体
 * （snake_case 列名）并只补 snake 别名（product_name/price/is_active 等），没有 camelCase DTO；
 * 本表 key 即 DTO 字段与出参键，单一形态。max 取 validator 的 max_length。
 */
export const PRODUCT_TEXT_FIELDS = [
  { key: 'name', max: 200 },
  { key: 'code', max: 50 },
  { key: 'barcode', max: 100 },
  { key: 'specification', max: 500 },
  { key: 'unit', max: 20 },
  { key: 'description', max: 1000 },
  { key: 'fabric_composition', max: 200 },
  { key: 'yarn_count', max: 50 },
  { key: 'density', max: 50 },
  { key: 'structure', max: 50 },
  { key: 'finish', max: 100 },
  { key: 'usage', max: 200 },
  { key: 'execution_standard', max: 50 },
  { key: 'factory_name', max: 200 },
  { key: 'factory_address', max: 500 },
] as const satisfies readonly { key: string; max: number }[]

export type TextFieldKey = (typeof PRODUCT_TEXT_FIELDS)[number]['key']

/**
 * DECIMAL 列：precision/scale 取 products 表真实列精度（types.ts 头注出处，m0106/system 迁移），
 * domain 取后端与 DB CHECK 的取值域：
 * - positive：幅宽/克重（validate_product_numeric_domains，创建与更新共用）与带针幅宽
 *   （m0108 chk_products_width_needle_included_cm），出现值必须严格大于 0；
 * - nonNegative：价格两列与订量（numeric_domains 非负）、克重公差
 *   （m0108 chk_products_weight_tolerance 非负，目标值在 gram_weight，本列只记允差幅度）；
 * - percent：氨纶含量（m0108 chk_products_spandex_percent，0~100 闭区间）。
 */
export const PRODUCT_DECIMAL_FIELDS = [
  { key: 'standard_price', precision: 18, scale: 4, domain: 'nonNegative' },
  { key: 'cost_price', precision: 18, scale: 4, domain: 'nonNegative' },
  { key: 'width', precision: 10, scale: 2, domain: 'positive' },
  { key: 'gram_weight', precision: 10, scale: 2, domain: 'positive' },
  { key: 'width_needle_included_cm', precision: 10, scale: 2, domain: 'positive' },
  { key: 'weight_tolerance', precision: 10, scale: 2, domain: 'nonNegative' },
  { key: 'spandex_percent', precision: 5, scale: 2, domain: 'percent' },
  { key: 'min_order_quantity', precision: 12, scale: 2, domain: 'nonNegative' },
] as const satisfies readonly {
  key: string
  precision: number
  scale: number
  domain: 'positive' | 'nonNegative' | 'percent'
}[]

export type DecimalFieldKey = (typeof PRODUCT_DECIMAL_FIELDS)[number]['key']

/** lead_time 两侧都是整数列，输入框按字符串收集、出站转数字。 */
export const PRODUCT_NUMBER_FIELDS = [{ key: 'lead_time' }] as const
export type NumberFieldKey = (typeof PRODUCT_NUMBER_FIELDS)[number]['key']

/**
 * 更新侧三态 DECIMAL/整数键（UpdateProductRequest 的 double_option 键，cost_price 除外——
 * 它另受写侧权限门按变更发送）。出参经过字段级权限过滤（product_handler 的 hidden_fields），
 * 被隐藏的列在详情响应里整键缺席；缺席键对用户不可见，更新载荷必须原样缺席（服务端保持原值），
 * 无条件发 null 会清空用户从未见过的列。
 */
export const PRODUCT_TRISTATE_KEYS = [
  'standard_price',
  'width',
  'gram_weight',
  'width_needle_included_cm',
  'weight_tolerance',
  'spandex_percent',
  'min_order_quantity',
  'lead_time',
] as const satisfies readonly (DecimalFieldKey | NumberFieldKey)[]
export type TriStateFieldKey = (typeof PRODUCT_TRISTATE_KEYS)[number]

/** i32 列上界（products.lead_time 为 INTEGER，反序列化超界即 400）。 */
const I32_MAX = 2_147_483_647

const FABRIC_TYPE_VALUES = Object.values(FABRIC_TYPE_TOKENS) as FabricTypeToken[]
const PRODUCT_GRADE_VALUES = Object.values(PRODUCT_GRADE_TOKENS) as ProductGradeToken[]

/**
 * 表单状态。选择器字段按 string 收集（WSelect 的 v-model 是可写回 string 的通道，
 * 窄联合类型在 vue-tsc 下不满足双向赋值）；合法值由四道同一词表的关口保证：
 * 候选项由本文件 *Options() 生成、回显经 readToken 过滤、出站经 asToken 收窄、
 * 服务端仍是最终权威（词表漂移会以业务错误显式暴露）。
 */
export interface ProductFormState {
  text: Record<TextFieldKey, string>
  decimals: Record<DecimalFieldKey, string>
  numbers: Record<NumberFieldKey, string>
  product_type: string
  product_grade: string
  safety_category: string
  status: string
}

/**
 * 编辑基线快照：更新是部分更新，只有与快照不同的键才值得发送；
 * cost_price 还叠加后端权限门（非 admin 提交该键即被业务错误拒绝），未改动时必须整键缺席；
 * presentTriState 记录加载响应里三态键的存在性（字段级权限可整键剔除），缺席即不可见、不可发送。
 */
export interface ProductFormBaseline {
  text: Record<TextFieldKey, string>
  costPrice: string
  productType: string
  productGrade: string
  safetyCategory: string
  presentSafetyCategory: boolean
  presentTriState: Record<TriStateFieldKey, boolean>
}

export function emptyProductFormState(): ProductFormState {
  const text = {} as Record<TextFieldKey, string>
  for (const field of PRODUCT_TEXT_FIELDS) text[field.key] = ''
  const decimals = {} as Record<DecimalFieldKey, string>
  for (const field of PRODUCT_DECIMAL_FIELDS) decimals[field.key] = ''
  const numbers = {} as Record<NumberFieldKey, string>
  for (const field of PRODUCT_NUMBER_FIELDS) numbers[field.key] = ''
  return {
    text,
    decimals,
    numbers,
    product_type: '',
    product_grade: '',
    safety_category: '',
    status: 'active',
  }
}

function trimmed(value: string): string {
  return value.trim()
}

/**
 * 出参统一是实体 snake_case 形态（backend/src/handlers/product_handler.rs 直接
 * serde_json::to_value(实体) 下发，别名亦为 snake 键）。DECIMAL 列出参是十进制字符串，
 * 原样读回即可回传；null/缺失读成空串：不兜假值，缺的键会在服务端校验处以显式错误暴露。
 */
function readString(product: Product, key: string): string {
  const value = (product as unknown as Record<string, unknown>)[key]
  return typeof value === 'string' ? value.trim() : ''
}

function readNumberField(product: Product, key: string): string {
  const value = (product as unknown as Record<string, unknown>)[key]
  if (typeof value === 'number' && Number.isFinite(value)) return String(value)
  return typeof value === 'string' ? value.trim() : ''
}

/** token 值只认写入方词表里的合法值，历史脏值不回显（避免把非法值原样保存回去）。 */
function readToken(value: string, allowed: readonly string[]): string {
  return allowed.includes(value) ? value : ''
}

function asToken<T extends string>(value: string, allowed: readonly T[]): T | '' {
  return (allowed as readonly string[]).includes(value) ? (value as T) : ''
}

/** 三态键的出参存在性：键在响应里（哪怕值为 null）才是用户可见、可由更新载荷表达清空/覆盖的列。 */
function hasKey(product: Product, key: string): boolean {
  return Object.prototype.hasOwnProperty.call(product, key)
}

/** 把已加载的商品灌进表单状态，并返回构造更新载荷所需的基线快照。 */
export function applyProductToForm(state: ProductFormState, product: Product): ProductFormBaseline {
  const baseline: ProductFormBaseline = {
    text: {} as Record<TextFieldKey, string>,
    costPrice: '',
    productType: '',
    productGrade: '',
    safetyCategory: '',
    presentSafetyCategory: false,
    presentTriState: {} as Record<TriStateFieldKey, boolean>,
  }
  for (const field of PRODUCT_TEXT_FIELDS) {
    const value = readString(product, field.key)
    state.text[field.key] = value
    baseline.text[field.key] = value
  }
  for (const field of PRODUCT_DECIMAL_FIELDS) {
    state.decimals[field.key] = readString(product, field.key)
  }
  for (const field of PRODUCT_NUMBER_FIELDS) {
    state.numbers[field.key] = readNumberField(product, field.key)
  }
  for (const key of PRODUCT_TRISTATE_KEYS) {
    baseline.presentTriState[key] = hasKey(product, key)
  }
  baseline.costPrice = state.decimals.cost_price
  const rawType = readString(product, 'product_type')
  state.product_type = readToken(rawType, FABRIC_TYPE_VALUES)
  baseline.productType = rawType
  const rawGrade = readString(product, 'product_grade')
  state.product_grade = readToken(rawGrade, PRODUCT_GRADE_VALUES)
  baseline.productGrade = rawGrade
  const rawSafety = readString(product, 'safety_category')
  state.safety_category = readToken(rawSafety, SAFETY_CLASSES)
  baseline.safetyCategory = rawSafety
  baseline.presentSafetyCategory = hasKey(product, 'safety_category')
  state.status = product.status
  return baseline
}

function triString(value: string): string | null {
  const v = trimmed(value)
  return v === '' ? null : v
}

function triNumber(value: string): number | null {
  const v = trimmed(value)
  return v === '' ? null : Number(v)
}

/**
 * 纯文本键（不含 name/code 两个特判键）：创建侧空值发 null 落 NULL，更新侧只在变更时发值。
 * 单列成表以便索引赋值在类型上只覆盖 string 形态的键。
 */
const PLAIN_TEXT_KEYS = [
  'barcode',
  'specification',
  'unit',
  'description',
  'fabric_composition',
  'yarn_count',
  'density',
  'structure',
  'finish',
  'usage',
  'execution_standard',
  'factory_name',
  'factory_address',
] as const satisfies readonly TextFieldKey[]

/**
 * 创建载荷：所有键按 CreateProductRequest 的 Option 形态构造。
 * 文本与 DECIMAL 的空输入发 null（创建侧 null 与缺席同义，落 NULL 或走服务端默认）；
 * code 空输入直接缺席，由服务端自动生成流水号；unit 缺席落默认「个」的语义交给服务端。
 */
export function buildProductCreatePayload(state: ProductFormState): ProductCreateInput {
  const payload: ProductCreateInput = {}
  const name = trimmed(state.text.name)
  if (name) payload.name = name
  const code = trimmed(state.text.code)
  if (code) payload.code = code
  for (const key of PLAIN_TEXT_KEYS) {
    const value = trimmed(state.text[key])
    payload[key] = value === '' ? null : value
  }
  for (const field of PRODUCT_DECIMAL_FIELDS) {
    payload[field.key] = triString(state.decimals[field.key])
  }
  payload.lead_time = triNumber(state.numbers.lead_time)
  payload.status = normalizeProductStatus(state.status)
  const productType = asToken(state.product_type, FABRIC_TYPE_VALUES)
  if (productType) payload.product_type = productType
  const productGrade = asToken(state.product_grade, PRODUCT_GRADE_VALUES)
  if (productGrade) payload.product_grade = productGrade
  const safety = asToken<SafetyClass>(state.safety_category, SAFETY_CLASSES)
  if (safety) payload.safety_category = safety
  return payload
}

/**
 * 单层 Option 文本键的变更判定：与快照一致不发；有差异显式发送，清空发空串——
 * UpdateProductRequest 的文本键只有 length(max) 无 min_length，服务端把 Some(空串) 原样
 * Set 落库（product_ops/crud.rs apply_product_basic_fields / apply_product_fabric_fields），
 * 回显再读为空串，清空通道真实可用。
 */
function changedText(value: string, baseline: string): string | undefined {
  const v = trimmed(value)
  return v === baseline ? undefined : v
}

function changedToken(value: string, baseline: string): string | undefined {
  return value !== '' && value !== baseline ? value : undefined
}

/**
 * 更新载荷（UpdateProductRequest 形状，绝不含 code / category_id）：
 * - 可见三态键空输入显式 null 清空；字段级权限剔掉的键必须缺席，避免清空用户不可见的列；
 * - cost_price 另受非 admin 写侧门约束，只在用户改动过（与快照不同）时发送；
 * - 单层 Option 文本键只在变更时发送，清空发送空串。
 */
export function buildProductUpdatePayload(
  state: ProductFormState,
  baseline: ProductFormBaseline,
): ProductUpdateInput {
  const payload: ProductUpdateInput = {
    name: trimmed(state.text.name),
    status: normalizeProductStatus(state.status),
  }
  for (const key of PRODUCT_TRISTATE_KEYS) {
    if (!baseline.presentTriState[key]) continue
    if (key === 'lead_time') {
      payload.lead_time = triNumber(state.numbers.lead_time)
    } else {
      payload[key] = triString(state.decimals[key])
    }
  }
  if (trimmed(state.decimals.cost_price) !== baseline.costPrice) {
    payload.cost_price = triString(state.decimals.cost_price)
  }
  for (const key of PLAIN_TEXT_KEYS) {
    const changed = changedText(state.text[key], baseline.text[key])
    if (changed !== undefined) payload[key] = changed
  }
  const productType = changedToken(state.product_type, baseline.productType)
  if (productType !== undefined) {
    const token = asToken<FabricTypeToken>(productType, FABRIC_TYPE_VALUES)
    if (token) payload.product_type = token
  }
  if (state.product_grade !== baseline.productGrade) {
    if (state.product_grade === '') {
      payload.product_grade = ''
    } else {
      const token = asToken<ProductGradeToken>(state.product_grade, PRODUCT_GRADE_VALUES)
      if (token) payload.product_grade = token
    }
  }
  if (baseline.presentSafetyCategory && state.safety_category !== baseline.safetyCategory) {
    if (state.safety_category === '') {
      payload.safety_category = null
    } else {
      const token = asToken<SafetyClass>(state.safety_category, SAFETY_CLASSES)
      if (!token) throw new Error('INVALID_SAFETY_CATEGORY')
      payload.safety_category = token
    }
  }
  return payload
}

/** 按 PostgreSQL DECIMAL(precision, scale) 校验整数位与小数位，不使用 f64 往返。 */
function decimalPattern(precision: number, scale: number): RegExp {
  const intDigits = precision - scale
  return scale === 0
    ? new RegExp(`^-?\\d{1,${intDigits}}$`)
    : new RegExp(`^-?\\d{1,${intDigits}}(?:\\.\\d{1,${scale}})?$`)
}

/**
 * 提交前的本地校验：必填 name；创建必填 product_type；面料必填门只用于创建；
 * DECIMAL 位数与 domain 对齐后端/DB CHECK，lead_time 为非负 i32。
 */
export function validateProductForm(
  state: ProductFormState,
  mode: 'create' | 'update',
): MessageKey | null {
  if (!trimmed(state.text.name)) return 'catalog.nameRequired'
  if (mode === 'create' && !state.product_type) return 'catalog.typeRequired'

  for (const field of PRODUCT_TEXT_FIELDS) {
    if (trimmed(state.text[field.key]).length > field.max) return 'catalog.fieldTooLong'
  }
  for (const field of PRODUCT_DECIMAL_FIELDS) {
    const value = trimmed(state.decimals[field.key])
    if (value === '') continue
    if (!decimalPattern(field.precision, field.scale).test(value)) return 'catalog.decimalInvalid'
    const numeric = Number(value)
    if (field.domain === 'positive' && numeric <= 0) return 'catalog.valueMustBePositive'
    if (field.domain === 'nonNegative' && numeric < 0) return 'catalog.valueNotPositive'
    if (field.domain === 'percent' && (numeric < 0 || numeric > 100)) {
      return 'catalog.valueOutOfRange'
    }
  }
  const leadTime = trimmed(state.numbers.lead_time)
  if (leadTime !== '') {
    if (!/^\d+$/.test(leadTime) || !Number.isSafeInteger(Number(leadTime))) {
      return 'catalog.integerInvalid'
    }
    if (Number(leadTime) > I32_MAX) return 'catalog.integerInvalid'
  }

  if (
    mode === 'create' &&
    (state.product_type === FABRIC_TYPE_TOKENS.greige ||
      state.product_type === FABRIC_TYPE_TOKENS.finished) &&
    (!trimmed(state.decimals.width) ||
      !trimmed(state.decimals.gram_weight) ||
      !trimmed(state.text.fabric_composition))
  ) {
    return 'catalog.fabricFieldsRequired'
  }
  return null
}

export function productTypeOptions(): WSelectOption[] {
  return [
    { value: FABRIC_TYPE_TOKENS.greige, label: t('catalog.typeGreigeLabel') },
    { value: FABRIC_TYPE_TOKENS.finished, label: t('catalog.typeFinishedLabel') },
    { value: FABRIC_TYPE_TOKENS.accessory, label: t('catalog.typeAccessoryLabel') },
  ]
}

export function productGradeOptions(): WSelectOption[] {
  return [
    { value: PRODUCT_GRADE_TOKENS.top, label: t('catalog.gradeTopLabel') },
    { value: PRODUCT_GRADE_TOKENS.first, label: t('catalog.gradeFirstLabel') },
    { value: PRODUCT_GRADE_TOKENS.qualified, label: t('catalog.gradeQualifiedLabel') },
  ]
}

export function safetyClassOptions(): WSelectOption[] {
  return [
    { value: SAFETY_CLASSES[0], label: t('catalog.safetyClassA') },
    { value: SAFETY_CLASSES[1], label: t('catalog.safetyClassB') },
    { value: SAFETY_CLASSES[2], label: t('catalog.safetyClassC') },
  ]
}

export function productStatusOptions(): WSelectOption[] {
  return [
    { value: 'active', label: t('statusTag.productActive') },
    { value: 'inactive', label: t('statusTag.productInactive') },
  ]
}
