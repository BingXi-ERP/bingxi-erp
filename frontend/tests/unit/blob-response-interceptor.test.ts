/**
 * Blob 响应拦截器归一化契约锁。
 * 功能：钉住 request.ts 响应拦截器对 blob 响应必须返回 Blob 本体（而非整个 AxiosResponse），
 * 否则 10+ 个声明 Promise<Blob> 的导出函数把 {data,headers,status} 当 Blob 传给
 * createObjectURL，表现为「提示导出成功但没有任何文件落盘」。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取源码文本，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const SRC = readFileSync(path.join(FRONTEND_ROOT, 'src/api/request.ts'), 'utf8').replace(
  /\r\n/g,
  '\n'
);

describe('Blob 响应归一化契约锁', () => {
  it('blob 响应返回 data 本体，不返回整个 AxiosResponse', () => {
    const s = SRC.indexOf("response.config.responseType === 'blob'");
    expect(s, '缺少 blob 响应分支').toBeGreaterThanOrEqual(0);
    const block = SRC.slice(s, SRC.indexOf('\n        }', s));
    expect(block).toMatch(/return response\.data as unknown as AxiosResponse/);
    // 回归判据：不得返回整个 response（那会让调用方把信封当 Blob）
    expect(block).not.toMatch(/return response;/);
  });
});
