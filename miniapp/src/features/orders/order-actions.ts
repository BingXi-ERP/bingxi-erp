import { compareDecimals, sumDecimals } from '../../shared/trade'
import type { ShipOrderPayload } from './types'

export interface ShipmentDraftItem {
  product_id: number
  ordered_quantity: string
  shipped_quantity: string
  quantity: string
  batch_no: string
  color_no: string
  dye_lot_no: string
  piece_no: string
}

export function remainingOrderQuantity(item: { quantity: string; shipped_quantity: string }) {
  const total = sumDecimals([item.quantity, `-${item.shipped_quantity}`])
  return compareDecimals(total, '0') > 0 ? total : '0'
}

export function buildShipmentItems(items: readonly ShipmentDraftItem[]): ShipOrderPayload['items'] {
  const payload: ShipOrderPayload['items'] = []
  for (const item of items) {
    const quantity = item.quantity.trim()
    if (!quantity || compareDecimals(quantity, '0') === 0) continue
    if (
      compareDecimals(quantity, '0') <= 0 ||
      compareDecimals(sumDecimals([item.shipped_quantity, quantity]), item.ordered_quantity) > 0
    ) {
      throw new Error('SHIP_QUANTITY_EXCEEDED')
    }
    const payloadItem: ShipOrderPayload['items'][number] = {
      product_id: item.product_id,
      quantity,
    }
    const batch = item.batch_no.trim()
    const color = item.color_no.trim()
    const dyeLot = item.dye_lot_no.trim()
    const piece = item.piece_no.trim()
    if (batch) payloadItem.batch_no = batch
    if (color) payloadItem.color_no = color
    if (dyeLot) payloadItem.dye_lot_no = dyeLot
    if (piece) payloadItem.piece_no = piece
    payload.push(payloadItem)
  }
  if (payload.length === 0) throw new Error('SHIP_QUANTITY_REQUIRED')
  return payload
}
