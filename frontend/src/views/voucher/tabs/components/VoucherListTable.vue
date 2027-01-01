<!--
  VoucherListTable.vue - 凭证列表表格
  拆分自 voucher/tabs/VoucherListTab.vue（P14 批 2 I-3 ）
  ：改造为 page/pageSize props + update:page/update:page-size emits
  行为完全保持一致（仅结构重构）
-->
<template>
  <!-- 手机卡片（<768 与 finance/VoucherTable 手机卡片同断点同范式） -->
  <section v-if="isPhone" v-loading="loading" class="voucher-mobile">
    <ul class="voucher-list" :aria-label="t('voucher.voucherListTable.mobileCardAriaLabel')">
      <li v-for="scope in tableData" :key="scope.id" class="voucher-card">
        <dl class="voucher-fields">
          <div class="voucher-number">
            <dt>{{ t('voucher.voucherListTable.columnVoucherNo') }}</dt>
            <dd>{{ scope.voucher_no }}</dd>
          </div>
          <div>
            <dt>{{ t('voucher.voucherListTable.columnVoucherDate') }}</dt>
            <dd>{{ scope.voucher_date }}</dd>
          </div>
          <div>
            <dt>{{ t('voucher.voucherListTable.columnVoucherType') }}</dt>
            <dd>{{ scope.voucher_type }}</dd>
          </div>
          <div>
            <dt>{{ t('voucher.voucherListTable.columnStatus') }}</dt>
            <dd>
              <span :class="['status-tag', getStatusClass(scope.status)]">
                {{ getStatusLabel(scope.status) }}
              </span>
            </dd>
          </div>
        </dl>
        <div class="voucher-actions">
          <ElButton
            v-permission-detail="{ resource: 'vouchers', action: 'read' }"
            @click="emit('view', scope as VoucherEntity)"
          >
            <View /> {{ t('voucher.voucherListTable.buttonView') }}
          </ElButton>
          <ElButton
            v-if="scope.status === 'draft'"
            v-permission-detail="{ resource: 'vouchers', action: 'update' }"
            type="primary"
            @click="emit('edit', scope as VoucherEntity)"
          >
            <Edit /> {{ t('voucher.voucherListTable.buttonEdit') }}
          </ElButton>
          <ElButton
            v-if="scope.status === 'draft'"
            type="primary"
            @click="emit('submit', scope as VoucherEntity)"
          >
            <Check /> {{ t('voucher.voucherListTable.buttonSubmit') }}
          </ElButton>
          <ElButton
            v-if="scope.status === 'submitted'"
            type="warning"
            @click="emit('approve', scope as VoucherEntity)"
          >
            <Check /> {{ t('voucher.voucherListTable.buttonApprove') }}
          </ElButton>
          <ElButton
            v-if="scope.status === 'reviewed'"
            type="success"
            @click="emit('post', scope as VoucherEntity)"
          >
            <Check /> {{ t('voucher.voucherListTable.buttonPost') }}
          </ElButton>
          <ElButton
            v-if="scope.status === 'posted'"
            v-permission-detail="{ resource: 'vouchers', action: 'unpost' }"
            type="info"
            @click="emit('unpost', scope as VoucherEntity)"
          >
            <Refresh /> {{ t('voucher.voucherListTable.buttonUnpost') }}
          </ElButton>
          <ElButton
            v-if="scope.status === 'draft'"
            type="danger"
            @click="emit('delete', scope as VoucherEntity)"
          >
            <Delete /> {{ t('voucher.voucherListTable.buttonDelete') }}
          </ElButton>
        </div>
      </li>
    </ul>
    <ElEmpty
      v-if="!loading && tableData.length === 0"
      :description="t('components.v2Table.empty')"
    />
  </section>
  <ElTable
    v-else
    :data="tableData"
    :loading="loading"
    border
    fit
    highlight-current-row
    :aria-label="t('voucher.voucherListTable.ariaLabel')"
    style="width: 100%"
  >
    <ElTableColumn
      prop="voucher_no"
      :label="t('voucher.voucherListTable.columnVoucherNo')"
      width="120"
    />
    <ElTableColumn
      prop="voucher_date"
      :label="t('voucher.voucherListTable.columnVoucherDate')"
      width="120"
    />
    <!-- P0 修复：列键对齐后端 voucher::Model 真实键 voucher_type（原 prop="type" 恒空）。
         展示值直接使用后端 code（记/收/付/转），前端不维护第二套类型常量。 -->
    <ElTableColumn
      prop="voucher_type"
      :label="t('voucher.voucherListTable.columnVoucherType')"
      width="100"
    />
    <!--
      P0 修复（移除假契约列）：后端 GET /vouchers 列表返回 Vec<voucher::Model>，
      不包含 total_debit/total_credit（无合计列）。
      人员姓名由后端 get_list 单次批量查询 users 富化为 created_by_name /
      reviewed_by_name / posted_by_name（无 N+1），列表与详情同源展示真实姓名。
    -->
    <ElTableColumn
      prop="created_by_name"
      :label="t('finance.voucherTable.columnCreatedBy')"
      min-width="100"
      show-overflow-tooltip
    />
    <ElTableColumn prop="status" :label="t('voucher.voucherListTable.columnStatus')" width="120">
      <template #default="scope">
        <span :class="['status-tag', getStatusClass(scope.row.status)]">
          {{ getStatusLabel(scope.row.status) }}
        </span>
      </template>
    </ElTableColumn>
    <ElTableColumn :label="t('voucher.voucherListTable.columnAction')" width="360" align="center">
      <template #default="scope">
        <ElButton
          v-permission-detail="{ resource: 'vouchers', action: 'read' }"
          size="small"
          @click="emit('view', scope.row as VoucherEntity)"
        >
          <View /> {{ t('voucher.voucherListTable.buttonView') }}
        </ElButton>
        <ElButton
          v-if="scope.row.status === 'draft'"
          v-permission-detail="{ resource: 'vouchers', action: 'update' }"
          size="small"
          type="primary"
          @click="emit('edit', scope.row as VoucherEntity)"
        >
          <Edit /> {{ t('voucher.voucherListTable.buttonEdit') }}
        </ElButton>
        <!-- P0 修复（三端同源）：后端状态机 draft→submitted→reviewed→posted（voucher_ops/workflow.rs），
             审核（/review）门为 submitted ⇒ 草稿行先「提交」（POST /vouchers/:id/submit，
             routes/finance.rs 已挂载），提交后的行才出现「审核」按钮；
             原「审核」按钮门 draft 点击必 400（review 要求 submitted），已订正。 -->
        <ElButton
          v-if="scope.row.status === 'draft'"
          size="small"
          type="primary"
          @click="emit('submit', scope.row as VoucherEntity)"
        >
          <Check /> {{ t('voucher.voucherListTable.buttonSubmit') }}
        </ElButton>
        <ElButton
          v-if="scope.row.status === 'submitted'"
          size="small"
          type="warning"
          @click="emit('approve', scope.row as VoucherEntity)"
        >
          <Check /> {{ t('voucher.voucherListTable.buttonApprove') }}
        </ElButton>
        <!-- 「记账」按钮门对齐真实可达态 reviewed（后端 post 门=reviewed） -->
        <ElButton
          v-if="scope.row.status === 'reviewed'"
          size="small"
          type="success"
          @click="emit('post', scope.row as VoucherEntity)"
        >
          <Check /> {{ t('voucher.voucherListTable.buttonPost') }}
        </ElButton>
        <ElButton
          v-if="scope.row.status === 'posted'"
          v-permission-detail="{ resource: 'vouchers', action: 'unpost' }"
          size="small"
          type="info"
          @click="emit('unpost', scope.row as VoucherEntity)"
        >
          <Refresh /> {{ t('voucher.voucherListTable.buttonUnpost') }}
        </ElButton>
        <!-- P0 修复：后端 delete 状态门仅 draft（凭证服务 crud.rs::delete），
             原 status !== 'posted' 会在 submitted/reviewed 行露出删除按钮、点击必 400 -->
        <ElButton
          v-if="scope.row.status === 'draft'"
          size="small"
          type="danger"
          @click="emit('delete', scope.row as VoucherEntity)"
        >
          <Delete /> {{ t('voucher.voucherListTable.buttonDelete') }}
        </ElButton>
      </template>
    </ElTableColumn>
    <!-- 桌面表格显式空态，与手机卡片列表同口径，避免空列表呈空白 -->
    <template #empty>
      <ElEmpty :description="t('components.v2Table.empty')" />
    </template>
  </ElTable>

  <div class="pagination-wrapper" :class="{ 'pagination-phone': isPhone }">
    <ElPagination
      v-if="!loading"
      :current-page="page"
      :page-size="pageSize"
      :page-sizes="[10, 20, 50, 100]"
      :total="total"
      layout="total, sizes, prev, pager, next, jumper"
      :aria-label="t('voucher.voucherListTable.paginationAriaLabel')"
      @update:current-page="emit('update:page', $event as number)"
      @update:page-size="emit('update:page-size', $event as number)"
    />
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { Edit, Delete, View, Refresh, Check } from '@element-plus/icons-vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import type { VoucherEntity } from '@/api/voucher';
import { getStatusClass } from '../composables/vchrLstFmts';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

