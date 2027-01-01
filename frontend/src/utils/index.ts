/**
 * 通用格式化与防抖工具函数
 */
import { i18n } from '@/i18n';

/** 当前界面语言：格式化函数据此选 locale，避免英文界面仍出中文日期/数字格式。 */
export function currentLocale(): string {
  return i18n.global.locale.value;
}

/**
 * 格式化金额为人民币货币字符串
 * 后端 Decimal 字段经 JSON 序列化为字符串（如 "1234.56"），此处统一转换为数字，
 * 避免调用方对字符串直接调用 toFixed 触发 TypeError（页面渲染崩溃）
 * @param amount 金额数值或后端返回的数字字符串（支持 null/undefined，按 0 处理）
 * @returns 格式化后的货币字符串（如 "￥1,234.56"）
 */
export function formatCurrency(amount: number | string | null | undefined): string {
  const value = typeof amount === 'number' ? amount : Number(amount);
  return new Intl.NumberFormat(currentLocale(), {
    style: 'currency',
    currency: 'CNY',
    currencyDisplay: 'narrowSymbol',
    minimumFractionDigits: 2,
  }).format(Number.isFinite(value) ? value : 0);
}

/**
 * 格式化日期为中文 locale 字符串
 * @param date 日期对象
 * @returns 格式化后的日期字符串
 */
export function formatDate(date: Date): string {
  return date.toLocaleDateString(currentLocale());
}

/**
 * 把后端日粒度字段（`YYYY-MM-DD` 或带时间的 ISO 串）渲染成 `YYYY-MM-DD`。
 * 不经过 Date 构造：`new Date('2026-12-18')` 按 UTC 解析，东八区以外会前移一天。
 * 空值返回 '—'，避免列表里出现 null / undefined。
 */
export function formatDateOnly(value: string | null | undefined): string {
  if (!value) return '—';
  const m = /^(\d{4}-\d{2}-\d{2})/.exec(value);
  return m ? m[1] : value;
}

/** 把后端 ISO 时间串渲染为 `YYYY-MM-DD HH:mm:ss` 本地时间，不暴露 T/Z/毫秒或原始 ISO 串。 */
export function formatDateTime(value: string | null | undefined): string {
  if (!value) return '—';
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return value;
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/**
 * 取本地日期的 YYYY-MM-DD 出线形态，供 el-date-picker 的 value-format 与后端日粒度字段使用
 * @param date 日期对象，缺省取当前时刻
 * @returns 形如 2026-10-21 的本地日期字符串，不含时区与时间部分
 */
export function toLocalDateString(date: Date = new Date()): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

/**
 * 创建防抖函数：在延迟时间内多次调用仅执行最后一次
 * @param fn 需要防抖的函数
 * @param delay 延迟毫秒数
 * @returns 防抖后的函数
 */
export function debounce<T extends (...args: unknown[]) => unknown>(
  fn: T,
  delay: number
): (...args: Parameters<T>) => void {
  let timer: ReturnType<typeof setTimeout> | null = null;
  return (...args: Parameters<T>) => {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => fn(...args), delay);
  };
}

/**
 * 深拷贝工具函数
 * FE-P2-5 修复（ 前端复审）：统一深拷贝实现，替换 9 个文件中的 JSON.parse(JSON.stringify(...)) 重复代码
 * 优先使用 structuredClone（支持 Date/Map/Set/循环引用），回退到 JSON 方式
 * @param value 需要深拷贝的值
 * @returns 深拷贝后的值
 */
export function deepClone<T>(value: T): T {
  if (typeof structuredClone === 'function') {
    try {
      return structuredClone(value);
    } catch {
      // structuredClone 不支持函数/Symbol 等，回退到 JSON
    }
  }
  return JSON.parse(JSON.stringify(value));
}

export * from './storage';
export * from './export';
export * from './print';
export * from './lazy-loader';
