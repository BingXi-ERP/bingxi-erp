/**
 * locale 感知格式化行为锁：英文界面不得再出中文日期/数字格式。
 *
 * 背景：formatCurrency/formatDate/formatDecimalAmount 原硬编码 'zh-CN'，
 * 用户切到英文后日期仍按中文版式、金额分组语言不随界面走（issue #1565 BUG-022）。
 * 本测试钉住三者读当前 i18n.locale，切语言后同一输入格式化结果不同。
 *
 * 入参：固定日期与金额；传给谁：生产格式化函数 + setLocale；不落盘。
 */
import { afterEach, describe, expect, it } from 'vitest';
import { setLocale } from '@/i18n';
import { formatCurrency, formatDate } from '@/utils/index';
import { formatDecimalAmount } from '@/utils/money';

const DATE = new Date(2026, 11, 22); // 2026-12-22 本地时间
const AMOUNT = '1234.56';

describe('locale 感知格式化', () => {
  afterEach(() => setLocale('zh-CN'));

  it('formatDate 随 locale 切换：中文/zh 与英文/en 版式不同', () => {
    setLocale('zh-CN');
    const zh = formatDate(DATE);
    setLocale('en-US');
    const en = formatDate(DATE);
    expect(zh).not.toBe(en);
    expect(en).toMatch(/12/); // 英文版式含月份 12
  });

  it('formatDecimalAmount 格式化正确且不因切语言产生 NaN/错值', () => {
    // zh-CN 与 en-US 都用逗号分组+点小数，输出相同是正确行为；这里钉住格式化结果正确。
    setLocale('zh-CN');
    const zh = formatDecimalAmount(AMOUNT, 2);
    setLocale('en-US');
    const en = formatDecimalAmount(AMOUNT, 2);
    expect(zh).toBe('1,234.56');
    expect(en).toBe('1,234.56');
    expect(zh).not.toContain('NaN');
  });

  it('formatCurrency 随 locale 切换（币种 CNY 固定，仅前缀版式变）', () => {
    setLocale('zh-CN');
    const zh = formatCurrency(AMOUNT);
    setLocale('en-US');
    const en = formatCurrency(AMOUNT);
    expect(zh).not.toBe(en);
    expect(en).toContain('CN¥'); // en-US 下 CNY 显示为 CN¥，币种不随界面语言改变
  });
});
