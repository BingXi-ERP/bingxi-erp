/**
 * 全局错误提示标记（纯叶子模块，不依赖 router / i18n / axios）。
 *
 * 拦截器（request.ts）在对外显统一错误提示后，会在 error 对象上打
 * `GLOBAL_ERROR_SHOWN` 标记；组件 catch 用 `isGlobalErrorShown` 判断是否已被
 * 全局提示过，从而抑制重复 toast。本模块零 app 依赖，可安全被单测局部 mock
 * 环境下的组件直接 import，避免把 router/index.ts、vue-i18n 拽进组件 import 图。
 */

export const GLOBAL_ERROR_SHOWN = '__globalErrorShown';

/** 响应应拦截器已对该错误外显统一提示；上层 catch 应据此抑制重复 toast（错误本身仍上抛）。 */
export function isGlobalErrorShown(error: unknown): boolean {
  return (
    typeof error === 'object' &&
    error !== null &&
    (error as Record<string, unknown>)[GLOBAL_ERROR_SHOWN] === true
  );
}
