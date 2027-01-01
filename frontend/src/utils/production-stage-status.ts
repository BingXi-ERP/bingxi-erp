import { i18n } from '@/i18n';
import { logger } from '@/utils/logger';

/**
 * 生产订单外发工序状态词表（17 态）单一映射源。
 *
 * 取值与后端 `backend/models/src/status/production.rs::outsourcing_stage` 逐字一致
 * （全大写下划线，VARCHAR(20) 内），中/英文案经 `production.stageStatus.*` 同源渲染，
 * 状态标签标签文案与配色取自同一表项，禁止再在组件内另写一套状态字符串或颜色。
 *
 * 状态机口径（可跳步/回退，留痕以审计日志为准，不虚构未落库字段）：
 * 待发坯 → 已发坯 → 织造中 → 待染色 → 染色中 → 染色完成 → 待定型 → 定型中 →
 * 定型完成 → 待验布 → 验布中 → 验布完成 → 待入库 → 已入库 → 已完成；
 * 已暂停、已取消为任意环节的中断态。
 *
 * 生产订单现存 8 态（草稿/待审批/已审批/已拒绝/已排产/生产中/已完成/已取消）属历史
 * 写库值，并入同一张映射表（标签与颜色同源），避免列表、详情、甘特各自硬编码。
 */
export type ProductionStageStatusTagType =
  '' | 'primary' | 'success' | 'warning' | 'info' | 'danger';

export interface ProductionStageStatusMeta {
  labelKey: string;
  type: ProductionStageStatusTagType;
  colorKey: string;
}

/** 17 态外发工序状态（词表 + 标签 + 颜色，三处同源） */
export const OUTSOURCING_STAGE_STATUS = {
  PENDING_ISSUE: {
    labelKey: 'production.stageStatus.pendingIssue',
    type: 'info',
    colorKey: 'pending',
  },
  ISSUED: {
    labelKey: 'production.stageStatus.issued',
    type: 'warning',
    colorKey: 'approved',
  },
  WEAVING: {
    labelKey: 'production.stageStatus.weaving',
    type: 'primary',
    colorKey: 'active',
  },
  PENDING_DYEING: {
    labelKey: 'production.stageStatus.pendingDyeing',
    type: 'info',
    colorKey: 'pending',
  },
  DYEING: {
    labelKey: 'production.stageStatus.dyeing',
    type: 'primary',
    colorKey: 'active',
  },
  DYEING_DONE: {
    labelKey: 'production.stageStatus.dyeingDone',
    type: 'success',
    colorKey: 'success',
  },
  PENDING_SETTING: {
    labelKey: 'production.stageStatus.pendingSetting',
    type: 'info',
    colorKey: 'pending',
  },
  SETTING: {
    labelKey: 'production.stageStatus.setting',
    type: 'primary',
    colorKey: 'active',
  },
  SETTING_DONE: {
    labelKey: 'production.stageStatus.settingDone',
    type: 'success',
    colorKey: 'success',
  },
  PENDING_INSPECTION: {
    labelKey: 'production.stageStatus.pendingInspection',
    type: 'info',
    colorKey: 'pending',
  },
  INSPECTING: {
    labelKey: 'production.stageStatus.inspecting',
    type: 'primary',
    colorKey: 'active',
  },
  INSPECTION_DONE: {
    labelKey: 'production.stageStatus.inspectionDone',
    type: 'success',
    colorKey: 'success',
  },
  PENDING_WAREHOUSE: {
    labelKey: 'production.stageStatus.pendingWarehouse',
    type: 'info',
    colorKey: 'pending',
  },
  WAREHOUSED: {
    labelKey: 'production.stageStatus.warehoused',
    type: 'warning',
    colorKey: 'shipped',
  },
  COMPLETED: {
    labelKey: 'production.stageStatus.completed',
    type: 'success',
    colorKey: 'success',
  },
  PAUSED: {
    labelKey: 'production.stageStatus.paused',
    type: 'warning',
    colorKey: 'warning',
  },
  CANCELLED: {
    labelKey: 'production.stageStatus.cancelled',
    type: 'info',
    colorKey: 'danger',
  },
} as const satisfies Record<string, ProductionStageStatusMeta>;

