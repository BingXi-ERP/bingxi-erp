import { test, expect } from '../diagnose-fixture';
import {
  APP_ERROR_CODES,
  apiCallExpectFail,
  apiCallRaw,
  ensureTestEntities,
  failureCode,
  genCode,
  genDyeLotNo,
  getCtx,
  getRoleCredential,
  loginInIsolatedContext,
  pickDyeableWarehouse,
  seedDyedPieceChain,
} from './helpers';
import { pickListArray } from './ui-helpers';

interface PieceRow {
  id: number;
  piece_no: string;
  piece_type: string;
  status: string;
  color_no: string | null;
  dye_lot_no: string | null;
  batch_no: string;
  product_id: number;
  warehouse_id: number;
  length: number | string;
}

interface PiecePageResponse {
  items?: unknown;
  total?: number;
  page?: number;
  page_size?: number;
}

type PieceQuery = Record<string, string | number>;

function piecesPath(params: PieceQuery): string {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    query.set(key, String(value));
  }
  return `/inventory/pieces?${query.toString()}`;
}

async function fetchPiecePage(page: import('@playwright/test').Page, params: PieceQuery) {
  const response = await apiCallRaw<PiecePageResponse>(page, 'GET', piecesPath(params));
  const items = pickListArray<Record<string, unknown>>(
    response,
    'items',
    `GET ${piecesPath(params)}`
  ) as unknown as PieceRow[];
  expect(typeof response.total, `GET ${piecesPath(params)} 必须返回 total`).toBe('number');
  expect(typeof response.page, `GET ${piecesPath(params)} 必须返回 page`).toBe('number');
  expect(typeof response.page_size, `GET ${piecesPath(params)} 必须返回 page_size`).toBe('number');
  return {
    items,
    total: Number(response.total),
    page: Number(response.page),
    pageSize: Number(response.page_size),
  };
}

