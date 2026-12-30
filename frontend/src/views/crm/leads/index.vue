<!--
  crm/leads/index.vue - 线索管理主入口
  ----------------------------------------------------------------
  拆分说明（2026-06-15 B3-3）：
  原 595 行"上帝组件"已拆分为：
  - tabs/LeadFormTab.vue - 新建/编辑线索对话框

  本主入口承担：页面布局 + 列表数据 + 公共样式。
  D05 ：接入 useI18n，所有硬编码中文迁移到 locales/zh-CN.ts + en-US.ts
-->
<template>
  <div class="crm-leads-page">
    <div class="page-header">
      <div class="header-left">
        <h1 class="page-title">{{ $t('crmLeads.title') }}</h1>
        <el-breadcrumb separator="/">
          <el-breadcrumb-item :to="{ path: '/' }">{{
            $t('crmLeads.breadcrumb.home')
          }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ $t('crmLeads.breadcrumb.crm') }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ $t('crmLeads.breadcrumb.leads') }}</el-breadcrumb-item>
        </el-breadcrumb>
      </div>
      <div class="header-actions">
        <el-button type="primary" @click="openCreateDialog">
          <el-icon><Plus /></el-icon>
          {{ $t('crmLeads.create') }}
        </el-button>
        <el-button @click="handleImport">
          <el-icon><Upload /></el-icon>
          {{ $t('crmLeads.import') }}
        </el-button>
        <el-button @click="handleDownloadTemplate">
          <el-icon><Download /></el-icon>
          {{ $t('crmLeads.importTemplate') }}
        </el-button>
        <el-button @click="handleExport">
          <el-icon><Download /></el-icon>
          {{ $t('crmLeads.export') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover" class="filter-card">
      <el-form
        :inline="true"
        :model="queryParams"
        class="filter-form"
        :aria-label="$t('crmLeads.filter.ariaLabel')"
      >
        <el-form-item :label="$t('crmLeads.filter.keyword')">
          <el-input
            v-model="queryParams.keyword"
            :placeholder="$t('crmLeads.filter.keywordPlaceholder')"
            clearable
            @clear="handleQuery"
            @keyup.enter="handleQuery"
          />
        </el-form-item>
        <el-form-item :label="$t('crmLeads.filter.leadSource')">
          <el-select
            v-model="queryParams.source"
            :placeholder="$t('crmLeads.filter.leadSourcePlaceholder')"
            clearable
            @change="handleQuery"
          >
            <el-option :label="$t('crmLeads.leadSource.website')" value="WEBSITE" />
            <el-option :label="$t('crmLeads.leadSource.phone')" value="PHONE" />
            <el-option :label="$t('crmLeads.leadSource.exhibition')" value="EXHIBITION" />
            <el-option :label="$t('crmLeads.leadSource.referral')" value="REFERRAL" />
            <el-option :label="$t('crmLeads.leadSource.other')" value="OTHER" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('crmLeads.filter.leadStatus')">
          <el-select
            v-model="queryParams.lead_status"
            :placeholder="$t('crmLeads.filter.leadStatusPlaceholder')"
            clearable
            @change="handleQuery"
          >
            <el-option :label="$t('crmLeads.leadStatus.new')" :value="LEAD_STATUS.NEW" />
            <el-option :label="$t('crmLeads.leadStatus.assigned')" :value="LEAD_STATUS.ASSIGNED" />
            <el-option
              :label="$t('crmLeads.leadStatus.contacted')"
              :value="LEAD_STATUS.CONTACTED"
            />
            <el-option
              :label="$t('crmLeads.leadStatus.qualified')"
              :value="LEAD_STATUS.QUALIFIED"
            />
            <el-option
              :label="$t('crmLeads.leadStatus.converted')"
              :value="LEAD_STATUS.CONVERTED"
            />
            <el-option :label="$t('crmLeads.leadStatus.lost')" :value="LEAD_STATUS.LOST" />
            <el-option :label="$t('crmLeads.leadStatus.pool')" :value="LEAD_STATUS.POOL" />
          </el-select>
        </el-form-item>
        <!-- 后端 LeadQuery（crm_dto.rs）不读 owner_id / priority：原"负责人/优先级"筛选控件为假筛选，已移除 -->
        <el-form-item>
          <el-button type="primary" @click="handleQuery">
            <el-icon><Search /></el-icon>
            {{ $t('crmLeads.filter.query') }}
          </el-button>
          <el-button @click="handleReset">
            <el-icon><Refresh /></el-icon>
            {{ $t('crmLeads.filter.reset') }}
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="hover" class="table-card">
      <!-- 手机端：单列卡片，字段与动作与桌面表格等价 -->
      <section v-if="isPhone" v-loading="loading" class="leads-mobile">
        <ul class="card-list" :aria-label="$t('crmLeads.table.ariaLabel')">
          <li v-for="(row, index) in leadList" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ $t('crmLeads.table.leadNo') }}</dt>
                <dd>{{ row.lead_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.companyName') }}</dt>
                <dd>{{ row.company_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.contactName') }}</dt>
                <dd>{{ row.contact_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.mobilePhone') }}</dt>
                <dd>{{ row.mobile_phone }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.leadSource') }}</dt>
                <dd>{{ getSourceLabel(row.lead_source ?? '') }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.leadStatus') }}</dt>
                <dd>
                  <StatusTag :type="leadStatusTagType(row.lead_status)">{{
                    $t(leadStatusLabelKey(row.lead_status))
                  }}</StatusTag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.priority') }}</dt>
                <dd>
                  <el-tag :type="getPriorityType(row.priority ?? '')">{{
                    getPriorityLabel(row.priority ?? '')
                  }}</el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.owner') }}</dt>
                <dd>{{ row.owner_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.lastFollowUp') }}</dt>
                <dd>
                  {{
                    row.last_follow_up_date ? formatDateOnly(String(row.last_follow_up_date)) : ''
                  }}
                </dd>
              </div>
              <div class="field">
                <dt>{{ $t('crmLeads.table.nextFollowUp') }}</dt>
                <dd>
                  {{
                    row.next_follow_up_date ? formatDateOnly(String(row.next_follow_up_date)) : ''
                  }}
                </dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="handleView(row)">{{
                $t('crmLeads.table.view')
              }}</el-button>
              <el-button
                v-if="row.lead_status !== LEAD_STATUS.CONVERTED"
                v-permission="PERMISSIONS.CRM_LEAD_UPDATE"
                @click="openEditDialog(row)"
              >
                {{ $t('crmLeads.table.edit') }}
              </el-button>
              <el-button v-if="row.lead_status === LEAD_STATUS.NEW" @click="handleContact(row)">
                {{ $t('crmLeads.table.contact') }}
              </el-button>
              <el-button
                v-if="row.lead_status === LEAD_STATUS.QUALIFIED"
                type="success"
                @click="handleConvert(row)"
              >
                {{ $t('crmLeads.table.convert') }}
              </el-button>
              <el-button
                v-if="row.lead_status !== LEAD_STATUS.CONVERTED"
                type="danger"
                @click="handleLost(row)"
              >
                {{ $t('crmLeads.table.lost') }}
              </el-button>
              <el-button
                v-if="row.lead_status !== LEAD_STATUS.CONVERTED"
                type="warning"
                @click="handleScore(row)"
              >
                {{ $t('crmLeads.table.score') }}
              </el-button>
            </div>
          </li>
        </ul>
        <ElEmpty v-if="!loading && leadList.length === 0" />
        <div class="pagination-container">
          <el-pagination
            v-if="!loading"
            v-model:current-page="page"
            v-model:page-size="pageSize"
            :page-sizes="[10, 20, 50, 100]"
            :total="total"
            layout="total, sizes, prev, next"
            :aria-label="$t('crmLeads.table.paginationAriaLabel')"
            @size-change="handleSizeChange"
            @current-change="handleCurrentChange"
          />
        </div>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="loading"
        :data="leadList"
        border
        stripe
        :aria-label="$t('crmLeads.table.ariaLabel')"
        @selection-change="handleSelectionChange"
      >
        <el-table-column type="selection" width="55" align="center" />
        <el-table-column
          type="index"
          :label="$t('crmLeads.table.index')"
          width="60"
          align="center"
        />
        <el-table-column
          prop="lead_no"
          :label="$t('crmLeads.table.leadNo')"
          width="120"
          show-overflow-tooltip
        />
        <el-table-column
          prop="company_name"
          :label="$t('crmLeads.table.companyName')"
          min-width="150"
          show-overflow-tooltip
        />
        <el-table-column
          prop="contact_name"
          :label="$t('crmLeads.table.contactName')"
          width="100"
          show-overflow-tooltip
        />
        <el-table-column
          prop="mobile_phone"
          :label="$t('crmLeads.table.mobilePhone')"
          width="120"
          show-overflow-tooltip
        />
        <el-table-column
          prop="lead_source"
          :label="$t('crmLeads.table.leadSource')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag>{{ getSourceLabel(row.lead_source) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="lead_status"
          :label="$t('crmLeads.table.leadStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="getStatusType(row.lead_status)">{{
              getStatusLabel(row.lead_status)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="priority"
          :label="$t('crmLeads.table.priority')"
          width="80"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="getPriorityType(row.priority)">{{
              getPriorityLabel(row.priority)
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="owner_name"
          :label="$t('crmLeads.table.owner')"
          width="100"
          show-overflow-tooltip
        />
        <el-table-column
          prop="last_follow_up_date"
          :label="$t('crmLeads.table.lastFollowUp')"
          width="120"
          align="center"
        />
        <el-table-column
          prop="next_follow_up_date"
          :label="$t('crmLeads.table.nextFollowUp')"
          width="120"
          align="center"
        />
        <el-table-column
          :label="$t('crmLeads.table.operation')"
          width="250"
          align="center"
          fixed="right"
        >
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="handleView(row)">{{
              $t('crmLeads.table.view')
            }}</el-button>
            <!-- P2-17 修复（ v2 复审）：编辑按钮补齐 v-permission -->
            <el-button
              v-if="row.lead_status !== LEAD_STATUS.CONVERTED"
              v-permission="PERMISSIONS.CRM_LEAD_UPDATE"
              type="primary"
              link
              size="small"
              @click="openEditDialog(row)"
              >{{ $t('crmLeads.table.edit') }}</el-button
            >
            <el-button
              v-if="row.lead_status === LEAD_STATUS.NEW"
              type="warning"
              link
              size="small"
              @click="handleContact(row)"
              >{{ $t('crmLeads.table.contact') }}</el-button
            >
            <el-button
              v-if="row.lead_status === LEAD_STATUS.QUALIFIED"
              type="success"
              link
              size="small"
              @click="handleConvert(row)"
              >{{ $t('crmLeads.table.convert') }}</el-button
            >
            <el-button
              v-if="row.lead_status !== LEAD_STATUS.CONVERTED"
              type="danger"
              link
              size="small"
              @click="handleLost(row)"
              >{{ $t('crmLeads.table.lost') }}</el-button
            >
            <el-button
              v-if="row.lead_status !== LEAD_STATUS.CONVERTED"
              type="warning"
              link
              size="small"
              @click="handleScore(row)"
              >{{ $t('crmLeads.table.score') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-container">
        <el-pagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="$t('crmLeads.table.paginationAriaLabel')"
          @size-change="handleSizeChange"
          @current-change="handleCurrentChange"
        />
      </div>
    </el-card>

    <LeadFormTab
      v-model="formDialogVisible"
      :title="formDialogTitle"
      :row-data="currentRow"
      @submitted="handleFormSubmitted"
    />
  </div>
</template>

<script setup lang="ts">
import { formatDateOnly } from '@/utils';
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import StatusTag from '@/components/StatusTag.vue';
import { PERMISSIONS } from '@/constants/permissions';
import { ref, reactive } from 'vue';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElEmpty, ElMessage, ElMessageBox } from 'element-plus';
import { Plus, Upload, Download, Search, Refresh } from '@element-plus/icons-vue';
import {
  exportLeads,
  importLeads,
  updateLeadStatus,
  convertLead,
  getLead,
  scoreLead,
  type Lead,
} from '@/api/crm';
import { useTableApi } from '@/composables/useTableApi';
import { downloadImportTemplate, saveTemplateBlob } from '@/api/import-template';
import { logger } from '@/utils/logger';
import { LEAD_STATUS, leadStatusLabelKey, leadStatusTagType } from '@/utils/crm-status';
import { useBreakpoint } from '@/composables/useBreakpoint';
import LeadFormTab from './tabs/LeadFormTab.vue';
import { triggerBlobDownload } from '@/utils/export';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// 实际接口字段名与类型定义不完全一致，扩展包含 UI 展示所需字段
interface LeadRow extends Lead {
  contact_name?: string;
  company_name?: string;
  mobile_phone?: string;
  lead_source?: string;
  lead_status?: string;
  owner_name?: string;
  last_follow_up_date?: string;
  next_follow_up_date?: string;
  priority?: string;
  requirement_desc?: string;
  remarks?: string;
}

// 键名与后端 LeadQuery（crm_dto.rs）对齐：source 即原 UI 的"线索来源"
const queryParams = reactive({
  keyword: '',
  source: '',
  lead_status: '',
});

// ：接入 useTableApi，消除手写分页重复
const {
  data: leadList,
  loading,
  page,
  pageSize,
  total,
  refresh: getList,
  setQueryParam,
} = useTableApi<LeadRow>({
  url: '/crm/leads',
  // 钉到后端真实键（services/crm/lead.rs 的 list_leads 产出 PaginatedResponse
  // {items,total,page,page_size}，utils/response.rs 的唯一分页信封形状）
  listKey: 'items',
  onError: (e: unknown) => logger.warn(t('crmLeads.message.loadListFailed'), String(e)),
});

const formDialogVisible = ref(false);
const formDialogTitle = ref(t('crmLeads.dialog.createTitle'));
const currentRow = ref<LeadRow | null>(null);

const handleQuery = () => {
  // 同步筛选条件到 useTableApi（键名与后端 LeadQuery 对齐；owner_id/priority 后端不读，控件已移除）
  setQueryParam('keyword', queryParams.keyword || undefined);
  setQueryParam('source', queryParams.source || undefined);
  setQueryParam('lead_status', queryParams.lead_status || undefined);
  page.value = 1;
  getList();
};

const handleReset = () => {
  queryParams.keyword = '';
  queryParams.source = '';
  queryParams.lead_status = '';
  handleQuery();
};

const openCreateDialog = () => {
  currentRow.value = null;
  formDialogTitle.value = t('crmLeads.dialog.createTitle');
  formDialogVisible.value = true;
};

const openEditDialog = (row: LeadRow) => {
  currentRow.value = row;
  formDialogTitle.value = t('crmLeads.dialog.editTitle');
  formDialogVisible.value = true;
};

const handleFormSubmitted = () => {
  formDialogVisible.value = false;
  getList();
};

// b P1-1 修复：接入 getLead API 展示线索详情
const handleView = async (row: LeadRow) => {
  try {
    const res = (await getLead(row.id)) as unknown as { data?: LeadRow };
    const d = res.data || row;
    const lines = [
      `${t('crmLeads.detail.leadNo')}${d.lead_no || '-'}`,
      `${t('crmLeads.detail.companyName')}${d.company_name || '-'}`,
      `${t('crmLeads.detail.contactName')}${d.contact_name || '-'}`,
      `${t('crmLeads.detail.mobilePhone')}${d.mobile_phone || '-'}`,
      `${t('crmLeads.detail.leadSource')}${getSourceLabel(d.lead_source || '')}`,
      `${t('crmLeads.detail.leadStatus')}${getStatusLabel(d.lead_status || '')}`,
      `${t('crmLeads.detail.priority')}${getPriorityLabel(d.priority || '')}`,
      `${t('crmLeads.detail.owner')}${d.owner_name || '-'}`,
      `${t('crmLeads.detail.lastFollowUp')}${d.last_follow_up_date || '-'}`,
      `${t('crmLeads.detail.nextFollowUp')}${d.next_follow_up_date || '-'}`,
      `${t('crmLeads.detail.requirementDesc')}${d.requirement_desc || '-'}`,
      `${t('crmLeads.detail.remarks')}${d.remarks || '-'}`,
    ];
    await ElMessageBox.alert(lines.join('\n'), t('crmLeads.detail.title'), {
      confirmButtonText: t('crmLeads.detail.close'),
    });
  } catch (error) {
    logger.warn(t('crmLeads.message.getDetailFailed'), (error as Error).message);
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('crmLeads.message.getDetailFailed'));
    }
  }
};

const handleContact = async (row: LeadRow) => {
  try {
    await ElMessageBox.confirm(
      t('crmLeads.message.contactConfirm', { name: row.contact_name }),
      t('crmLeads.message.tip'),
      {
        type: 'warning',
      }
    );
    //   修复：原占位假成功，现接入真实状态变更 API
    await updateLeadStatus(row.id, { status: 'contacted' });
    ElMessage.success(t('crmLeads.message.contactSuccess'));
    getList();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      logger.warn(t('crmLeads.message.contactFailed'), (error as Error).message);
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(t('crmLeads.message.contactFailed'));
      }
    }
  }
};

const handleConvert = async (row: LeadRow) => {
  try {
    await ElMessageBox.confirm(
      t('crmLeads.message.convertConfirm', { name: row.contact_name }),
      t('crmLeads.message.tip'),
      {
        type: 'warning',
      }
    );
    //   修复：原占位假成功，现接入真实转化 API
    await convertLead(row.id);
    ElMessage.success(t('crmLeads.message.convertSuccess'));
    getList();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      logger.warn(t('crmLeads.message.convertFailed'), (error as Error).message);
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(t('crmLeads.message.convertFailed'));
      }
    }
  }
};

const handleLost = async (row: LeadRow) => {
  try {
    await ElMessageBox.confirm(
      t('crmLeads.message.lostConfirm', { name: row.contact_name }),
      t('crmLeads.message.tip'),
      {
        type: 'warning',
      }
    );
    //   修复：原占位假成功，现接入真实状态变更 API
    await updateLeadStatus(row.id, { status: 'lost' });
    ElMessage.success(t('crmLeads.message.lostSuccess'));
    getList();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      logger.warn(t('crmLeads.message.lostFailed'), (error as Error).message);
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(t('crmLeads.message.lostFailed'));
      }
    }
  }
};

// 线索评分：调用后端评分引擎，弹窗展示评分结果
// 后端 LeadScoreResult = { lead_id, score, priority, breakdown }，breakdown 是各维度
// { source:{score,lead_source}, behavior:{score}, demographics:{score} } 的对象，必须按结构
// 逐项本地化渲染；早期用 Object.entries 把整个对象 `${v}` 直插，breakdown 会显示成 [object Object]。
const handleScore = async (row: LeadRow) => {
  try {
    const res = await scoreLead(row.id);
    const d = (res.data ?? {}) as unknown as {
      score?: number;
      priority?: string;
      breakdown?: Record<string, { score?: number; lead_source?: string }>;
    };
    const b = d.breakdown ?? {};
    const lines: string[] = [];
    lines.push(`${t('crmLeads.scoreDetail.total')}: ${d.score ?? 0}`);
    lines.push(`${t('crmLeads.scoreDetail.priority')}: ${getPriorityLabel(d.priority || '')}`);
    const dims: Array<[string, string]> = [
      ['source', t('crmLeads.scoreDetail.dimSource')],
      ['behavior', t('crmLeads.scoreDetail.dimBehavior')],
      ['demographics', t('crmLeads.scoreDetail.dimDemographics')],
    ];
    for (const [key, label] of dims) {
      const item = b[key];
      if (!item) continue;
      let line = `${label}: ${item.score ?? 0}`;
      if (key === 'source' && item.lead_source) {
        line += `（${t('crmLeads.scoreDetail.sourceField')}${getSourceLabel(item.lead_source)}）`;
      }
      lines.push(line);
    }
    ElMessageBox.alert(
      lines.join('\n') || t('crmLeads.message.scoreEmpty'),
      `${t('crmLeads.table.score')} - ${row.contact_name}`,
      { type: 'info' }
    );
    getList();
  } catch (error) {
    logger.warn('lead score failed', (error as Error).message);
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('crmLeads.message.scoreFailed'));
    }
  }
};

//  d-4 修复：接入 importLeads API 真实导入 xlsx 文件
const handleImport = () => {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '.xlsx';
  input.onchange = async (event: Event) => {
    const target = event.target as HTMLInputElement;
    const file = target.files?.[0];
    if (!file) return;
    try {
      const res = await importLeads(file);
      const result = res.data;
      if (result.failed_count > 0) {
        const errorLines = result.errors
          .map(e => t('crmLeads.message.importErrorLine', { row: e.row, message: e.message }))
          .join('\n');
        await ElMessageBox.alert(
          t('crmLeads.message.importPartialResult', {
            total: result.total,
            success: result.success_count,
            failed: result.failed_count,
            detail: errorLines,
          }),
          t('crmLeads.message.importPartialTitle'),
          { confirmButtonText: t('crmLeads.message.close') }
        );
      } else {
        ElMessage.success(t('crmLeads.message.importSuccess', { count: result.success_count }));
      }
      getList();
    } catch (e: unknown) {
      const err = e as Error;
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(err.message || t('crmLeads.message.importFailed'));
      }
      logger.error(t('crmLeads.message.importFailed'), err.message);
    }
  };
  input.click();
};

// 导入模板下载：列序与列名由后端模板登记表出，前端不另写一份，改列只需改后端
const handleDownloadTemplate = async () => {
  try {
    const blob = await downloadImportTemplate('crm_leads');
    await saveTemplateBlob(blob, 'crm_leads_template.xlsx');
    logger.info('[crm-leads] import template downloaded');
    ElMessage.success(t('crmLeads.message.templateDownloaded'));
  } catch (e: unknown) {
    const err = e as Error;
    logger.error(t('crmLeads.message.templateDownloadFailed'), err);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('crmLeads.message.templateDownloadFailed'));
    }
  }
};

