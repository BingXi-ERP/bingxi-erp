import { describe, expect, it } from 'vitest';
import {
  WORKSPACES,
  getVisibleWorkspaceTabs,
  resolveWorkspaceTab,
  workspaceEntryPermissions,
} from '@/config/workspaces';
import { LEGACY_ROUTE_RETIREMENTS } from '@/config/route-retirement';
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
import { collectLegacyNavigationReferences, readFrontendSource } from './route-source';

describe('业务工作台注册表', () => {
  it('全站收敛为 32 个业务工作台', () => {
    expect(Object.keys(WORKSPACES).sort()).toEqual(
      [
        '/advanced',
        '/ai-extend',
        '/ap',
        '/ar',
        '/bpm',
        '/business-trace',
        '/color-cards/list',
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
    expect(tabModules).toHaveLength(120);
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

  it('权限派生跟随保留 query 的迁移重定向字面量目标', () => {
    const source = `const routes: RouteRecordRaw[] = [
      { path: 'purchase-return', redirect: legacyRouteRedirect('/purchase?workspace_tab=returns'), permission: 'inventory:write' },
      { path: 'purchase', permission: 'purchase:read' },
    ];
    createRouter(`;
    expect(parseRouterPermissions(source)).toEqual({
      '/purchase-return': 'purchase:read',
      '/purchase': 'purchase:read',
    });

    const dynamicSource = source.replace(
      "legacyRouteRedirect('/purchase?workspace_tab=returns')",
      "makeRedirect('/purchase?workspace_tab=returns')"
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
      scheduling: ['scheduling:read'],
      gantt: ['scheduling:read'],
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

function routeObjectSource(source: string, routePath: string): string {
  const pathPattern = new RegExp(`path:\\s*['"]${routePath.slice(1)}['"]`);
  const pathMatch = pathPattern.exec(source);
  if (!pathMatch) return '';
  const start = source.lastIndexOf('{', pathMatch.index);
  let depth = 0;
  for (let index = start; index < source.length; index += 1) {
    if (source[index] === '{') depth += 1;
    if (source[index] === '}') depth -= 1;
    if (depth === 0) return source.slice(start, index + 1);
  }
  throw new Error(`路由 ${routePath} 对象未闭合`);
}

describe('旧路径下线台账', () => {
  it('业务源码导航不得继续指向已退役旧路径', () => {
    const references = collectLegacyNavigationReferences(
      LEGACY_ROUTE_RETIREMENTS.map(retirement => retirement.from)
    );
    expect(
      references.map(reference => `${reference.file}:${reference.line} -> ${reference.target}`)
    ).toEqual([]);
  });

  it('主线新增系统页纳入既有工作台并保留细粒度权限', () => {
    const routerSource = readFrontendSource('src/router/index.ts');
    expect(routeObjectSource(routerSource, '/system/payment-channels')).toContain(
      "title: i18n.global.t('paymentChannels.title')"
    );
    expect(LEGACY_ROUTE_RETIREMENTS).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          from: '/system/payment-channels',
          to: '/notification?workspace_tab=payment-channels',
          status: 'migrating',
        }),
        expect.objectContaining({
          from: '/system/number-rules',
          to: '/system-update?workspace_tab=number-rules',
          status: 'migrating',
        }),
      ])
    );
    expect(WORKSPACES['/notification'].tabs.find(tab => tab.key === 'payment-channels')).toEqual(
      expect.objectContaining({
        labelKey: 'layout.menu.paymentChannels',
        permissions: 'payment-channels:read',
      })
    );
    expect(WORKSPACES['/system-update'].tabs.find(tab => tab.key === 'number-rules')).toEqual(
      expect.objectContaining({
        labelKey: 'layout.menu.numberRules',
        permissions: 'number-rules:read',
      })
    );
  });

  it('供应商旧路径必须登记目标、批次与下线版本', () => {
    expect(LEGACY_ROUTE_RETIREMENTS).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          from: '/supplier-evaluation',
          to: '/supplier?workspace_tab=evaluation',
          batch: 'workspace-phase-1',
          retireVersion: '2026.12',
          status: 'migrating',
        }),
        expect.objectContaining({
          from: '/supplier-enhanced',
          to: '/supplier?workspace_tab=360',
          batch: 'workspace-phase-1',
          retireVersion: '2026.12',
          status: 'migrating',
        }),
      ])
    );
  });

  it('隐藏重定向保留业务 query，并用目标页签参数覆盖冲突值', async () => {
    const module = await import('@/config/route-retirement');
    const factory = (
      module as unknown as {
        legacyRouteRedirect?: (
          target: string
        ) => (to: {
          query: Record<string, string | string[] | null | undefined>;
          hash: string;
        }) => { path: string; query: Record<string, unknown>; hash: string };
      }
    ).legacyRouteRedirect;
    expect(factory).toBeTypeOf('function');

    const purchaseReturn = factory!('/purchase?workspace_tab=returns');
    expect(
      purchaseReturn({
        query: { fromInspection: '17', workspace_tab: 'inspections' },
        hash: '#items',
      })
    ).toEqual({
      path: '/purchase',
      query: { fromInspection: '17', workspace_tab: 'returns' },
      hash: '#items',
    });

    const arEnhanced = factory!('/ar?workspace_tab=reconciliation&tab=enhanced');
    expect(arEnhanced({ query: { tab: 'standard', customer_id: '23' }, hash: '' })).toEqual({
      path: '/ar',
      query: { tab: 'enhanced', customer_id: '23', workspace_tab: 'reconciliation' },
      hash: '',
    });
  });

  it('每条隐藏旧路径都使用保留 query 的重定向工厂', () => {
    const routerSource = readFrontendSource('src/router/index.ts');
    for (const retirement of LEGACY_ROUTE_RETIREMENTS) {
      expect(routeObjectSource(routerSource, retirement.from)).toContain(
        `redirect: legacyRouteRedirect('${retirement.to}')`
      );
    }
  });

  it('应收标准与增强对账旧深链迁入真实工作台并保留内层 enhanced 参数', () => {
    const routerSource = readFrontendSource('src/router/index.ts');
    expect(routeObjectSource(routerSource, '/ar-reconciliation')).toContain(
      "redirect: legacyRouteRedirect('/ar?workspace_tab=reconciliation')"
    );
    expect(routeObjectSource(routerSource, '/ar-reconciliation/enhanced')).toContain(
      "redirect: legacyRouteRedirect('/ar?workspace_tab=reconciliation&tab=enhanced')"
    );
    expect(WORKSPACES['/ar'].tabs.map(tab => tab.key)).toContain('reconciliation');
  });

  it('非工作台内层页签继续使用 tab，不能被外层参数迁移误改', () => {
    const routerSource = readFrontendSource('src/router/index.ts');
    expect(routeObjectSource(routerSource, '/bi/sales-analysis')).toContain(
      "redirect: '/sales-analysis?tab=bi'"
    );
  });

  it('每个台账旧路径都在 router 中注册为隐藏重定向', () => {
    const routerSource = readFrontendSource('src/router/index.ts');
    for (const retirement of LEGACY_ROUTE_RETIREMENTS) {
      const routeSource = routeObjectSource(routerSource, retirement.from);
      expect(routeSource, `${retirement.from} 必须存在于 router`).not.toBe('');
      expect(routeSource).toContain(`redirect: legacyRouteRedirect('${retirement.to}')`);
      expect(routeSource).toMatch(/hidden:\s*true/);
      expect(routeSource).not.toMatch(/\bcomponent:/);
    }
  });
});
