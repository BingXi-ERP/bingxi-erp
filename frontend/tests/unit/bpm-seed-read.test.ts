import { describe, expect, it } from 'vitest';
import { parseBpmSeedDefinitionPage, readBpmSeedDefinitions } from '../../e2e/bpm-seed-read';

describe('BPM 种子定义读取契约', () => {
  it('只把有效分页信封中的显式空集合视为不存在定义', () => {
    expect(
      parseBpmSeedDefinitionPage(
        { code: 200, data: { items: [], total: 0, page: 1, page_size: 50 } },
        1,
        50
      )
    ).toEqual({ items: [], total: 0, page: 1, page_size: 50 });
  });

  it('保留实体 code 用于幂等判断，不使用 process_key 别名覆盖', () => {
    const parsed = parseBpmSeedDefinitionPage(
      {
        code: 200,
        data: {
          items: [{ id: 71, code: 'sales_order_approval', process_key: 'wrong_alias' }],
          total: 1,
          page: 1,
          page_size: 50,
        },
      },
      1,
      50
    );
    expect(parsed.items).toEqual([{ id: 71, code: 'sales_order_approval' }]);
  });

  it.each([
    ['缺失响应', null],
    ['非 JSON 对象', '<html>Not Found</html>'],
    ['错误信封', { code: 'NOT_FOUND', message: 'not found' }],
    ['缺失 data', { code: 200 }],
    ['data 为空', { code: 200, data: null }],
    ['缺失 items', { code: 200, data: { total: 0, page: 1, page_size: 50 } }],
    ['旧列表键 list', { code: 200, data: { list: [], total: 0, page: 1, page_size: 50 } }],
    ['items 非数组', { code: 200, data: { items: {}, total: 0, page: 1, page_size: 50 } }],
  ])('%s 必须拒绝，不能降为空集合', (_label, body) => {
    expect(() => parseBpmSeedDefinitionPage(body, 1, 50)).toThrow();
  });

  it.each([
    ['缺失 total', undefined],
    ['字符串 total', '0'],
    ['负数 total', -1],
    ['非整数 total', 0.5],
    ['无限 total', Number.POSITIVE_INFINITY],
    ['非安全整数 total', Number.MAX_SAFE_INTEGER + 1],
  ])('%s 不能决定分页终点', (_label, total) => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        { code: 200, data: { items: [], total, page: 1, page_size: 50 } },
        1,
        50
      )
    ).toThrow();
  });

  it.each([
    ['返回错误页码', 2, 50],
    ['缺失页码', undefined, 50],
    ['字符串页码', '1', 50],
    ['返回错误每页条数', 1, 10],
    ['缺失每页条数', 1, undefined],
  ])('%s 不得继续补建定义', (_label, page, pageSize) => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        { code: 200, data: { items: [], total: 0, page, page_size: pageSize } },
        1,
        50
      )
    ).toThrow();
  });

  it.each([
    ['空行', null],
    ['缺失 code', { id: 71, process_key: 'sales_order_approval' }],
    ['空 code', { id: 71, code: '' }],
    ['纯空白 code', { id: 71, code: '  ' }],
    ['非字符串 code', { id: 71, code: 71 }],
    ['缺失 id', { code: 'sales_order_approval' }],
    ['无效 id', { id: 0, code: 'sales_order_approval' }],
  ])('%s 不能参与存在性判断', (_label, item) => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        { code: 200, data: { items: [item], total: 1, page: 1, page_size: 50 } },
        1,
        50
      )
    ).toThrow();
  });

  it('total 声明有定义但当前页丢行时拒绝，而非猜测不存在', () => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        { code: 200, data: { items: [], total: 1, page: 1, page_size: 50 } },
        1,
        50
      )
    ).toThrow();
  });

  it('正确接受第二页尾页，不把总数与本页条数混用', () => {
    expect(
      parseBpmSeedDefinitionPage(
        {
          code: 200,
          data: {
            items: [{ id: 71, code: 'sales_order_approval' }],
            total: 51,
            page: 2,
            page_size: 50,
          },
        },
        2,
        50
      )
    ).toEqual({
      items: [{ id: 71, code: 'sales_order_approval' }],
      total: 51,
      page: 2,
      page_size: 50,
    });
  });

  it('同一页重复 id 即使 code 不同也不能冒充完整定义集合', () => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        {
          code: 200,
          data: {
            items: [
              { id: 71, code: 'sales_order_approval' },
              { id: 71, code: 'quotation_approval' },
            ],
            total: 2,
            page: 1,
            page_size: 50,
          },
        },
        1,
        50
      )
    ).toThrow(/重复 id/);
  });

  it('同 code 不同 id 的版本记录按独立记录保留', () => {
    expect(
      parseBpmSeedDefinitionPage(
        {
          code: 200,
          data: {
            items: [
              { id: 71, code: 'sales_order_approval' },
              { id: 72, code: 'sales_order_approval' },
            ],
            total: 2,
            page: 1,
            page_size: 50,
          },
        },
        1,
        50
      ).items
    ).toEqual([
      { id: 71, code: 'sales_order_approval' },
      { id: 72, code: 'sales_order_approval' },
    ]);
  });

  it.each([
    ['本页超过 page_size', 1, 1, 3],
    ['尾页超过剩余 total', 2, 2, 3],
    ['空列表 total 却返回记录', 1, 50, 0],
  ])('%s 必须拒绝', (_label, page, pageSize, total) => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        {
          code: 200,
          data: {
            items: [
              { id: 71, code: 'sales_order_approval' },
              { id: 72, code: 'quotation_approval' },
            ],
            total,
            page,
            page_size: pageSize,
          },
        },
        page,
        pageSize
      )
    ).toThrow(/条数/);
  });

  it.each([
    [0, 50],
    [1.5, 50],
    [1, 0],
    [1, 101],
    [Number.MAX_SAFE_INTEGER, 50],
  ])('请求 page=%s page_size=%s 非法时拒绝', (page, pageSize) => {
    expect(() =>
      parseBpmSeedDefinitionPage(
        { code: 200, data: { items: [], total: 0, page, page_size: pageSize } },
        page,
        pageSize
      )
    ).toThrow(/请求非法/);
  });
});

