/**
 * prdFmts.ts - 生产管理格式化工具
 * 任务编号: P14 批 2 I-3 （拆分原 production/index.vue）
 * 提供状态文本格式化等纯函数
 * 行为完全保持一致（仅结构重构）
 *
 * 状态词表与标签/颜色映射统一由 utils/production-stage-status.ts 单源维护
 * （历史 8 态 + 外发 17 态），本文件只做转发，避免列表/详情各自硬编码。
 */
import { getStageStatusLabel, getStageStatusType } from '@/utils/production-stage-status';

export type TagType = 'primary' | 'success' | 'warning' | 'info' | 'danger';

/**
 * 生产订订单文本；状态机之外的取值告警后原样显示，
 * 不静默套用默认文案（那会把脏数据伪装成正常状态）
 */
export const getStatusLabel = (status: string): string => getStageStatusLabel(status);

/** 状态对应的 el-tag 配色（词表内状态均为具体配色，未知状态已由词表工具回退 info） */
export const getStatusType = (status: string): TagType => getStageStatusType(status) as TagType;
