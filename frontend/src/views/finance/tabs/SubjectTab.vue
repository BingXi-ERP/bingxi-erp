<!--
  SubjectTab.vue - 会计科目 Tab
  来源：原 finance/index.vue 中 科目管理 tab 内容
  拆分日期：2026-06-15 B3-2
-->
<template>
  <div class="subject-tab">
    <div class="page-header">
      <h2 class="page-title">{{ t('finance.subjectTab.pageTitle') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="openSubjectDialog()">
          <el-icon><Plus /></el-icon>
          {{ t('finance.subjectTab.buttonNewSubject') }}
        </el-button>
        <!-- 打印入口只把本页已读到的科目行交给浏览器本地打印，不落后端打印端点，门控取读面键；
             导出走 GET /subjects/export，权限键按该路径段派生为 subjects:export -->
        <el-button v-permission="PERMISSIONS.SUBJECT_READ" @click="handlePrintSubjects">
          <el-icon><Printer /></el-icon>
          {{ t('finance.subjectTab.buttonPrint') }}
        </el-button>
        <el-button v-permission="PERMISSIONS.SUBJECT_EXPORT" @click="handleExportSubjects">
          <el-icon><Download /></el-icon>
          {{ t('finance.subjectTab.buttonExport') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover">
      <!-- 手机端：科目树改单列卡片，按 level 缩进体现层级 -->
      <section v-if="isPhone" v-loading="subjectLoading" class="subject-mobile">
        <ul class="card-list" :aria-label="t('finance.subjectTab.ariaLabel')">
          <li v-for="(row, index) in flatSubjects" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('finance.subjectTab.columnName') }}</dt>
                <dd :style="{ 'padding-left': `${(row.level ?? 1) * 8}px` }">{{ row.name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.subjectTab.columnCode') }}</dt>
                <dd>{{ row.code }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.subjectTab.columnCategory') }}</dt>
                <dd>
                  <el-tag size="small">{{ getCategoryLabel(categoryOf(row.code)) }}</el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.subjectTab.columnDirection') }}</dt>
                <dd>
                  <el-tag
                    v-if="row.balance_direction"
                    :type="isDebitDirection(row.balance_direction) ? 'success' : 'danger'"
                    size="small"
                  >
                    {{ getDirectionLabel(row.balance_direction) }}
                  </el-tag>
                  <span v-else>-</span>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.subjectTab.columnLevel') }}</dt>
                <dd>{{ row.level }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.subjectTab.columnIsLeaf') }}</dt>
                <dd>
                  <el-tag :type="!row.children?.length ? 'success' : 'info'" size="small">
                    {{
                      !row.children?.length
                        ? t('finance.subjectTab.yes')
                        : t('finance.subjectTab.no')
                    }}
                  </el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('common.status') }}</dt>
                <dd>
                  <el-tag :type="row.status === 'active' ? 'success' : 'info'" size="small">
                    {{
                      row.status === 'active'
                        ? t('finance.subjectTab.statusActive')
                        : t('finance.subjectTab.statusInactive')
                    }}
                  </el-tag>
                </dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button
                v-permission="PERMISSIONS.SUBJECT_UPDATE"
                type="primary"
                @click="openSubjectDialog(row)"
              >
                {{ t('common.edit') }}
              </el-button>
              <el-button
                v-permission="PERMISSIONS.SUBJECT_DELETE"
                type="danger"
                @click="deleteSubject(row)"
              >
                {{ t('common.delete') }}
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="subjectLoading"
        :data="subjects"
        stripe
        row-key="id"
        default-expand-all
        :aria-label="t('finance.subjectTab.ariaLabel')"
      >
        <el-table-column prop="code" :label="t('finance.subjectTab.columnCode')" width="120" />
        <el-table-column prop="name" :label="t('finance.subjectTab.columnName')" min-width="200" />
        <el-table-column
          prop="category"
          :label="t('finance.subjectTab.columnCategory')"
          width="100"
        >
          <template #default="{ row }">
            <el-tag size="small">{{ getCategoryLabel(categoryOf(row.code)) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="balance_direction"
          :label="t('finance.subjectTab.columnDirection')"
          width="100"
        >
          <template #default="{ row }">
            <!-- 词表外值/空值原样呈现，不并入借贷任一（DB 可空且存量含中文借/贷，见 api/finance.ts 注释） -->
            <el-tag
              v-if="row.balance_direction"
              :type="isDebitDirection(row.balance_direction) ? 'success' : 'danger'"
              size="small"
            >
              {{ getDirectionLabel(row.balance_direction) }}
            </el-tag>
            <span v-else>-</span>
          </template>
        </el-table-column>
        <el-table-column
          prop="level"
          :label="t('finance.subjectTab.columnLevel')"
          width="80"
          align="center"
        />
        <el-table-column :label="t('finance.subjectTab.columnIsLeaf')" width="80" align="center">
          <!-- 后端 /subjects/tree 不输出 is_leaf；叶子=该节点无 children（与 useVchr 叶子判定同源） -->
          <template #default="{ row }">
            <el-tag :type="!row.children?.length ? 'success' : 'info'" size="small">
              {{ !row.children?.length ? t('finance.subjectTab.yes') : t('finance.subjectTab.no') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('finance.subjectTab.columnStatus')"
          width="80"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="row.status === 'active' ? 'success' : 'info'" size="small">
              {{
                row.status === 'active'
                  ? t('finance.subjectTab.statusActive')
                  : t('finance.subjectTab.statusInactive')
              }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('finance.subjectTab.columnAction')" width="150" fixed="right">
          <template #default="{ row }">
            <!-- 编辑/删除面的权限键按 PUT 与 DELETE /subjects/{id} 的路径段派生为 subjects 资源 -->
            <el-button
              v-permission="PERMISSIONS.SUBJECT_UPDATE"
              type="primary"
              link
              size="small"
              @click="openSubjectDialog(row)"
              >{{ t('finance.subjectTab.buttonEdit') }}</el-button
            >
            <el-button
              v-permission="PERMISSIONS.SUBJECT_DELETE"
              type="danger"
              link
              size="small"
              @click="deleteSubject(row)"
              >{{ t('finance.subjectTab.buttonDelete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog
      v-model="subjectDialogVisible"
      :title="
        subjectForm.id
          ? t('finance.subjectTab.dialogTitleEdit')
          : t('finance.subjectTab.dialogTitleNew')
      "
      :width="isPhone ? '95%' : '500px'"
      :aria-label="
        subjectForm.id
          ? t('finance.subjectTab.dialogAriaLabelEdit')
          : t('finance.subjectTab.dialogAriaLabelNew')
      "
    >
      <el-form
        ref="subjectFormRef"
        :model="subjectForm"
        :rules="subjectRules"
        label-width="80px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="t('finance.subjectTab.formAriaLabel')"
      >
        <el-form-item :label="t('finance.subjectTab.labelCode')" prop="code">
          <el-input
            v-model="subjectForm.code"
            :placeholder="t('finance.subjectTab.placeholderCode')"
          />
        </el-form-item>
        <el-form-item :label="t('finance.subjectTab.labelName')" prop="name">
          <el-input
            v-model="subjectForm.name"
            :placeholder="t('finance.subjectTab.placeholderName')"
          />
        </el-form-item>
        <el-form-item :label="t('finance.subjectTab.labelParent')">
          <el-tree-select
            v-model="subjectForm.parent_id"
            :data="subjectTreeData"
            :props="{ label: 'name', value: 'id' }"
            :placeholder="t('finance.subjectTab.placeholderParent')"
            clearable
            check-strictly
          />
        </el-form-item>
        <el-form-item :label="t('finance.subjectTab.labelDirection')" prop="balance_direction">
          <el-radio-group v-model="subjectForm.balance_direction">
            <el-radio value="debit">{{ t('finance.subjectTab.directionDebit') }}</el-radio>
            <el-radio value="credit">{{ t('finance.subjectTab.directionCredit') }}</el-radio>
          </el-radio-group>
        </el-form-item>
        <!-- 启用/停用：绑定 account_subjects.status 真实列（'active'/'inactive'），仅编辑态可切换 -->
        <el-form-item v-if="subjectForm.id" :label="t('finance.subjectTab.labelStatus')">
          <el-switch
            v-model="subjectForm.status"
            :active-value="'active'"
            :inactive-value="'inactive'"
            :active-text="t('finance.subjectTab.statusActive')"
            :inactive-text="t('finance.subjectTab.statusInactive')"
          />
        </el-form-item>
        <el-form-item :label="t('finance.subjectTab.assistAccounting')">
          <el-checkbox v-model="subjectForm.assist_customer">{{
            t('finance.subjectTab.assistCustomer')
          }}</el-checkbox>
          <el-checkbox v-model="subjectForm.assist_supplier">{{
            t('finance.subjectTab.assistSupplier')
          }}</el-checkbox>
          <el-checkbox v-model="subjectForm.assist_batch">{{
            t('finance.subjectTab.assistBatch')
          }}</el-checkbox>
          <el-checkbox v-model="subjectForm.assist_color_no">{{
            t('finance.subjectTab.assistColorNo')
          }}</el-checkbox>
          <el-checkbox v-model="subjectForm.enable_dual_unit">{{
            t('finance.subjectTab.enableDualUnit')
          }}</el-checkbox>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="subjectDialogVisible = false">{{
          t('finance.subjectTab.buttonCancel')
        }}</el-button>
        <el-button type="primary" :loading="subjectSubmitLoading" @click="submitSubject">{{
          t('finance.subjectTab.buttonConfirm')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { ref, reactive, computed, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus, Printer, Download } from '@element-plus/icons-vue';
import printJS from 'print-js';
import { printTableOnAndroid } from '@/utils/print';
import type { FormInstance, FormRules } from 'element-plus';
import {
  getSubjectList,
  createSubject,
  updateSubject,
  deleteSubject as deleteSubjectApi,
  type AccountSubject,
} from '@/api/finance';
import { exportFromBackend } from '@/utils/export';
import { PERMISSIONS } from '@/constants/permissions';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const subjects = ref<AccountSubject[]>([]);
// 手机卡片无法表达树展开，拉平为列表并保留 level 供缩进
const flatSubjects = computed<AccountSubject[]>(() => {
  const flatten = (nodes: AccountSubject[]): AccountSubject[] =>
    nodes.flatMap(node => [node, ...flatten((node.children as AccountSubject[]) ?? [])]);
  return flatten(subjects.value);
});
const subjectLoading = ref(false);
const subjectSubmitLoading = ref(false);
const subjectDialogVisible = ref(false);
const subjectFormRef = ref<FormInstance>();

const blankSubjectForm = () => ({
  id: 0,
  code: '',
  name: '',
  parent_id: undefined as number | undefined,
  // 新建默认 debit（与 DB 列默认一致，m0006:23）；编辑回填真实值，可空列为 null 时
  // 单选组留空、由必填规则强制用户显式选择——禁止 || 'debit' 类兜底伪造方向后回写覆盖
  balance_direction: 'debit' as string | null,
  // 启用/停用状态：新建默认 active（与后端 account_subjects.status DB 默认一致），编辑时回填真实值
  status: 'active',
  assist_customer: false,
  assist_supplier: false,
  assist_batch: false,
  assist_color_no: false,
  enable_dual_unit: false,
});

const subjectForm = reactive(blankSubjectForm());

// 级次按上级科目派生：无上级=1 级，有上级=上级级次 +1（后端 level 必填）
const findNodeLevel = (list: AccountSubject[], id: number): number | undefined => {
  for (const node of list) {
    if (node.id === id) return node.level;
    if (node.children?.length) {
      const found = findNodeLevel(node.children, id);
      if (found !== undefined) return found;
    }
  }
  return undefined;
};
const resolveLevel = (parentId?: number): number => {
  if (parentId === undefined) return 1;
  const parentLevel = findNodeLevel(subjects.value, parentId);
  return parentLevel === undefined ? 2 : parentLevel + 1;
};

const subjectRules = computed<FormRules>(() => ({
  code: [{ required: true, message: t('finance.subjectTab.ruleCodeRequired'), trigger: 'blur' }],
  name: [{ required: true, message: t('finance.subjectTab.ruleNameRequired'), trigger: 'blur' }],
  balance_direction: [
    { required: true, message: t('finance.subjectTab.ruleDirectionRequired'), trigger: 'change' },
  ],
}));

const subjectTreeData = computed(() => subjects.value);

/**
 * 科目类别。account_subjects 表**没有 category 列**（backend/models/src/account_subject.rs），
 * 出参里也没有该键，原先按 row.category 渲染必然空白（第三方工单 BUG-020）。
 * 改按《企业会计准则》科目编码首位推导：1 资产 / 2 负债 / 3 共同 / 4 所有者权益 /
 * 5 成本 / 6 损益；编码不在该范围时原样显示，不臆造类别。
 */
const CATEGORY_BY_CODE_PREFIX: Record<string, string> = {
  '1': 'asset',
  '2': 'liability',
  '3': 'common',
  '4': 'equity',
  '5': 'cost',
  '6': 'profit_loss',
};

const categoryOf = (code: string | null | undefined): string => {
  const first = (code ?? '').trim().charAt(0);
  return CATEGORY_BY_CODE_PREFIX[first] ?? '';
};

const getCategoryLabel = (category: string) => {
  const map: Record<string, string> = {
    asset: t('finance.subjectTab.categoryAsset'),
    liability: t('finance.subjectTab.categoryLiability'),
    common: t('finance.subjectTab.categoryCommon'),
    equity: t('finance.subjectTab.categoryEquity'),
    cost: t('finance.subjectTab.categoryCost'),
    profit_loss: t('finance.subjectTab.categoryProfitLoss'),
  };
  return map[category] || category || '—';
};

// 方向取值四词表并存（同源证据见 api/finance.ts::AccountSubject.balance_direction 注释）：
// debit/credit（radio 写入值与 DB 默认）与 借/贷（后端余额计算与 e2e 存量直灌）→ 如实映射；
// 其余值原样展示，不并入借贷任一。
const isDebitDirection = (value: string) => value === 'debit' || value === '借';
const getDirectionLabel = (value: string) => {
  if (isDebitDirection(value)) return t('finance.subjectTab.directionDebit');
  if (value === 'credit' || value === '贷') return t('finance.subjectTab.directionCredit');
  return value;
};

// 树在前端按 parent_id 组装：数据源为 GET /subjects（list_subjects 直出 account_subject::Model
// 全列，含 balance_direction）；GET /subjects/tree 的 SubjectTreeNode 不含该列（service:494-502），
// 无法支撑方向列展示与编辑回填。排序沿用后端 Code Asc（service:213-215），孤儿节点上提为根
// ——与后端 get_tree 组装规则一致（service:162-177），显示顺序与原树视图相同。
const buildSubjectTree = (flat: AccountSubject[]): AccountSubject[] => {
  const nodeMap = new Map<number, AccountSubject>();
  flat.forEach(item => nodeMap.set(item.id, { ...item, children: [] }));
  const roots: AccountSubject[] = [];
  flat.forEach(item => {
    const node = nodeMap.get(item.id)!;
    const parentNode = item.parent_id ? nodeMap.get(item.parent_id) : undefined;
    if (parentNode) parentNode.children?.push(node);
    else roots.push(node);
  });
  return roots;
};

const fetchSubjects = async () => {
  subjectLoading.value = true;
  try {
    const res = await getSubjectList();
    subjects.value = buildSubjectTree(res.data);
  } catch (error) {
    const err = error as Error;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(err.message || t('finance.subjectTab.messageFetchFailed'));
    }
  } finally {
    subjectLoading.value = false;
  }
};

const openSubjectDialog = (row?: AccountSubject) => {
  subjectFormRef.value?.resetFields();
  Object.assign(subjectForm, blankSubjectForm());
  if (row) {
    subjectForm.id = row.id;
    subjectForm.code = row.code;
    subjectForm.name = row.name;
    subjectForm.parent_id = row.parent_id;
    // 方向如实回填：DB 列可空（m0006:23），Model 为 Option——键缺席/值为 null 时置空单选，
    // 由必填规则强制显式选择；禁止 || 'debit' 兜底伪造方向再回写覆盖真实值
    subjectForm.balance_direction = row.balance_direction ?? null;
    // 启用/停用开关按真实值回填（account_subjects.status NOT NULL，直连不兜底）
    subjectForm.status = row.status;
    // 辅助核算位：数据源已改为 GET /subjects（Model 直出含 assist_* 全列），
    // 回填链路可用——但属另一缺陷域，本轮不扩改（见交付报告）。
  }
  subjectDialogVisible.value = true;
};

const submitSubject = async () => {
  const valid = await subjectFormRef.value?.validate().catch(() => false);
  if (!valid) return;
  // 空方向（legacy NULL 行编辑未选）已被上面的必填规则拦下；这里仅让类型收敛到后端要求的非空值
  const balanceDirection = subjectForm.balance_direction;
  if (balanceDirection === null) return;

  subjectSubmitLoading.value = true;
  try {
    if (subjectForm.id) {
      await updateSubject(subjectForm.id, {
        name: subjectForm.name,
        balance_direction: balanceDirection,
        assist_customer: subjectForm.assist_customer,
        assist_supplier: subjectForm.assist_supplier,
        assist_batch: subjectForm.assist_batch,
        assist_color_no: subjectForm.assist_color_no,
        enable_dual_unit: subjectForm.enable_dual_unit,
        status: subjectForm.status,
      });
      ElMessage.success(t('finance.subjectTab.messageUpdateSuccess'));
    } else {
      await createSubject({
        code: subjectForm.code,
        name: subjectForm.name,
        level: resolveLevel(subjectForm.parent_id),
        parent_id: subjectForm.parent_id,
        balance_direction: balanceDirection,
        assist_customer: subjectForm.assist_customer,
        assist_supplier: subjectForm.assist_supplier,
        assist_batch: subjectForm.assist_batch,
        assist_color_no: subjectForm.assist_color_no,
        enable_dual_unit: subjectForm.enable_dual_unit,
      });
      ElMessage.success(t('finance.subjectTab.messageCreateSuccess'));
    }
    subjectDialogVisible.value = false;
    fetchSubjects();
  } catch (error) {
    const err = error as Error;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(err.message || t('finance.subjectTab.messageOperationFailed'));
    }
  } finally {
    subjectSubmitLoading.value = false;
  }
};

const deleteSubject = async (row: AccountSubject) => {
  try {
    await ElMessageBox.confirm(
      t('finance.subjectTab.messageDeleteConfirm', { name: row.name }),
      t('finance.subjectTab.messageDeleteTitle'),
      { type: 'warning' }
    );
    await deleteSubjectApi(row.id);
    ElMessage.success(t('finance.subjectTab.messageDeleteSuccess'));
    fetchSubjects();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      const err = error as Error;
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(err.message || t('finance.subjectTab.messageDeleteFailed'));
      }
    }
  }
};

const handlePrintSubjects = async () => {
  const printData = subjects.value.map((item, index) => ({
    [t('finance.subjectTab.exportColIndex')]: index + 1,
    [t('finance.subjectTab.exportColCode')]: item.code,
    [t('finance.subjectTab.exportColName')]: item.name,
    [t('finance.subjectTab.exportColCategory')]: getCategoryLabel(categoryOf(item.code)),
    [t('finance.subjectTab.exportColDirection')]: item.balance_direction
      ? getDirectionLabel(item.balance_direction)
      : '-',
    [t('finance.subjectTab.exportColLevel')]: `L${item.level}`,
  }));
  if (
    await printTableOnAndroid({
      title: t('finance.subjectTab.printHeader'),
      rows: printData,
      columns: Object.keys(printData[0] || {}),
      documentKey: 'finance_subject',
    })
  )
    return;
  printJS({
    printable: printData,
    properties: Object.keys(printData[0] || {}) as string[],
    type: 'json',
    header: t('finance.subjectTab.printHeader'),
    style: 'padding: 20px; font-size: 14px;',
    headerStyle: 'font-size: 20px; font-weight: bold; margin-bottom: 20px;',
    gridHeaderStyle: 'font-weight: bold; background-color: var(--bx-bg-subtle);',
    gridStyle: 'border-collapse: collapse; width: 100%;',
  } as never);
};

const handleExportSubjects = () => {
  exportFromBackend('/subjects/export', {}, t('finance.subjectTab.exportFilename'));
};

onMounted(() => {
  fetchSubjects();
});
</script>

<style scoped>
.subject-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.subject-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.subject-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.subject-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.subject-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.subject-mobile .field-emphasis dd {
  font-weight: 500;
}

.subject-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.subject-mobile .card-actions .el-button {
  margin: 0;
}
</style>
