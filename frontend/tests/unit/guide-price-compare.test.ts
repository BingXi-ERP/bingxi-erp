/**
 * 指导价十进制字符串比较的行为锁。
 * 功能：验证 compareDecimalStrings 在字符串域比较后端 rust_decimal 十进制串，
 * 不经 Number 中转（超过 2^53 的整数或高精度小数不得被就近改写），
 * 负号与不同小数位必须正确归位；非十进制输入 fail-closed 抛错而非静默失真。
 * 调用方：报价详情/创建态指导价三分支判定（低于 / 不低于）。
 * 存什么/存哪里：不落盘，纯函数。
 */
import { describe, expect, it } from 'vitest';

import { compareDecimalStrings } from '@/utils/money';

describe('compareDecimalStrings：十进制字符串域比较', () => {
  it('等值（含不同小数尾零）判 0', () => {
    expect(compareDecimalStrings('100', '100.00')).toBe(0);
    expect(compareDecimalStrings('100.0', '100.000')).toBe(0);
    expect(compareDecimalStrings('0.30', '0.3')).toBe(0);
  });

  it('小于 / 大于判定正确', () => {
    expect(compareDecimalStrings('99.99', '100.00')).toBe(-1);
    expect(compareDecimalStrings('100.01', '100.00')).toBe(1);
    expect(compareDecimalStrings('0.1', '0.2')).toBe(-1);
  });

  it('小数位不同先补齐再比较（不按字符串字典序）', () => {
    expect(compareDecimalStrings('0.9', '1.00')).toBe(-1);
    expect(compareDecimalStrings('0.95', '0.9')).toBe(1);
    expect(compareDecimalStrings('0.99999', '1')).toBe(-1);
  });

  it('负数与正数符号先行判定', () => {
    expect(compareDecimalStrings('-1', '1')).toBe(-1);
    expect(compareDecimalStrings('1', '-1')).toBe(1);
  });

  it('同为负数时绝对值小者更大', () => {
    expect(compareDecimalStrings('-2', '-1')).toBe(-1);
    expect(compareDecimalStrings('-1', '-2')).toBe(1);
    expect(compareDecimalStrings('-1.5', '-1.5')).toBe(0);
  });

  it('超过 2^53 的整数不经 Number 中转，精确比较', () => {
    const big = '9007199254740993'; // Number 会就近改写为 9007199254740992
    expect(compareDecimalStrings(big, '9007199254740992')).toBe(1);
    expect(compareDecimalStrings(big, big)).toBe(0);
  });

  it('非十进制输入 fail-closed 抛错，不静默失真', () => {
    expect(() => compareDecimalStrings('1e3', '2')).toThrow();
    expect(() => compareDecimalStrings('abc', '2')).toThrow();
    expect(() => compareDecimalStrings('1.2.3', '2')).toThrow();
  });
});
