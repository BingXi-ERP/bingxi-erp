import { z } from 'zod'
import { FABRIC_TYPE_TOKENS, PRODUCT_GRADE_TOKENS, SAFETY_CLASSES } from './constants'

export const productStatusSchema = z.enum(['active', 'inactive'])

/**
 * 中文业务 token 的输入侧校验：值来自 backend/src/models/status/general.rs 写入方词表
 * （经 constants.ts 从 zh 字典取，禁止在业务代码里另抄一份）。
 */
export const fabricTypeTokenSchema = z.enum([
  FABRIC_TYPE_TOKENS.greige,
  FABRIC_TYPE_TOKENS.finished,
  FABRIC_TYPE_TOKENS.accessory,
])

export const productGradeTokenSchema = z.enum([
  PRODUCT_GRADE_TOKENS.top,
  PRODUCT_GRADE_TOKENS.first,
  PRODUCT_GRADE_TOKENS.qualified,
])

export const productSafetyClassSchema = z.enum(SAFETY_CLASSES)

/**
 * 商品录入契约的单一事实来源：backend/src/handlers/product_handler.rs 的
 * CreateProductRequest / UpdateProductRequest，字段、长度、DECIMAL 字符串形态逐字段对齐。
 * 要点：
 * - DECIMAL 列入参统一是 rust_decimal，十进制字符串形态与实体出参同口径，不走 f64 往返；
 *   decimalIn 按 products 表真实列精度（precision, scale）校验整数位与小数位：
 *   standard_price/cost_price DECIMAL(18,4)、width/gram_weight/width_needle_included_cm/
 *   weight_tolerance DECIMAL(10,2)、spandex_percent DECIMAL(5,2)、min_order_quantity DECIMAL(12,2)
 *   （backend/migration/src/domain/system/mod.rs 与 product_spec_extension_columns/m0106）。
 * - 更新侧没有 code / category_id 键，任何更新请求都不得发送它们。
 * - 更新侧三态键（standard_price、cost_price、width、gram_weight、width_needle_included_cm、
 *   weight_tolerance、spandex_percent、min_order_quantity、lead_time）：键缺席保持原值、
 *   显式 null 清空为 NULL、有值覆盖；字段级权限剔掉的键必须允许缺席。
 * - 更新侧单层 Option 文本键无 min_length（UpdateProductRequest 只有 length(max)），
 *   显式空串是合法的「清空该列」表达（product_ops/crud.rs apply_product_* 原样 Set），schema 放行 ''。
 * - min_order_quantity 在创建与更新两侧都是 DECIMAL 字符串；lead_time 两侧都是非负整数，
 *   上限是 i32（列 INTEGER，反序列化超界直接 400）。
 * 本 schema 只把守出站载荷的序列化错误（字段名漂移、形态错误、漏掉三态键），
 * 用户输入的自由文本校验在表单侧按 validator 等长的规则先行拦截。
 */

/**
 * DECIMAL 列的入参形态：十进制字符串 + 真实列精度位数（整数位 ≤ precision-scale、小数位 ≤ scale）。
 * 超 scale 会被 PostgreSQL 静默四舍五入、超 precision 会撞数值溢出，两者都在出站前按位数拒绝。
 */
function decimalIn(precision: number, scale: number) {
  const intDigits = precision - scale
  const pattern =
    scale === 0 ? `^-?\\d{1,${intDigits}}$` : `^-?\\d{1,${intDigits}}(?:\\.\\d{1,${scale}})?$`
  return z.string().regex(new RegExp(pattern))
}

/** lead_time 的整数线：非负（validate_product_numeric_domains）且不超 i32 列上界。 */
const i32LeadTime = z.number().int().min(0).max(2_147_483_647)

