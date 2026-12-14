import { describe, it, expect } from 'vitest';
import {
  LEAD_STATUSES,
  OPPORTUNITY_STAGES,
  normalizeLeadStatus,
  normalizeOpportunityStage,
  leadStatusLabelKey,
  leadStatusTagType,
  opportunityStageLabelKey,
  opportunityStageTagType,
} from '@/utils/crm-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger', 'primary'];

describe('crm-status 线索状态与商机阶段纯函数', () => {
  it('线索词表非空且无重复', () => {
    expect(LEAD_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(LEAD_STATUSES).size).toBe(LEAD_STATUSES.length);
  });

  it('商机阶段词表非空、无重复且全大写', () => {
    expect(OPPORTUNITY_STAGES.length).toBeGreaterThan(0);
    expect(new Set(OPPORTUNITY_STAGES).size).toBe(OPPORTUNITY_STAGES.length);
    for (const s of OPPORTUNITY_STAGES) expect(s).toBe(s.toUpperCase());
  });

  it('线索 normalize 对全部词表值恒等返回', () => {
    for (const s of LEAD_STATUSES) expect(normalizeLeadStatus(s)).toBe(s);
  });

  it('线索 normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeLeadStatus(null)).toBeUndefined();
    expect(normalizeLeadStatus(undefined)).toBeUndefined();
    expect(normalizeLeadStatus('')).toBeUndefined();
  });

  it('线索 normalize 对未知 token 与大小写变体抛错', () => {
    expect(() => normalizeLeadStatus('__bogus__')).toThrow();
    expect(() => normalizeLeadStatus('NEW')).toThrow();
  });

  it('线索 labelKey 覆盖全部词表值且落在 crmLeads.leadStatus 命名空间', () => {
    for (const s of LEAD_STATUSES) {
      const key = leadStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('crmLeads.leadStatus.')).toBe(true);
    }
  });

  it('线索 labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(leadStatusLabelKey(undefined)).toBe('common.statusUnknown');
    expect(leadStatusTagType(undefined)).toBe('info');
  });

  it('线索 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of LEAD_STATUSES) expect(TAG_TYPES).toContain(leadStatusTagType(s));
  });

  it('商机阶段 normalize 对全部词表值恒等返回', () => {
    for (const s of OPPORTUNITY_STAGES) expect(normalizeOpportunityStage(s)).toBe(s);
  });

  it('商机阶段 normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeOpportunityStage(null)).toBeUndefined();
    expect(normalizeOpportunityStage(undefined)).toBeUndefined();
    expect(normalizeOpportunityStage('')).toBeUndefined();
  });

  it('商机阶段 normalize 对未知 token 与小写变体抛错', () => {
    expect(() => normalizeOpportunityStage('__bogus__')).toThrow();
    expect(() => normalizeOpportunityStage('proposal')).toThrow();
  });

  it('商机阶段 labelKey 覆盖全部词表值且落在 crmOpportunities.stageLabels 命名空间', () => {
    for (const s of OPPORTUNITY_STAGES) {
      const key = opportunityStageLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('crmOpportunities.stageLabels.')).toBe(true);
    }
  });

  it('商机阶段 labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(opportunityStageLabelKey(null)).toBe('common.statusUnknown');
    expect(opportunityStageTagType(null)).toBe('info');
  });

  it('商机阶段 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of OPPORTUNITY_STAGES) {
      expect(TAG_TYPES).toContain(opportunityStageTagType(s));
    }
  });
});
