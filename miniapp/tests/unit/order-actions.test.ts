import { describe, expect, it } from 'vitest'
import {
  buildShipmentItems,
  remainingOrderQuantity,
  type ShipmentDraftItem,
} from '../../src/features/orders/order-actions'

function draft(overrides: Partial<ShipmentDraftItem> = {}): ShipmentDraftItem {
  return {
    product_id: 3,
    ordered_quantity: '10.00',
    shipped_quantity: '0.00',
    quantity: '10.00',
    batch_no: ' B-01 ',
    color_no: ' 黑色 ',
    dye_lot_no: '',
    piece_no: '',
    ...overrides,
  }
}

describe('order shipment actions', () => {
  it('calculates the exact remaining quantity for partial shipment', () => {
    expect(remainingOrderQuantity({ quantity: '10.00', shipped_quantity: '3.25' })).toBe('6.75')
    expect(remainingOrderQuantity({ quantity: '10.00', shipped_quantity: '10.00' })).toBe('0')
  })

  it('omits zero lines and normalizes optional outbound dimensions', () => {
    expect(
      buildShipmentItems([
        draft({ quantity: '0' }),
        draft({ product_id: 4, quantity: ' 2.50 ', dye_lot_no: ' D-01 ', piece_no: ' P-01 ' }),
      ]),
    ).toEqual([
      {
        product_id: 4,
        quantity: '2.50',
        batch_no: 'B-01',
        color_no: '黑色',
        dye_lot_no: 'D-01',
        piece_no: 'P-01',
      },
    ])
  })

  it('rejects negative, excessive and empty shipments', () => {
    expect(() => buildShipmentItems([draft({ quantity: '-1' })])).toThrow('SHIP_QUANTITY_EXCEEDED')
    expect(() =>
      buildShipmentItems([draft({ shipped_quantity: '3.00', quantity: '7.01' })]),
    ).toThrow('SHIP_QUANTITY_EXCEEDED')
    expect(() => buildShipmentItems([draft({ quantity: '' })])).toThrow('SHIP_QUANTITY_REQUIRED')
  })
})