/**
 * 凭证列表表格组件
 * 仅做展示，行内操作通过 emit 通知父组件
 * 分页通过 v-model:page / v-model:page-size 与父组件双向绑定
 */
const props = defineProps<{
  // 列表数据
  tableData: VoucherEntity[];
  // 加载中
  loading: boolean;
  // 总数
  total: number;
  // 当前页码
  page: number;
  // 每页大小
  pageSize: number;
}>();

const emit = defineEmits<{
  // 查看
  view: [row: VoucherEntity];
  // 编辑
  edit: [row: VoucherEntity];
  // 提交（draft→submitted，POST /vouchers/:id/submit）
  submit: [row: VoucherEntity];
  // 审核（submitted→reviewed，POST /vouchers/:id/review）
  approve: [row: VoucherEntity];
  // 记账
  post: [row: VoucherEntity];
  // 反记账
  unpost: [row: VoucherEntity];
  // 删除
  delete: [row: VoucherEntity];
  // 翻页
  'update:page': [page: number];
  // 每页大小
  'update:page-size': [size: number];
}>();

/** 状态 → 国际化标签（语言切换时响应式刷新；词表对齐后端 status::finance::voucher） */
const getStatusLabel = (value: string) => {
  const map: Record<string, string> = {
    draft: t('voucher.voucherListTable.statusDraft'),
    submitted: t('voucher.voucherListTable.statusSubmitted'),
    reviewed: t('voucher.voucherListTable.statusReviewed'),
    posted: t('voucher.voucherListTable.statusPosted'),
  };
  return map[value] || value;
};