export const createProductInputSchema = z.strictObject({
  name: z.string().min(1).max(200).optional(),
  code: z.string().min(1).max(50).optional(),
  barcode: z.string().min(1).max(100).nullable().optional(),
  specification: z.string().min(1).max(500).nullable().optional(),
  unit: z.string().min(1).max(20).nullable().optional(),
  standard_price: decimalIn(18, 4).nullable().optional(),
  cost_price: decimalIn(18, 4).nullable().optional(),
  description: z.string().min(1).max(1000).nullable().optional(),
  status: productStatusSchema.optional(),
  product_type: fabricTypeTokenSchema.nullable().optional(),
  fabric_composition: z.string().min(1).max(200).nullable().optional(),
  yarn_count: z.string().min(1).max(50).nullable().optional(),
  density: z.string().min(1).max(50).nullable().optional(),
  width: decimalIn(10, 2).nullable().optional(),
  gram_weight: decimalIn(10, 2).nullable().optional(),
  structure: z.string().min(1).max(50).nullable().optional(),
  finish: z.string().min(1).max(100).nullable().optional(),
  width_needle_included_cm: decimalIn(10, 2).nullable().optional(),
  weight_tolerance: decimalIn(10, 2).nullable().optional(),
  spandex_percent: decimalIn(5, 2).nullable().optional(),
  usage: z.string().min(1).max(200).nullable().optional(),
  safety_category: productSafetyClassSchema.nullable().optional(),
  min_order_quantity: decimalIn(12, 2).nullable().optional(),
  lead_time: i32LeadTime.nullable().optional(),
  execution_standard: z.string().min(1).max(50).nullable().optional(),
  factory_name: z.string().min(1).max(200).nullable().optional(),
  factory_address: z.string().min(1).max(500).nullable().optional(),
  product_grade: productGradeTokenSchema.nullable().optional(),
})

export const updateProductInputSchema = z.strictObject({
  name: z.string().min(1).max(200),
  // 单层 Option 文本键无 min_length（UpdateProductRequest 仅 length(max)），显式空串是合法清空通道。
  barcode: z.string().max(100).optional(),
  specification: z.string().max(500).optional(),
  unit: z.string().max(20).optional(),
  standard_price: decimalIn(18, 4).nullable().optional(),
  cost_price: decimalIn(18, 4).nullable().optional(),
  description: z.string().max(1000).optional(),
  status: productStatusSchema.optional(),
  product_type: fabricTypeTokenSchema.optional(),
  fabric_composition: z.string().max(200).optional(),
  yarn_count: z.string().max(50).optional(),
  density: z.string().max(50).optional(),
  width: decimalIn(10, 2).nullable().optional(),
  gram_weight: decimalIn(10, 2).nullable().optional(),
  structure: z.string().max(50).optional(),
  finish: z.string().max(100).optional(),
  width_needle_included_cm: decimalIn(10, 2).nullable().optional(),
  weight_tolerance: decimalIn(10, 2).nullable().optional(),
  spandex_percent: decimalIn(5, 2).nullable().optional(),
  usage: z.string().max(200).optional(),
  safety_category: productSafetyClassSchema.nullable().optional(),
  min_order_quantity: decimalIn(12, 2).nullable().optional(),
  lead_time: i32LeadTime.nullable().optional(),
  execution_standard: z.string().max(50).optional(),
  factory_name: z.string().max(200).optional(),
  factory_address: z.string().max(500).optional(),
  // 等级清空走显式空串：服务端把去空白后的空值特判为落 NULL（product_ops/crud.rs 等级分支）。
  product_grade: z.union([productGradeTokenSchema, z.literal('')]).optional(),
})

export type ProductCreateInput = z.infer<typeof createProductInputSchema>
export type ProductUpdateInput = z.infer<typeof updateProductInputSchema>
export type FabricTypeToken = z.infer<typeof fabricTypeTokenSchema>
export type ProductGradeToken = z.infer<typeof productGradeTokenSchema>
export type ProductSafetyClass = z.infer<typeof productSafetyClassSchema>

