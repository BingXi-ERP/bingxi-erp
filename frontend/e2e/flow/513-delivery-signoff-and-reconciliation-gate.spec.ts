// 送货单签收事实落库与对账来源门用例（D-50，R 节第 3 条链）
//
// 本文件把三件事钉在真实后端读回上，全部打真实接口，不用路由拦截一类伪造响应的手段。
//   一、签收事实三列落库。签收写入方是服务层 so 域 delivery.rs 的 sign_delivery，
//       仅 status=shipped 且未签收的送货单可签收，签收后 delivered_at 与 signed_at
//       与 signed_by 三列落值，signed_by 等于经办人 users.id，状态列不动（签收是事实
//       登记不是状态跃迁）。本用例对签收前后三列读回做精确比对，不接受只断 200。
//   二、非法前置与重复签收拦截。pending 送货单签收被拒（货未出库无从签收），
//       已签收送货单重复签收被拒，两类都只回可外显业务错（HTTP 400 code BusinessError），
//       不出现内部 ID 与状态实值。
//   三、对账来源门。该客户存在已发货未签收的送货单时，POST /ar-reconciliations-enhanced/generate
//       被拒；签收后再生成对账单放行。无送货单的客户生成对账单不拦（对账可从发票与
//       期初余额正常生成）。
//
// 造数纪律。白坯口径出库免缸号免匹号，只强制批次，seedGreigeStockIn 建本轮唯一批次的
// 白坯库存行，出库按批次精确命中；签收链与对账腿用同一支专属客户，门只看该客户全域，
// 不受并发用例干扰。清理依赖批次唯一取值隔离，不做删除动作。

import { test, expect, type Page } from '../diagnose-fixture';
import { apiCall, apiCallAsApprover, apiCallRaw, apiCallExpectFail } from './helpers';
import { ensureTestEntities } from './helpers';
import { PRODUCT_TYPE } from '../../src/constants/product-type';

type Row = Record<string, unknown>;

function readNumber(v: unknown, label: string): number {
  const n = Number(v);
  if (!Number.isFinite(n) || n <= 0)
    throw new Error(`${label}：非正数值，raw=${JSON.stringify(v)}`);
  return n;
}

function expectStatusChar(status: unknown, expected: string, label: string): void {
  expect(
    typeof status === 'string' && status.length > 0,
    `${label} 必须为非空字符串，raw=${JSON.stringify(status)}`
  ).toBe(true);
  expect(status, `${label} 词值逐字符比对`).toBe(expected);
}

/** 取本用例专属客户 id（ensureTestEntities 提供共享实体，本用例再建一支专属客户） */
async function createOwnCustomer(page: Page, nameSuffix: string): Promise<number> {
  const cust = await apiCallRaw<Row>(page, 'POST', '/crm/customers', {
    customer_name: `签收对账门专属客户_${nameSuffix}_${Date.now()}`,
    customer_type: 'mid',
    credit_limit: '100000',
    contact_person: '签收用例',
    phone: '13800001122',
  });
  const id = readNumber(cust.id, '建专属客户');
  return id;
}

/** 解析产品与仓库 id：产品自建专属（不锚共享行第一行漂移），仓库仍取共享列表首行 */
async function resolveProductAndWarehouse(
  page: Page
): Promise<{ productId: number; warehouseId: number }> {
  // 共享实体面 products 第一行在不同 worker 并发夹具下会漂移到非面料类或被清理，
  // 建单/发货链路因此踩到校验门。自建一支本腿专属面料产品（键名与必填面照
  // helpers 报价专用产品范式：面料类必录门要求成分/克重/幅宽/每匹米数齐全），
  // 与 11 号用例「锚定真实来源行」同源——本腿全链只认该自建行，零共享行依赖。
  const code513 = `E2E513${Date.now().toString().slice(-9)}`;
  const created = await apiCallRaw<Row>(page, 'POST', '/products', {
    code: code513,
    name: `签收对账门专属产品${code513}`,
    unit: '米',
    category_id: 1,
    product_type: PRODUCT_TYPE.finished,
    fabric_composition: '100%涤纶',
    gram_weight: 180,
    width: 150,
    meters_per_piece: 50,
  });
  const productId = readNumber(created.id, '自建专属产品 id');
  const warehouses = await apiCallRaw<{ items: Array<Row> }>(
    page,
    'GET',
    '/warehouses?page=1&page_size=20'
  );
  const warehouse = warehouses.items?.[0];
  expect(warehouse, '共享实体面 warehouses 至少一行').toBeTruthy();
  return {
    productId,
    warehouseId: readNumber(warehouse.id, '仓库 id'),
  };
}

