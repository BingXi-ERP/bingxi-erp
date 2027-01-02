/**
 * IAM 角色变更审批「同意/不同意原因」闭环静态锁（C2）。
 * 功能：钉死 ① 审批弹窗拒绝时原因必填且以 comments 键提交（= 后端 ApproveRoleChangeRequest）；
 *       ② 详情弹窗结构化回显 approverN_comment/approverN_at/completed_at（= 实体列名）；
 *       ③ API 类型声明与后端实体列逐键对齐；④ 后端 reject 服务层存在原因必填校验；
 *       ⑤ 新增 i18n 键中英双侧齐全。
 * 调用方：vitest（tests/unit，CI vitest job）。入参：仅读仓库内源码文本，不执行组件。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const REPO_ROOT = path.resolve(FRONTEND_ROOT, '..');
const read = (p: string) =>
  readFileSync(path.join(FRONTEND_ROOT, p), 'utf8').replace(/\r\n/g, '\n');
const readRepo = (p: string) =>
  readFileSync(path.join(REPO_ROOT, p), 'utf8').replace(/\r\n/g, '\n');

const view = read('src/views/system-governance/index.vue');
const api = read('src/api/system-governance.ts');
const zh = read('src/locales/zh-CN.ts');
const en = read('src/locales/en-US.ts');
const service = readRepo('backend/src/services/role_change_approval_service.rs');

describe('IAM 角色变更审批原因闭环锁', () => {
  it('审批弹窗：拒绝原因必填，提交键名 comments 对齐后端 DTO', () => {
    expect(view).toMatch(/openApprovalDialog/);
    // 拒绝前本地拦截空原因（与后端同口径）
    expect(view).toMatch(/approvalAction\.value === 'reject' && comment === ''/);
    expect(view).toMatch(/rejectRoleChangeApproval\(id, \{ comments: comment \}\)/);
    // 同意也走同一弹窗可附意见（键名 comments）
    expect(view).toMatch(/approveRoleChangeL1\(id, \{ comments: comment \|\| undefined \}\)/);
    expect(view).toMatch(/approveRoleChangeL2\(id, \{ comments: comment \|\| undefined \}\)/);
    // 意见输入为 textarea，长度上限对齐列宽 VARCHAR(255)
    expect(view).toMatch(/v-model="approvalComment"[\s\S]*?type="textarea"[\s\S]*?maxlength="255"/);
  });

  it('详情弹窗结构化回显两级审批人/意见/时间（键名 = 实体列）', () => {
    for (const col of [
      'approver1_comment',
      'approver1_at',
      'approver2_comment',
      'approver2_at',
      'completed_at',
    ]) {
      expect(view, `详情回显缺少列 ${col}`).toContain(`detailCell('${col}')`);
    }
    // 审批人列按用户下拉富化名称回显（approverLabel），键名仍取实体列
    expect(view).toContain('approverLabel(roleChangeDetail.approver1_id)');
    expect(view).toContain('approverLabel(roleChangeDetail.approver2_id)');
    expect(view).toMatch(/roleChangeDetailVisible/);
  });

  it('API 类型 RoleChangeApproval 声明全部审批回显列', () => {
    const iface = api.slice(
      api.indexOf('export interface RoleChangeApproval '),
      api.indexOf('export interface RoleChangeApprovalQuery')
    );
    for (const key of [
      'approver1_id',
      'approver1_comment',
      'approver1_at',
      'approver2_id',
      'approver2_comment',
      'approver2_at',
      'status',
      'current_level',
      'completed_at',
      'created_at',
      'updated_at',
    ]) {
      expect(iface, `接口缺少键 ${key}`).toContain(`${key}:`);
    }
  });

  it('后端 reject 服务层存在原因必填与列宽校验（跨端同口径锁）', () => {
    expect(service).toMatch(/拒绝时必须填写原因/);
    expect(service).toMatch(/reason\.chars\(\)\.count\(\) > 255/);
    expect(service).toMatch(/active\.approver1_comment = Set\(Some\(reason\)\)/);
    expect(service).toMatch(/active\.approver2_comment = Set\(Some\(reason\)\)/);
  });

  it('新增 i18n 键中英双侧齐全', () => {
    for (const key of [
      "approver1: '一级审批人'",
      "approver1Comment: '一级审批意见'",
      "approver2At: '二级审批时间'",
      "completedAt: '完成时间'",
      "roleChangeDetail: '审批单据详情'",
      "approveL1Title: '一级审批通过'",
      "approvalCommentPlaceholder: '选填，同意时可附审批意见'",
      "rejectCommentPlaceholder: '必填，说明不同意的原因'",
      "confirmCancelApproval: '确认撤销该审批单？'",
      "approverWithName: '{name}（ID：{id}）'",
    ]) {
      expect(zh, `zh-CN 缺少键 ${key}`).toContain(key);
    }
    for (const key of [
      "approver1: 'L1 Approver'",
      "approver1Comment: 'L1 Approval Comment'",
      "approver2At: 'L2 Approval Time'",
      "completedAt: 'Completed At'",
      "roleChangeDetail: 'Approval Detail'",
      "approveL1Title: 'Approve (Level 1)'",
      "approvalCommentPlaceholder: 'Optional comment when approving'",
      "rejectCommentPlaceholder: 'Required: explain why this is rejected'",
      "confirmCancelApproval: 'Cancel this approval request?'",
      "approverWithName: '{name} (ID: {id})'",
    ]) {
      expect(en, `en-US 缺少键 ${key}`).toContain(key);
    }
  });
});
