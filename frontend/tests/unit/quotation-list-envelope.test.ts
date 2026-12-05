/**
 * 报价列表分页信封静态契约锁。
 *
 * 锁定三件事：后端 list_quotations 出参必须是全局 PaginatedResponse{items,total,page,page_size}；
 * 前端 api 声明必须是 ApiResponse<PaginatedResponse<QuotationResponseDto>>；
 * 列表页必须只对 items 键取数且启用 strictListKey，禁止旧 list 键兜底。
 * 同时锁定 E2E 非空断言必须直接读 data.items。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const REPO_ROOT = path.resolve(FRONTEND_ROOT, '..');

function readRepoSource(absPath: string): string {
  return readFileSync(absPath, 'utf8').replace(/\r\n/g, '\n');
}

function feSrc(rel: string): string {
  return readRepoSource(path.join(FRONTEND_ROOT, rel));
}

function beSrc(rel: string): string {
  return readRepoSource(path.join(REPO_ROOT, 'backend', 'src', rel));
}

const HANDLER_RS = beSrc('handlers/quotation_handler.rs');
const API_TS = feSrc('src/api/quotation.ts');
const LIST_VUE = feSrc('src/views/quotations/list.vue');
const E2E_TS = readRepoSource(
  path.join(REPO_ROOT, 'frontend', 'e2e', 'quotations', '01-create.spec.ts')
);

describe('quotation list envelope', () => {
  it('backend list_quotations returns global PaginatedResponse with items', () => {
    expect(
      HANDLER_RS,
      'list_quotations 出参必须是 ApiResponse<PaginatedResponse<QuotationResponseDto>>'
    ).toMatch(
      /pub async fn list_quotations\([\s\S]*?\) -> Result<Json<ApiResponse<PaginatedResponse<QuotationResponseDto>>>, AppError>/
    );
    expect(HANDLER_RS, '自定义 ListQuotationsResponse 旧信封不得回潮').not.toMatch(
      /pub struct ListQuotationsResponse/
    );
  });

  it('frontend api declares only the global items envelope', () => {
    expect(
      API_TS,
      'getQuotationList 出参必须是 ApiResponse<PaginatedResponse<QuotationResponseDto>>'
    ).toMatch(
      /export function getQuotationList\([\s\S]*?Promise<ApiResponse<PaginatedResponse<QuotationResponseDto>>>/
    );
    expect(API_TS, 'api 层不得再声明 list 键').not.toMatch(/list:\s*QuotationResponseDto\[\]/);
  });

  it('list page reads only items with strict key and no multi-key fallback', () => {
    expect(LIST_VUE, '列表页必须钉 listKey: items').toMatch(/listKey:\s*'items'/);
    expect(LIST_VUE, '列表页必须启用 strictListKey').toMatch(/strictListKey:\s*true/);
    expect(LIST_VUE, '客户下拉不得再用 payload?.list 兜底').not.toMatch(/payload\?\.list/);
    expect(LIST_VUE, '到期弹窗不得再用 d?.list 兜底').not.toMatch(/\bd\?\.list\b/);
  });

  it('E2E asserts data.items non-empty and rejects legacy list key', () => {
    expect(E2E_TS, 'E2E 必须直接读 data.items').toMatch(/payload\?\.data\?\.items/);
    expect(E2E_TS, 'E2E 必须断言列表非空').toMatch(
      /payload\.data\.items\.length[^\n]*toBeGreaterThan\(0\)/
    );
    expect(E2E_TS, 'E2E 必须断言旧 list 键不存在').toMatch(
      /payload\?\.data\?\.list[^\n]*toBeUndefined/
    );
  });
});
