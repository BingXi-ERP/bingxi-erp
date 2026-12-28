import { test, expect } from '../diagnose-fixture';
import { apiCallRaw, ensureTestEntities, getCtx, genCode, tryCleanup } from '../flow/helpers';
import { PRODUCT_TYPE } from '../../src/constants/product-type';
import { gotoWithRetry } from './_goto';

const TS = Date.now().toString().slice(-8);

test.describe('门禁冒烟 02：纺织核心基础资料', () => {
  test.beforeEach(async ({ page }) => {
    await ensureTestEntities(page);
  });

  test('面料档案新增保存，列表可检索到', async ({ page }) => {
    const name = `门禁面料${TS}`;
    const created = await apiCallRaw<{ id?: number }>(page, 'POST', '/products', {
      name,
      code: `GMFAB${TS}`,
      category_id: getCtx().productCategoryIds[0],
      unit: '米',
      status: 'active',
      product_type: PRODUCT_TYPE.finished,
      width: 150,
      gram_weight: 180,
      fabric_composition: '100%涤纶',
      standard_price: 10,
      cost_price: 5,
    });
    expect(created?.id, '面料保存必须返回主键').toBeTruthy();
    const list = await apiCallRaw<{ items?: Array<{ name?: string }> }>(
      page,
      'GET',
      `/products?search=${encodeURIComponent(name)}&page=1&page_size=20`
    );
    expect(
      list?.items?.some(r => r.name === name),
      '面料列表必须检索到新增档案'
    ).toBe(true);
    await gotoWithRetry(page, '/product?workspace_tab=greige');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    if (created.id) await tryCleanup(page, 'DELETE', `/products/${created.id}`, '[gate-02 面料]');
  });

  test('织布厂、染厂供应商与贸易客户档案新增保存，列表可检索到', async ({ page }) => {
    const supplierName = `门禁织布厂${TS}`;
    const supplier = await apiCallRaw<{ id?: number }>(page, 'POST', '/purchase/suppliers', {
      supplier_name: supplierName,
      supplier_short_name: `门禁织${TS}`,
      contact_phone: '13800000002',
      credit_code: `91${TS}${(Date.now() % 100000000).toString().padStart(8, '0')}`,
    });
    expect(supplier?.id, '供应商保存必须返回主键').toBeTruthy();

    const customerName = `门禁贸易客户${TS}`;
    const customer = await apiCallRaw<{ id?: number }>(page, 'POST', '/crm/customers', {
      customer_name: customerName,
      customer_code: `RET${String(Date.now() % 1000000).padStart(6, '0')}`,
      contact_person: '门禁联系人',
      contact_phone: '13900000002',
      customer_type: 'ret',
    });
    expect(customer?.id, '客户保存必须返回主键').toBeTruthy();

    const suppliers = await apiCallRaw<{ items?: Array<{ supplier_name?: string }> }>(
      page,
      'GET',
      `/purchase/suppliers?keyword=${encodeURIComponent(supplierName)}&page=1&page_size=20`
    );
    expect(
      suppliers?.items?.some(r => r.supplier_name === supplierName),
      '供应商列表必须检索到新增档案'
    ).toBe(true);
    const customers = await apiCallRaw<{ items?: Array<{ customer_name?: string }> }>(
      page,
      'GET',
      `/crm/customers?keyword=${encodeURIComponent(customerName)}&page=1&page_size=20`
    );
    expect(
      customers?.items?.some(r => r.customer_name === customerName),
      '客户列表必须检索到新增档案'
    ).toBe(true);
    await gotoWithRetry(page, '/supplier');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    if (supplier.id)
      await tryCleanup(page, 'DELETE', `/purchase/suppliers/${supplier.id}`, '[gate-02 供应商]');
    if (customer.id)
      await tryCleanup(page, 'DELETE', `/crm/customers/${customer.id}`, '[gate-02 客户]');
  });
});
