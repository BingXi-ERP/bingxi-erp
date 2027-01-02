/**
 * 操作员管理入口收敛契约锁。
 * 功能：pin 住 operator 保留 users:read 供辅助人名查询，但 /users、/permissions、
 * /print-templates、/system-update 四项入口门均排除 users:read；admin/gm/auditor
 * 按种子授权保留各自入口，页签细粒度权限与 e2e 快照同步。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内前端源码、e2e 权限模型与后端种子，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';
import { WORKSPACES, workspaceEntryPermissions } from '@/config/workspaces';
import { hasRoutePermission } from '@/utils/permissions';
import {
  assertRoutePermissionsInSync,
  parseRouterPermissions,
  parseWorkspaceTabPermissions,
  ROUTE_PERMISSIONS,
} from '../../e2e/traversal/permission-model';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const REPO_ROOT = path.resolve(FRONTEND_ROOT, '..');
const load = (rel: string) =>
  readFileSync(path.join(FRONTEND_ROOT, rel), 'utf8').replace(/\r\n/g, '\n');

const WORKSPACES_SRC = load('src/config/workspaces.ts');
const ROUTER_SRC = load('src/router/index.ts');
const SEED = readFileSync(
  path.join(REPO_ROOT, 'backend/src/services/init_service_ops/permission.rs'),
  'utf8'
).replace(/\r\n/g, '\n');

const CONVERGED_ENTRIES = [
  { path: '/users', moduleId: 'users', gate: ['roles:read'] },
  { path: '/permissions', moduleId: 'permissions', gate: ['roles:read'] },
  { path: '/print-templates', moduleId: 'print-templates', gate: ['audit-logs:read'] },
  { path: '/system-update', moduleId: 'system-update', gate: ['system-update-check:read'] },
] as const;

/** 从种子角色块解析真实权限码 "{resource}:{action}"，不做人工抄表。 */
function seedPermissions(role: string): string[] {
  const anchor = SEED.indexOf(`"${role}",`);
  expect(anchor, `种子缺少角色 ${role}`).toBeGreaterThan(-1);
  const start = SEED.indexOf('&[', anchor);
  const end = SEED.indexOf('],', start);
  expect(start, `角色 ${role} 缺少权限数组`).toBeGreaterThan(-1);
  expect(end, `角色 ${role} 权限数组未闭合`).toBeGreaterThan(start);
  return [...SEED.slice(start, end).matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map(
    match => `${match[1]}:${match[2]}`
  );
}

const operatorPermissions = seedPermissions('operator');
const gmPermissions = seedPermissions('gm');
const adminPermissions = seedPermissions('admin');

describe('操作员管理入口收敛：入口门排除 users:read', () => {
  it('operator 种子仍持 users:read / departments:read，供辅助人名与部门查询', () => {
    expect(operatorPermissions).toContain('users:read');
    expect(operatorPermissions).toContain('departments:read');
    expect(operatorPermissions).toContain('production-orders:read');
  });

  it('四项入口门均显式声明且不含 users:read，operator 直访全部被拦', () => {
    const parsed = parseRouterPermissions(ROUTER_SRC, WORKSPACES_SRC);
    for (const entry of CONVERGED_ENTRIES) {
      const workspace = WORKSPACES[entry.path];
      expect(workspace.entryPermissions, `${entry.path} 缺少显式 entryPermissions`).toEqual([
        ...entry.gate,
      ]);
      expect(workspaceEntryPermissions(workspace)).toEqual([...entry.gate]);
      expect(workspaceEntryPermissions(workspace)).not.toContain('users:read');
      expect(parsed[entry.path], `${entry.path} 派生门控与显式入口门不一致`).toEqual(
        workspaceEntryPermissions(workspace)
      );
      expect(hasRoutePermission(parsed[entry.path], operatorPermissions)).toBe(false);
      expect(hasRoutePermission(parsed[entry.path], ['*:*'])).toBe(true);
    }
    expect(() => assertRoutePermissionsInSync(parsed)).not.toThrow();
  });

  it('e2e ROUTE_PERMISSIONS 评审快照与收敛后入口门逐字一致', () => {
    for (const entry of CONVERGED_ENTRIES) {
      expect(ROUTE_PERMISSIONS[entry.moduleId]).toEqual([...entry.gate]);
    }
  });

  it('admin 保留全部四项入口，gm 保留 /users 与 /permissions，auditor 保留 /print-templates', () => {
    for (const entry of CONVERGED_ENTRIES) {
      expect(hasRoutePermission(WORKSPACES[entry.path].entryPermissions, adminPermissions)).toBe(
        true
      );
    }
    for (const path of ['/users', '/permissions']) {
      expect(hasRoutePermission(WORKSPACES[path].entryPermissions, gmPermissions)).toBe(true);
    }
    expect(
      hasRoutePermission(
        WORKSPACES['/print-templates'].entryPermissions,
        seedPermissions('auditor')
      )
    ).toBe(true);
  });

  it('页签细粒度权限保持不变，入口收敛不抬高页签门', () => {
    const tabs = parseWorkspaceTabPermissions(WORKSPACES_SRC);
    expect(Object.fromEntries(tabs['/permissions'])).toEqual({
      permissions: 'users:read',
      fields: 'users:read',
      data: 'users:read',
      'payment-methods': 'payment-methods:read',
      units: 'units:read',
      governance: 'admin:read',
    });
    expect(Object.fromEntries(tabs['/print-templates'])).toEqual({
      templates: 'users:read',
      targets: 'users:read',
      'export-approvals': 'audit-logs:read',
    });
    expect(Object.fromEntries(tabs['/system-update'])).toEqual({
      main: 'system-update-check:read',
      failover: 'users:read',
      'number-rules': 'number-rules:read',
    });
  });
});
