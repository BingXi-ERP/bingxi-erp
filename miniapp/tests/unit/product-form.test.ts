import { describe, expect, it } from 'vitest'
import {
  FABRIC_TYPE_TOKENS,
  PRODUCT_GRADE_TOKENS,
  SAFETY_CLASSES,
} from '../../src/features/catalog/constants'
import {
  applyProductToForm,
  buildProductCreatePayload,
  buildProductUpdatePayload,
  emptyProductFormState,
  productStatusOptions,
  productTypeOptions,
  validateProductForm,
} from '../../src/features/catalog/product-form'
import {
  createProductInputSchema,
  updateProductInputSchema,
  type Product,
} from '../../src/features/catalog/types'

/**
 * 商品表单纯逻辑：出站载荷形状、编辑基线与三态清空、本地校验。
 * 断言里的中文是后端写入方词表的 token 值本身（落库比较用的字面量），测试目录不受源码扫描门禁约束。
 */

type ProductFormStateLike = ReturnType<typeof emptyProductFormState>

function state(): ProductFormStateLike {
  return emptyProductFormState()
}

const loadedProduct = {
  id: 3,
  name: '全棉坯布',
  code: 'P-0003',
  barcode: 'B1',
  category_id: 1,
  specification: '40S',
  unit: '米',
  standard_price: '25.50',
  cost_price: '18.00',
  description: null,
  status: 'active',
  product_type: '坯布',
  fabric_composition: '100%棉',
  yarn_count: '40S',
  density: '133x72',
  width: '160.00',
  gram_weight: '180.00',
  structure: '平纹',
  finish: null,
  width_needle_included_cm: null,
  weight_tolerance: null,
  spandex_percent: null,
  usage: '服装面料',
  min_order_quantity: '100.00',
  lead_time: 7,
  execution_standard: null,
  factory_name: null,
  factory_address: null,
  product_grade: '一等品',
  safety_category: 'A',
} as unknown as Product

describe('buildProductCreatePayload', () => {
  it('maps empty inputs to explicit nulls and omits empty code for auto-generation', () => {
    const form = state()
    form.text.name = '测试布'
    const payload = buildProductCreatePayload(form)

    expect(payload.name).toBe('测试布')
    expect(payload).not.toHaveProperty('code')
    expect(payload.barcode).toBeNull()
    expect(payload.standard_price).toBeNull()
    expect(payload.width).toBeNull()
    expect(payload.lead_time).toBeNull()
    expect(payload.status).toBe('active')
    expect(payload).not.toHaveProperty('product_type')
    expect(createProductInputSchema.safeParse(payload).success).toBe(true)
  })

  it('sends business tokens verbatim and decimals as strings', () => {
    const form = state()
    form.text.name = '弹力布'
    form.product_type = FABRIC_TYPE_TOKENS.finished
    form.product_grade = PRODUCT_GRADE_TOKENS.first
    form.safety_category = SAFETY_CLASSES[0]
    form.decimals.standard_price = '25.50'
    form.decimals.min_order_quantity = '100.00'
    form.numbers.lead_time = '7'
    form.text.code = '  P-0001  '

    const payload = buildProductCreatePayload(form)
    expect(payload.product_type).toBe('成品布')
    expect(payload.product_grade).toBe('一等品')
    expect(payload.safety_category).toBe('A')
    expect(payload.standard_price).toBe('25.50')
    expect(payload.min_order_quantity).toBe('100.00')
    expect(payload.lead_time).toBe(7)
    expect(payload.code).toBe('P-0001')
    expect(createProductInputSchema.safeParse(payload).success).toBe(true)
  })
})

