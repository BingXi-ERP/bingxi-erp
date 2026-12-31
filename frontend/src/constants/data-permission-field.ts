/**
 * 数据权限「允许字段 / 隐藏字段」候选清单（按业务模块给出中文字段名）。
 *
 * 用户口径（2026-12-31）：数据权限可看/隐藏字段按业务模块建立中文字段清单，下拉多选只能从
 * 清单选，不许自由手填。key 为资源 token（与 constants/data-permission-resource.ts 的
 * resource_type 逐字一致），value 为字段 token（与后端出参 snake_case 键名逐字一致，
 * 过滤时后端按这些键移除/保留），label 为该字段的中文展示名。
 */
export interface DataPermissionFieldOption {
  /** 字段 token：与后端出参键名（snake_case）逐字一致 */
  value: string;
  /** 中文字段名：下拉展示与已选标签文案 */
  label: string;
}

export const DATA_PERMISSION_FIELD_OPTIONS: Record<string, DataPermissionFieldOption[]> = {
  customer: [
    { value: 'customer_code', label: '客户编码' },
    { value: 'customer_name', label: '客户名称' },
    { value: 'contact_person', label: '联系人' },
    { value: 'contact_phone', label: '联系电话' },
    { value: 'contact_email', label: '联系邮箱' },
    { value: 'address', label: '地址' },
    { value: 'credit_limit', label: '信用额度' },
    { value: 'payment_terms', label: '付款条件' },
    { value: 'tax_id', label: '税号' },
    { value: 'bank_name', label: '开户行' },
    { value: 'bank_account', label: '银行账号' },
  ],
  supplier: [
    { value: 'supplier_code', label: '供应商编码' },
    { value: 'supplier_name', label: '供应商名称' },
    { value: 'supplier_type', label: '供应商类型' },
    { value: 'credit_code', label: '统一社会信用代码' },
    { value: 'registered_address', label: '注册地址' },
    { value: 'legal_representative', label: '法定代表人' },
    { value: 'registered_capital', label: '注册资本' },
    { value: 'bank_name', label: '开户行' },
    { value: 'bank_account', label: '银行账号' },
    { value: 'contact_person', label: '联系人' },
    { value: 'contact_phone', label: '联系电话' },
  ],
  sales_order: [
    { value: 'order_no', label: '订单号' },
    { value: 'order_date', label: '订单日期' },
    { value: 'status', label: '订单状态' },
    { value: 'subtotal', label: '不含税金额' },
    { value: 'tax_amount', label: '税额' },
    { value: 'discount_amount', label: '折扣金额' },
    { value: 'total_amount', label: '订单总额' },
    { value: 'currency', label: '币种' },
    { value: 'paid_amount', label: '已付金额' },
    { value: 'balance_amount', label: '未付余额' },
    { value: 'shipping_address', label: '收货地址' },
    { value: 'contact_person', label: '联系人' },
  ],
  purchase_order: [
    { value: 'order_no', label: '订单号' },
    { value: 'order_date', label: '订单日期' },
    { value: 'expected_delivery_date', label: '预计交货日期' },
    { value: 'total_amount', label: '订单总额' },
    { value: 'total_quantity', label: '总数量' },
    { value: 'currency', label: '币种' },
    { value: 'exchange_rate', label: '汇率' },
    { value: 'order_status', label: '订单状态' },
    { value: 'payment_terms', label: '付款条件' },
  ],
  purchase_receipt: [
    { value: 'receipt_no', label: '收货单号' },
    { value: 'receipt_date', label: '收货日期' },
    { value: 'total_amount', label: '收货总额' },
    { value: 'status', label: '状态' },
  ],
  purchase_receipt_item: [
    { value: 'quantity', label: '数量' },
    { value: 'unit_price', label: '单价' },
    { value: 'amount', label: '金额' },
    { value: 'batch_no', label: '批次号' },
    { value: 'color_no', label: '色号' },
  ],
  inventory_stock: [
    { value: 'quantity_on_hand', label: '在库数量' },
    { value: 'quantity_available', label: '可用数量' },
    { value: 'quantity_reserved', label: '预留数量' },
    { value: 'reorder_point', label: '补货点' },
    { value: 'reorder_quantity', label: '补货数量' },
    { value: 'bin_location', label: '库位' },
    { value: 'batch_no', label: '批次号' },
    { value: 'color_no', label: '色号' },
    { value: 'dye_lot_no', label: '缸号' },
    { value: 'grade', label: '等级' },
    { value: 'quantity_meters', label: '米数' },
    { value: 'quantity_kg', label: '公斤数' },
  ],
  product: [
    { value: 'name', label: '产品名称' },
    { value: 'code', label: '产品编码' },
    { value: 'barcode', label: '条码' },
    { value: 'specification', label: '规格' },
    { value: 'unit', label: '单位' },
    { value: 'standard_price', label: '指导价' },
    { value: 'cost_price', label: '成本价' },
    { value: 'product_type', label: '产品类型' },
    { value: 'fabric_composition', label: '成分' },
    { value: 'width', label: '幅宽' },
    { value: 'gram_weight', label: '克重' },
  ],
  ap_payment_request: [
    { value: 'request_no', label: '付款申请单号' },
    { value: 'request_date', label: '申请日期' },
    { value: 'request_amount', label: '申请金额' },
    { value: 'payment_type', label: '付款类型' },
    { value: 'status', label: '状态' },
    { value: 'supplier_id', label: '供应商' },
  ],
  crm_lead: [
    { value: 'lead_name', label: '线索名称' },
    { value: 'company_name', label: '公司名称' },
    { value: 'contact_person', label: '联系人' },
    { value: 'contact_phone', label: '联系电话' },
    { value: 'status', label: '状态' },
    { value: 'source', label: '来源' },
  ],
  crm_opportunity: [
    { value: 'opportunity_name', label: '商机名称' },
    { value: 'customer_name', label: '客户名称' },
    { value: 'amount', label: '预计金额' },
    { value: 'stage', label: '阶段' },
    { value: 'status', label: '状态' },
    { value: 'expected_close_date', label: '预计成交日期' },
  ],
  'bi-analysis': [
    { value: 'amount', label: '金额' },
    { value: 'quantity', label: '数量' },
    { value: 'order_count', label: '订单数' },
    { value: 'customer_name', label: '客户名称' },
    { value: 'product_name', label: '产品名称' },
  ],
};

/**
 * 取某资源类型的字段候选清单；未登记的资源类型返回空数组，
 * 由调用方禁用字段下拉并给出明确提示（不静默放开自由手填）。
 */
export function dataPermissionFieldOptions(resourceType: string): DataPermissionFieldOption[] {
  return DATA_PERMISSION_FIELD_OPTIONS[resourceType] ?? [];
}