void props;
</script>

<style scoped>
.voucher-mobile {
  min-width: 0;
}
.voucher-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0 0 16px;
  list-style: none;
}
.voucher-card {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.voucher-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.voucher-fields > div {
  min-width: 0;
}
.voucher-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.voucher-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.voucher-number dd {
  font-weight: 600;
}
.voucher-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.voucher-actions .el-button {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
}
.status-tag {
  display: inline-block;
  padding: 4px 12px;
  border-radius: 20px;
  font-size: 12px;
}
.status-draft {
  background: var(--bx-bg-subtle);
  color: var(--bx-text-secondary);
}
.status-submitted {
  background: #e6f7ff;
  color: var(--bx-color-primary);
}
.status-reviewed {
  background: color-mix(in srgb, var(--bx-color-warning) 18%, transparent);
  color: var(--bx-color-warning);
}
.status-posted {
  background: color-mix(in srgb, var(--bx-color-success) 18%, transparent);
  color: var(--bx-color-success);
}
.pagination-wrapper {
  margin-top: 16px;
  display: flex;
  justify-content: flex-end;
}
.pagination-phone {
  flex-wrap: wrap;
  gap: 8px;
  justify-content: center;
}
.pagination-phone :deep(button),
.pagination-phone :deep(.el-pager li),
.pagination-phone :deep(.el-pagination__sizes .el-select__wrapper) {
  min-width: 44px;
  min-height: 44px;
}
</style>
