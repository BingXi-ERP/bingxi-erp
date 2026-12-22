/**
 * 权限资源词条与后端注册表的一致性静态锁。
 * 功能：把 constants/permission-resource.ts 的 PERMISSION_RESOURCE_OPTIONS 与后端
 * backend/src/services/init_service.rs 的 PERMISSION_RESOURCES 互锁——集合必须双向相等：
 * 后端新增资源而前端不补词条，权限管理页与角色权限树会原样露出 token（本锁拦在提交前）；
 * 前端残留已删资源则为死词条，同样判红；value 重复会让 Object.fromEntries 静默丢条目，
 * 单独一档判红。文案存在性由 check-i18n 按 labelKey 字面量在中英两侧另行校验，本锁不重复。
 * 背景判据：词条来源错配（拿数据权限 A 页的 11 token 词表去标注注册表 200+ 资源）
 * 曾让 Resource Type 列大面积显示原始码，静态锁把「注册表 ⊆ 词条」固化为提交门。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内后端源码文本并 import 常量表，不执行后端代码、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { PERMISSION_RESOURCE_OPTIONS } from '@/constants/permission-resource';

const TEST_DIR = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(TEST_DIR, '..', '..');
const REPO_ROOT = path.resolve(FRONTEND_ROOT, '..');

/** 去 BOM 读源码文本；Rust 文件在 Windows 工具链下可能带 BOM，不去则首行正则失配 */
function readRepoSource(absPath: string): string {
  const text = readFileSync(absPath, 'utf8');
  return text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
}

/** 从注册表常量声明处截到数组闭合，只认行首缩进 + 引号 + 逗号形状的真实条目行 */
function registryTokens(): Set<string> {
  const source = readRepoSource(path.join(REPO_ROOT, 'backend/src/services/init_service.rs'));
  const start = source.indexOf('pub const PERMISSION_RESOURCES');
  if (start === -1) {
    throw new Error('后端源码中找不到 PERMISSION_RESOURCES（后端改名必须同步本锁）');
  }
  const end = source.indexOf('];', start);
  if (end === -1) {
    throw new Error('PERMISSION_RESOURCES 数组字面量未闭合');
  }
  const tokens = [...source.slice(start, end).matchAll(/^\s*"([a-z0-9_-]+)",/gm)].map(m => m[1]);
  if (tokens.length === 0) {
    throw new Error('注册表解析为空：正则与源码形状漂移，解析结果为空即 fail');
  }
  return new Set(tokens);
}

describe('permission-resource 词条 ↔ 后端 PERMISSION_RESOURCES 注册表', () => {
  const registry = registryTokens();
  const mapped = PERMISSION_RESOURCE_OPTIONS.map(option => option.value);

  it('注册表每个资源都有词条（防 Resource Type 列露原始码）', () => {
    const missing = [...registry].filter(token => !mapped.includes(token));
    expect(missing).toEqual([]);
  });

  it('词条不残留注册表已删资源', () => {
    const stale = mapped.filter(value => !registry.has(value));
    expect(stale).toEqual([]);
  });

  it('词条 value 无重复（重复会让映射静默丢条目）', () => {
    expect(new Set(mapped).size).toBe(mapped.length);
  });
});
