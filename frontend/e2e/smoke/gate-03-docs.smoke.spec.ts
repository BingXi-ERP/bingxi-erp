import { test, expect } from '../diagnose-fixture';
import { apiCallRaw, ensureTestEntities, getCtx, genCode, tryCleanup } from '../flow/helpers';

const TS = Date.now().toString().slice(-8);
const NOW = new Date().toISOString();
const TODAY = NOW.slice(0, 10);

test.describe('门禁冒烟 03：纺织核心单据主干', () => {
  test.beforeEach(async ({ page }) => {
    await ensureTestEntities(page);
  });

  test('坯布采购单保存，列表可检索到', async ({ page }) => {
    const ctx = getCtx();
    const notes = `GM-PO-${TS}`;
    const created = await apiCallRaw<{ id?: number; order_no?: string }>(
      page,
      'POST',
      '/purchase/orders',
      {
        supplier_id: ctx.supplierId,
        order_date: TODAY,
        expected_delivery_date: new Date(Date.now() + 14 * 86400000).toISOString().slice(0, 10),
        warehouse_id: ctx.warehouseIds[0],
        department_id: ctx.departmentIds[0],
        currency: 'USD',
        exchange_rate: '7.15',
        notes,
        items: [
          {
            line_no: 1,
            material_id: ctx.productIds[0],
            quantity_ordered: '10',
            quantity_alt_ordered: '0',
            unit_price: '10.00',
            tax_rate: '0',
            quantity_tolerance_pct: '0',
          },
        ],
      }
    );
    expect(created?.id, '采购单保存必须返回主键').toBeTruthy();
    const orderNo = String(created.order_no ?? '');
    expect(orderNo, '采购单保存必须返回单号').toBeTruthy();
    const list = await apiCallRaw<{ items?: Array<{ order_no?: string }> }>(
      page,
      'GET',
      `/purchase/orders?keyword=${encodeURIComponent(orderNo)}&page=1&page_size=20`
    );
    expect(
      list?.items?.some(r => r.order_no === orderNo),
      '采购单列表必须检索到新增单据'
    ).toBe(true);
    if (created.id)
      await tryCleanup(page, 'DELETE', `/purchase/orders/${created.id}`, '[gate-03 采购单]');
  });

  test('外发加工单（染整加工）保存，列表可检索到', async ({ page }) => {
    const ctx = getCtx();
    const orderNo = genCode(`GM-OS-${TS}`);
    const created = await apiCallRaw<{ id?: number }>(
      page,
      'POST',
      '/production/outsourcing-orders',
      {
        order_no: orderNo,
        order_type: 'dyeing',
        supplier_id: ctx.supplierId,
        issue_date: TODAY,
        issue_quantity: '10',
        issue_unit: '米',
        material_cost: '100',
      }
    );
    expect(created?.id, '外发加工单保存必须返回主键').toBeTruthy();
    const list = await apiCallRaw<{ items?: Array<{ order_no?: string }> }>(
      page,
      'GET',
      `/production/outsourcing-orders?keyword=${encodeURIComponent(orderNo)}&page=1&page_size=20`
    );
    expect(
      list?.items?.some(r => r.order_no === orderNo),
      '外发加工单列表必须检索到新增单据'
    ).toBe(true);
    const detail = await apiCallRaw<{ order_no?: string }>(
      page,
      'GET',
      `/production/outsourcing-orders/by-no/${encodeURIComponent(orderNo)}`
    );
    expect(detail?.order_no === orderNo, '外发加工单按单号必须回读到新增单据').toBe(true);
    if (created.id)
      await tryCleanup(
        page,
        'DELETE',
        `/production/outsourcing-orders/${created.id}`,
        '[gate-03 外发单]'
      );
  });

  test('销售发货单保存，列表可检索到', async ({ page }) => {
    const ctx = getCtx();
    const created = await apiCallRaw<{ id?: number; order_no?: string }>(
      page,
      'POST',
      '/sales/orders',
      {
        customer_id: ctx.customerId,
        order_date: NOW,
        items: [{ product_id: ctx.productIds[0], quantity: '2', unit_price: '25.00' }],
        notes: `GM-SO-${TS}`,
      }
    );
    expect(created?.id, '销售单保存必须返回主键').toBeTruthy();
    const orderNo = String(created.order_no ?? '');
    expect(orderNo, '销售单保存必须返回单号').toBeTruthy();
    const list = await apiCallRaw<{ items?: Array<{ order_no?: string }> }>(
      page,
      'GET',
      `/sales/orders?order_no=${encodeURIComponent(orderNo)}&page=1&page_size=20`
    );
    expect(
      list?.items?.some(r => r.order_no === orderNo),
      '销售单列表必须检索到新增单据'
    ).toBe(true);
    if (created.id)
      await tryCleanup(page, 'DELETE', `/sales/orders/${created.id}`, '[gate-03 销售单]');
  });

  test('坯布入库单保存，列表可检索到', async ({ page }) => {
    const ctx = getCtx();
    const batchNo = `GM-IN-${TS}`;
    const created = await apiCallRaw<{ id?: number }>(page, 'POST', '/inventory/stock', {
      warehouse_id: ctx.warehouseIds[0],
      product_id: ctx.productIds[0],
      batch_no: batchNo,
      color_no: '',
      dye_lot_no: '',
      grade: '一等品',
      quantity_meters: '10',
      quantity_kg: '5',
    });
    expect(created?.id, '坯布入库保存必须返回主键').toBeTruthy();
    const list = await apiCallRaw<Array<{ batch_no?: string }>>(
      page,
      'GET',
      `/inventory/stock/fabric?batch_no=${encodeURIComponent(batchNo)}&warehouse_id=${ctx.warehouseIds[0]}`
    );
    expect(
      Array.isArray(list) && list.some(r => r.batch_no === batchNo),
      '坯布入库列表必须检索到新增记录'
    ).toBe(true);
  });

  test('成品入库（染回入库）保存，列表可检索到', async ({ page }) => {
    const ctx = getCtx();
    const batchNo = `GM-FG-${TS}`;
    const colorNo = ctx.colorNos[0] || 'TEST-COLOR';
    const created = await apiCallRaw<{ id?: number }>(page, 'POST', '/inventory/stock/fabric', {
      warehouse_id: ctx.warehouseIds[0],
      product_id: ctx.productIds[0],
      batch_no: batchNo,
      color_no: colorNo,
      dye_lot_no: `GM-DYE-${TS}`,
      grade: '一等品',
      quantity_meters: '10',
      quantity_kg: '5',
    });
    expect(created?.id, '成品入库保存必须返回主键').toBeTruthy();
    const list = await apiCallRaw<Array<{ batch_no?: string }>>(
      page,
      'GET',
      `/inventory/stock/fabric?batch_no=${encodeURIComponent(batchNo)}&color_no=${encodeURIComponent(colorNo)}&warehouse_id=${ctx.warehouseIds[0]}`
    );
    expect(
      Array.isArray(list) && list.some(r => r.batch_no === batchNo),
      '成品入库列表必须检索到新增记录'
    ).toBe(true);
  });

  test('成品出库单保存，列表可检索到', async ({ page }) => {
    const ctx = getCtx();
    const notes = `GM-OUT-${TS}`;
    const batchNo = `GM-OUT-B-${TS}`;
    const fromWarehouse = ctx.warehouseIds[0];
    const toWarehouse = ctx.warehouseIds[1] ?? fromWarehouse;
    // 调拨出库要求调出仓存在同四维库存行，先建白坯库存（空色号+空缸号免匹号）
    const stock = await apiCallRaw<{ id?: number }>(page, 'POST', '/inventory/stock', {
      warehouse_id: fromWarehouse,
      product_id: ctx.productIds[0],
      batch_no: batchNo,
      color_no: '',
      dye_lot_no: '',
      grade: '一等品',
      quantity_meters: '10',
      quantity_kg: '5',
    });
    expect(stock?.id, '出库前置库存必须创建成功').toBeTruthy();
    const created = await apiCallRaw<{ id?: number; transfer_no?: string }>(
      page,
      'POST',
      '/inventory/transfers',
      {
        from_warehouse_id: fromWarehouse,
        to_warehouse_id: toWarehouse,
        transfer_date: NOW,
        notes,
        items: [
          {
            product_id: ctx.productIds[0],
            quantity: '1',
            color_no: '',
            dye_lot_no: '',
            batch_no: batchNo,
            piece_no: '',
          },
        ],
      }
    );
    expect(created?.id, '出库单保存必须返回主键').toBeTruthy();
    const list = await apiCallRaw<{ items?: Array<{ notes?: string }> }>(
      page,
      'GET',
      `/inventory/transfers?keyword=${encodeURIComponent(notes)}&page=1&page_size=20`
    );
    expect(
      list?.items?.some(r => r.notes === notes),
      '出库单列表必须检索到新增单据'
    ).toBe(true);
    if (created.id)
      await tryCleanup(page, 'DELETE', `/inventory/transfers/${created.id}`, '[gate-03 出库单]');
  });
});