//  P2-12 修复：原占位假成功，现接入真实导出 API 并触发浏览器下载
const handleExport = async () => {
  try {
    // 后端 export_leads 带 Query<LeadQuery> 并应用 lead_status/source/keyword；
    // 空串归一为 undefined，避免 Some("") 精确匹配把结果滤空。
    const blob = await exportLeads({
      keyword: queryParams.keyword || undefined,
      source: queryParams.source || undefined,
      lead_status: queryParams.lead_status || undefined,
    });
    triggerBlobDownload(
      blob,
      `${t('crmLeads.exportFile.filename')}_${new Date().toISOString().split('T')[0]}.xlsx`
    );
    ElMessage.success(t('crmLeads.message.exportSuccess'));
  } catch (error) {
    logger.error(t('crmLeads.message.exportFailed'), error);
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('crmLeads.message.exportFailed'));
    }
  }
};

const handleSelectionChange = (selection: LeadRow[]) => {
  // 选择变化（占位）
  logger.debug(t('crmLeads.message.selectionChanged'), selection.length);
};

const handleSizeChange = (val: number) => {
  pageSize.value = val;
  page.value = 1;
};

const handleCurrentChange = (val: number) => {
  page.value = val;
};

// D05 ：getSourceLabel/getStatusLabel/getPriorityLabel 改为函数，使 t() 在每次渲染时响应式求值
const getSourceLabel = (source: string) => {
  const labelMap: Record<string, string> = {
    WEBSITE: t('crmLeads.leadSource.website'),
    PHONE: t('crmLeads.leadSource.phone'),
    EXHIBITION: t('crmLeads.leadSource.exhibition'),
    REFERRAL: t('crmLeads.leadSource.referral'),
    OTHER: t('crmLeads.leadSource.other'),
  };
  return labelMap[source] || source;
};