describe('buildProductUpdatePayload', () => {
  it('sends the full tri-state set, never code/category_id, and omits untouched cost_price', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)
    form.text.code = 'P-MUTATED'
    const payload = buildProductUpdatePayload(form, baseline)

    expect(payload).not.toHaveProperty('code')
    expect(payload).not.toHaveProperty('category_id')
    expect(payload).not.toHaveProperty('cost_price')
    expect(payload.standard_price).toBe('25.50')
    expect(payload.width).toBe('160.00')
    expect(payload.gram_weight).toBe('180.00')
    expect(payload.width_needle_included_cm).toBeNull()
    expect(payload.weight_tolerance).toBeNull()
    expect(payload.spandex_percent).toBeNull()
    expect(payload.min_order_quantity).toBe('100.00')
    expect(payload.lead_time).toBe(7)
    expect(updateProductInputSchema.safeParse(payload).success).toBe(true)
  })

  it('clears DECIMAL and lead_time to explicit null, never to absent', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)
    form.decimals.width = ''
    form.numbers.lead_time = '   '
    const payload = buildProductUpdatePayload(form, baseline)

    expect(payload.width).toBeNull()
    expect(payload.lead_time).toBeNull()
    expect('width' in payload).toBe(true)
    expect('lead_time' in payload).toBe(true)
  })

  it('sends cost_price only when the user changed it from the loaded snapshot', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)

    form.decimals.cost_price = '20.00'
    expect(buildProductUpdatePayload(form, baseline).cost_price).toBe('20.00')

    form.decimals.cost_price = ''
    const cleared = buildProductUpdatePayload(form, baseline)
    expect(cleared).toHaveProperty('cost_price', null)

    form.decimals.cost_price = '18.00'
    expect(buildProductUpdatePayload(form, baseline)).not.toHaveProperty('cost_price')
  })

  it('sends an empty string when an optional text value is cleared', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)

    expect(buildProductUpdatePayload(form, baseline)).not.toHaveProperty('yarn_count')

    form.text.yarn_count = '32S'
    expect(buildProductUpdatePayload(form, baseline).yarn_count).toBe('32S')

    form.text.yarn_count = '   '
    const cleared = buildProductUpdatePayload(form, baseline)
    expect(cleared).toHaveProperty('yarn_count', '')
    expect(updateProductInputSchema.safeParse(cleared).success).toBe(true)
  })

  it('sends product_type only when it moved off the snapshot', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)

    expect(buildProductUpdatePayload(form, baseline)).not.toHaveProperty('product_type')

    form.product_type = FABRIC_TYPE_TOKENS.accessory
    expect(buildProductUpdatePayload(form, baseline).product_type).toBe('辅料')
  })

  it('clears product_grade with the empty-string channel supported by the backend', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)

    form.product_grade = ''
    const payload = buildProductUpdatePayload(form, baseline)

    expect(payload).toHaveProperty('product_grade', '')
    expect(updateProductInputSchema.safeParse(payload).success).toBe(true)
  })

  it('clears safety_category with an explicit null tri-state value', () => {
    const form = state()
    const baseline = applyProductToForm(form, loadedProduct)

    form.safety_category = ''
    const payload = buildProductUpdatePayload(form, baseline)

    expect(payload).toHaveProperty('safety_category', null)
    expect(updateProductInputSchema.safeParse(payload).success).toBe(true)
  })

  it('never clears tri-state columns hidden by field permissions', () => {
    const form = state()
    const masked = { ...loadedProduct } as Partial<Product>
    delete masked.width
    delete masked.lead_time
    delete masked.safety_category
    const baseline = applyProductToForm(form, masked as Product)

    form.decimals.width = '170'
    form.numbers.lead_time = '12'
    form.safety_category = SAFETY_CLASSES[0]
    const payload = buildProductUpdatePayload(form, baseline)

    expect(payload).not.toHaveProperty('width')
    expect(payload).not.toHaveProperty('lead_time')
    expect(payload).not.toHaveProperty('safety_category')
    expect(payload.standard_price).toBe('25.50')
    expect(updateProductInputSchema.safeParse(payload).success).toBe(true)
  })
})

describe('applyProductToForm', () => {
  it('loads the entity snake_case shape and leaves absent nullable keys empty', () => {
    // 出参形态与后端一致：实体 snake_case，无 camelCase DTO 腿；未录入列缺席或为 null。
    const sparseEntity = {
      id: 8,
      name: '涤纶成品布',
      code: 'P-0008',
      status: 'active',
      fabric_composition: null,
      standard_price: null,
      lead_time: null,
    } as unknown as Product
    const form = state()
    applyProductToForm(form, sparseEntity)

    expect(form.text.name).toBe('涤纶成品布')
    expect(form.text.fabric_composition).toBe('')
    expect(form.decimals.standard_price).toBe('')
    expect(form.numbers.lead_time).toBe('')

    const fullEntity = { ...loadedProduct } as unknown as Product
    applyProductToForm(form, fullEntity)
    expect(form.text.fabric_composition).toBe('100%棉')
    expect(form.decimals.standard_price).toBe('25.50')
    expect(form.numbers.lead_time).toBe('7')
  })

  it('refuses to echo tokens outside the authoritative vocabulary', () => {
    const form = state()
    applyProductToForm(form, { ...loadedProduct, product_type: '废布' } as unknown as Product)
    expect(form.product_type).toBe('')
  })
})

