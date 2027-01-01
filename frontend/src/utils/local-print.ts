/**
 * 本地浏览器打印工具（不经过服务器、不调用系统 lp 命令）。
 *
 * 用途：报价单 / 销售订单 / 销售合同 / 发货单等业务单据的打印入口，直接把排版好的
 * 打印文档 HTML 载入页面内隐藏 iframe，调用该 iframe 的 `window.print()` 交给本机
 * 浏览器打印。后端 print_service 仍保留模板 / 预览能力，但前端不再 POST /print-tasks
 * 触发服务器端 lp 命令。
 *
 * 约定：
 * - 不展开系统打印设置界面，不触碰主窗口，不触发服务器打印任务投递。
 * - 失败时给业务化中英提示（i18n），不抛出原始技术异常给调用方。
 * - 打印完成后清理 iframe，不残留 DOM。
 */
import { msg } from '@/utils/message';

/**
 * 打印选项
 */
export interface LocalPrintOptions {
  /** 打印任务名，用作打印文档标题与 iframe 无障碍标题（可选） */
  jobName?: string;
  /** 纸张方向（仅作为文档内 CSS 提示，浏览器打印对话框以用户选择为准） */
  orientation?: 'portrait' | 'landscape';
}

/**
 * 判断给定字符串是否已是完整 HTML 文档。
 */
function isFullDocument(html: string): boolean {
  return /<html[\s>]/i.test(html);
}

/** 转义文档标题中的特殊字符，避免破坏 HTML 结构。 */
function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

/**
 * 把业务打印内容包装为可打印的完整 HTML 文档。
 * 已是完整文档的直接透传；片段内容补全基础打印样式，保证隐藏 iframe 内排版稳定。
 */
function buildPrintDocument(html: string, options: LocalPrintOptions): string {
  if (isFullDocument(html)) {
    return html;
  }
  const direction = options.orientation === 'landscape' ? 'landscape' : 'portrait';
  const title = options.jobName ? escapeHtml(options.jobName) : 'Print';
  return [
    '<!DOCTYPE html>',
    '<html lang="zh-CN">',
    '<head>',
    '<meta charset="utf-8" />',
    '<meta name="viewport" content="width=device-width, initial-scale=1" />',
    `<title>${title}</title>`,
    `<style>@page { size: A4 ${direction}; margin: 12mm; } html, body { margin: 0; padding: 0; } body { font-size: 12px; }</style>`,
    '</head>',
    '<body>',
    html,
    '</body>',
    '</html>',
  ].join('\n');
}

/**
 * 把打印文档载入隐藏 iframe 并调用该 iframe 的 window.print()。
 *
 * @param html 打印文档 HTML（完整文档或内容片段均可）
 * @param options 打印选项（任务名、方向）
 * @returns 打印是否已成功交给浏览器打印对话框
 */
export async function printLocalHtml(
  html: string,
  options: LocalPrintOptions = {}
): Promise<boolean> {
  if (!html || !html.trim()) {
    msg.warning('noDataToPrint');
    return false;
  }

  const iframe = document.createElement('iframe');
  iframe.setAttribute('aria-hidden', 'true');
  iframe.setAttribute('title', options.jobName || 'local-print');
  iframe.style.cssText =
    'position:fixed;right:0;bottom:0;width:0;height:0;border:0;visibility:hidden;';
  document.body.appendChild(iframe);

  const documentHtml = buildPrintDocument(html, options);

  const cleanup = (): void => {
    if (iframe.parentNode) {
      iframe.parentNode.removeChild(iframe);
    }
  };

  try {
    const doc = iframe.contentDocument;
    if (!doc) {
      msg.error('printLocalFailed');
      cleanup();
      return false;
    }
    doc.open();
    doc.write(documentHtml);
    doc.close();

    // 等待文档载入完成再触发打印，避免内容未渲染导致空白页。
    await new Promise<void>(resolve => {
      if (doc.readyState === 'complete') {
        resolve();
        return;
      }
      iframe.onload = () => resolve();
      // 兜底：部分浏览器在 write 后未触发 load，超时后仍尝试打印。
      window.setTimeout(resolve, 800);
    });

    const printWindow = iframe.contentWindow;
    if (!printWindow) {
      msg.error('printLocalFailed');
      cleanup();
      return false;
    }

    // 交给浏览器打印对话框；不打开系统打印设置界面，不走服务器 lp。
    printWindow.print();
    msg.success('printLocalStarted');
    cleanup();
    return true;
  } catch {
    msg.error('printLocalFailed');
    cleanup();
    return false;
  }
}

/**
 * 业务化打印入口：传入单据名与打印文档 HTML，直接本地打印。
 * 适合报价 / 订单 / 合同 / 发货单等单据打印按钮直接调用。
 */
export async function printDocumentLocally(
  documentName: string,
  html: string,
  options: LocalPrintOptions = {}
): Promise<boolean> {
  return printLocalHtml(html, { jobName: documentName, ...options });
}
