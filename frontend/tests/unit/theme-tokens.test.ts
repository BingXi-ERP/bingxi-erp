/**
 * design token 自引用锁（BUG-011 弹窗透底根因）
 *
 * theme.css 亮色模式原写 `--bx-bg-base: var(--bx-bg-base)`，CSS 自定义属性自引用
 * 在浏览器中解析为无效值 → `--el-bg-color: var(--bx-bg-base)` 继承空值 → Element Plus
 * 弹窗背景透明、底层文字透出。本锁钉住：任何 token 不得自引用，且亮色组件底色必须是具体色值。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const THEME_CSS = readFileSync(path.resolve(HERE, '../../src/styles/theme.css'), 'utf8');

describe('theme.css design token', () => {
  it('无自引用变量（--x: var(--x) 会让浏览器判为无效值）', () => {
    const selfRefs = [...THEME_CSS.matchAll(/--([\w-]+):\s*var\(\s*--\1\s*\)/g)];
    expect(selfRefs.map(m => `--${m[1]}`)).toEqual([]);
  });

  it('亮色模式 --bx-bg-base 是具体色值（弹窗/组件底色有效）', () => {
    const m = THEME_CSS.match(/--bx-bg-base:\s*([^;]+);/);
    expect(m).not.toBeNull();
    expect(m![1].trim()).toMatch(/^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/);
  });
});
