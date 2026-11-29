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

/** DECIMAL 入参的合法线格式（rust_decimal 接受十进制字符串，与实体出参同口径）。 */
const DECIMAL_REGEX = /^-?\d+(?:\.\d+)?$/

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

/** DECIMAL 列：max 取数据库精度上限（validator 的 max_length 同源）。 */
export const PRODUCT_DECIMAL_FIELDS = [
  { key: 'standard_price', max: 10 },
  { key: 'cost_price', max: 10 },
  { key: 'width', max: 10 },
  { key: 'gram_weight', max: 10 },
  { key: 'width_needle_included_cm', max: 8 },
  { key: 'weight_tolerance', max: 8 },
  { key: 'spandex_percent', max: 5 },
  { key: 'min_order_quantity', max: 10 },
] as const satisfies readonly { key: string; max: number }[]

export type DecimalFieldKey = (typeof PRODUCT_DECIMAL_FIELDS)[number]['key']

/** lead_time 两侧都是整数列，输入框按字符串收集、出站转数字。 */
export const PRODUCT_NUMBER_FIELDS = [{ key: 'lead_time' }] as const
export type NumberFieldKey = (typeof PRODUCT_NUMBER_FIELDS)[number]['key']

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
 * cost_price 还叠加后端权限门（非 admin 提交该键即被业务错误拒绝），未改动时必须整键缺席。
 */
export interface ProductFormBaseline {
  text: Record<TextFieldKey, string>
  costPrice: string
  productType: string
  productGrade: string
  safetyCategory: string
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

/** 把已加载的商品灌进表单状态，并返回构造更新载荷所需的基线快照。 */
export function applyProductToForm(state: ProductFormState, product: Product): ProductFormBaseline {
  const baseline: ProductFormBaseline = {
    text: {} as Record<TextFieldKey, string>,
    costPrice: '',
    productType: '',
    productGrade: '',
    safetyCategory: '',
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
 * 单层 Option 文本键的变更判定：与快照一致不发；有新值才发；
 * 清空诉求（空值且基线非空）无法表达——该键的入参校验 min_length=1 会拒绝空串，
 * 发 null 会被 DTO 形状校验拒绝，强行发送只会把本可成功保存的其余字段一起打挂，
 * 因此按未变更缺席处理。清空能力缺失属服务端契约限制，已在交付报告申报。
 */
function changedText(value: string, baseline: string): string | undefined {
  const v = trimmed(value)
  if (v === baseline || v === '') return undefined
  return v
}

function changedToken(value: string, baseline: string): string | undefined {
  return value !== '' && value !== baseline ? value : undefined
}

/**
 * 更新载荷（UpdateProductRequest 形状，绝不含 code / category_id）：
 * - 三态键（standard_price、width、gram_weight、width_needle_included_cm、weight_tolerance、
 *   spandex_percent、min_order_quantity、lead_time）恒发且全量：空输入必须显式 null 清空，
 *   缺席会被服务端静默保持原值，违背「清空即清空」的口径；
 * - cost_price 是 DECIMAL 三态键且受非 admin 权限门约束，只在用户改动过（与快照不同）时发送，
 *   改动后清空发显式 null；
 * - 其余单层 Option 键只在值变更且非空时发送。
 */
export function buildProductUpdatePayload(
  state: ProductFormState,
  baseline: ProductFormBaseline,
): ProductUpdateInput {
  const payload: ProductUpdateInput = {
    name: trimmed(state.text.name),
    status: normalizeProductStatus(state.status),
    standard_price: triString(state.decimals.standard_price),
    width: triString(state.decimals.width),
    gram_weight: triString(state.decimals.gram_weight),
    width_needle_included_cm: triString(state.decimals.width_needle_included_cm),
    weight_tolerance: triString(state.decimals.weight_tolerance),
    spandex_percent: triString(state.decimals.spandex_percent),
    min_order_quantity: triString(state.decimals.min_order_quantity),
    lead_time: triNumber(state.numbers.lead_time),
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
  const productGrade = changedToken(state.product_grade, baseline.productGrade)
  if (productGrade !== undefined) {
    const token = asToken<ProductGradeToken>(productGrade, PRODUCT_GRADE_VALUES)
    if (token) payload.product_grade = token
  }
  const safetyCategory = changedToken(state.safety_category, baseline.safetyCategory)
  if (safetyCategory !== undefined) {
    const token = asToken<SafetyClass>(safetyCategory, SAFETY_CLASSES)
    if (token) payload.safety_category = token
  }
  return payload
}

/**
 * 提交前的本地校验，规则与服务端对齐：必填 name；创建必填 product_type；
 * 坯布/成品布必须有门幅、克重与布种成分（validate_product_create_fields 同规则）；
 * 长度不超 validator max；DECIMAL 形态与非负（允差列可负）；lead_time 非负整数。
 * 返回 i18n 键由调用方渲染，不在此拼接文案。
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
    if (!DECIMAL_REGEX.test(value)) return 'catalog.decimalInvalid'
    if (field.key !== 'weight_tolerance' && Number(value) < 0) return 'catalog.valueNotPositive'
  }
  const leadTime = trimmed(state.numbers.lead_time)
  if (leadTime !== '') {
    if (!/^\d+$/.test(leadTime) || !Number.isSafeInteger(Number(leadTime))) {
      return 'catalog.integerInvalid'
    }
  }

  if (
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