describe('validateProductForm', () => {
  it('requires name in both modes and product_type on create', () => {
    const form = state()
    expect(validateProductForm(form, 'create')).toBe('catalog.nameRequired')
    form.text.name = '布'
    expect(validateProductForm(form, 'create')).toBe('catalog.typeRequired')
    expect(validateProductForm(form, 'update')).toBeNull()
  })

  it('applies the server fabric required rule only when creating', () => {
    const form = state()
    form.text.name = '布'
    form.product_type = FABRIC_TYPE_TOKENS.greige
    expect(validateProductForm(form, 'create')).toBe('catalog.fabricFieldsRequired')
    form.decimals.width = '160'
    form.decimals.gram_weight = '180'
    expect(validateProductForm(form, 'create')).toBe('catalog.fabricFieldsRequired')
    form.text.fabric_composition = '棉'
    expect(validateProductForm(form, 'create')).toBeNull()

    form.decimals.width = ''
    form.decimals.gram_weight = ''
    form.text.fabric_composition = ''
    expect(validateProductForm(form, 'update')).toBeNull()
  })

  it('checks DECIMAL shape, sign rules and integer lead_time', () => {
    const form = state()
    form.text.name = '布'
    form.product_type = FABRIC_TYPE_TOKENS.accessory
    form.decimals.standard_price = '12,5'
    expect(validateProductForm(form, 'create')).toBe('catalog.decimalInvalid')

    form.decimals.standard_price = '12.50'
    form.decimals.gram_weight = '-1'
    expect(validateProductForm(form, 'create')).toBe('catalog.valueMustBePositive')

    form.decimals.gram_weight = '180'
    form.decimals.weight_tolerance = '2.5'
    expect(validateProductForm(form, 'create')).toBeNull()

    form.numbers.lead_time = '7.5'
    expect(validateProductForm(form, 'create')).toBe('catalog.integerInvalid')
  })

  it.each([
    ['width', '0', 'catalog.valueMustBePositive'],
    ['gram_weight', '0', 'catalog.valueMustBePositive'],
    ['width_needle_included_cm', '0', 'catalog.valueMustBePositive'],
    ['weight_tolerance', '-0.01', 'catalog.valueNotPositive'],
    ['spandex_percent', '-0.01', 'catalog.valueOutOfRange'],
    ['spandex_percent', '100.01', 'catalog.valueOutOfRange'],
  ] as const)('rejects %s=%s according to the database domain', (key, value, message) => {
    const form = state()
    form.text.name = '布'
    form.product_type = FABRIC_TYPE_TOKENS.accessory
    form.decimals[key] = value

    expect(validateProductForm(form, 'create')).toBe(message)
  })

  it('accepts zero where the database allows it and the spandex upper bound', () => {
    const form = state()
    form.text.name = '布'
    form.product_type = FABRIC_TYPE_TOKENS.accessory
    form.decimals.standard_price = '0'
    form.decimals.cost_price = '0'
    form.decimals.weight_tolerance = '0'
    form.decimals.min_order_quantity = '0'
    form.decimals.spandex_percent = '100.00'
    form.numbers.lead_time = '0'

    expect(validateProductForm(form, 'create')).toBeNull()
  })

  it('accepts decimal strings at the database precision boundary', () => {
    const values = {
      standard_price: '99999999999999.9999',
      cost_price: '99999999999999.9999',
      width: '99999999.99',
      gram_weight: '99999999.99',
      width_needle_included_cm: '99999999.99',
      weight_tolerance: '99999999.99',
      spandex_percent: '100.00',
      min_order_quantity: '9999999999.99',
    } as const

    for (const [key, value] of Object.entries(values)) {
      expect(createProductInputSchema.safeParse({ [key]: value }).success, key).toBe(true)
    }
    expect(
      createProductInputSchema.safeParse({ standard_price: '999999999999999.9999' }).success,
    ).toBe(false)
  })

  it('enforces validator max lengths client-side', () => {
    const form = state()
    form.product_type = FABRIC_TYPE_TOKENS.accessory
    form.text.name = '名'.repeat(201)
    expect(validateProductForm(form, 'create')).toBe('catalog.fieldTooLong')
  })
})

describe('option builders', () => {
  it('expose exactly the authoritative token values and reuse shared status vocabulary', () => {
    expect(productTypeOptions().map((option) => option.value)).toEqual(['坯布', '成品布', '辅料'])
    expect(productStatusOptions().map((option) => option.value)).toEqual(['active', 'inactive'])
  })
})
