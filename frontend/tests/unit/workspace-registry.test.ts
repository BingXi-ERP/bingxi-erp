import { describe, expect, it } from 'vitest';
import {
  WORKSPACES,
  getVisibleWorkspaceTabs,
  resolveWorkspaceTab,
  workspaceEntryPermissions,
} from '@/config/workspaces';
import { TRAVERSAL_MODULES } from '../../e2e/traversal/modules.config';
import {
  assertRoutePermissionsInSync,
  currentReachableRoutes,
  deriveReachableRoutes,
  parseRouterPermissions,
  parseWorkspaceTabPermissions,
  resolveDerivedReachability,
  resolveWorkspaceTabSelection,
  type RoleAccessMap,
} from '../../e2e/traversal/permission-model';
import { readFrontendSource } from './route-source';

describe('业务工作台注册表', () => {
  it('全站收敛为 33 个业务工作台', () => {
    expect(Object.keys(WORKSPACES).sort()).toEqual(
      [
        '/advanced',
        '/ai-extend',
        '/ap',
        '/ar',
        '/bpm',
        '/business-trace',
        '/color-cards/list',
        '/contract-templates',
        '/customer',
        '/dashboard',
        '/dye-batch',
        '/finance',
        '/finance-report',
        '/fixed-assets',
        '/inventory',
        '/logistics',
        '/omni-audit',
        '/permissions',
        '/print-templates',
        '/product',
        '/production',
        '/purchase',
        '/quality',
        '/quotations',
        '/sales',
        '/sales-analysis',
        '/supplier',
        '/system-update',
        '/users',
        '/voucher',
        '/wage',
        '/warehouse',
        '/notification',
      ].sort()
    );
    for (const workspace of Object.values(WORKSPACES)) {
      expect(workspace.tabs.length, `${workspace.path} 至少保留一个业务页签`).toBeGreaterThan(0);
      expect(new Set(workspace.tabs.map(tab => tab.key)).size).toBe(workspace.tabs.length);
    }
  });

  it('全量遍历清单逐个覆盖每个工作台页签的确定性深链', () => {
    const traversedRoutes = new Set(TRAVERSAL_MODULES.map(module => module.route));
    const missing = Object.values(WORKSPACES).flatMap(workspace =>
      workspace.tabs
        .map(tab => `${workspace.path}?workspace_tab=${tab.key}`)
        .filter(route => !traversedRoutes.has(route))
    );
    expect(missing).toEqual([]);
    const tabModules = TRAVERSAL_MODULES.filter(module => module.route.includes('?workspace_tab='));
    // 2027-01-01: outsourcing tab added, traversal modules 121 -> 122
    expect(tabModules).toHaveLength(122);
    expect(new Set(tabModules.map(module => module.id)).size).toBe(tabModules.length);
  });

  it('工作台页面统一包装为 Vue 异步组件，不能直接渲染 import loader', () => {
    const invalid = Object.values(WORKSPACES).flatMap(workspace =>
      workspace.tabs
        .filter(tab => {
          const component = tab.component as { __asyncLoader?: unknown } | null;
          return (
            typeof component !== 'object' ||
            component === null ||
            typeof component.__asyncLoader !== 'function'
          );
        })
        .map(tab => `${workspace.path}:${tab.key}`)
    );
    expect(invalid).toEqual([]);
  });

  it('别名路由 redirect 目标必须是单引号字符串字面量，否则显式判红', () => {
    const literalSource = `const routes: RouteRecordRaw[] = [
      { path: 'purchase', permission: 'purchase:read' },
      { path: 'purchase-return', redirect: '/purchase?workspace_tab=returns' },
    ];
    createRouter(`;
    expect(parseRouterPermissions(literalSource)).toEqual({
      '/purchase': 'purchase:read',
      '/purchase-return': 'purchase:read',
    });

    const dynamicSource = literalSource.replace(
      "redirect: '/purchase?workspace_tab=returns'",
      'redirect: makeRedirect()'
    );
    expect(() => parseRouterPermissions(dynamicSource)).toThrow(
      /redirect 目标不是单引号字符串字面量/
    );
  });

  it('工作台深链按 pathname 进入角色守卫模型，查询参数不制造假拒绝', () => {
    const routePerms = parseRouterPermissions(
      readFrontendSource('src/router/index.ts'),
      readFrontendSource('src/config/workspaces.ts')
    );
    const adminReachable = deriveReachableRoutes(['*:*'], routePerms);
    const tabModules = TRAVERSAL_MODULES.filter(module => module.route.includes('?workspace_tab='));
    expect(tabModules.filter(module => !adminReachable.get(module.id))).toEqual([]);

    const supplierReachable = deriveReachableRoutes(['suppliers:read'], routePerms);
    expect(supplierReachable.get('supplier-tab-evaluation')).toBe(true);
    expect(supplierReachable.get('customer-tab-credit')).toBe(false);
  });

  it('权限派生缺失时显式判红，不能默认按可达放行', () => {
    expect(resolveDerivedReachability(new Map([['supplier', false]]), 'supplier')).toBe(false);
    expect(() => resolveDerivedReachability(new Map(), 'supplier')).toThrow(
      /模块 supplier 缺少权限派生结果/
    );
  });

  it('所有工作台主路径门控等于全部页签权限并集（/ap 保留九枚字面量）', () => {
    const permissions = parseRouterPermissions(
      readFrontendSource('src/router/index.ts'),
      readFrontendSource('src/config/workspaces.ts')
    );
    for (const workspace of Object.values(WORKSPACES)) {
      const gate = permissions[workspace.path];
      const normalizedGate = typeof gate === 'string' ? [gate] : gate;
      expect(normalizedGate, workspace.path).toEqual(workspaceEntryPermissions(workspace));
    }
    expect(permissions['/ap']).toHaveLength(9);
    expect(() => assertRoutePermissionsInSync(permissions)).not.toThrow();
  });

  it('权限基线只固定工作台入口，页签内容另按细粒度权限实测', () => {
    const accessMap: RoleAccessMap = {
      role: 'fixture',
      entries: [
        { route: '/supplier', derived: 'reachable', actual: 'reachable', match: true },
        {
          route: '/supplier?workspace_tab=evaluation',
          derived: 'reachable',
          actual: 'reachable',
          match: true,
        },
        {
          route: '/customer?workspace_tab=credit',
          derived: 'denied',
          actual: 'denied',
          match: true,
        },
      ],
      menuDiff: { unexpected: [], missing: [] },
      routerMissingRoutes: [],
      summary: { total: 3, match: 3, drift: 0 },
    };
    expect(currentReachableRoutes(accessMap)).toEqual(['/supplier']);
  });

  it('工作台深链按 tab 自身权限选择，无权页签回落到首有权页签', () => {
    const tabs = parseWorkspaceTabPermissions(readFrontendSource('src/config/workspaces.ts'));
    expect(Object.fromEntries(tabs['/production'])).toEqual({
      plan: ['production-orders:read'],
      capacity: ['capacity:read'],
      shortage: 'material-shortage:read',
      gantt: ['scheduling:read'],
      // 2027-01-01: production workspace gains an outsourcing tab
      outsourcing: ['outsourcing-orders:read', 'outsourcing-receipts:read'],
    });
    expect(
      resolveWorkspaceTabSelection('/production?workspace_tab=capacity', ['capacity:read'], tabs)
    ).toEqual({ allowedKeys: ['capacity'], activeKey: 'capacity' });
    expect(
      resolveWorkspaceTabSelection(
        '/production?workspace_tab=capacity',
        ['production-orders:read'],
        tabs
      )
    ).toEqual({ allowedKeys: ['plan'], activeKey: 'plan' });
    expect(resolveWorkspaceTabSelection('/production?workspace_tab=capacity', [], tabs)).toEqual({
      allowedKeys: [],
      activeKey: undefined,
    });
  });

  it('供应商权限模型保留数字页签键的源顺序与首个有权页签', () => {
    const tabs = parseWorkspaceTabPermissions(readFrontendSource('src/config/workspaces.ts'));
    expect(resolveWorkspaceTabSelection('/supplier', ['suppliers:read'], tabs)).toEqual({
      allowedKeys: ['profile', 'evaluation', '360'],
      activeKey: 'profile',
    });
    expect(
      resolveWorkspaceTabSelection('/supplier?workspace_tab=evaluation', ['suppliers:read'], tabs)
    ).toEqual({ allowedKeys: ['profile', 'evaluation', '360'], activeKey: 'evaluation' });
    expect(
      resolveWorkspaceTabSelection('/supplier?workspace_tab=360', ['suppliers:read'], tabs)
    ).toEqual({ allowedKeys: ['profile', 'evaluation', '360'], activeKey: '360' });
  });

  it('供应商工作台保留档案、评估与 360 三个能力', () => {
    const workspace = WORKSPACES['/supplier'];
    expect(workspace.tabs.map(tab => tab.key)).toEqual(['profile', 'evaluation', '360']);
    expect(workspaceEntryPermissions(workspace)).toEqual(['suppliers:read']);
  });

  it('Tab 按原细粒度权限过滤，不使用工作台并集放行', () => {
    const workspace = WORKSPACES['/supplier'];
    const visible = getVisibleWorkspaceTabs(
      workspace,
      permission => permission === 'suppliers:read'
    );
    expect(visible.map(tab => tab.key)).toEqual(['profile', 'evaluation', '360']);

    const denied = getVisibleWorkspaceTabs(workspace, () => false);
    expect(denied).toEqual([]);
  });

  it('非法或无权限深链回落到首个有权 Tab', () => {
    const workspace = WORKSPACES['/supplier'];
    expect(resolveWorkspaceTab(workspace, 'evaluation', () => true)?.key).toBe('evaluation');
    expect(resolveWorkspaceTab(workspace, 'missing', () => true)?.key).toBe('profile');
    expect(
      resolveWorkspaceTab(workspace, 'evaluation', permission => permission !== 'suppliers:read')
    ).toBeUndefined();
  });
});
