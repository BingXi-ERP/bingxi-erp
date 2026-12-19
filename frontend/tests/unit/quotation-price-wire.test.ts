/**
 * BUG-004 报价单价清零回归锁：净价/含税价两向勾稽。
 *
 * 测试方 2026-12-19 复测：数量 100、含税单价 10 保存后净价 0、税额 1000、总计 1000
 * ——后端 calculate_totals 含税态 subtotal=Σ(qty×净价)、total=Σ(qty×含税价)，
 * 净价漏传就得到「税额=本金」的错账。本锁钉住提交前勾稽纯函数的行为。
 */
import { describe, expect, it } from 'vitest';

import {
  quotationItemToWire,
  reconcileQuotationItemPrices,
  type QuotationItemEditForm,
} from '@/api/quotation';

const base: QuotationItemEditForm = {
  product_id: 1,
  unit: '米',
  quantity: 100,
  unit_price: 0,
  unit_price_with_tax: 10,
};

describe('报价单价勾稽（BUG-004）', () => {
  it('含税模式：只填含税价时反算净价，避免税额=本金错账', () => {
    const fixed = reconcileQuotationItemPrices(base, true, 13);
    expect(fixed.unit_price).toBeCloseTo(8.85, 2); // 10 / 1.13
    const wire = quotationItemToWire({ ...fixed, quantity: 100 });
    expect(wire.unit_price).not.toBe('0');
    expect(wire.unit_price_with_tax).toBe('10');
  });

  it('含税模式：只填净价时补含税价', () => {
    const fixed = reconcileQuotationItemPrices(
      { ...base, unit_price: 10, unit_price_with_tax: 0 },
      true,
      13
    );
    expect(fixed.unit_price_with_tax).toBe(11.3);
  });

  it('两列都填时不覆盖用户录入', () => {
    const row = { ...base, unit_price: 8.85, unit_price_with_tax: 10 };
    expect(reconcileQuotationItemPrices(row, true, 13)).toBe(row);
  });

  it('不含税模式原样返回（净价即录入事实，不反算）', () => {
    expect(reconcileQuotationItemPrices(base, false, 13)).toBe(base);
  });

  it('税率缺失原样返回，由后端校验拒绝，不造默认价', () => {
    expect(reconcileQuotationItemPrices(base, true, undefined)).toBe(base);
  });
});
