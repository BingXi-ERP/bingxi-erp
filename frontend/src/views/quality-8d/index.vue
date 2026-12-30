<template>
  <div class="page">
    <el-card shadow="never">
      <template #header>
        <div class="card-header">
          <span>{{ t('quality8d.title') }}</span>
          <el-button type="primary" @click="dialogVisible = true">{{
            t('quality8d.startButton')
          }}</el-button>
        </div>
      </template>
      <el-table v-loading="loading" :data="list" border>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column
          :prop="'quality_issue_id'"
          :label="t('quality8d.columnIssueId')"
          width="110"
        />
        <el-table-column :prop="'status'" :label="t('quality8d.columnStatus')" width="130">
          <template #default="{ row }">
            <el-tag :type="stageTag(row.status)">{{ stageLabel(row.status) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :prop="'plan'"
          :label="t('quality8d.columnPlan')"
          min-width="180"
          show-overflow-tooltip
        />
        <el-table-column :prop="'created_at'" :label="t('quality8d.columnCreatedAt')" width="170" />
        <el-table-column
          :label="t('quality8d.columnAction')"
          width="260"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button
              v-if="row.status !== 'closed'"
              size="small"
              type="primary"
              @click="onAdvance(row)"
              >{{ t('quality8d.advance') }}</el-button
            >
            <el-button
              v-if="row.status === 'd8_recognize'"
              size="small"
              type="success"
              @click="onClose(row)"
              >{{ t('quality8d.close') }}</el-button
            >
            <el-button size="small" @click="onPrint(row)">{{ t('quality8d.print') }}</el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog v-model="dialogVisible" :title="t('quality8d.startDialogTitle')" width="480">
      <el-form :model="form" label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('quality8d.fieldIssueId')" required>
          <NumericInput v-model="form.quality_issue_id" class="w-full" :min="1" />
        </el-form-item>
        <el-form-item :label="t('quality8d.fieldPlan')">
          <el-input
            v-model="form.plan"
            type="textarea"
            :rows="3"
            :placeholder="t('quality8d.fieldPlanPlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{ t('quality8d.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="onStart">{{
          t('quality8d.start')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { msg } from '@/utils/message';
import { useBreakpoint } from '@/composables/useBreakpoint';
import NumericInput from '@/components/NumericInput.vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import { logAuxLoadFailure, logger } from '@/utils/logger';
import {
  advanceQuality8d,
  closeQuality8d,
  getQuality8dList,
  printQuality8d,
  startQuality8d,
  type Quality8dReport,
} from '@/api/quality-8d';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const list = ref<Quality8dReport[]>([]);
const loading = ref(false);
const saving = ref(false);
const dialogVisible = ref(false);
const form = reactive({ quality_issue_id: undefined as number | undefined, plan: '' });

/**
 * 解包 8D 列表响应：request 返回完整信封 {code,message,data}，
 * 分页体在 data.items（EightDPagedResponse）。原实现直接读顶层 items，
 * 恒为 undefined 后 `?? []` 静默变成空列表——列表有数据也显示"暂无数据"。
 */
const unwrapList = (res: unknown): Quality8dReport[] => {
  const data = (res as { data?: unknown })?.data;
  if (Array.isArray(data)) return data as Quality8dReport[];
  const items = (data as { items?: unknown })?.items;
  if (!Array.isArray(items)) {
    throw new Error(`8D 列表响应缺少 data.items 数组：${JSON.stringify(res).slice(0, 200)}`);
  }
  return items as Quality8dReport[];
};

// 阶段 token 与 i18n 键 quality8d.stages.* 同名；词表外值如实回显并告警，不猜文案
const STAGE_TOKENS = new Set([
  'not_started',
  'd0_plan',
  'd1_team',
  'd2_problem',
  'd3_interim',
  'd4_root_cause',
  'd5_permanent',
  'd6_verify',
  'd7_prevent',
  'd8_recognize',
  'closed',
]);

const stageLabel = (s: string) => {
  if (!STAGE_TOKENS.has(s)) {
    logger.warn(t('quality8d.messages.unknownStage', { token: s }));
    return s;
  }
  return t(`quality8d.stages.${s}`);
};
const stageTag = (s: string) =>
  s === 'closed' ? 'info' : s === 'not_started' ? 'warning' : 'primary';

async function load() {
  loading.value = true;
  try {
    list.value = unwrapList(await getQuality8dList());
  } catch (e: unknown) {
    logAuxLoadFailure(t('quality8d.messages.loadFailed'), e);
  } finally {
    loading.value = false;
  }
}

async function onStart() {
  if (!form.quality_issue_id) {
    msg.warning('legacyNotice118');
    return;
  }
  saving.value = true;
  try {
    await startQuality8d({
      quality_issue_id: form.quality_issue_id,
      plan: form.plan || undefined,
    });
    msg.success('legacyNotice1');
    dialogVisible.value = false;
    form.quality_issue_id = undefined;
    form.plan = '';
    await load();
  } finally {
    saving.value = false;
  }
}

// 推进边按「当前状态」索引，字段名与 step 取值对齐 AdvanceStepPayload
// （models/quality_8d_dto.rs 的 tagged enum，step 为 snake_case 变体名，
//  且每个 step 的适用前态由后端 quality_8d_service.rs 规定）
const STAGE_EDGES: Record<
  string,
  {
    step: string;
    fields: Array<{ key: string }>;
  }
> = {
  d0_plan: {
    step: 'd1_team',
    fields: [{ key: 'team_members' }],
  },
  d1_team: {
    step: 'd2_problem',
    fields: [{ key: 'problem_description' }],
  },
  d2_problem: {
    step: 'd3_interim',
    fields: [{ key: 'interim_action' }],
  },
  d3_interim: {
    step: 'd4_root_cause',
    fields: [{ key: 'method' }, { key: 'detail' }, { key: 'summary' }],
  },
  d4_root_cause: {
    step: 'd5_permanent',
    fields: [{ key: 'permanent_action' }, { key: 'action_owner' }, { key: 'due_date' }],
  },
  d5_permanent: {
    step: 'd6_verify',
    fields: [{ key: 'verification_result' }],
  },
  d6_verify: {
    step: 'd7_prevent',
    fields: [{ key: 'prevention_action' }],
  },
  d7_prevent: {
    step: 'd8_recognize',
    fields: [{ key: 'closure_summary' }],
  },
};

async function onAdvance(row: Quality8dReport) {
  const edge = STAGE_EDGES[row.status];
  if (!edge) {
    // 终态（d8_recognize 只能关闭、closed）或后端新增了阶段值：明确提示，不静默
    ElMessage.warning(
      t('quality8d.messages.noEdge', { stage: stageLabel(row.status), token: row.status })
    );
    return;
  }
  const values: Record<string, string> = {};
  for (const f of edge.fields) {
    const { value } = await ElMessageBox.prompt(
      f.key === 'method'
        ? t('quality8d.messages.fieldPrompt', {
            label: t(`quality8d.edgeFields.${f.key}`),
            placeholder: t('quality8d.edgeFields.methodPlaceholder'),
          })
        : t(`quality8d.edgeFields.${f.key}`),
      t('quality8d.messages.advanceTitle', { stage: stageLabel(edge.step) })
    );
    values[f.key] = value;
  }
  const payload = { step: edge.step, ...values } as Parameters<typeof advanceQuality8d>[1];
  await advanceQuality8d(row.id, payload);
  msg.success('legacyNotice58');
  await load();
}

async function onClose(row: Quality8dReport) {
  await ElMessageBox.confirm(
    t('quality8d.messages.closeConfirm'),
    t('quality8d.messages.closeTitle')
  );
  await closeQuality8d(row.id);
  msg.success('legacyNotice52');
  await load();
}

async function onPrint(row: Quality8dReport) {
  await printQuality8d(row.id);
  msg.success('legacyNotice68');
}

onMounted(load);
</script>

<style scoped>
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.w-full {
  width: 100%;
}
</style>
