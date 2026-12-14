/**
 * Playwright 网络观察工具集
 *
 * 设计原则（E2E 真实数据强制 IR）：本文件**不提供任何响应伪造/mock 能力**。
 * 一切断言基于真实后端响应；请求观察走 `response` 事件监听，不安装 route 拦截。
 *
 * 历史背景：早期版本曾提供 mockApiError / mockApiSuccess / mockNetworkFailure /
 * simulateSlowNetwork / mockOnce 等伪造工具，违反「真实后端、真数据库」契约且
 * 全仓零真实调用（仅遗留注释引用），已整体删除。
 */
import type { BrowserContext, Page, Response } from '@playwright/test';

/**
 * 项目统一 API 响应结构（与后端 AppError 脱敏响应一致）
 */
export interface ApiResponse<T = unknown> {
  code: number | string;
  message: string;
  data: T | null;
  timestamp?: string;
}

/**
 * 将 Playwright URL glob 转为 RegExp，用于响应事件观察器按 urlPattern 过滤。
 * 支持 `**`（跨任意字符，含 `/`）与 `*`（匹配单段内非 `/` 字符）。
 */
function globToRegExp(glob: string): RegExp {
  let re = '';
  for (let i = 0; i < glob.length; i++) {
    const c = glob[i];
    if (c === '*') {
      if (glob[i + 1] === '*') {
        re += '.*';
        i++;
        // 折叠 `**/` 的前导分隔符，避免要求 URL 必带该斜杠
        if (glob[i + 1] === '/') i++;
      } else {
        re += '[^/]*';
      }
    } else {
      re += c.replace(/[.+?^${}()|[\]\\]/g, '\\$&');
    }
  }
  return new RegExp(`^${re}$`);
}

/**
 * 网络请求观察器（爬虫/RPA 类：记录请求与响应供断言）
 *
 * 使用场景：
 * - 验证前端是否发起了预期的 API 请求（如点击按钮后触发的请求）
 * - 验证请求参数是否正确（如分页参数、过滤条件）
 * - 爬虫类场景：批量收集接口响应数据
 *
 * 实现说明（去 route 拦截）：
 * 原实现用 `context.route(pattern, handler)`，handler 内 `await route.fetch()` 再
 * `await route.fulfill({ response })` 记录响应。`route.fetch()` 会让被观察的请求再次
 * 经过本 pattern 的同一 route handler（Playwright 文档：fetch 仍受其它拦截器影响），
 * 于是同一个 route 被两次处理 → `route.fulfill: Route is already handled!`。
 * 现改为纯 `response` 事件监听记录真实响应：观察器不再安装任何 route 拦截，
 * 请求直达真实后端，每条响应只被记录一次，彻底消除重复处理，同时仍满足
 * urlPattern 过滤、status/body 采集与「停止后不再增长」的既有断言。
 *
 * @example
 * const observer = observeRequests(page, SALES_ORDERS_GLOB)
 * await page.click('button:has-text("查询")')
 * const requests = await observer.collect()
 * expect(requests.length).toBeGreaterThan(0)
 */
export class RequestObserver {
  context: BrowserContext | Page;
  urlPattern: string;
  requests: Array<{
    url: string;
    method: string;
    status: number;
    body: string | null;
  }> = [];
  private matcher: RegExp;
  private handler: ((response: Response) => void) | null = null;

  constructor(context: BrowserContext | Page, urlPattern: string) {
    this.context = context;
    this.urlPattern = urlPattern;
    this.matcher = globToRegExp(urlPattern);
  }

  /**
   * 启动观察：注册 response 监听，放行请求至真实后端并记录响应（不拦截、不 fulfill）
   */
  async start(): Promise<void> {
    if (this.handler) return;
    this.handler = (response: Response) => {
      const url = response.url();
      if (!this.matcher.test(url)) return;
      const request = response.request();
      const record = {
        url,
        method: request.method(),
        status: response.status(),
        body: null as string | null,
      };
      this.requests.push(record);
      // body 为尽力采集：断言只用 url/method/status，响应体读取失败不影响记录，
      // 但读取本身要留痕，不静默丢弃异常。
      response
        .text()
        .then(text => {
          record.body = text;
        })
        .catch(e => {
          console.warn(`[E2E] observeRequests 读取响应体失败 ${url}: ${(e as Error).message}`);
        });
    };
    this.context.on('response', this.handler);
  }

  /**
   * 收集已观察到的请求记录
   */
  async collect(): Promise<typeof this.requests> {
    // 等待一个微任务周期，确保所有 pending 响应回调完成入列
    await new Promise(resolve => setTimeout(resolve, 100));
    return [...this.requests];
  }

  /**
   * 停止观察（移除 response 监听）
   */
  async stop(): Promise<void> {
    if (this.handler) {
      this.context.off('response', this.handler);
      this.handler = null;
    }
  }
}

/**
 * 创建网络请求观察器（便捷工厂函数）
 */
export function observeRequests(
  context: BrowserContext | Page,
  urlPattern: string
): RequestObserver {
  return new RequestObserver(context, urlPattern);
}