/** 建审批通过的销售订单（单行，白坯口径），返回订单 id 与客户 id */
async function createApprovedOrder(
  page: Page,
  customerId: number,
  productId: number,
  quantityMeters: string,
  unitPrice: string
): Promise<{ orderId: number; orderNo: string }> {
  const created = await apiCallRaw<Row>(page, 'POST', '/sales/orders', {
    customer_id: customerId,
    order_date: new Date().toISOString(),
    delivery_date: new Date(Date.now() + 7 * 86_400_000).toISOString(),
    remarks: '签收对账门用例订单',
    items: [
      {
        product_id: productId,
        quantity: quantityMeters,
        unit_price: unitPrice,
      },
    ],
  });
  const orderId = readNumber(created.id, '销售建单');
  await apiCall(page, 'POST', `/sales/orders/${orderId}/submit`);
  await apiCallAsApprover(page, 'POST', `/sales/orders/${orderId}/approve`);
  const detail = await apiCallRaw<Row>(page, 'GET', `/sales/orders/${orderId}`);
  expectStatusChar(detail.status, 'approved', '订单审批后状态');
  return { orderId, orderNo: String(detail.order_no ?? '') };
}

/** 发货整单并回读送货单（动作发货生成一张 shipped 送货单） */
async function shipFullAndReadDelivery(
  page: Page,
  orderId: number,
  productId: number,
  quantityMeters: string,
  batchNo: string
): Promise<{ deliveryId: number; deliveryNo: string }> {
  await apiCallRaw(page, 'POST', `/sales/orders/${orderId}/ship`, {
    order_id: orderId,
    warehouse_code: await resolveWarehouseCode(page),
    items: [
      {
        product_id: productId,
        quantity: quantityMeters,
        batch_no: batchNo,
      },
    ],
  });
  const res = await apiCallRaw<{ items: Array<Row>; total: number }>(
    page,
    'GET',
    `/sales/orders/${orderId}/deliveries`
  );
  expect(Array.isArray(res.items), '送货记录响应必须提供 items 数组').toBe(true);
  expect(res.total, '送货记录总数必须与实际返回条数一致').toBe(res.items.length);
  const delivery = res.items.find(d => String(d.status) === 'shipped');
  if (!delivery) throw new Error('发货后不存在 shipped 送货单');
  return {
    deliveryId: readNumber(delivery.id, '送货单 id'),
    deliveryNo: String(delivery.delivery_no ?? ''),
  };
}

async function resolveWarehouseCode(page: Page): Promise<string> {
  const warehouses = await apiCallRaw<{ items: Array<Row> }>(
    page,
    'GET',
    '/warehouses?page=1&page_size=20'
  );
  const warehouse = warehouses.items?.[0];
  expect(warehouse, '仓库至少一行').toBeTruthy();
  const code = warehouse.warehouse_code ?? warehouse.code;
  expect(typeof code === 'string' && code.length > 0, '仓库编码非空').toBe(true);
  return String(code);
}

