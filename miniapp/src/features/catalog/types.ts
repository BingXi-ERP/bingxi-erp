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
 *   DECIMAL_REGEX 即它的合法线格式。长度上限取 validator 的 max_length（数据库精度）。
 * - 更新侧没有 code / category_id 键，任何更新请求都不得发送它们。
 * - 更新侧三态键（standard_price、cost_price、width、gram_weight、width_needle_included_cm、
 *   weight_tolerance、spandex_percent、min_order_quantity、lead_time）：键缺席保持原值、
 *   显式 null 清空为 NULL、有值覆盖，因此 schema 里必须是不带 optional 的可空形态。
 * - min_order_quantity 在创建与更新两侧都是 DECIMAL 字符串；lead_time 两侧都是整数。
 * 本 schema 只把守出站载荷的序列化错误（字段名漂移、形态错误、漏掉三态键），
 * 用户输入的自由文本校验在表单侧按 validator 等长的规则先行拦截。
 */
const DECIMAL_REGEX = /^-?\d+(?:\.\d+)?$/

/** DECIMAL 列的入参形态：十进制字符串（服务端同时接受 JSON 数字，出参恒为字符串）。 */
function decimalIn(maxLength: number) {
  return z.string().regex(DECIMAL_REGEX).max(maxLength)
}

export const createProductInputSchema = z.strictObject({
  name: z.string().min(1).max(200).optional(),
  code: z.string().min(1).max(50).optional(),
  barcode: z.string().min(1).max(100).nullable().optional(),
  specification: z.string().min(1).max(500).nullable().optional(),
  unit: z.string().min(1).max(20).nullable().optional(),
  standard_price: decimalIn(10).nullable().optional(),
  cost_price: decimalIn(10).nullable().optional(),
  description: z.string().min(1).max(1000).nullable().optional(),
  status: productStatusSchema.optional(),
  product_type: fabricTypeTokenSchema.nullable().optional(),
  fabric_composition: z.string().min(1).max(200).nullable().optional(),
  yarn_count: z.string().min(1).max(50).nullable().optional(),
  density: z.string().min(1).max(50).nullable().optional(),
  width: decimalIn(10).nullable().optional(),
  gram_weight: decimalIn(10).nullable().optional(),
  structure: z.string().min(1).max(50).nullable().optional(),
  finish: z.string().min(1).max(100).nullable().optional(),
  width_needle_included_cm: decimalIn(8).nullable().optional(),
  weight_tolerance: decimalIn(8).nullable().optional(),
  spandex_percent: decimalIn(5).nullable().optional(),
  usage: z.string().min(1).max(200).nullable().optional(),
  safety_category: productSafetyClassSchema.nullable().optional(),
  min_order_quantity: decimalIn(10).nullable().optional(),
  lead_time: z.number().int().nullable().optional(),
  execution_standard: z.string().min(1).max(50).nullable().optional(),
  factory_name: z.string().min(1).max(200).nullable().optional(),
  factory_address: z.string().min(1).max(500).nullable().optional(),
  product_grade: productGradeTokenSchema.nullable().optional(),
})

export const updateProductInputSchema = z.strictObject({
  name: z.string().min(1).max(200),
  barcode: z.string().min(1).max(100).optional(),
  specification: z.string().min(1).max(500).optional(),
  unit: z.string().min(1).max(20).optional(),
  standard_price: decimalIn(10).nullable(),
  cost_price: decimalIn(10).nullable().optional(),
  description: z.string().min(1).max(1000).optional(),
  status: productStatusSchema.optional(),
  product_type: fabricTypeTokenSchema.optional(),
  fabric_composition: z.string().min(1).max(200).optional(),
  yarn_count: z.string().min(1).max(50).optional(),
  density: z.string().min(1).max(50).optional(),
  width: decimalIn(10).nullable(),
  gram_weight: decimalIn(10).nullable(),
  structure: z.string().min(1).max(50).optional(),
  finish: z.string().min(1).max(100).optional(),
  width_needle_included_cm: decimalIn(8).nullable(),
  weight_tolerance: decimalIn(8).nullable(),
  spandex_percent: decimalIn(5).nullable(),
  usage: z.string().min(1).max(200).optional(),
  safety_category: productSafetyClassSchema.optional(),
  min_order_quantity: decimalIn(10).nullable(),
  lead_time: z.number().int().nullable(),
  execution_standard: z.string().min(1).max(50).optional(),
  factory_name: z.string().min(1).max(200).optional(),
  factory_address: z.string().min(1).max(500).optional(),
  product_grade: productGradeTokenSchema.optional(),
})

export type ProductCreateInput = z.infer<typeof createProductInputSchema>
export type ProductUpdateInput = z.infer<typeof updateProductInputSchema>
export type FabricTypeToken = z.infer<typeof fabricTypeTokenSchema>
export type ProductGradeToken = z.infer<typeof productGradeTokenSchema>
export type ProductSafetyClass = z.infer<typeof productSafetyClassSchema>

export const productSchema = z.strictObject({
  id: z.number().int(),
  name: z.string(),
  code: z.string(),
  barcode: z.string().nullable().optional(),
  category_id: z.number().int().nullable().optional(),
  specification: z.string().nullable().optional(),
  unit: z.string().optional(),
  standard_price: z.string().nullable().optional(),
  cost_price: z.string().nullable().optional(),
  description: z.string().nullable().optional(),
  status: productStatusSchema,
  is_deleted: z.boolean().optional(),
  created_at: z.string().optional(),
  updated_at: z.string().optional(),
  product_type: z.string().optional(),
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
  created_at: z.string().optional(),
  updated_at: z.string().optional(),
})

export type ProductColor = z.infer<typeof productColorSchema>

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