const getStatusType = (status: string) => {
  return leadStatusTagType(status);
};

const getStatusLabel = (status: string) => {
  return t(leadStatusLabelKey(status));
};

const getPriorityType = (priority: string) => {
  const typeMap: Record<string, string> = {
    LOW: 'info',
    MEDIUM: '',
    HIGH: 'warning',
    URGENT: 'danger',
  };
  return typeMap[(priority || '').toUpperCase()] || '';
};

const getPriorityLabel = (priority: string) => {
  const labelMap: Record<string, string> = {
    LOW: t('crmLeads.priority.low'),
    MEDIUM: t('crmLeads.priority.medium'),
    HIGH: t('crmLeads.priority.high'),
    URGENT: t('crmLeads.priority.urgent'),
  };
  return labelMap[(priority || '').toUpperCase()] || priority;
};
</script>

<style scoped>
.crm-leads-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}

.header-left {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.page-title {
  margin: 0;
  font-size: 28px;
  font-weight: 600;
}

.header-actions {
  display: flex;
  gap: 10px;
}

.filter-card {
  margin-bottom: 20px;
}

.filter-form {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.table-card {
  margin-bottom: 20px;
}

.pagination-container {
  display: flex;
  justify-content: flex-end;
  margin-top: 20px;
}

.leads-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.leads-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.leads-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.leads-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.leads-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.leads-mobile .field-emphasis dd {
  font-weight: 500;
}

.leads-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.leads-mobile .card-actions .el-button {
  margin: 0;
}

.leads-mobile .pagination-container {
  justify-content: center;
  flex-wrap: wrap;
}
</style>