/** 仅为单元测试提供传输边界输入，解析、翻页和错误传播均执行真实 reader。 */
function pageResponse(page: number, total: number, items: unknown[], pageSize = 2) {
  return {
    ok: () => true,
    status: () => 200,
    json: async () => ({ code: 200, data: { items, total, page, page_size: pageSize } }),
  };
}

describe('BPM 种子定义全页读取', () => {
  it('读完尾页才返回，后续页的已有定义不被漏掉，重复读取保持同一集合', async () => {
    const requests: number[][] = [];
    const fetchPage = async (page: number, pageSize: number) => {
      requests.push([page, pageSize]);
      if (page === 1) {
        return pageResponse(1, 3, [
          { id: 71, code: 'other_flow_a' },
          { id: 72, code: 'other_flow_b' },
        ]);
      }
      if (page === 2) {
        return pageResponse(2, 3, [{ id: 73, code: 'sales_order_approval' }]);
      }
      throw new Error(`不应请求尾页之后的第 ${page} 页`);
    };
    const first = await readBpmSeedDefinitions(fetchPage, 2);
    const second = await readBpmSeedDefinitions(fetchPage, 2);
    expect(first).toEqual([
      { id: 71, code: 'other_flow_a' },
      { id: 72, code: 'other_flow_b' },
      { id: 73, code: 'sales_order_approval' },
    ]);
    expect(second).toEqual(first);
    expect(first.some(item => item.code === 'sales_order_approval')).toBe(true);
    expect(requests).toEqual([
      [1, 2],
      [2, 2],
      [1, 2],
      [2, 2],
    ]);
  });

  it('有效空库只读一页并显式返回空集合', async () => {
    const requests: number[][] = [];
    const result = await readBpmSeedDefinitions(async (page, pageSize) => {
      requests.push([page, pageSize]);
      return pageResponse(page, 0, [], pageSize);
    });
    expect(result).toEqual([]);
    expect(requests).toEqual([[1, 50]]);
  });

  it.each([401, 403, 404, 500])('HTTP %s 不得被成功信封或空集合掩盖', async status => {
    let parsed = false;
    await expect(
      readBpmSeedDefinitions(async () => ({
        ok: () => false,
        status: () => status,
        json: async () => {
          parsed = true;
          return { code: 200, data: { items: [], total: 0, page: 1, page_size: 50 } };
        },
      }))
    ).rejects.toThrow(`HTTP ${status}`);
    expect(parsed).toBe(false);
  });

  it('HTTP 成功但响应不是 JSON 时拒绝', async () => {
    await expect(
      readBpmSeedDefinitions(async () => ({
        ok: () => true,
        status: () => 200,
        json: async () => {
          throw new SyntaxError('Unexpected token <');
        },
      }))
    ).rejects.toThrow(/第 1 页.*JSON/);
  });

  it('后续页请求失败时拒绝整次读取，不能返回首页的部分集合', async () => {
    const failure = new Error('第二页连接中断');
    const requests: number[] = [];
    await expect(
      readBpmSeedDefinitions(async page => {
        requests.push(page);
        if (page === 1) {
          return pageResponse(1, 3, [
            { id: 71, code: 'other_flow_a' },
            { id: 72, code: 'other_flow_b' },
          ]);
        }
        throw failure;
      }, 2)
    ).rejects.toBe(failure);
    expect(requests).toEqual([1, 2]);
  });

  it.each([
    [
      'total 变化',
      4,
      [
        { id: 73, code: 'sales_order_approval' },
        { id: 74, code: 'fourth' },
      ],
    ],
    ['跨页重复 id', 3, [{ id: 71, code: 'sales_order_approval' }]],
    ['尾页丢行', 3, []],
  ])('%s 时不得把部分集合用于补建', async (_label, total, items) => {
    await expect(
      readBpmSeedDefinitions(async page => {
        if (page === 1) {
          return pageResponse(1, 3, [
            { id: 71, code: 'other_flow_a' },
            { id: 72, code: 'other_flow_b' },
          ]);
        }
        return pageResponse(page, total, items);
      }, 2)
    ).rejects.toThrow();
  });
});
