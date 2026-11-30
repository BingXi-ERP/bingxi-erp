import { describe, expect, it } from 'vitest';
import { countInventoryAlertsForProduct } from '../../e2e/flow/notification-count';

describe('countInventoryAlertsForProduct', () => {
  it('ignores inventory alerts for other products in the shared inbox', () => {
    const rows = [
      { id: 1, title: '库存预警', business_type: 'INVENTORY', business_id: 7 },
      { id: 2, title: '库存预警', business_type: 'INVENTORY', business_id: 8 },
      { id: 3, title: '库存预警', business_type: 'INVENTORY', business_id: 9 },
    ];

    expect(countInventoryAlertsForProduct(rows, 7)).toBe(1);
  });

  it('ignores other notification types and missing business ids', () => {
    const rows = [
      { id: 1, title: '库存预警', business_type: 'ORDER', business_id: 7 },
      { id: 2, title: '库存预警', business_type: 'INVENTORY', business_id: null },
      { id: 3, title: '库存预警', business_type: 'INVENTORY' },
    ];

    expect(countInventoryAlertsForProduct(rows, 7)).toBe(0);
  });

  it('counts every matching notification so duplicates still fail the invariant', () => {
    const rows = [
      { id: 1, title: '库存预警', business_type: 'INVENTORY', business_id: 7 },
      { id: 2, title: '库存预警', business_type: 'INVENTORY', business_id: 7 },
    ];

    expect(countInventoryAlertsForProduct(rows, 7)).toBe(2);
  });
});