/**
 * 响应解析契约：出参恒为实体 serde 序列化（snake_case）+ 别名/派生键补丁。
 * 必填面以 backend/src/models/product.rs 实体列为准：id/name/code/unit/status/is_deleted/
 * created_at/updated_at/product_type 是 NOT NULL 列，实体恒下发（serde 无 skip），必须必填；
 * 可选面只有两类：实体 Option 列（未录入下发 null，键在）与 cost_price
 * （skip_serializing_if，DB NULL 时整键缺席）；别名与 category_name 按装配条件缺席合法。
 * 字段级权限（hidden_fields）剔键的响应会在这里显式解析失败（INVALID_RESPONSE），
 * 属 fail-closed，不做第二套宽松 schema 掩盖缺键。
 */
export const productSchema = z.strictObject({
  id: z.number().int(),
  name: z.string(),
  code: z.string(),
  barcode: z.string().nullable().optional(),
  category_id: z.number().int().nullable().optional(),
  specification: z.string().nullable().optional(),
  unit: z.string(),
  standard_price: z.string().nullable().optional(),
  cost_price: z.string().nullable().optional(),
  description: z.string().nullable().optional(),
  status: productStatusSchema,
  is_deleted: z.boolean(),
  created_at: z.string(),
  updated_at: z.string(),
  product_type: z.string(),
  fabric_composition: z.string().nullable().optional(),
  yarn_count: z.string().nullable().optional(),
  density: z.string().nullable().optional(),
  width: z.string().nullable().optional(),
  gram_weight: z.string().nullable().optional(),
  structure: z.string().nullable().optional(),
  finish: z.string().nullable().optional(),
  width_needle_included_cm: z.string().nullable().optional(),
  weight_tolerance: z.string().nullable().optional(),
  spandex_percent: z.string().nullable().optional(),
  usage: z.string().nullable().optional(),
  min_order_quantity: z.string().nullable().optional(),
  lead_time: z.number().int().nullable().optional(),
  meters_per_piece: z.string().nullable().optional(),
  supplier_product_code: z.string().nullable().optional(),
  supplier_id: z.number().int().nullable().optional(),
  is_batch_managed: z.boolean().nullable().optional(),
  batch_level: z.string().nullable().optional(),
  execution_standard: z.string().nullable().optional(),
  factory_name: z.string().nullable().optional(),
  factory_address: z.string().nullable().optional(),
  product_grade: z.string().nullable().optional(),
  safety_category: z.string().nullable().optional(),
  product_name: z.string().optional(),
  product_code: z.string().optional(),
  price: z.string().nullable().optional(),
  is_active: z.boolean().optional(),
  meters_per_kg: z.string().nullable().optional(),
  category_name: z.string().nullable().optional(),
})

export type Product = z.infer<typeof productSchema>

export const productColorSchema = z.strictObject({
  id: z.number().int(),
  product_id: z.number().int(),
  color_no: z.string(),
  color_name: z.string(),
  pantone_code: z.string().nullable().optional(),
  color_type: z.string(),
  dye_formula: z.string().nullable().optional(),
  extra_cost: z.string(),
  color_fastness_grade: z.string().nullable().optional(),
  is_active: z.boolean(),
  created_at: z.string(),
  updated_at: z.string(),
})

export type ProductColor = z.infer<typeof productColorSchema>

export const productColorInputSchema = z.strictObject({
  color_no: z.string().min(1),
  color_name: z.string().min(1),
  pantone_code: z.string().optional(),
  color_type: z.string().min(1),
  dye_formula: z.string().optional(),
  extra_cost: z.string().regex(/^\d{1,8}(?:\.\d{1,2})?$/),
  color_fastness_grade: z.string().optional(),
})

export const updateProductColorInputSchema = productColorInputSchema.partial().extend({
  is_active: z.boolean().optional(),
})

export type ProductColorInput = z.infer<typeof productColorInputSchema>
export type UpdateProductColorInput = z.infer<typeof updateProductColorInputSchema>

export const colorCardStatusSchema = z.enum([
  'draft',
  'issued',
  'received',
  'used',
  'expired',
  'archived',
  'lost',
])

