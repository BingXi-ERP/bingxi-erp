export interface InboxNotification {
  id: number;
  title: string;
  business_type?: string | null;
  business_id?: number | null;
}

export function countInventoryAlertsForProduct(
  rows: readonly InboxNotification[],
  productId: number
): number {
  return rows.filter(
    row =>
      row.title === '库存预警' && row.business_type === 'INVENTORY' && row.business_id === productId
  ).length;
}
