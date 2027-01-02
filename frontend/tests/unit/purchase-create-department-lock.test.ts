/**
 * 采购新建对话框部门自动填入契约锁。
 * 功能：pin 住部门列的口径——始终只读、按登录账号部门自动填入且在表单重置竞态后重挂、
 * 账号无部门时业务化提示且禁止手选，详情弹窗回显部门。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内前端源码与双语文案，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const load = (rel: string) =>
  readFileSync(path.join(FRONTEND_ROOT, rel), 'utf8').replace(/\r\n/g, '\n');

const DIALOG = load('src/views/purchase/components/PurchaseCreateDialog.vue');
const VIEW_DIALOG = load('src/views/purchase/components/PurchaseViewDialog.vue');
const ZH = load('src/locales/zh-CN.ts');
const EN = load('src/locales/en-US.ts');

describe('采购新建对话框：部门按登录账号自动填入且只读', () => {
  it('部门下拉无条件禁用，不再随账号有无部门放开手选', () => {
    // 旧写法 :disabled="departmentLocked" 在有部门时锁死、无部门时放开手选，与口径不符
    expect(DIALOG).not.toContain(':disabled="departmentLocked"');
    const deptSelect = DIALOG.slice(
      DIALOG.indexOf('prop="department_id"'),
      DIALOG.indexOf('</el-form-item>', DIALOG.indexOf('prop="department_id"'))
    );
    expect(deptSelect).toMatch(/v-model="localForm\.department_id"\s*\n\s*disabled\s*\n/);
  });

  it('部门取值源为登录会话用户（userStore.userInfo.department_id），非表单字段', () => {
    expect(DIALOG).toMatch(/userStore\.userInfo\?\.department_id \?\? null/);
  });

  it('自动填入在弹窗打开与父表单重置两条路径都重挂，重置竞态不再把部门清空', () => {
    // 打开弹窗路径
    const modelValueWatch = DIALOG.slice(
      DIALOG.indexOf('watch(\n  () => props.modelValue'),
      DIALOG.indexOf('{ immediate: true }')
    );
    expect(modelValueWatch).toContain('applyAccountDepartment()');
    // handleCreate 同 tick 用 defaultForm（部门空）替换父表单时，deepClone 后立即重挂
    const formWatch = DIALOG.slice(
      DIALOG.indexOf('watch(\n  () => props.form'),
      DIALOG.indexOf(
        'nextTick(() => {\n      syncing = false;',
        DIALOG.indexOf('watch(\n  () => props.form')
      )
    );
    expect(formWatch).toContain('applyAccountDepartment()');
    // 刷新首屏 /auth/me 异步补全、部门晚到时也要回填
    expect(DIALOG).toMatch(/watch\(\s*currentDepartmentId,\s*applyAccountDepartment\s*\)/);
  });

  it('账号无部门时展示业务化提示且字段保持禁用', () => {
    expect(DIALOG).toContain('v-if="!hasAccountDepartment"');
    expect(DIALOG).toContain("t('purchase.createDlg.departmentNoAccountHint')");
    expect(ZH).toMatch(/departmentNoAccountHint:\s*'当前账号未分配部门/);
    expect(EN).toContain('departmentNoAccountHint');
  });

  it('详情弹窗回显部门（department_name 与建单自动填入同源）', () => {
    expect(VIEW_DIALOG).toContain("t('purchase.viewDlg.department')");
    expect(VIEW_DIALOG).toContain('data.department_name');
  });

  it('部门校验文案为业务口径（不可选部门），双语文案对称', () => {
    expect(ZH).toMatch(/departmentRequired: '部门按登录账号自动带入/);
    expect(EN).toMatch(
      /departmentRequired:\s*'Department is auto-filled from the logged-in account/
    );
  });
});