test('513-01 签收事实三列落库，状态列不动', async ({ page }) => {
  await ensureTestEntities(page);
  const { productId, warehouseId } = await resolveProductAndWarehouse(page);
  const customerId = await createOwnCustomer(page, '51301');
  const batchNo = `51301_${Date.now()}`;
  const qty = '30';

  await apiCall(page, 'POST', '/inventory/stock', {
    warehouse_id: warehouseId,
    product_id: productId,
    batch_no: batchNo,
    color_no: '',
    grade: '一等品',
    quantity_meters: qty,
    quantity_kg: qty,
  });

  const { orderId } = await createApprovedOrder(page, customerId, productId, qty, '12.50');
  const { deliveryId } = await shipFullAndReadDelivery(page, orderId, productId, qty, batchNo);

  // 签收前三列必须全空
  const before = await apiCallRaw<{ items: Array<Row>; total: number }>(
    page,
    'GET',
    `/sales/orders/${orderId}/deliveries`
  );
  expect(Array.isArray(before.items), '签收前送货记录必须提供 items 数组').toBe(true);
  expect(before.total, '签收前送货记录总数一致').toBe(before.items.length);
  const beforeRow = before.items.find(d => Number(d.id) === deliveryId);
  if (!beforeRow) throw new Error('签收前送货单行不存在');
  expect(beforeRow.delivered_at, '签收前 delivered_at 为空').toBeNull();
  expect(beforeRow.signed_at, '签收前 signed_at 为空').toBeNull();
  expect(beforeRow.signed_by, '签收前 signed_by 为空').toBeNull();

  const actor = await apiCallRaw<{ id: number }>(page, 'GET', '/users/me');
  const actorId = readNumber(actor.id, '当前签收经办人 id');
  const signed = await apiCallRaw<Row>(
    page,
    'POST',
    `/sales/orders/${orderId}/deliveries/${deliveryId}/sign`
  );
  expect(signed.delivered_at, '签收后 delivered_at 落值').toBeTruthy();
  expect(signed.signed_at, '签收后 signed_at 落值').toBeTruthy();
  expect(signed.signed_by, '签收后 signed_by 等于当前经办人').toBe(actorId);
  expectStatusChar(signed.status, 'shipped', '签收后送货单状态列不动');

  // 读回路径二次确认（不采信签收响应自带值）
  const after = await apiCallRaw<{ items: Array<Row>; total: number }>(
    page,
    'GET',
    `/sales/orders/${orderId}/deliveries`
  );
  expect(Array.isArray(after.items), '签收后送货记录必须提供 items 数组').toBe(true);
  expect(after.total, '签收后送货记录总数一致').toBe(after.items.length);
  const afterRow = after.items.find(d => Number(d.id) === deliveryId);
  if (!afterRow) throw new Error('签收后送货单行不存在');
  expect(afterRow.delivered_at, '读回 delivered_at 与签收响应一致').toBe(signed.delivered_at);
  expect(afterRow.signed_at, '读回 signed_at 与签收响应一致').toBe(signed.signed_at);
  expect(afterRow.signed_by, '读回 signed_by 等于当前经办人').toBe(actorId);
  expectStatusChar(afterRow.status, 'shipped', '读回送货单状态列不动');
});