/** 17 态外发工序顺序（甘特/留痕时间线按此顺序展示，允许跳步与回退） */
export const OUTSOURCING_STAGE_FLOW_ORDER: (keyof typeof OUTSOURCING_STAGE_STATUS)[] = [
  'PENDING_ISSUE',
  'ISSUED',
  'WEAVING',
  'PENDING_DYEING',
  'DYEING',
  'DYEING_DONE',
  'PENDING_SETTING',
  'SETTING',
  'SETTING_DONE',
  'PENDING_INSPECTION',
  'INSPECTING',
  'INSPECTION_DONE',
  'PENDING_WAREHOUSE',
  'WAREHOUSED',
  'COMPLETED',
];

/** 生产订单历史 8 态（沿用既有 DB 值，标签与颜色并入同一映射） */
export const PRODUCTION_LEGACY_STATUS = {
  DRAFT: {
    labelKey: 'production.status.draft',
    type: 'info',
    colorKey: 'draft',
  },
  PENDING_APPROVAL: {
    labelKey: 'production.status.pendingApproval',
    type: 'warning',
    colorKey: 'pending',
  },
  APPROVED: {
    labelKey: 'production.status.approved',
    type: 'primary',
    colorKey: 'approved',
  },
  REJECTED: {
    labelKey: 'production.status.rejected',
    type: 'danger',
    colorKey: 'danger',
  },
  SCHEDULED: {
    labelKey: 'production.status.scheduled',
    type: 'warning',
    colorKey: 'warning',
  },
  IN_PROGRESS: {
    labelKey: 'production.status.inProgress',
    type: 'primary',
    colorKey: 'active',
  },
  COMPLETED: {
    labelKey: 'production.status.completed',
    type: 'success',
    colorKey: 'success',
  },
  CANCELLED: {
    labelKey: 'production.status.cancelled',
    type: 'info',
    colorKey: 'danger',
  },
} as const satisfies Record<string, ProductionStageStatusMeta>;

/**
 * 生产订订单全量映射（历史 8 态 + 外发 17 态）。
 * 列表筛选、状态标签、详情、甘特、留痕均取此表，未知取值告警后原样显示，
 * 不静默套用默认文案（避免把脏数据伪装成正常状态）。
 */
export const PRODUCTION_ORDER_STATUS: Record<string, ProductionStageStatusMeta> = {
  ...PRODUCTION_LEGACY_STATUS,
  ...OUTSOURCING_STAGE_STATUS,
};

/** 全部合法状态值（筛选下拉/状态机校验取此列表） */
export const PRODUCTION_ORDER_STATUS_VALUES: string[] = Object.keys(PRODUCTION_ORDER_STATUS);

/** 全部合法状态值（按外发流程顺序排列，未知值置后） */
export const OUTSOURCING_STAGE_STATUS_VALUES: (keyof typeof OUTSOURCING_STAGE_STATUS)[] =
  OUTSOURCING_STAGE_FLOW_ORDER.concat(['PAUSED', 'CANCELLED']);

/** 状态 → 映射项；不在词表内返回 undefined */
export function getStageStatusMeta(status: string): ProductionStageStatusMeta | undefined {
  return PRODUCTION_ORDER_STATUS[status];
}

/** 状态标签文案（中/英由 i18n 同源解析） */
export function getStageStatusLabel(status: string): string {
  const meta = getStageStatusMeta(status);
  if (!meta) {
    logger.warn(i18n.global.t('production.stageStatus.unknownLabel', { status }));
    return status;
  }
  return i18n.global.t(meta.labelKey);
}

/** 状态对应的 el-tag 配色类型 */
export function getStageStatusType(status: string): ProductionStageStatusTagType {
  const meta = getStageStatusMeta(status);
  if (!meta) {
    logger.warn(i18n.global.t('production.stageStatus.unknownType', { status }));
    return 'info';
  }
  return meta.type;
}

/** 状态对应的 StatusTag 颜色键（绑定 --bx-state-* 语义 token） */
export function getStageStatusColorKey(status: string): string {
  return getStageStatusMeta(status)?.colorKey ?? 'neutral';
}
