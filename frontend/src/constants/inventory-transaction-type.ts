import { logger } from '@/utils/logger';

/**
 * 库存流水交易类型（inventory_transactions.transaction_type）单一真相源。
 *
 * 取值来自后端各写入入口字面量（全大写稳定码）：
 * purchase_receipt_private.rs / purchase_return_service.rs / sales_return_service.rs /
 * so/delivery_ops/ship.rs / production_order_ops/completion.rs /
 * inventory_adjustment_service.rs / inventory_count_service.rs /
 * inventory_stock_service.rs / inv/batch.rs。
 * 界面此前直接渲染原值，出现 `SALES_DELIVERY` 这类未译枚举。
 *
 * 用 Record<…> 让「新增取值必须补全映射」由编译器保证；库内若出现表外取值，
 * 记录日志并原样显示，不猜含义。
 */
export const INVENTORY_TRANSACTION_TYPE = {
  purchaseReceipt: 'PURCHASE_RECEIPT',
  purchaseReturn: 'PURCHASE_RETURN',
  salesDelivery: 'SALES_DELIVERY',
  salesReturn: 'SALES_RETURN',
  productionOutput: 'PRODUCTION_OUTPUT',
  productionConsumption: 'PRODUCTION_CONSUMPTION',
  inventoryAdjustment: 'INVENTORY_ADJUSTMENT',
  inventoryCount: 'INVENTORY_COUNT',
  manualStockIn: 'MANUAL_STOCK_IN',
  transferIn: 'TRANSFER_IN',
  transferOut: 'TRANSFER_OUT',
} as const;

export type InventoryTransactionTypeValue =
  (typeof INVENTORY_TRANSACTION_TYPE)[keyof typeof INVENTORY_TRANSACTION_TYPE];

export const INVENTORY_TRANSACTION_TYPE_VALUES: InventoryTransactionTypeValue[] = [
  INVENTORY_TRANSACTION_TYPE.purchaseReceipt,
  INVENTORY_TRANSACTION_TYPE.purchaseReturn,
  INVENTORY_TRANSACTION_TYPE.salesDelivery,
  INVENTORY_TRANSACTION_TYPE.salesReturn,
  INVENTORY_TRANSACTION_TYPE.productionOutput,
  INVENTORY_TRANSACTION_TYPE.productionConsumption,
  INVENTORY_TRANSACTION_TYPE.inventoryAdjustment,
  INVENTORY_TRANSACTION_TYPE.inventoryCount,
  INVENTORY_TRANSACTION_TYPE.manualStockIn,
  INVENTORY_TRANSACTION_TYPE.transferIn,
  INVENTORY_TRANSACTION_TYPE.transferOut,
];

/** 交易类型 → i18n 文案键（locales 的 inventory.transaction.type*） */
export const INVENTORY_TRANSACTION_TYPE_LABEL_KEY: Record<InventoryTransactionTypeValue, string> = {
  [INVENTORY_TRANSACTION_TYPE.purchaseReceipt]: 'inventory.transaction.typePurchaseReceipt',
  [INVENTORY_TRANSACTION_TYPE.purchaseReturn]: 'inventory.transaction.typePurchaseReturn',
  [INVENTORY_TRANSACTION_TYPE.salesDelivery]: 'inventory.transaction.typeSalesDelivery',
  [INVENTORY_TRANSACTION_TYPE.salesReturn]: 'inventory.transaction.typeSalesReturn',
  [INVENTORY_TRANSACTION_TYPE.productionOutput]: 'inventory.transaction.typeProductionOutput',
  [INVENTORY_TRANSACTION_TYPE.productionConsumption]:
    'inventory.transaction.typeProductionConsumption',
  [INVENTORY_TRANSACTION_TYPE.inventoryAdjustment]: 'inventory.transaction.typeInventoryAdjustment',
  [INVENTORY_TRANSACTION_TYPE.inventoryCount]: 'inventory.transaction.typeInventoryCount',
  [INVENTORY_TRANSACTION_TYPE.manualStockIn]: 'inventory.transaction.typeManualStockIn',
  [INVENTORY_TRANSACTION_TYPE.transferIn]: 'inventory.transaction.typeTransferIn',
  [INVENTORY_TRANSACTION_TYPE.transferOut]: 'inventory.transaction.typeTransferOut',
};

export type InventoryTransactionTagType = 'success' | 'warning' | 'danger' | 'info';

/** 交易类型 → el-tag 配色：出库类按警告/危险，入库类按成功 */
export const INVENTORY_TRANSACTION_TYPE_TAG_TYPE: Record<
  InventoryTransactionTypeValue,
  InventoryTransactionTagType
> = {
  [INVENTORY_TRANSACTION_TYPE.purchaseReceipt]: 'success',
  [INVENTORY_TRANSACTION_TYPE.purchaseReturn]: 'warning',
  [INVENTORY_TRANSACTION_TYPE.salesDelivery]: 'warning',
  [INVENTORY_TRANSACTION_TYPE.salesReturn]: 'danger',
  [INVENTORY_TRANSACTION_TYPE.productionOutput]: 'success',
  [INVENTORY_TRANSACTION_TYPE.productionConsumption]: 'warning',
  [INVENTORY_TRANSACTION_TYPE.inventoryAdjustment]: 'info',
  [INVENTORY_TRANSACTION_TYPE.inventoryCount]: 'info',
  [INVENTORY_TRANSACTION_TYPE.manualStockIn]: 'success',
  [INVENTORY_TRANSACTION_TYPE.transferIn]: 'success',
  [INVENTORY_TRANSACTION_TYPE.transferOut]: 'warning',
};

/** 判断已存库的交易类型是否在本词表内（越界值界面按原样展示，不猜测含义） */
export const isInventoryTransactionType = (value: string): value is InventoryTransactionTypeValue =>
  (INVENTORY_TRANSACTION_TYPE_VALUES as readonly string[]).includes(value);

/** 取交易类型的文案键；表外取值记日志并返回 undefined 交由调用方原样展示 */
export function inventoryTransactionTypeLabelKey(value: string): string | undefined {
  if (isInventoryTransactionType(value)) {
    return INVENTORY_TRANSACTION_TYPE_LABEL_KEY[value];
  }
  logger.warn(`未知库存流水交易类型，需与后端写入方词表同步：${value}`);
  return undefined;
}

/** 取交易类型的 el-tag 配色；表外取值按中性处理 */
export function inventoryTransactionTypeTagType(value: string): InventoryTransactionTagType {
  if (isInventoryTransactionType(value)) {
    return INVENTORY_TRANSACTION_TYPE_TAG_TYPE[value];
  }
  return 'info';
}