test('513-02 pending 送货单签收被拒，已签收重复签收被拒', async ({ page }) => {
  await ensureTestEntities(page);
  const { productId, warehouseId } = await resolveProductAndWarehouse(page);
  const customerId = await createOwnCustomer(page, '51302');
  const batchNo = `51302_${Date.now()}`;

  await apiCall(page, 'POST', '/inventory/stock', {
    warehouse_id: warehouseId,
    product_id: productId,
    batch_no: batchNo,
    color_no: '',
    grade: '一等品',
    quantity_meters: '50',
    quantity_kg: '50',
  });

  const { orderId } = await createApprovedOrder(page, customerId, productId, '50', '10.00');

  // 手动建单口 create_delivery 落 pending（货未出库）
  const manual = await apiCallRaw<Row>(page, 'POST', `/sales/orders/${orderId}/deliveries`, {
    warehouse_id: warehouseId,
  });
  const pendingId = readNumber(manual.id, '手动建送货单');
  expectStatusChar(manual.status, 'pending', '手动建单初态');

  const fPendingSign = await apiCallExpectFail(
    page,
    'POST',
    `/sales/orders/${orderId}/deliveries/${pendingId}/sign`
  );
  expect(fPendingSign.status, `pending 签收应 400，实际=${JSON.stringify(fPendingSign)}`).toBe(400);
  expect(JSON.stringify(fPendingSign), '拒因可外显').toContain('仅已发货的送货单可签收');

  // 发货后签收一次成功，再签一次被拒
  const shipped = await shipFullAndReadDelivery(page, orderId, productId, '50', batchNo);
  await apiCall(page, 'POST', `/sales/orders/${orderId}/deliveries/${shipped.deliveryId}/sign`);
  const firstRead = await apiCallRaw<{ items: Array<Row>; total: number }>(
    page,
    'GET',
    `/sales/orders/${orderId}/deliveries`
  );
  const firstRow = firstRead.items.find(d => Number(d.id) === shipped.deliveryId);
  if (!firstRow) throw new Error('首次签收后送货单行不存在');
  expect(firstRow.delivered_at, '首次签收送达时间已落库').toBeTruthy();
  expect(firstRow.signed_at, '首次签收时间已落库').toBeTruthy();
  expectStatusChar(firstRow.status, 'shipped', '首次签收后状态不变');
  const fRepeatSign = await apiCallExpectFail(
    page,
    'POST',
    `/sales/orders/${orderId}/deliveries/${shipped.deliveryId}/sign`
  );
  expect(fRepeatSign.status, `重复签收应 400，实际=${JSON.stringify(fRepeatSign)}`).toBe(400);
  expect(JSON.stringify(fRepeatSign), '重复签收拒因可外显').toContain('不可重复签收');
  const repeatRead = await apiCallRaw<{ items: Array<Row>; total: number }>(
    page,
    'GET',
    `/sales/orders/${orderId}/deliveries`
  );
  const repeatRow = repeatRead.items.find(d => Number(d.id) === shipped.deliveryId);
  if (!repeatRow) throw new Error('重复签收被拒后送货单行不存在');
  expect(repeatRead.total, '拒绝重复签收不增减送货记录').toBe(firstRead.total);
  expect(repeatRow.delivered_at, '拒绝重复签收不改送达时间').toBe(firstRow.delivered_at);
  expect(repeatRow.signed_at, '拒绝重复签收不改签收时间').toBe(firstRow.signed_at);
  expect(repeatRow.signed_by, '拒绝重复签收不改签收人').toBe(firstRow.signed_by);
  expect(repeatRow.updated_at, '拒绝重复签收不改更新时间').toBe(firstRow.updated_at);
  expectStatusChar(repeatRow.status, 'shipped', '拒绝重复签收后状态不变');
});