test.describe('匹号列表：数据范围 × 精确筛选 × 分页 total 同源（真实后端链路）', () => {
  test('admin(all) 可见按缸号/批次筛出的 3 匹，salesperson(self) 不可见且 total=0', async ({
    page,
    browser,
  }) => {
    // 全程只请求真实 /api/v1/erp/inventory/pieces；不 mock、不 page.route、不拦截网络。
    await ensureTestEntities(page);
    const ctx = getCtx();
    expect(ctx.productIds.length, '基础产品夹具未就绪').toBeGreaterThan(0);
    expect(ctx.supplierId, '染色委外夹具 supplierId 未就绪').toBeGreaterThan(0);

    const warehouse = await pickDyeableWarehouse(page);
    const dyeLotNo = genDyeLotNo();
    const colorNo = genCode('E2EDSCLR');
    const seeded = await seedDyedPieceChain(page, {
      productId: ctx.productIds[0],
      warehouseId: warehouse.id,
      colorNo,
      dyeLotNo,
      pieceCount: 3,
      lengthPerPieceMeters: 120,
      context: 'PIECEISOPAGE',
    });
    expect(seeded.length, '真实委外染色链应生成 3 匹染色匹').toBe(3);

    const exactFilter = {
      dye_lot_no: dyeLotNo,
      batch_no: dyeLotNo,
      piece_type: 'dyed',
      status: 'AVAILABLE',
      warehouse_id: warehouse.id,
      product_id: ctx.productIds[0],
    };

    const expectedById = new Map(seeded.map(piece => [piece.id, piece]));
    const first = await fetchPiecePage(page, { ...exactFilter, page: 1, page_size: 2 });
    expect(first.total, 'admin(all) 按缸号+批次+状态筛选的 total 应为 3').toBe(3);
    expect(first.items.length, '第一页 page_size=2 应返回 2 条').toBe(2);

    const second = await fetchPiecePage(page, { ...exactFilter, page: 2, page_size: 2 });
    expect(second.total, '第二页 total 必须与第一页同源').toBe(3);
    expect(second.items.length, '第二页应返回剩余 1 条').toBe(1);

    const beyond = await fetchPiecePage(page, { ...exactFilter, page: 3, page_size: 2 });
    expect(beyond.total, '越界页 total 仍应来自同一已过滤集合').toBe(3);
    expect(beyond.items.length, '越界页不应返回重复行').toBe(0);

    const paged = [...first.items, ...second.items];
    const pagedIds = paged.map(row => row.id);
    expect(new Set(pagedIds).size, '两页不得出现重复匹号行').toBe(pagedIds.length);
    expect(pagedIds.sort((a, b) => a - b)).toEqual(
      seeded.map(piece => piece.id).sort((a, b) => a - b)
    );

    for (const row of paged) {
      const expected = expectedById.get(row.id);
      expect(expected, `分页行 ${row.id} 必须来自本轮真实染色链`).toBeDefined();
      expect(row.piece_no, `匹 ${row.id} 匹号必须逐字符回读`).toBe(expected?.piece_no);
      expect(row.batch_no, `匹 ${row.id} 批次必须等于缸号`).toBe(dyeLotNo);
      expect(row.dye_lot_no, `匹 ${row.id} 缸号必须逐字符回读`).toBe(dyeLotNo);
      expect(row.color_no, `匹 ${row.id} 色号必须逐字符回读`).toBe(colorNo);
      expect(row.piece_type, `匹 ${row.id} 类型必须为染色匹`).toBe('dyed');
      expect(row.status, `匹 ${row.id} 状态必须使用后端大写词表`).toBe('AVAILABLE');
      expect(row.product_id, `匹 ${row.id} 产品 ID 必须精确`).toBe(ctx.productIds[0]);
      expect(row.warehouse_id, `匹 ${row.id} 仓库 ID 必须精确`).toBe(warehouse.id);
      expect(Number(row.length), `匹 ${row.id} 米数必须为 120`).toBe(120);
    }

    const salesCredential = getRoleCredential('salesperson');
    expect(
      salesCredential,
      'salesperson 角色凭证未就绪，不能把 setup 缺陷伪装成隔离通过'
    ).not.toBeNull();
    if (!salesCredential) return;

    const salesSession = await loginInIsolatedContext(
      browser,
      salesCredential.username,
      salesCredential.password
    );
    try {
      const selfResult = await fetchPiecePage(salesSession.page, {
        ...exactFilter,
        page: 1,
        page_size: 100,
      });
      expect(selfResult.items.length, 'salesperson(self) 不得看到 admin 拥有的匹').toBe(0);
      expect(selfResult.total, 'salesperson(self) 的 total 必须与可见行同口径为 0').toBe(0);
    } finally {
      await salesSession.close();
    }
  });

  test('分页参数越界由后端收敛到合法边界，total 仍来自同一筛选集合', async ({ page }) => {
    const clamped = await fetchPiecePage(page, { page: 5000, page_size: 500 });
    expect(clamped.page, 'page 超过 1000 必须由后端收敛到 1000').toBe(1000);
    expect(clamped.pageSize, 'page_size 超过 100 必须由后端收敛到 100').toBe(100);
    expect(Array.isArray(clamped.items), '收敛后仍应返回 items 数组').toBe(true);
    expect(clamped.items.length, '收敛后每页不得超过 100 条').toBeLessThanOrEqual(100);
  });

  test('匹号状态过滤只接受后端权威词表，非法状态必须 400 VALIDATION_ERROR', async ({ page }) => {
    const allowedStatuses = ['AVAILABLE', 'RESERVED', 'SHIPPED', 'DEFECT', 'UNAVAILABLE', 'SAMPLE'];
    for (const status of allowedStatuses) {
      const result = await fetchPiecePage(page, { status, page: 1, page_size: 1 });
      expect(typeof result.total, `合法状态 ${status} 必须由后端返回 total，不能靠前端词表猜`).toBe(
        'number'
      );
    }

    const illegal = await apiCallExpectFail(
      page,
      'GET',
      piecesPath({ status: 'IN_PROGRESS', page: 1, page_size: 1 })
    );
    expect(illegal.status, '非法状态不得静默返回空 200').toBe(400);
    expect(failureCode(illegal), '非法状态必须返回统一错误信封的 VALIDATION_ERROR 机器码').toBe(
      APP_ERROR_CODES.VALIDATION_ERROR
    );
  });
});
