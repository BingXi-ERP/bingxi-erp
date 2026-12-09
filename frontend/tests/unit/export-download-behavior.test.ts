/**
 * 导出下载行为契约锁。
 * 功能：钉住 utils/export.ts 的两条真实缺陷修复——
 *   1) revokeObjectURL 不得与 a.click() 同步（同步撤销会让浏览器未消费 blob URL 前失效，
 *      表现为「提示导出成功但没有任何文件落到磁盘」）；
 *   2) 空 blob / JSON 错误信封不得假报导出成功。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取源码文本，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const SRC = readFileSync(path.join(FRONTEND_ROOT, 'src/utils/export.ts'), 'utf8').replace(
  /\r\n/g,
  '\n'
);

const triggerBlock = () => {
  const s = SRC.indexOf('function triggerBlobDownload');
  expect(s, '缺少 triggerBlobDownload').toBeGreaterThanOrEqual(0);
  return SRC.slice(s, SRC.indexOf('\n}', s) + 2);
};

describe('导出下载行为契约锁', () => {
  it('revokeObjectURL 与 click 异步错开（不在 click 后同步撤销）', () => {
    const block = triggerBlock();
    // 必须是延迟撤销：click 之后经 setTimeout 再 revoke
    expect(block).toMatch(/link\.click\(\)/);
    expect(block).toMatch(/setTimeout\(\s*\(\)\s*=>\s*URL\.revokeObjectURL\(url\)/);
    // 不允许 click 之后立刻同步 revoke（回归即判红）
    const clickIdx = block.indexOf('link.click()');
    const revokeIdx = block.indexOf('URL.revokeObjectURL(url)');
    expect(revokeIdx).toBeGreaterThan(clickIdx);
    const between = block.slice(clickIdx, revokeIdx);
    expect(between, 'revoke 必须经 setTimeout 延迟，不得同步紧跟 click').toMatch(/setTimeout/);
  });

  it('空 blob 或 JSON 错误信封不假报导出成功', () => {
    // exportFromBackend 与 downloadExportWithToken 两条路径都要有校验
    const occurrences = SRC.match(
      /blob\.size === 0 \|\| contentType\.includes\('application\/json'\)/g
    );
    expect(occurrences?.length ?? 0, '两条导出路径都需空/JSON 校验').toBe(2);
    // 校验失败必须抛错（进入 catch 报错），而不是继续 triggerBlobDownload
    expect(SRC).toMatch(/throw new Error\(detail \|\| msg\.translate\('exportFailed'\)\)/);
  });

  it('下载统一收敛：新增页面不得散落 createObjectURL 自研下载', () => {
    const srcDir = path.join(FRONTEND_ROOT, 'src');
    // 允许 createObjectURL 的白名单：统一底座、api 层响应注释、api 层 save 函数、附件预览
    const allowed = new Set([
      'src/utils/export.ts',
      'src/api/import-template.ts',
      'src/views/supplier/enhanced/index.vue',
      // 以下 api 文件只在注释里说明「返回 blob，前端 createObjectURL 下载」，无实际调用
      'src/api/audit.ts',
      'src/api/crm.ts',
      'src/api/purchase-contract.ts',
      'src/api/ap.ts',
      'src/api/ar.ts',
      'src/api/inventory-transfer.ts',
      'src/api/request.ts',
    ]);
    const files = readdirSync(srcDir, { recursive: true })
      .filter(f => typeof f === 'string' && /\.(vue|ts)$/.test(f))
      .map(f => f.replace(/\\/g, '/'));
    const offenders: string[] = [];
    for (const rel of files) {
      if (allowed.has('src/' + rel)) continue;
      const content = readFileSync(path.join(srcDir, rel), 'utf8');
      // 只看真实调用（有 .createObjectURL( 且后面跟 URL/Blob 构造），忽略纯注释行
      const lines = content.split(/\r?\n/);
      for (const line of lines) {
        const trimmed = line.trim();
        if (trimmed.startsWith('*') || trimmed.startsWith('//')) continue;
        if (/createObjectURL\s*\(/.test(line)) {
          offenders.push('src/' + rel);
          break;
        }
      }
    }
    expect(offenders, '下载必须走 triggerBlobDownload，禁止散落 createObjectURL').toEqual([]);
  });
});
