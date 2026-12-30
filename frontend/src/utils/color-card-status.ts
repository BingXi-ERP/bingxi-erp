import { logger } from '@/utils/logger';

/**
 * 色卡状态的单一映射源。
 *
 * 词表与后端 models/status/wage_energy_chemical_business.rs::color_card
 * 及 DB CHECK chk_color_card_status 逐项一致（全小写）。
 * 历史值 active 按迁移口径等价 draft，仅在归一化入口转换，不进入词表；
 * 其余未知 token 记错误日志并抛错，禁止在界面露出空白或裸枚举。
 */
export const COLOR_CARD_STATUS_TOKENS = [
  'draft',
  'issued',
  'received',
  'used',
  'expired',
  'archived',
  'lost',
] as const;

export type ColorCardStatusToken = (typeof COLOR_CARD_STATUS_TOKENS)[number];

/** Element Plus el-tag 类型（与 list/detail 既有配色一致，'' 为 el-tag 默认色） */
export type ColorCardTagType = '' | 'success' | 'warning' | 'info' | 'primary' | 'danger';

export const COLOR_CARD_STATUS_LABEL_KEYS: Record<ColorCardStatusToken, string> = {
  draft: 'colorCards.cardStatus.draft',
  issued: 'colorCards.cardStatus.issued',
  received: 'colorCards.cardStatus.received',
  used: 'colorCards.cardStatus.used',
  expired: 'colorCards.cardStatus.expired',
  archived: 'colorCards.cardStatus.archived',
  lost: 'colorCards.cardStatus.lost',
};

export const COLOR_CARD_STATUS_TAG_TYPES: Record<ColorCardStatusToken, ColorCardTagType> = {
  draft: 'info',
  issued: 'warning',
  received: '',
  used: 'success',
  expired: 'info',
  archived: 'info',
  lost: 'danger',
};

/** 数据尚未加载时返回 undefined，由调用方渲染空标签；未知 token 抛错 */
export function normalizeColorCardStatus(
  status: string | undefined | null
): ColorCardStatusToken | undefined {
  if (status === undefined || status === null || status === '') return undefined;
  if (status === 'active') return 'draft';
  if ((COLOR_CARD_STATUS_TOKENS as readonly string[]).includes(status)) {
    return status as ColorCardStatusToken;
  }
  const message = `Unrecognized color card status token: ${status}`;
  logger.error(message, { status });
  throw new Error(message);
}

export function colorCardStatusLabelKey(status: string | undefined | null): string | undefined {
  const normalized = normalizeColorCardStatus(status);
  return normalized ? COLOR_CARD_STATUS_LABEL_KEYS[normalized] : undefined;
}

export function colorCardStatusTagType(status: string | undefined | null): ColorCardTagType {
  const normalized = normalizeColorCardStatus(status);
  return normalized ? COLOR_CARD_STATUS_TAG_TYPES[normalized] : 'info';
}