test('513-03 对账来源门：未签收拒、签收后放行、无送货单客户不拦', async ({ page }) => {
  await ensureTestEntities(page);
  const { productId, warehouseId } = await resolveProductAndWarehouse(page);
  const customerId = await createOwnCustomer(page, '51303');
  const batchNo = `51303_${Date.now()}`;

  await apiCall(page, 'POST', '/inventory/stock', {
    warehouse_id: warehouseId,
    product_id: productId,
    batch_no: batchNo,
    color_no: '',
    grade: '一等品',
    quantity_meters: '60',
    quantity_kg: '60',
  });

  const { orderId } = await createApprovedOrder(page, customerId, productId, '60', '9.00');
  const { deliveryId } = await shipFullAndReadDelivery(page, orderId, productId, '60', batchNo);

  const periodStart = '2000-01-01';
  const periodEnd = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
  const genBody = {
    customer_id: customerId,
    start_date: periodStart,
    end_date: periodEnd,
    notes: '签收对账门用例',
  };

  // 未签收：生成对账单被拒
  const fGen = await apiCallExpectFail(
    page,
    'POST',
    '/ar-reconciliations-enhanced/generate',
    genBody
  );
  expect(fGen.status, `未签收生成对账单应 400，实际=${JSON.stringify(fGen)}`).toBe(400);
  expect(JSON.stringify(fGen), '来源门拒因可外显').toContain('未签收的送货单');

  // 签收后再生成放行
  await apiCall(page, 'POST', `/sales/orders/${orderId}/deliveries/${deliveryId}/sign`);
  const generated = await apiCallRaw<Row>(
    page,
    'POST',
    '/ar-reconciliations-enhanced/generate',
    genBody
  );
  expect(generated.reconciliation_no, '签收后对账单生成带 RC 号').toBeTruthy();

  // 无送货单的客户：生成对账单不拦（只建发票即生成）
  const bareCustomerId = await createOwnCustomer(page, '51303b');
  await apiCall(page, 'POST', '/ar/invoices', {
    customer_id: bareCustomerId,
    invoice_amount: '100.00',
    invoice_date: new Date().toISOString().slice(0, 10),
    due_date: new Date().toISOString().slice(0, 10),
  });
  const bareGen = await apiCallRaw<Row>(page, 'POST', '/ar-reconciliations-enhanced/generate', {
    customer_id: bareCustomerId,
    start_date: periodStart,
    end_date: periodEnd,
    notes: '无送货单客户放行腿',
  });
  expect(bareGen.reconciliation_no, '无送货单客户对账单正常生成').toBeTruthy();
});

