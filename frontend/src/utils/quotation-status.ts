import type { QuotationStatus } from '@/api/quotation';

/** Matches the cancellation lifecycle: converted and cancelled quotations have no action. */
export function canCancelQuotation(status: QuotationStatus): boolean {
  return ['draft', 'pending_approval', 'approved', 'rejected', 'expired'].includes(status);
}

/**
 * 报价单状态的单一映射源。
 *
 * 状态取值与后端报价状态词表一一对应；此前文案硬编码中文（QUOTATION_STATUS_LABELS）
 * 直接在列表/详情渲染，英文模式残留中文。改为 i18n 键路径，渲染处用 t() 取值，
 * 与 sales-status 范式一致。新增状态必须补全键，由 Record 类型保证。
 */

/** i18n 文案键（locales 的 quotations.statusLabels.*） */
export const QUOTATION_STATUS_LABEL_KEYS: Record<QuotationStatus, string> = {
  draft: 'quotations.statusLabels.draft',
  pending_approval: 'quotations.statusLabels.pending_approval',
  approved: 'quotations.statusLabels.approved',
  rejected: 'quotations.statusLabels.rejected',
  expired: 'quotations.statusLabels.expired',
  converted: 'quotations.statusLabels.converted',
  cancelled: 'quotations.statusLabels.cancelled',
};
