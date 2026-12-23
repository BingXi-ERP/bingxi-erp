/**
 * 通用状态展示文案：把后端落库 token（英文机器值）映射为 i18n 完整键路径。
 *
 * 后端状态 token 是写入方契约（DRAFT/pending/COMPLETED 等），中文化会破坏
 * 筛选与状态门；展示层必须经本映射取完整 labelKey，禁止 `{{ row.status }}`
 * 直出英文，也禁止 `t('prefix.' + status)` 动态拼接（check-i18n 无法静态
 * 校验动态键，拼错会把 key 本身显示给用户）。
 */
const STATUS_LABEL_KEYS: Record<string, string> = {
  draft: 'common.statusLabels.draft',
  DRAFT: 'common.statusLabels.draft',
  pending: 'common.statusLabels.pending',
  PENDING: 'common.statusLabels.pending',
  confirmed: 'common.statusLabels.confirmed',
  completed: 'common.statusLabels.completed',
  COMPLETED: 'common.statusLabels.completed',
  cancelled: 'common.statusLabels.cancelled',
  approved: 'common.statusLabels.approved',
  rejected: 'common.statusLabels.rejected',
  submitted: 'common.statusLabels.submitted',
  active: 'common.statusLabels.active',
  retired: 'common.statusLabels.retired',
  locked: 'common.statusLabels.locked',
  released: 'common.statusLabels.released',
  qualified: 'common.statusLabels.qualified',
  unqualified: 'common.statusLabels.unqualified',
  normal: 'common.statusLabels.normal',
  scrapped: 'common.statusLabels.scrapped',
  deleted: 'common.statusLabels.deleted',
  partial_received: 'common.statusLabels.partial_received',
  in_review: 'common.statusLabels.in_review',
  shipped: 'common.statusLabels.shipped',
  closed: 'common.statusLabels.closed',
  failed: 'common.statusLabels.failed',
};

/** 状态 token → 完整 i18n 键；未知 token 返回 unknown 键（不回显英文原文） */
export function statusLabelKey(status: string | null | undefined): string {
  if (!status) return 'common.statusLabels.unknown';
  return STATUS_LABEL_KEYS[status] ?? 'common.statusLabels.unknown';
}
