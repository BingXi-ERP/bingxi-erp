/**
 * 辅助接口权限前置门闸形态锁（页面加载不向无读权接口刷 403）。
 * 背景：多角色本职页的辅助取数（单位选项、公海池、币种、客户协作、用户候选、
 * 扫码历史）未按派生权限键门控，开页即发请求并被后端 403 拒绝，污染页面健康日志。
 * 功能：钉住每个已登记调用方在发辅助请求前先用 hasRoutePermission 判定派生键，
 * 且门闸源码位置先于对应请求；useTableApi 的总闸在无权限时也不发初始/分页/刷新请求。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内前端源码文本，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const SRC_ROOT = path.join(FRONTEND_ROOT, 'src');

/** 读仓库内源码并统一行尾为 LF：Windows 检出为 CRLF、CI 检出为 LF。 */
function readRepoSource(relPath: string): string {
  return readFileSync(path.join(SRC_ROOT, relPath), 'utf8').replace(/\r\n/g, '\n');
}

interface AuxCallSpec {
  file: string;
  key: string;
  call: string;
}

/** 辅助调用方 → 权限派生键 → 辅助请求调用文本 */
const AUX_CALL_SPECS: readonly AuxCallSpec[] = [
  { file: 'views/outsourcing/index.vue', key: 'units:read', call: 'getUnitOptions()' },
  { file: 'views/crm/assignment.vue', key: 'pool:read', call: 'getCustomerPoolList({' },
  { file: 'composables/useCurrencyFormat.ts', key: 'currencies:read', call: 'getCurrencyList()' },
  {
    file: 'views/currency/tabs/CurrencyListTab.vue',
    key: 'currencies:read',
    call: 'getCurrencyList()',
  },
  { file: 'views/ar/tabs/InvoiceTab.vue', key: 'currencies:read', call: 'getCurrencyList()' },
  {
    file: 'views/crm/opportunities/index.vue',
    key: 'currencies:read',
    call: 'getCurrencyList()',
  },
  { file: 'views/quotations/create.vue', key: 'currencies:read', call: 'getCurrencyList()' },
  { file: 'views/quotations/detail.vue', key: 'currencies:read', call: 'getCurrencyList()' },
  {
    file: 'views/sales/composables/useOrderCurrency.ts',
    key: 'currencies:read',
    call: 'getCurrencyList()',
  },
  {
    file: 'views/customer-collab/index.vue',
    key: 'contract-signatures:read',
    call: 'listSignedContracts()',
  },
  {
    file: 'views/customer-collab/index.vue',
    key: 'customer-shares:read',
    call: 'listCustomerShares()',
  },
  { file: 'views/crm/pool.vue', key: 'users:read', call: 'getUserList()' },
  {
    file: 'views/bpm/index.vue',
    key: 'users:read',
    call: 'getUserList({ page: 1, page_size: 200 })',
  },
  {
    file: 'views/bpm/approval/composables/useBpmApProc.ts',
    key: 'users:read',
    call: 'getUserList({ page: 1, page_size: 200 })',
  },
  {
    file: 'views/bpm/definitions/composables/useAssigneeSearch.ts',
    key: 'users:read',
    call: 'getUserList({',
  },
  {
    file: 'views/notification/index.vue',
    key: 'users:read',
    call: 'getUserList({ page: 1, page_size: 200 })',
  },
  {
    file: 'views/departments/index.vue',
    key: 'users:read',
    call: 'getUserList({ page: 1, page_size: 100 })',
  },
  {
    file: 'views/system/oa-announcements/index.vue',
    key: 'users:read',
    call: 'getUserList({ page: 1, page_size: 200 })',
  },
  {
    file: 'views/barcode-scanner/index.vue',
    key: 'history:read',
    call: "url: '/scanner/history'",
  },
];

const SOURCES = new Map<string, string>();
for (const spec of AUX_CALL_SPECS) {
  if (!SOURCES.has(spec.file)) SOURCES.set(spec.file, readRepoSource(spec.file));
}
const TABLE_API_SRC = readRepoSource('composables/useTableApi.ts');

describe('辅助接口权限前置门闸形态锁', () => {
  it.each(AUX_CALL_SPECS)('$file 在 $call 前以 $key 门控', ({ file, key, call }) => {
    const src = SOURCES.get(file)!;
    const guard = `hasRoutePermission('${key}', userStore.userInfo?.permissions || [])`;
    const guardIdx = src.indexOf(guard);
    const callIdx = src.indexOf(call);
    expect(src, `${file} 缺少 hasRoutePermission / useUserStore 导入`).toContain(
      "import { hasRoutePermission } from '@/utils/permissions';"
    );
    expect(src, `${file} 缺少 useUserStore 导入`).toContain(
      "import { useUserStore } from '@/store/user';"
    );
    expect(guardIdx, `${file} 缺少 ${guard}`).toBeGreaterThanOrEqual(0);
    expect(callIdx, `${file} 缺少 ${call}`).toBeGreaterThanOrEqual(0);
    expect(guardIdx, `${file} 的 ${key} 门闸必须先于 ${call}`).toBeLessThan(callIdx);
  });

  it('扫码历史经 useTableApi enabled 总闸传递并在无权限时静默跳过', () => {
    const src = SOURCES.get('views/barcode-scanner/index.vue')!;
    const gateIdx = src.indexOf('enabled: canReadHistory.value');
    const urlIdx = src.indexOf("url: '/scanner/history'");
    expect(urlIdx, '扫码历史表应绑定 /scanner/history').toBeGreaterThanOrEqual(0);
    expect(gateIdx, '扫码历史必须把权限门闸传入 useTableApi').toBeGreaterThan(urlIdx);
    expect(gateIdx - urlIdx, '门闸选项须紧邻 url 选项').toBeLessThan(200);
    expect(TABLE_API_SRC, 'useTableApi 须在 fetchData 内拦截未启用的取数').toContain(
      'if (!enabled) {'
    );
    expect(TABLE_API_SRC, 'useTableApi 初始加载须遵守 enabled').toContain('if (enabled) {');
  });

  it('检测力自证：拆掉门闸后判据必须失去命中', () => {
    const src = SOURCES.get('views/outsourcing/index.vue')!;
    const broken = src.replace(
      "if (!hasRoutePermission('units:read', userStore.userInfo?.permissions || [])) return;",
      'if (false) return;'
    );
    expect(broken).not.toBe(src);
    expect(
      broken.indexOf("hasRoutePermission('units:read', userStore.userInfo?.permissions || [])")
    ).toBe(-1);
  });
});
