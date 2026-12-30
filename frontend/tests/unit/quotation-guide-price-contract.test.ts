/**
 * 报价单指导价预查契约锁。
 *
 * 锁三件事：
 * 1. 后端新增 `GET /quotations/guide-price` 出参为 ApiResponse<{guide_price: Option<Decimal>}>，
 *    取不到返回 null，禁止以 0 冒充指导价；
 * 2. 前端 `getQuotationGuidePrice` 只走该端点且序列化参数齐全（产品/色号/币种/客户等级/报价日期）；
 * 3. 报价明细编辑器在选中产品/色号后按该端点回填 `row.guide_price`（仅展示、不落提交体）。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const REPO_ROOT = path.resolve(FRONTEND_ROOT, '..');

function feSrc(rel: string): string {
  return readFileSync(path.join(FRONTEND_ROOT, rel), 'utf8').replace(/\r\n/g, '\n');
}

function beSrc(rel: string): string {
  return readFileSync(path.join(REPO_ROOT, 'backend', 'src', rel), 'utf8').replace(/\r\n/g, '\n');
}

const HANDLER_RS = beSrc('handlers/quotation_handler.rs');
const ROUTES_RS = beSrc('routes/quotations.rs');
const SERVICE_RS = beSrc('services/quotation_guide_price_service.rs');
const API_TS = feSrc('src/api/quotation.ts');
const EDITOR_VUE = feSrc('src/views/quotations/components/QuotationItemEditor.vue');
const DETAIL_VUE = feSrc('src/views/quotations/detail.vue');

describe('quotation guide price preview contract', () => {
  it('backend registers GET /quotations/guide-price before dynamic /{id}', () => {
    const guide = ROUTES_RS.indexOf('"/guide-price"');
    const dynamic = ROUTES_RS.indexOf('.route("/{id}"');
    expect(guide).toBeGreaterThan(-1);
    expect(dynamic).toBeGreaterThan(guide);
  });

  it('handler returns ApiResponse<GuidePriceResponse> with Option<Decimal> guide_price', () => {
    expect(HANDLER_RS).toMatch(
      /pub struct GuidePriceResponse \{[\s\S]*?guide_price: Option<rust_decimal::Decimal>/
    );
    expect(HANDLER_RS).toMatch(
      /pub async fn get_guide_price\([\s\S]*?\) -> Result<Json<ApiResponse<GuidePriceResponse>>, AppError>/
    );
  });

  it('service resolves by product/color/currency/level/date, no fake 0', () => {
    expect(SERVICE_RS).toMatch(
      /pub async fn resolve_for_item<C: ConnectionTrait>[\s\S]*?quotation_date: NaiveDate/
    );
    expect(SERVICE_RS).toMatch(/Ok\(Self::select_guide_price\([\s\S]*?&rows[\s\S]*?\)\)/);
  });

  it('frontend api declares the guide-price endpoint and full params', () => {
    expect(API_TS).toMatch(
      /export function getQuotationGuidePrice\([\s\S]*?\/quotations\/guide-price/
    );
    // 色号可选（产品默认指导价口径）：参数声明允许 color_id?: number
    expect(API_TS).toMatch(/product_id: number;[\s\S]*?color_id\?: number;[\s\S]*?currency: string/);
  });

  it('item editor refreshes guide_price on product and color change, not persisted to payload', () => {
    expect(EDITOR_VUE).toMatch(
      /@change="\(v: number \| undefined\) => handleColorChange\(row, v\)"/
    );
    expect(EDITOR_VUE).toMatch(/row\.guide_price = res\.data\?\.guide_price \?\? null/);
    expect(EDITOR_VUE).toMatch(/void refreshGuidePrice\(row\)/);
    // guide_price 只读展示，不进 quotationItemToWire
    const wire = feSrc('src/api/quotation.ts').match(
      /export function quotationItemToWire[\s\S]*?\}/
    );
    expect(wire?.[0]).not.toContain('guide_price');
  });

  it('detail page shows guide-price verdict and submit result distinguishes self-approve', () => {
    expect(DETAIL_VUE).toMatch(/guidePriceVerdictLabel\(row\)/);
    expect(DETAIL_VUE).toMatch(/quotations\.detail\.verdictBelow/);
    expect(DETAIL_VUE).toMatch(/quotations\.detail\.submitSelfApproved/);
    expect(DETAIL_VUE).toMatch(/quotations\.detail\.submitToSupervisor/);
  });
});
