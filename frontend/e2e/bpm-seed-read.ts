/**
 * BPM 种子定义的严格读取边界：完整读完分页后才允许判断是否补建。
 * 响应遵循 bpm_definition_handler 的 ApiResponse<PaginatedResponse>，幂等键使用实体 code。
 * HTTP、JSON、分页或行契约错误一律抛出，不把读取失败降级成空集合。
 */

export interface BpmSeedDefinitionLite {
  id: number;
  code: string;
}

export interface BpmSeedDefinitionPage {
  items: BpmSeedDefinitionLite[];
  total: number;
  page: number;
  page_size: number;
}

/** 与 Playwright APIResponse 的读取方法兼容，不依赖完整浏览器运行环境。 */
interface BpmSeedPageResponse {
  ok(): boolean;
  status(): number;
  json(): Promise<unknown>;
}

/** 与 bpm_process_definition_service::list_process_definitions 的 clamp 上限一致。 */
const MAX_PAGE_SIZE = 100;

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const isSafeNonNegativeInteger = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;

const isPositiveSafeInteger = (value: unknown): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value > 0;

/** 校验请求页码、页宽和偏移，禁止页码钳制或数值溢出污染完整性判断。 */
function validatePageRequest(page: number, pageSize: number): void {
  if (
    !isPositiveSafeInteger(page) ||
    !isPositiveSafeInteger(pageSize) ||
    pageSize > MAX_PAGE_SIZE ||
    !Number.isSafeInteger((page - 1) * pageSize)
  ) {
    throw new Error(
      `BPM 定义列表读取请求非法：page=${page} page_size=${pageSize}（须为正安全整数、page_size≤${MAX_PAGE_SIZE} 且偏移不溢出）`
    );
  }
}

/** 解析真实分页信封，页码、页宽及逐页条数必须与请求和 total 严格一致。 */
export function parseBpmSeedDefinitionPage(
  body: unknown,
  requestedPage: number,
  requestedPageSize: number
): BpmSeedDefinitionPage {
  validatePageRequest(requestedPage, requestedPageSize);
  if (!isRecord(body)) {
    throw new Error('BPM 定义列表读取失败：响应体不是 JSON 对象');
  }
  if (body.code !== 200) {
    throw new Error(`BPM 定义列表读取失败：信封 code=${String(body.code)}，非成功响应不得当空列表`);
  }
  const data = body.data;
  if (!isRecord(data)) {
    throw new Error('BPM 定义列表读取失败：信封缺失 data 分页载荷');
  }
  if (!Array.isArray(data.items)) {
    throw new Error('BPM 定义列表读取失败：data.items 缺失或非数组');
  }
  if (!isSafeNonNegativeInteger(data.total)) {
    throw new Error('BPM 定义列表读取失败：data.total 缺失或不是非负安全整数');
  }
  if (data.page !== requestedPage || data.page_size !== requestedPageSize) {
    throw new Error(
      `BPM 定义列表读取失败：响应 page=${String(data.page)} page_size=${String(data.page_size)} 与请求 page=${requestedPage} page_size=${requestedPageSize} 不一致`
    );
  }

  const pageStart = (requestedPage - 1) * requestedPageSize;
  const expectedCount = Math.min(requestedPageSize, Math.max(0, data.total - pageStart));
  if (data.items.length !== expectedCount) {
    throw new Error(
      `BPM 定义列表读取失败：第 ${requestedPage} 页条数 ${data.items.length} 与预期 ${expectedCount} 不一致（total=${data.total}）`
    );
  }

  const items: BpmSeedDefinitionLite[] = [];
  const seenIds = new Set<number>();
  for (const item of data.items) {
    if (!isRecord(item)) {
      throw new Error('BPM 定义列表读取失败：items 中出现非对象行');
    }
    if (!isPositiveSafeInteger(item.id)) {
      throw new Error(`BPM 定义列表读取失败：行 id 非正安全整数（${String(item.id)}）`);
    }
    if (typeof item.code !== 'string' || item.code.trim() === '') {
      throw new Error('BPM 定义列表读取失败：行缺实体真源键 code，不接受 process_key 别名兜底');
    }
    // 版本记录可以共享 code，但同一实体 id 在一页内只能出现一次。
    if (seenIds.has(item.id)) {
      throw new Error(`BPM 定义列表读取失败：同页重复 id=${item.id}`);
    }
    seenIds.add(item.id);
    items.push({ id: item.id, code: item.code });
  }

  return { items, total: data.total, page: requestedPage, page_size: requestedPageSize };
}

/**
 * 顺序读完全部定义；任一页失败、total 漂移或实体跨页重复均拒绝整次读取。
 * fetchPage 只负责按指定页码发真实 GET，返回原始响应，不能吞错或预先拆掉信封。
 */
export async function readBpmSeedDefinitions(
  fetchPage: (page: number, pageSize: number) => Promise<BpmSeedPageResponse>,
  pageSize = 50
): Promise<BpmSeedDefinitionLite[]> {
  validatePageRequest(1, pageSize);
  const definitions: BpmSeedDefinitionLite[] = [];
  const seenIds = new Set<number>();
  let expectedTotal: number | undefined;
  for (let page = 1; ; page++) {
    const response = await fetchPage(page, pageSize);
    if (!response.ok()) {
      throw new Error(`BPM 定义列表读取失败：第 ${page} 页 HTTP ${response.status()}`);
    }
    let body: unknown;
    try {
      body = await response.json();
    } catch (error) {
      throw new Error(`BPM 定义列表读取失败：第 ${page} 页 JSON 解析失败：${String(error)}`);
    }
    const parsed = parseBpmSeedDefinitionPage(body, page, pageSize);
    if (expectedTotal === undefined) expectedTotal = parsed.total;
    if (parsed.total !== expectedTotal) {
      throw new Error(
        `BPM 定义列表读取失败：第 ${page} 页 total 从 ${expectedTotal} 变为 ${parsed.total}，不能据部分集合补建`
      );
    }
    for (const item of parsed.items) {
      if (seenIds.has(item.id)) {
        throw new Error(`BPM 定义列表读取失败：跨页重复 id=${item.id}，存在分页漂移`);
      }
      seenIds.add(item.id);
      definitions.push(item);
    }
    if (definitions.length === expectedTotal) return definitions;
  }
}