export const colorCardItemSchema = z.strictObject({
  id: z.number().int(),
  color_card_id: z.number().int(),
  color_code: z.string(),
  color_name: z.string(),
  rgb_r: z.number().int(),
  rgb_g: z.number().int(),
  rgb_b: z.number().int(),
  cmyk_c: z.string().nullable().optional(),
  cmyk_m: z.string().nullable().optional(),
  cmyk_y: z.string().nullable().optional(),
  cmyk_k: z.string().nullable().optional(),
  lab_l: z.string().nullable().optional(),
  lab_a: z.string().nullable().optional(),
  lab_b: z.string().nullable().optional(),
  pantone_code: z.string().nullable().optional(),
  cncs_code: z.string().nullable().optional(),
  custom_code: z.string().nullable().optional(),
  hex_value: z.string(),
  dye_recipe_id: z.number().int().nullable().optional(),
  product_color_price_id: z.number().int().nullable().optional(),
  swatch_image_url: z.string().nullable().optional(),
  sequence: z.number().int(),
  product_name: z.string().nullable().optional(),
  product_code: z.string().nullable().optional(),
})

export const colorCardItemEntitySchema = colorCardItemSchema.extend({
  created_at: z.string(),
  updated_at: z.string(),
})

export const colorCardSchema = z.strictObject({
  id: z.number().int(),
  card_no: z.string(),
  card_name: z.string(),
  card_type: z.string(),
  season: z.string().nullable().optional(),
  brand: z.string().nullable().optional(),
  total_colors: z.number().int(),
  status: colorCardStatusSchema,
  cover_image_url: z.string().nullable().optional(),
  stock_quantity: z.number().int(),
  issued_quantity: z.number().int(),
  created_at: z.string().optional(),
})

export const colorCardDetailSchema = colorCardSchema.extend({
  description: z.string().nullable().optional(),
  items: z.array(colorCardItemSchema),
  updated_at: z.string().optional(),
})

export type ColorCard = z.infer<typeof colorCardSchema>
export type ColorCardDetail = z.infer<typeof colorCardDetailSchema>
export type ColorCardItem = z.infer<typeof colorCardItemSchema>

const optionalText = z.string().nullable().optional()
const decimalString = z.string().regex(/^-?\d+(?:\.\d+)?$/)
const nonNegativeInteger = z.number().int().min(0)

export const createColorCardInputSchema = z.strictObject({
  card_no: z.string().min(1).max(50),
  card_name: z.string().min(1).max(200),
  card_type: z.string().min(1).max(50),
  season: optionalText,
  brand: optionalText,
  description: optionalText,
  cover_image_url: optionalText,
})

export const updateColorCardInputSchema = z.strictObject({
  card_name: z.string().min(1).max(200).optional(),
  card_type: z.string().min(1).max(50).optional(),
  season: optionalText,
  brand: optionalText,
  description: optionalText,
  cover_image_url: optionalText,
  stock_quantity: nonNegativeInteger.optional(),
})

export const colorItemInputSchema = z.strictObject({
  color_code: z.string().min(1).max(50),
  color_name: z.string().min(1).max(200),
  rgb_r: z.number().int().min(0).max(255),
  rgb_g: z.number().int().min(0).max(255),
  rgb_b: z.number().int().min(0).max(255),
  cmyk_c: decimalString.nullable().optional(),
  cmyk_m: decimalString.nullable().optional(),
  cmyk_y: decimalString.nullable().optional(),
  cmyk_k: decimalString.nullable().optional(),
  lab_l: decimalString.nullable().optional(),
  lab_a: decimalString.nullable().optional(),
  lab_b: decimalString.nullable().optional(),
  pantone_code: optionalText,
  cncs_code: optionalText,
  custom_code: optionalText,
  hex_value: z.string().regex(/^#[0-9A-Fa-f]{6}$/),
  dye_recipe_id: z.number().int().positive().nullable().optional(),
  product_color_price_id: z.number().int().positive().nullable().optional(),
  swatch_image_url: optionalText,
  sequence: nonNegativeInteger.optional(),
})

export type CreateColorCardInput = z.infer<typeof createColorCardInputSchema>
export type UpdateColorCardInput = z.infer<typeof updateColorCardInputSchema>
export type ColorItemInput = z.infer<typeof colorItemInputSchema>
