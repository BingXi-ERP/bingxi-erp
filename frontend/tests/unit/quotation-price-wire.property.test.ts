/**
 * 报价净价/含税双向换算属性测试：对输入空间成立的不变量，不是逐例断言。
 *
 * 背景：历史缺陷是「单价清零」——含税列不反算净价、税率未填强写 0，导致
 * Subtotal/Tax 错乱。本测试把「换算勾稽」写成不变量：任意净价、税率下，
 * 正向换算后勾稽误差 ≤0.01，且两向输入互不覆盖用户录入。
 */
import { describe, expect, it } from 'vitest';

import {
  reconcileQuotationItemPrices,
  type QuotationItemEditForm,
} from '@/api/quotation';

/** 确定性伪随机（线性同余），固定种子保证同一输入空间完整复现。 */
class Lcg {
  private state: number;
  constructor(seed: number) {
    this.state = seed >>> 0;
  }
  next(): number {
    // 32 位安全 LCG（乘数 1664525 + 增量 1013904223，Numerical Recipes），
    // 大常数会超 Number 精度被 no-loss-of-precision 拦下
    this.state = (Math.imul(this.state, 1664525) + 1013904223) >>> 0;
    return this.state;
  }
  pick<T>(items: readonly T[]): T {
    return items[this.next() % items.length];
  }
  int(max: number): number {
    return this.next() % max;
  }
  price(): number {
    return Number((this.int(999900) / 100 + 0.01).toFixed(2));
  }
  taxRate(): number {
    return this.pick([0, 5, 6, 9, 13, 17, 3.5, 2.75]);
  }
}

const base = (net: number, gross: number): QuotationItemEditForm => ({
  product_id: 1,
  unit: '米',
  quantity: 100,
  unit_price: net,
  unit_price_with_tax: gross,
});

describe('报价单价勾稽属性', () => {
  it('只有净价时：含税价 = 净价 × (1 + 税率)，勾稽误差 ≤0.01', () => {
    const rng = new Lcg(0xfeed_004);
    for (let i = 0; i < 500; i++) {
      const net = rng.price();
      const rate = rng.taxRate();
      const row = reconcileQuotationItemPrices(base(net, 0), true, rate);
      const expected = +(net * (1 + rate / 100)).toFixed(2);
      expect(Math.abs((row.unit_price_with_tax ?? 0) - expected)).toBeLessThanOrEqual(0.01);
      expect(row.unit_price).toBe(net);
    }
  });

  it('只有含税价时：净价 = 含税价 ÷ (1 + 税率)，勾稽误差 ≤0.01', () => {
    const rng = new Lcg(0xfeed_005);
    for (let i = 0; i < 500; i++) {
      const gross = rng.price();
      const rate = rng.taxRate();
      const row = reconcileQuotationItemPrices(base(0, gross), true, rate);
      const expected = +(gross / (1 + rate / 100)).toFixed(2);
      expect(Math.abs((row.unit_price ?? 0) - expected)).toBeLessThanOrEqual(0.01);
      expect(row.unit_price_with_tax).toBe(gross);
    }
  });

  it('两列都填时不覆盖用户录入（返回原对象引用）', () => {
    const rng = new Lcg(0xfeed_006);
    for (let i = 0; i < 300; i++) {
      const net = rng.price();
      const gross = rng.price();
      const rate = rng.taxRate();
      const row = base(net, gross);
      expect(reconcileQuotationItemPrices(row, true, rate)).toBe(row);
    }
  });

  it('税率未填或临界 -100 时原样返回，不造默认价', () => {
    const rng = new Lcg(0xfeed_007);
    for (let i = 0; i < 200; i++) {
      const row = base(rng.price(), rng.price());
      expect(reconcileQuotationItemPrices(row, true, undefined)).toBe(row);
      expect(reconcileQuotationItemPrices(row, true, -100)).toBe(row);
    }
  });

  it('不含税模式恒原样返回（不反算）', () => {
    const rng = new Lcg(0xfeed_008);
    for (let i = 0; i < 200; i++) {
      const row = base(rng.price(), rng.price());
      expect(reconcileQuotationItemPrices(row, false, rng.taxRate())).toBe(row);
    }
  });
});