test('513-04 部分签收仍拦对账，全签后明细与余额守恒', async ({ page }) => {
  await ensureTestEntities(page);
  // AR 收款确认要走会计期间门；init 幂等，前置失败按真实缺陷判红。
  await apiCall(page, 'POST', '/finance/accounting-periods/init', {});
  const suffix = `${Date.now().toString().slice(-9)}${Math.floor(Math.random() * 1000)
    .toString()
    .padStart(3, '0')}`;
  const { productId, warehouseId } = await resolveProductAndWarehouse(page);
  const customerId = await createOwnCustomer(page, `51304${suffix}`);
  const batchA = `51304A_${suffix}`;
  const batchB = `51304B_${suffix}`;

  for (const batchNo of [batchA, batchB]) {
    await apiCall(page, 'POST', '/inventory/stock', {
      warehouse_id: warehouseId,
      product_id: productId,
      batch_no: batchNo,
      color_no: '',
      grade: '一等品',
      quantity_meters: '30',
      quantity_kg: '30',
    });
  }

  const first = await createApprovedOrder(page, customerId, productId, '30', '10.00');
  const second = await createApprovedOrder(page, customerId, productId, '30', '10.00');
  const firstShip = await shipFullAndReadDelivery(page, first.orderId, productId, '30', batchA);
  const secondShip = await shipFullAndReadDelivery(page, second.orderId, productId, '30', batchB);

  const periodStart = '2000-01-01';
  const periodEnd = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
  const genBody = {
    customer_id: customerId,
    start_date: periodStart,
    end_date: periodEnd,
    notes: '部分签收门回归',
  };

  // 先签第一张：门必须按“该客户存在任一未签收送货单”拦截，而不是只看是否有签收记录。
  await apiCall(
    page,
    'POST',
    `/sales/orders/${first.orderId}/deliveries/${firstShip.deliveryId}/sign`
  );
  const partial = await apiCallExpectFail(
    page,
    'POST',
    '/ar-reconciliations-enhanced/generate',
    genBody
  );
  expect(partial.status, `部分签收仍应 400，实际=${JSON.stringify(partial)}`).toBe(400);
  expect(JSON.stringify(partial), '部分签收拒因可外显').toContain('未签收的送货单');

  const secondDeliveries = await apiCallRaw<{ items: Array<Row>; total: number }>(
    page,
    'GET',
    `/sales/orders/${second.orderId}/deliveries`
  );
  const secondPending = secondDeliveries.items.find(d => Number(d.id) === secondShip.deliveryId);
  if (!secondPending) throw new Error('第二张送货单读回不存在');
  expect(secondPending.signed_at, '第二张送货单签收前 signed_at 为空').toBeNull();

  await apiCall(
    page,
    'POST',
    `/sales/orders/${second.orderId}/deliveries/${secondShip.deliveryId}/sign`
  );

  const day = new Date().toISOString().slice(0, 10);
  const invoiceAmount = 200;
  const paymentAmount = 80;
  const invoice = await apiCallRaw<Row>(page, 'POST', '/ar/invoices', {
    customer_id: customerId,
    invoice_amount: String(invoiceAmount),
    invoice_date: day,
    due_date: day,
    source_type: 'MANUAL',
  });
  const invoiceId = readNumber(invoice.id, '应收发票 id');
  const payment = await apiCallRaw<Row>(page, 'POST', '/ar/payments', {
    customer_id: customerId,
    amount: String(paymentAmount),
    payment_method: '银行转账',
    payment_date: day,
  });
  const paymentId = readNumber(payment.id, 'AR 收款 id');
  const confirmed = await apiCallRaw<Row>(page, 'POST', `/ar/payments/${paymentId}/confirm`);
  expect(confirmed.status, '收款确认后才进入对账聚合').toBe('confirmed');

  const generated = await apiCallRaw<Row>(
    page,
    'POST',
    '/ar-reconciliations-enhanced/generate',
    genBody
  );
  const reconId = readNumber(generated.id, '对账单 id');
  expect(generated.reconciliation_no, '对账单号非空').toBeTruthy();
  const opening = Number(generated.opening_balance);
  expect(
    Number.isFinite(opening),
    `期初余额不可解析：${JSON.stringify(generated.opening_balance)}`
  ).toBe(true);
  expect(opening, '专属客户无期初应收').toBe(0);
  const details = await apiCallRaw<{ reconciliation: Row; details: Array<Row> }>(
    page,
    'GET',
    `/ar-reconciliations-enhanced/${reconId}/details`
  );

  expect(readNumber(details.reconciliation.id, '明细回读对账单 id')).toBe(reconId);
  // 发票合计按对账明细实际 INVOICE 行求和，涵盖两张销售发货自动生成的应收单。
  const invoiceLineTotal = details.details
    .filter(d => d.item_type === 'INVOICE')
    .reduce((sum, d) => sum + Number(d.amount || 0), 0);
  expect(Number(generated.total_invoices), '发票合计应等于明细 INVOICE 行之和').toBe(
    invoiceLineTotal
  );
  expect(Number(generated.total_collections), '收款合计').toBe(paymentAmount);
  expect(Number(generated.closing_balance), '期末=期初+发票-收款').toBe(
    opening + invoiceLineTotal - paymentAmount
  );

  const invoiceItem = details.details.find(
    d => d.item_type === 'INVOICE' && Number(d.document_id) === invoiceId
  );
  expect(invoiceItem, `对账明细应含 document_id=${invoiceId} 的 INVOICE 行`).toBeTruthy();
  expect(invoiceItem!.document_type).toBe('SALES_INVOICE');
  expect(Number(invoiceItem!.amount), 'INVOICE 行金额取发票原值').toBe(invoiceAmount);
  const receiptItem = details.details.find(
    d => d.item_type === 'RECEIPT' && Number(d.document_id) === paymentId
  );
  expect(receiptItem, `对账明细应含 document_id=${paymentId} 的 RECEIPT 行`).toBeTruthy();
  expect(receiptItem!.document_type).toBe('COLLECTION');
  // 后端 RECEIPT 明细以负数落库，用于冲减应收；不能按收款原值断言。
  expect(Number(receiptItem!.amount), 'RECEIPT 行按负额冲减').toBe(-paymentAmount);
});
