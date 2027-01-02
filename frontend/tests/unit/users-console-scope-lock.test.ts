/**
 * 用户管理控制台入口/页签门控契约锁。
 * 功能：pin 住 /users 入口门与页签细粒度权限解耦、e2e 静态解析器同步、gm 公司档案授权
 * 与存量库迁移双通道，防止回退为「gm 半开+双提示」「operator 整页可见」。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内前端源码、e2e 权限模型与后端种子，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';
import {
  parseRouterPermissions,
  parseWorkspaceTabPermissions,
  ROUTE_PERMISSIONS,
} from '../../e2e/traversal/permission-model';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const REPO_ROOT = path.resolve(FRONTEND_ROOT, '..');
const load = (rel: string) =>
  readFileSync(path.join(FRONTEND_ROOT, rel), 'utf8').replace(/\r\n/g, '\n');
const loadRepo = (rel: string) =>
  readFileSync(path.join(REPO_ROOT, rel), 'utf8').replace(/\r\n/g, '\n');

const WORKSPACES = load('src/config/workspaces.ts');
const ROUTER = load('src/router/index.ts');
const USERS_VIEW = load('src/views/users/index.vue');
const SEED = loadRepo('backend/src/services/init_service_ops/permission.rs');
const MIGRATION = loadRepo('backend/migration/src/domain/user_console_grant.rs');

describe('用户管理控制台：入口门与页签门解耦', () => {
  it('/users 入口门取 roles:read，operator 保留 users:read 也不可达', () => {
    const block = WORKSPACES.slice(
      WORKSPACES.indexOf("'/users': workspace("),
      WORKSPACES.indexOf("'/permissions': workspace(")
    );
    expect(block).toMatch(/\[\s*'roles:read'\s*\]\s*,?\s*\)/);
    expect(ROUTE_PERMISSIONS.users).toEqual(['roles:read']);
  });

  it('五页签按各自真实模块键门控，不再全借 users:read', () => {
    const tabs = parseWorkspaceTabPermissions(WORKSPACES)['/users'];
    expect(Object.fromEntries(tabs)).toEqual({
      users: 'users:read',
      roles: 'roles:read',
      departments: 'departments:read',
      company: 'company-profile:read',
      security: 'login-logs:read',
    });
  });

  it('e2e 静态解析器与 ROUTE_PERMISSIONS 评审快照逐字一致', () => {
    expect(parseRouterPermissions(ROUTER, WORKSPACES)['/users']).toEqual(['roles:read']);
  });

  it('页级守卫不重复弹无权限提示（路由守卫已单条提示 + /403）', () => {
    const guard = USERS_VIEW.slice(
      USERS_VIEW.indexOf('onMounted(() => {'),
      USERS_VIEW.indexOf("router.replace({ path: '/403' });") + 34
    );
    expect(guard).not.toContain("ElMessage.error(t('error.forbidden.routeMessage'))");
  });
});

describe('用户管理控制台授权：种子与存量库双通道', () => {
  it('gm 种子补 company-profile:read，operator 仍不持 roles:read', () => {
    expect(SEED).toMatch(/fn executive_role_resources[\s\S]*?\("company-profile", "read"\)/);
    const operator = SEED.slice(SEED.indexOf('"operator",'), SEED.indexOf('"gm",'));
    expect(operator).not.toContain('("roles", "read")');
  });

  it('存量迁移 m0156 按 (role_id, resource_type, action) 判重补 gm 一行', () => {
    expect(MIGRATION).toContain('r."code" = \'gm\'');
    expect(MIGRATION).toContain("'company-profile', 'read'");
    expect(MIGRATION).toContain('WHERE NOT EXISTS');
    expect(MIGRATION).toContain('RAISE NOTICE');
  });
});
