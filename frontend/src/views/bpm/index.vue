<!--
  bpm/index.vue - 审批管理
  D05 ：接入 useI18n，所有硬编码中文迁移到 locales/zh-CN.ts + en-US.ts
-->
<template>
  <div class="bpm-page">
    <div class="page-header">
      <div class="header-left">
        <h1 class="page-title">{{ $t('bpm.title') }}</h1>
        <el-breadcrumb separator="/">
          <el-breadcrumb-item :to="{ path: '/' }">{{
            $t('bpm.breadcrumb.home')
          }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ $t('bpm.breadcrumb.bpm') }}</el-breadcrumb-item>
          <el-breadcrumb-item>{{ $t('bpm.breadcrumb.myApproval') }}</el-breadcrumb-item>
        </el-breadcrumb>
      </div>
    </div>

    <el-row v-if="canReadMonitorFace" :gutter="20" class="stats-row">
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card warning">
          <div class="stat-content">
            <div class="stat-icon pending-icon">
              <el-icon><Clock /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ $t('bpm.stats.pendingTasks') }}</div>
              <div class="stat-value">{{ stats.pendingTasks }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card">
          <div class="stat-content">
            <div class="stat-icon completed-icon">
              <el-icon><CircleCheck /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ $t('bpm.stats.completedTasks') }}</div>
              <div class="stat-value">{{ stats.completedTasks }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card highlight">
          <div class="stat-content">
            <div class="stat-icon urgent-icon">
              <el-icon><Warning /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ $t('bpm.stats.urgentTasks') }}</div>
              <div class="stat-value">{{ stats.urgentTasks }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card">
          <div class="stat-content">
            <div class="stat-icon avg-icon">
              <el-icon><Timer /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ $t('bpm.stats.avgProcessingTime') }}</div>
              <div class="stat-value">{{ avgProcessingTimeText }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <el-tabs v-model="activeTab" @tab-change="handleTabChange">
      <el-tab-pane :label="$t('bpm.tab.pending')" name="pending">
        <el-card shadow="hover" class="table-card">
          <!-- 手机卡片（<768 与流程定义表同断点同范式） -->
          <section v-if="isPhone" class="bpm-mobile">
            <ul class="card-list" :aria-label="$t('bpm.pendingTable.mobileCardAria')">
              <li v-for="task in pendingTasks" :key="task.id" class="card-item">
                <dl class="card-fields">
                  <div class="field-emphasis">
                    <dt>{{ $t('bpm.pendingTable.taskNo') }}</dt>
                    <dd>{{ task.task_no }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.pendingTable.taskName') }}</dt>
                    <dd>{{ task.node_name }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.pendingTable.applicant') }}</dt>
                    <dd>{{ task.applicant_name || task.actual_handler_name || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.pendingTable.applyTime') }}</dt>
                    <dd>{{ formatDateTime(task.created_at) }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.pendingTable.dueDate') }}</dt>
                    <dd :class="{ overdue: task.due_date && isOverdue(task.due_date) }">
                      {{ formatDateTime(task.due_date) }}
                    </dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.pendingTable.priority') }}</dt>
                    <dd>
                      <el-tag :type="getPriorityType(task.priority || '')" size="small">
                        {{ getPriorityText(task.priority || '') }}
                      </el-tag>
                    </dd>
                  </div>
                </dl>
                <div class="card-actions">
                  <el-button
                    v-permission="PERMISSIONS.BPM_TASK_APPROVE"
                    type="primary"
                    size="small"
                    @click="handleApprove(task)"
                    >{{ $t('bpm.pendingTable.approve') }}</el-button
                  >
                  <el-button
                    v-permission="PERMISSIONS.BPM_TASK_APPROVE"
                    type="danger"
                    size="small"
                    @click="handleReject(task)"
                    >{{ $t('bpm.pendingTable.reject') }}</el-button
                  >
                  <el-button size="small" @click="handleDetail(task)">{{
                    $t('bpm.pendingTable.detail')
                  }}</el-button>
                  <el-button
                    v-permission="PERMISSIONS.BPM_TASK_CREATE"
                    size="small"
                    @click="handleTransfer(task)"
                    >{{ $t('bpm.pendingTable.transfer') }}</el-button
                  >
                  <el-button
                    v-permission="PERMISSIONS.BPM_TASK_CREATE"
                    size="small"
                    @click="handleUrge(task)"
                    >{{ $t('bpm.pendingTable.urge') }}</el-button
                  >
                </div>
              </li>
            </ul>
          </section>
          <el-table
            v-else
            :data="pendingTasks"
            stripe
            :aria-label="$t('bpm.pendingTable.ariaLabel')"
          >
            <el-table-column
              prop="task_no"
              :label="$t('bpm.pendingTable.taskNo')"
              min-width="150"
              fixed
            />
            <el-table-column
              prop="node_name"
              :label="$t('bpm.pendingTable.taskName')"
              min-width="150"
            />
            <el-table-column
              prop="applicant_name"
              :label="$t('bpm.pendingTable.applicant')"
              width="120"
            >
              <template #default="{ row }">
                {{ row.applicant_name || row.actual_handler_name || '-' }}
              </template>
            </el-table-column>
            <el-table-column
              prop="created_at"
              :label="$t('bpm.pendingTable.applyTime')"
              width="160"
            />
            <el-table-column prop="due_date" :label="$t('bpm.pendingTable.dueDate')" width="160">
              <template #default="{ row }">
                <span v-if="row.due_date" :class="{ overdue: isOverdue(row.due_date) }">
                  {{ formatDateOnly(String(row.due_date)) }}
                </span>
                <span v-else>-</span>
              </template>
            </el-table-column>
            <el-table-column prop="priority" :label="$t('bpm.pendingTable.priority')" width="100">
              <template #default="{ row }">
                <el-tag :type="getPriorityType(row.priority)" size="small">
                  {{ getPriorityText(row.priority) }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column :label="$t('bpm.pendingTable.operation')" width="180" fixed="right">
              <template #default="{ row }">
                <el-button
                  v-permission="PERMISSIONS.BPM_TASK_APPROVE"
                  type="primary"
                  link
                  size="small"
                  @click="handleApprove(row as BPMTask)"
                  >{{ $t('bpm.pendingTable.approve') }}</el-button
                >
                <el-button
                  v-permission="PERMISSIONS.BPM_TASK_APPROVE"
                  type="danger"
                  link
                  size="small"
                  @click="handleReject(row as BPMTask)"
                  >{{ $t('bpm.pendingTable.reject') }}</el-button
                >
                <el-button type="warning" link size="small" @click="handleDetail(row as BPMTask)">{{
                  $t('bpm.pendingTable.detail')
                }}</el-button>
                <!-- 转办与催办（POST /bpm/tasks/{id}/transfer、/urge）末段不是路径动作关键字，
                     按方法派生同落 bpm-tasks:create；后端审批岗种子刻意不含该键，故两入口对审批人隐藏 -->
                <el-button
                  v-permission="PERMISSIONS.BPM_TASK_CREATE"
                  type="info"
                  link
                  size="small"
                  @click="handleTransfer(row as BPMTask)"
                  >{{ $t('bpm.pendingTable.transfer') }}</el-button
                >
                <el-button
                  v-permission="PERMISSIONS.BPM_TASK_CREATE"
                  type="danger"
                  link
                  size="small"
                  @click="handleUrge(row as BPMTask)"
                  >{{ $t('bpm.pendingTable.urge') }}</el-button
                >
              </template>
            </el-table-column>
          </el-table>
        </el-card>
      </el-tab-pane>

      <el-tab-pane :label="$t('bpm.tab.processed')" name="processed">
        <el-card shadow="hover" class="table-card">
          <section v-if="isPhone" class="bpm-mobile">
            <ul class="card-list" :aria-label="$t('bpm.processedTable.mobileCardAria')">
              <li v-for="task in processedTasks" :key="task.id" class="card-item">
                <dl class="card-fields">
                  <div class="field-emphasis">
                    <dt>{{ $t('bpm.processedTable.taskNo') }}</dt>
                    <dd>{{ task.task_no }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.processedTable.taskName') }}</dt>
                    <dd>{{ task.node_name }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.processedTable.handler') }}</dt>
                    <dd>{{ task.actual_handler_name || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.processedTable.completedAt') }}</dt>
                    <dd>{{ task.handled_at || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.processedTable.status') }}</dt>
                    <dd>
                      <el-tag :type="getTaskStatusType(task.status)" size="small">
                        {{ getTaskStatusText(task.status) }}
                      </el-tag>
                    </dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.processedTable.comment') }}</dt>
                    <dd>{{ task.approval_opinion || '-' }}</dd>
                  </div>
                </dl>
              </li>
            </ul>
          </section>
          <el-table
            v-else
            :data="processedTasks"
            stripe
            :aria-label="$t('bpm.processedTable.ariaLabel')"
          >
            <el-table-column prop="task_no" :label="$t('bpm.processedTable.taskNo')" fixed />
            <el-table-column
              prop="node_name"
              :label="$t('bpm.processedTable.taskName')"
              min-width="150"
            />
            <el-table-column
              prop="actual_handler_name"
              :label="$t('bpm.processedTable.handler')"
              width="120"
            />
            <el-table-column prop="handled_at" :label="$t('bpm.processedTable.completedAt')" />
            <el-table-column :label="$t('bpm.processedTable.status')" width="100">
              <template #default="{ row }">
                <el-tag :type="getTaskStatusType(row.status)" size="small">
                  {{ getTaskStatusText(row.status) }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="approval_opinion"
              :label="$t('bpm.processedTable.comment')"
              min-width="150"
              show-overflow-tooltip
            />
          </el-table>
        </el-card>
      </el-tab-pane>

      <el-tab-pane v-if="canReadMonitorFace" :label="$t('bpm.tab.monitor')" name="monitor">
        <div class="monitor-toolbar">
          <!-- 发起流程是 POST /bpm/process/start，按方法派生键 bpm-process:create；
               后端刻意不把这个键授给审批岗（发起审批由业务单据提交端点在服务层内部调用） -->
          <el-button
            v-permission="PERMISSIONS.BPM_PROCESS_CREATE"
            type="primary"
            @click="openStartProcessDialog"
            >{{ $t('bpm.monitorTable.startProcess') }}</el-button
          >
          <!-- 业务关联查询是 GET /bpm/business-relation → bpm-business-relation:read -->
          <el-button
            v-permission="PERMISSIONS.BPM_BUSINESS_RELATION_READ"
            @click="openBusinessRelationDialog"
            >{{ $t('bpm.monitorTable.businessRelation') }}</el-button
          >
        </div>
        <el-card shadow="hover" class="table-card">
          <template #header>{{ $t('bpm.monitorTable.instancesTitle') }}</template>
          <section v-if="isPhone" class="bpm-mobile">
            <ul class="card-list" :aria-label="$t('bpm.monitorTable.mobileCardAria')">
              <li v-for="instance in processInstances" :key="instance.id" class="card-item">
                <dl class="card-fields">
                  <div class="field-emphasis">
                    <dt>{{ $t('bpm.monitorTable.instanceId') }}</dt>
                    <dd>{{ instance.instance_no }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.monitorTable.title') }}</dt>
                    <dd>{{ instance.title }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.monitorTable.businessType') }}</dt>
                    <dd>{{ instance.business_type || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.monitorTable.startUser') }}</dt>
                    <dd>{{ instance.initiator_name || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.monitorTable.startTime') }}</dt>
                    <dd>{{ instance.started_at || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.monitorTable.currentNode') }}</dt>
                    <dd>{{ instance.current_node_name || '-' }}</dd>
                  </div>
                  <div>
                    <dt>{{ $t('bpm.monitorTable.status') }}</dt>
                    <dd>
                      <el-tag :type="getProcessStatusType(instance.status || '')" size="small">
                        {{ getProcessStatusText(instance.status || '') }}
                      </el-tag>
                    </dd>
                  </div>
                </dl>
                <div class="card-actions">
                  <el-button type="primary" size="small" @click="handleViewProcess(instance)">{{
                    $t('bpm.monitorTable.view')
                  }}</el-button>
                  <el-button size="small" @click="handleProcessImage(instance)">{{
                    $t('bpm.monitorTable.processImage')
                  }}</el-button>
                  <el-button size="small" @click="handleTrace(instance)">{{
                    $t('bpm.initiatedTable.trace')
                  }}</el-button>
                  <el-button
                    v-permission="PERMISSIONS.BPM_INSTANCE_CANCEL"
                    size="small"
                    @click="handleCancel(instance)"
                    >{{ $t('bpm.initiatedTable.cancel') }}</el-button
                  >
                </div>
              </li>
            </ul>
          </section>
          <el-table
            v-else
            :data="processInstances"
            stripe
            :aria-label="$t('bpm.monitorTable.ariaLabel')"
          >
            <el-table-column
              prop="instance_no"
              :label="$t('bpm.monitorTable.instanceId')"
              min-width="160"
              fixed
            />
            <el-table-column prop="title" :label="$t('bpm.monitorTable.title')" min-width="150" />
            <el-table-column
              prop="business_type"
              :label="$t('bpm.monitorTable.businessType')"
              width="140"
            />
            <el-table-column
              prop="initiator_name"
              :label="$t('bpm.monitorTable.startUser')"
              width="120"
            />
            <el-table-column prop="started_at" :label="$t('bpm.monitorTable.startTime')" />
            <el-table-column
              prop="current_node_name"
              :label="$t('bpm.monitorTable.currentNode')"
              width="140"
            />
            <el-table-column prop="status" :label="$t('bpm.monitorTable.status')" width="120">
              <template #default="{ row }">
                <el-tag :type="getProcessStatusType(row.status)" size="small">
                  {{ getProcessStatusText(row.status) }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column
              :label="$t('bpm.monitorTable.operation')"
              width="240"
              :fixed="isPhone ? false : 'right'"
            >
              <template #default="{ row }">
                <el-button
                  type="primary"
                  link
                  size="small"
                  @click="handleViewProcess(row as BPMInstance)"
                  >{{ $t('bpm.monitorTable.view') }}</el-button
                >
                <el-button
                  type="info"
                  link
                  size="small"
                  @click="handleProcessImage(row as BPMInstance)"
                  >{{ $t('bpm.monitorTable.processImage') }}</el-button
                >
                <el-button
                  type="primary"
                  link
                  size="small"
                  @click="handleTrace(row as BPMInstance)"
                  >{{ $t('bpm.initiatedTable.trace') }}</el-button
                >
                <el-button
                  v-permission="PERMISSIONS.BPM_INSTANCE_CANCEL"
                  type="info"
                  link
                  size="small"
                  @click="handleCancel(row as BPMInstance)"
                  >{{ $t('bpm.initiatedTable.cancel') }}</el-button
                >
              </template>
            </el-table-column>
          </el-table>
        </el-card>
      </el-tab-pane>
    </el-tabs>

    <!-- 审批弹窗：同意/不同意 + 原因（不同意必填，同意可填意见） -->
    <el-dialog
      v-model="approveDialog.visible"
      :title="
        approveDialog.action === 'approve'
          ? $t('bpm.pendingTable.approve')
          : $t('bpm.pendingTable.reject')
      "
      width="520px"
      destroy-on-close
      :aria-label="$t('bpm.pendingTable.approveDialogAria')"
    >
      <el-form :model="approveDialog" label-width="100px">
        <el-form-item :label="$t('bpm.pendingTable.approveTaskName')">
          <span>{{ approveDialog.taskName }}</span>
        </el-form-item>
        <el-form-item
          :label="$t('bpm.pendingTable.approveOpinion')"
          :required="approveDialog.action === 'reject'"
        >
          <el-input
            v-model="approveDialog.opinion"
            type="textarea"
            :rows="4"
            :placeholder="
              approveDialog.action === 'approve'
                ? $t('bpm.pendingTable.approveOpinionPlaceholder')
                : $t('bpm.pendingTable.rejectReasonPlaceholder')
            "
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="approveDialog.visible = false">{{ $t('common.cancel') }}</el-button>
        <el-button
          :type="approveDialog.action === 'approve' ? 'success' : 'danger'"
          :loading="approveDialog.loading"
          @click="confirmApproveDialog"
          >{{ $t('common.confirm') }}</el-button
        >
      </template>
    </el-dialog>

    <el-dialog
      v-model="startProcessDialog.visible"
      :title="$t('bpm.startProcessDialog.title')"
      width="500px"
      destroy-on-close
      :aria-label="$t('bpm.startProcessDialog.ariaLabel')"
    >
      <el-form
        :model="startProcessDialog"
        label-width="100px"
        :aria-label="$t('bpm.startProcessDialog.formAriaLabel')"
      >
        <el-form-item :label="$t('bpm.startProcessDialog.processKey')">
          <el-input
            v-model="startProcessDialog.processKey"
            :placeholder="$t('bpm.startProcessDialog.processKeyPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('bpm.startProcessDialog.businessType')">
          <el-input
            v-model="startProcessDialog.businessType"
            :placeholder="$t('bpm.startProcessDialog.businessTypePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('bpm.startProcessDialog.businessId')">
          <NumericInput
            v-model="startProcessDialog.businessId"
            :placeholder="$t('bpm.startProcessDialog.businessIdPlaceholder')"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="$t('bpm.startProcessDialog.processTitle')">
          <el-input
            v-model="startProcessDialog.processTitle"
            :placeholder="$t('bpm.startProcessDialog.processTitlePlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="startProcessDialog.visible = false">{{
          $t('bpm.startProcessDialog.cancel')
        }}</el-button>
        <el-button
          type="primary"
          :loading="startProcessDialog.loading"
          @click="handleStartProcess"
          >{{ $t('bpm.startProcessDialog.confirm') }}</el-button
        >
      </template>
    </el-dialog>

    <el-dialog
      v-model="businessRelation.visible"
      :title="$t('bpm.businessRelationDialog.title')"
      width="520px"
      destroy-on-close
      :aria-label="$t('bpm.businessRelationDialog.ariaLabel')"
    >
      <el-form label-width="100px" :aria-label="$t('bpm.businessRelationDialog.formAriaLabel')">
        <el-form-item :label="$t('bpm.businessRelationDialog.businessType')">
          <el-input
            v-model="businessRelation.businessType"
            :placeholder="$t('bpm.businessRelationDialog.businessTypePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('bpm.businessRelationDialog.businessId')">
          <NumericInput
            v-model="businessRelation.businessId"
            :placeholder="$t('bpm.businessRelationDialog.businessIdPlaceholder')"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleQueryBusinessRelation">{{
            $t('bpm.businessRelationDialog.query')
          }}</el-button>
        </el-form-item>
      </el-form>
      <div v-if="businessRelation.result" class="relation-result">
        <el-descriptions :column="1" border>
          <el-descriptions-item :label="$t('bpm.businessRelationDialog.hasProcess')">{{
            businessRelation.result.has_process
              ? $t('bpm.businessRelationDialog.yes')
              : $t('bpm.businessRelationDialog.no')
          }}</el-descriptions-item>
          <el-descriptions-item :label="$t('bpm.businessRelationDialog.instanceId')">{{
            businessRelation.result.instance_no
          }}</el-descriptions-item>
          <el-descriptions-item :label="$t('bpm.businessRelationDialog.status')">{{
            getProcessStatusText(businessRelation.result.process_status)
          }}</el-descriptions-item>
          <el-descriptions-item :label="$t('bpm.businessRelationDialog.startTime')">{{
            businessRelation.result.started_at
          }}</el-descriptions-item>
          <el-descriptions-item :label="$t('bpm.businessRelationDialog.endTime')">{{
            businessRelation.result.completed_at
          }}</el-descriptions-item>
          <el-descriptions-item :label="$t('bpm.businessRelationDialog.taskProgress')">{{
            businessRelation.result.completed_tasks + ' / ' + businessRelation.result.task_count
          }}</el-descriptions-item>
        </el-descriptions>
      </div>
    </el-dialog>

    <el-dialog
      v-model="transfer.visible"
      :title="$t('bpm.message.transferTitle')"
      width="500px"
      destroy-on-close
      :aria-label="$t('bpm.message.transferTitle')"
    >
      <el-form label-width="100px" :aria-label="$t('bpm.message.transferTitle')">
        <el-form-item :label="$t('bpm.approval.transferDialog.targetAssignee')">
          <el-select
            v-model="transfer.assigneeId"
            filterable
            :placeholder="$t('bpm.approval.transferDialog.assigneePlaceholder')"
            style="width: 100%"
          >
            <el-option
              v-for="u in transfer.candidates"
              :key="u.id"
              :label="`${u.real_name}（${u.username}）`"
              :value="u.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('bpm.message.transferComment')">
          <el-input
            v-model="transfer.reason"
            type="textarea"
            :rows="3"
            :placeholder="$t('bpm.approval.transferDialog.commentPlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="transfer.visible = false">{{ $t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="transfer.loading" @click="confirmTransfer">
          {{ $t('common.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { formatDateOnly, formatDateTime } from '@/utils';
import { isGlobalErrorShown } from '@/api/request';
import { isDialogDismissal } from '@/utils/monitor';
import { computed, ref, reactive, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { Clock, CircleCheck, Warning, Timer } from '@element-plus/icons-vue';
// D14 Batch 5b：原 bpmApi 对象已转风格 B 函数
import {
  getBpmTaskList,
  getBpmInstanceListForMonitor,
  approveBpmTask,
  getBpmInstanceById,
  transferBpmTask,
  urgeBpmTask,
  getBpmApprovalChain,
  getBpmProcessVisualization,
  cancelBpmInstance,
  startBpmProcess,
  getBpmBusinessRelation,
  getBpmMonitorStats,
} from '@/api/bpm';
import type {
  BPMTask,
  BPMInstance,
  BpmBusinessRelation,
  BpmInstanceDetail,
  BPMTaskStatus,
  ApprovalChainItem,
} from '@/api/bpm';
import { useUserStore } from '@/store/user';
import { getUserList, type User } from '@/api/user';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { getSalesOrderById } from '@/api/sales';
import { getPurchaseOrderById } from '@/api/purchase';
import { getQuotation } from '@/api/quotation';
import { hasRoutePermission } from '@/utils/permissions';
import { PERMISSIONS } from '@/constants/permissions';
import NumericInput from '@/components/NumericInput.vue';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
const userStore = useUserStore();

// 全局流程监控面（/bpm/monitor/*）未按发起人收窄，只有持 bpm-monitor:read 的角色可读；
// 与 v-permission 指令同源判定（列表级宽松匹配 hasRoutePermission），无该键的角色不渲染
// 统计卡区与流程实例页签，也不发该面查询（否则开页即 403）。
const canReadMonitorFace = computed(() =>
  hasRoutePermission(PERMISSIONS.BPM_MONITOR_READ, userStore.userInfo?.permissions || [])
);

//   P2-1 修复：el-tag type 联合字面量类型，替代 Record<string, any>
type TagType = 'success' | 'warning' | 'info' | 'primary' | 'danger';

const activeTab = ref('pending');

const stats = ref({
  pendingTasks: 0,
  completedTasks: 0,
  urgentTasks: 0,
  /** 后端给分钟数，无已完成样本时为 null（不用 0 冒充"处理很快"） */
  avgProcessingTime: null as number | null,
});

const avgProcessingTimeText = computed(() =>
  stats.value.avgProcessingTime === null
    ? t('bpm.stats.noSample')
    : `${Math.round(stats.value.avgProcessingTime)}${t('bpm.stats.minuteUnit')}`
);

//   P2-1 修复：any[] 改为具体类型 BPMTask[]/BPMInstance[]
const pendingTasks = ref<BPMTask[]>([]);
const processedTasks = ref<BPMTask[]>([]);
const processInstances = ref<BPMInstance[]>([]);
// 业务关系查询结果（后端扁平 BpmBusinessRelation）
const businessRelation = reactive<{
  visible: boolean;
  businessType: string;
  businessId: number | null;
  result: BpmBusinessRelation | null;
}>({
  visible: false,
  businessType: '',
  businessId: null,
  result: null,
});
// 启动流程对话框
// 字段以后端 StartProcessRequest 为准（models/dto/bpm_dto.rs）：
// process_key / business_type / business_id / title 必填，
// initiator_id / initiator_name 取登录用户，无 business_key 字段。
const startProcessDialog = reactive<{
  visible: boolean;
  loading: boolean;
  processKey: string;
  businessType: string;
  businessId: number | null;
  processTitle: string;
}>({
  visible: false,
  loading: false,
  processKey: '',
  businessType: '',
  businessId: null,
  processTitle: '',
});

const getPriorityType = (priority: string): TagType => {
  const map: Record<string, TagType> = { high: 'danger', medium: 'warning', low: 'info' };
  return map[priority] || 'info';
};

const getPriorityText = (priority: string) => {
  const map: Record<string, string> = {
    high: t('bpm.priority.high'),
    medium: t('bpm.priority.medium'),
    low: t('bpm.priority.low'),
  };
  return map[priority] || priority;
};

// 流程实例状态词表为大写（models/status/bpm_crm_contract.rs bpm_instance）
const getProcessStatusType = (status: string): TagType => {
  const map: Record<string, TagType> = {
    PROCESSING: 'primary',
    COMPLETED: 'success',
    TERMINATED: 'danger',
    CANCELLED: 'info',
  };
  return map[status] || 'info';
};

const getProcessStatusText = (status: string) => {
  const map: Record<string, string> = {
    PROCESSING: t('bpm.processStatus.processing'),
    COMPLETED: t('bpm.processStatus.completed'),
    TERMINATED: t('bpm.processStatus.terminated'),
    CANCELLED: t('bpm.processStatus.cancelled'),
  };
  return map[status] || status;
};

// 任务状态词表为小写（models/status/bpm_crm_contract.rs bpm_task）
const getTaskStatusType = (status: string | null | undefined): TagType => {
  const map: Record<BPMTaskStatus, TagType> = {
    pending: 'warning',
    completed: 'success',
    rejected: 'danger',
    cancelled: 'info',
  };
  return status ? map[status as BPMTaskStatus] || 'info' : 'info';
};

const getTaskStatusText = (status: string | null | undefined) => {
  const map: Record<BPMTaskStatus, string> = {
    pending: t('bpm.taskStatus.pending'),
    completed: t('bpm.taskStatus.completed'),
    rejected: t('bpm.taskStatus.rejected'),
    cancelled: t('bpm.taskStatus.cancelled'),
  };
  return status ? map[status as BPMTaskStatus] || status : status || '';
};

const isOverdue = (dueDate: string) => {
  return new Date(dueDate) < new Date();
};

const handleTabChange = (tabName: string) => {
  if (tabName === 'pending') {
    fetchPendingTasks();
  } else if (tabName === 'processed') {
    fetchProcessedTasks();
  } else if (tabName === 'monitor') {
    fetchProcessInstances();
    fetchMonitorStats();
  }
};

const fetchPendingTasks = async () => {
  try {
    const res = await getBpmTaskList({ status: 'pending', page_size: 100 });
    pendingTasks.value = res.data?.items || [];
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('bpm.message.fetchPendingFailed')
      );
    }
    pendingTasks.value = [];
  }
};

const fetchProcessedTasks = async () => {
  try {
    const res = await getBpmTaskList({ status: 'completed' });
    processedTasks.value = res.data?.items || [];
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('bpm.message.fetchProcessedFailed')
      );
    }
    processedTasks.value = [];
  }
};

const fetchProcessInstances = async () => {
  try {
    const res = await getBpmInstanceListForMonitor();
    processInstances.value = res.data?.items || [];
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('bpm.message.fetchInstancesFailed')
      );
    }
    processInstances.value = [];
  }
};

// 监控统计：接入 getBpmMonitorStats（/bpm/monitor/stats）填充首页 4 个统计卡片
const fetchMonitorStats = async () => {
  try {
    const res = await getBpmMonitorStats();
    const d = res.data;
    if (d) {
      stats.value.pendingTasks = d.pending_tasks;
      stats.value.completedTasks = d.completed_tasks;
      stats.value.urgentTasks = d.overdue_tasks;
      stats.value.avgProcessingTime = d.avg_process_duration_minutes;
    }
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('bpm.message.fetchMonitorStatsFailed')
      );
    }
  }
};

// 启动流程：接入 startBpmProcess（/bpm/process/start）
const handleStartProcess = async () => {
  if (!startProcessDialog.processKey) {
    ElMessage.warning(t('bpm.message.processKeyRequired'));
    return;
  }
  if (!startProcessDialog.businessType) {
    ElMessage.warning(t('bpm.message.businessTypeRequired'));
    return;
  }
  if (startProcessDialog.businessId == null) {
    ElMessage.warning(t('bpm.message.businessIdRequired'));
    return;
  }
  if (!startProcessDialog.processTitle) {
    ElMessage.warning(t('bpm.message.processTitleRequired'));
    return;
  }
  // 发起人身份取登录态：后端 StartProcessRequest 必填 initiator_id / initiator_name
  //（models/dto/bpm_dto.rs），不伪造、不硬编码
  const user = userStore.userInfo;
  if (!user) {
    ElMessage.error(t('bpm.message.currentUserMissing'));
    return;
  }
  startProcessDialog.loading = true;
  try {
    const res = await startBpmProcess({
      process_key: startProcessDialog.processKey,
      business_type: startProcessDialog.businessType,
      business_id: startProcessDialog.businessId,
      title: startProcessDialog.processTitle,
      initiator_id: user.id,
      initiator_name: user.real_name || user.username,
      initiator_department_id: user.department_id,
    });
    ElMessage.success(
      t('bpm.message.startProcessSuccess', { instanceId: res.data?.instance_id || '' })
    );
    startProcessDialog.visible = false;
    startProcessDialog.processKey = '';
    startProcessDialog.businessType = '';
    startProcessDialog.businessId = null;
    startProcessDialog.processTitle = '';
    // 该页的实例列表与统计卡都取自监控面，无该面键的角色不刷新（发起入口本身已按
    // bpm-process:create 隐藏，走到这里的只有持监控键或通配权限的角色）
    if (canReadMonitorFace.value) {
      fetchMonitorStats();
      fetchProcessInstances();
    }
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('bpm.message.startProcessFailed')
      );
    }
  } finally {
    startProcessDialog.loading = false;
  }
};

// 业务关系查询：接入 getBpmBusinessRelation（/bpm/business-relation）
const handleQueryBusinessRelation = async () => {
  if (!businessRelation.businessType || businessRelation.businessId == null) {
    ElMessage.warning(t('bpm.message.businessRelationInputRequired'));
    return;
  }
  try {
    const res = await getBpmBusinessRelation(
      businessRelation.businessType,
      businessRelation.businessId
    );
    // 后端恒返回扁平 BpmBusinessRelation：未关联时 has_process=false / instance_id=0，
    // 而非 null（services/bpm_ops/instance.rs）。整包存入 result。
    businessRelation.result = res.data ?? null;
    if (businessRelation.result && !businessRelation.result.has_process) {
      ElMessage.info(t('bpm.message.businessRelationNotFound'));
    }
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('bpm.message.fetchBusinessRelationFailed')
      );
    }
    businessRelation.result = null;
  }
};

const openStartProcessDialog = () => {
  startProcessDialog.visible = true;
};

const openBusinessRelationDialog = () => {
  businessRelation.visible = true;
};

// 审批弹窗状态：同意/不同意 + 原因（不同意必填，同意可填意见）
const approveDialog = reactive({
  visible: false,
  loading: false,
  taskId: 0,
  taskName: '',
  action: 'approve' as 'approve' | 'reject',
  opinion: '',
});

const openApproveDialog = (row: BPMTask, action: 'approve' | 'reject') => {
  const user = userStore.userInfo;
  if (!user) {
    ElMessage.error(t('bpm.message.currentUserMissing'));
    return;
  }
  approveDialog.taskId = row.id;
  approveDialog.taskName = row.node_name || '';
  approveDialog.action = action;
  approveDialog.opinion = '';
  approveDialog.visible = true;
};

const handleApprove = (row: BPMTask) => openApproveDialog(row, 'approve');
const handleReject = (row: BPMTask) => openApproveDialog(row, 'reject');

const confirmApproveDialog = async () => {
  const user = userStore.userInfo;
  if (!user) {
    ElMessage.error(t('bpm.message.currentUserMissing'));
    return;
  }
  const opinion = approveDialog.opinion.trim();
  // 不同意必填原因：缺原因直接拦下，不静默提交
  if (approveDialog.action === 'reject' && !opinion) {
    ElMessage.error(t('bpm.pendingTable.rejectReasonRequired'));
    return;
  }
  approveDialog.loading = true;
  try {
    // 任务主键为 id（models/bpm_task.rs）；审批意见字段为 approval_opinion；
    // action 取值域 approve | reject（services/bpm_ops/task.rs）
    await approveBpmTask({
      task_id: approveDialog.taskId,
      handler_id: user.id,
      handler_name: user.real_name || user.username,
      action: approveDialog.action,
      approval_opinion: opinion || undefined,
    });
    ElMessage.success(
      approveDialog.action === 'approve'
        ? t('bpm.message.approveSuccess')
        : t('bpm.pendingTable.rejectSuccess')
    );
    approveDialog.visible = false;
    fetchPendingTasks();
  } catch (e) {
    if (!isDialogDismissal(e)) logger.error(String(e));
  } finally {
    approveDialog.loading = false;
  }
};

// 后端详情为嵌套 ProcessInstanceDetail（services/bpm_service_dto.rs）：
// instance 为 bpm_process_instance::Model，流程名称取顶层 definition_name。
// 业务类型为后端写入码（sales_order/purchase_order/BPM…），词表外原值原样显示。
const businessTypeText = (businessType: string) => {
  const map: Record<string, string> = {
    sales_order: t('bpm.detail.businessTypeSalesOrder'),
    purchase_order: t('bpm.detail.businessTypePurchaseOrder'),
    BPM: t('bpm.detail.businessTypeGeneric'),
  };
  return map[businessType] || businessType;
};

const buildDetailLines = (d: BpmInstanceDetail): string[] => [
  `${t('bpm.detail.instanceId')}：${d.instance.instance_no}`,
  `${t('bpm.detail.businessType')}：${businessTypeText(d.instance.business_type)}`,
  `${t('bpm.detail.businessNo')}：${d.instance.title || d.instance.instance_no}`,
  `${t('bpm.detail.processName')}：${d.definition_name}`,
  `${t('bpm.detail.startUser')}：${d.instance.initiator_name}`,
  `${t('bpm.detail.startTime')}：${d.instance.started_at ?? ''}`,
  `${t('bpm.detail.endTime')}：${d.instance.completed_at ?? ''}`,
  `${t('bpm.detail.currentStatus')}：${getProcessStatusText(d.instance.status ?? '')}`,
  `${t('bpm.detail.currentNode')}：${d.instance.current_node_name ?? ''}`,
  `${t('bpm.detail.currentHandlers')}：${
    (d.instance.current_handler_names || []).join('、') || '-'
  }`,
  ...buildApprovalHistoryLines(d.approval_chain),
];

// 审批历史逐节点：处理人、结论、意见、完成时间（后端 ApprovalChainNode 字段）
const buildApprovalHistoryLines = (chain: ApprovalChainItem[]): string[] =>
  chain.map((item, index) => {
    const parts = [`${index + 1}. ${item.node_name}`];
    if (item.assignee_name) parts.push(`（${item.assignee_name}）`);
    parts.push(`- ${getTaskStatusText(item.status)}`);
    if (item.comment) parts.push(`（${item.comment}）`);
    if (item.completed_at) parts.push(` @ ${item.completed_at}`);
    return `${t('bpm.detail.approvalHistory')} ${parts.join('')}`;
  });

/** 审批业务单据金额与明细富化：复用各业务域既有详情接口，按 business_type 分派。
 *  金额与明细属关联业务单据真实数据，取不到时显式记错、不臆造。 */
async function buildBusinessDetailLines(d: BpmInstanceDetail): Promise<string[]> {
  const id = d.instance.business_id;
  const type = d.instance.business_type;
  if (!id || !['sales_order', 'purchase_order', 'quotation'].includes(type)) return [];
  try {
    let amount = '';
    let currency = '';
    let items: Array<{
      name?: string | null;
      quantity: string;
      unitPrice: string;
      amount: string;
    }> = [];
    if (type === 'sales_order') {
      const res = await getSalesOrderById(id);
      const data = res.data;
      amount = String(data.total_amount);
      currency = data.currency;
      items = data.items.map(it => ({
        name: it.product_name,
        quantity: String(it.quantity),
        unitPrice: String(it.unit_price),
        amount: String(it.subtotal),
      }));
    } else if (type === 'purchase_order') {
      const res = await getPurchaseOrderById(id);
      const data = res.data;
      amount = String(data.total_amount);
      currency = data.currency;
      items = data.items.map(it => ({
        name: it.product_name,
        quantity: String(it.quantity),
        unitPrice: String(it.unit_price),
        amount: String(it.total_amount),
      }));
    } else {
      const res = await getQuotation(id);
      const data = res.data;
      amount = String(data.total_amount);
      currency = data.currency;
      items = data.items.map(it => ({
        name: it.product_name,
        quantity: String(it.quantity),
        unitPrice: String(it.unit_price),
        amount: String(it.amount),
      }));
    }
    const lines = [`${t('bpm.detail.amount')}：${amount}${currency ? ` ${currency}` : ''}`];
    if (items.length > 0) {
      lines.push(t('bpm.detail.businessItems'));
      items.forEach((it, index) => {
        lines.push(
          t('bpm.detail.itemRow', {
            index: index + 1,
            name: it.name || '-',
            quantity: it.quantity,
            unitPrice: it.unitPrice,
            amount: it.amount,
          })
        );
      });
    }
    return lines;
  } catch (e: unknown) {
    logAuxLoadFailure(t('bpm.detail.businessDetailLoadFailed'), e);
    return [];
  }
}

// a P1-1 修复：接入 getInstanceDetail API 展示任务关联的流程实例详情
const handleDetail = async (row: BPMTask) => {
  try {
    // 任务指向的实例主键为外键 instance_id（models/bpm_task.rs）
    const instanceId = row.instance_id;
    if (!instanceId) {
      ElMessage.warning(t('bpm.message.instanceIdNotFound'));
      return;
    }
    const res = await getBpmInstanceById(String(instanceId));
    const d = res.data;
    if (!d) {
      ElMessage.warning(t('bpm.message.instanceDetailNotFound'));
      return;
    }
    const businessLines = await buildBusinessDetailLines(d);
    const lines = [...buildDetailLines(d), ...businessLines];
    await ElMessageBox.alert(lines.join('\n'), t('bpm.detail.taskDetailTitle'), {
      confirmButtonText: t('bpm.message.close'),
    });
  } catch (e) {
    if (!isDialogDismissal(e)) logger.error(String(e));
    const err = e as Error;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('bpm.message.fetchDetailFailed'));
    }
  }
};

const transfer = reactive<{
  visible: boolean;
  taskId: number;
  assigneeId?: number;
  reason: string;
  candidates: User[];
  loading: boolean;
}>({
  visible: false,
  taskId: 0,
  assigneeId: undefined,
  reason: '',
  candidates: [],
  loading: false,
});

const handleTransfer = async (row: BPMTask) => {
  transfer.taskId = row.id;
  transfer.assigneeId = undefined;
  transfer.reason = '';
  transfer.visible = true;
  // 转办候选人（/users → users:read）属辅助取数，无读权不发请求
  if (!hasRoutePermission('users:read', userStore.userInfo?.permissions || [])) {
    transfer.candidates = [];
    logger.warn('BPM transfer candidates skipped: users:read not granted');
    return;
  }
  try {
    const res = await getUserList({ page: 1, page_size: 200 });
    transfer.candidates = res.data.users;
  } catch (e) {
    // 候选人取不到时不猜接收人：清空列表并显式报错，避免退化成手填内部 ID。
    transfer.candidates = [];
    logger.error(String(e));
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('message.loadFailed'));
    }
  }
};

/** 提交转办：接收人必选（后端 new_assignee_id: i32），转交意见按操作者所填原样提交 */
const confirmTransfer = async () => {
  if (transfer.assigneeId === undefined) {
    ElMessage.warning(t('bpm.approval.transferDialog.assigneeRequired'));
    return;
  }
  transfer.loading = true;
  try {
    // 任务主键为 id（models/bpm_task.rs）；三参对齐后端
    // TransferTaskRequest { new_assignee_id, transfer_reason }（handlers/bpm_handler.rs）
    await transferBpmTask(transfer.taskId, transfer.assigneeId, transfer.reason);
    ElMessage.success(t('bpm.message.transferSuccess'));
    transfer.visible = false;
    fetchPendingTasks();
  } catch (e) {
    logger.error(String(e));
  } finally {
    transfer.loading = false;
  }
};

const handleUrge = async (row: BPMTask) => {
  try {
    await ElMessageBox.confirm(t('bpm.message.urgeConfirm'), t('bpm.message.urgeConfirmTitle'), {
      type: 'warning',
    });
    // urgeBpmTask 第二参为必填催办消息（后端 UrgeTaskRequest.urge_message，
    // handlers/bpm_handler.rs）；任务主键为 id（models/bpm_task.rs）
    await urgeBpmTask(row.id, t('bpm.message.urgeMessage'));
    ElMessage.success(t('bpm.message.urgeSuccess'));
  } catch (e) {
    if (!isDialogDismissal(e)) logger.error(String(e));
  }
};

// a P1-1 修复：接入 getApprovalChain API 展示流程审批链追溯
//   P2-1 修复：row 联合类型 BPMTask | BPMInstance，替代 any
const handleTrace = async (row: BPMTask | BPMInstance) => {
  try {
    // BPMTask 的外键字段为 instance_id（models/bpm_task.rs），
    // BPMInstance 的主键即 id（models/bpm_process_instance.rs）
    const instanceId = 'instance_id' in row ? row.instance_id : row.id;
    if (!instanceId) {
      ElMessage.warning(t('bpm.message.instanceIdNotFound'));
      return;
    }
    const res = await getBpmApprovalChain(String(instanceId));
    const chain = res.data || [];
    if (chain.length === 0) {
      await ElMessageBox.alert(
        t('bpm.message.noApprovalChain'),
        t('bpm.message.approvalChainTitle'),
        { confirmButtonText: t('bpm.message.close') }
      );
      return;
    }
    // 审批链条目字段以后端 ApprovalChainNode 为准
    //（services/bpm_service_dto.rs）：无 order/approver_name/approved_at，
    // 序号由前端按下标生成，处理人=assignee_name，完成时间=completed_at
    const lines = chain.map(
      (item, index) =>
        `${index + 1}. ${item.node_name}${item.assignee_name ? `（${item.assignee_name}）` : ''} - ${item.status}${item.comment ? `（${item.comment}）` : ''}${item.completed_at ? ` @ ${item.completed_at}` : ''}`
    );
    await ElMessageBox.alert(lines.join('\n'), t('bpm.detail.traceTitle', { instanceId }), {
      confirmButtonText: t('bpm.message.close'),
    });
  } catch (e) {
    if (!isDialogDismissal(e)) logger.error(String(e));
    const err = e as Error;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('bpm.message.fetchApprovalChainFailed'));
    }
  }
};
// d-3 修复：接入 cancelInstance API 真实撤回流程
const handleCancel = async (row: BPMInstance) => {
  try {
    const confirmRes = await ElMessageBox.confirm(
      // 面向用户展示实例单号 instance_no（models/bpm_process_instance.rs）
      t('bpm.message.cancelConfirm', { instanceId: row.instance_no }),
      t('bpm.message.cancelConfirmTitle'),
      {
        type: 'warning',
        confirmButtonText: t('bpm.message.cancelConfirmButton'),
        cancelButtonText: t('bpm.message.cancelCancelButton'),
        inputPlaceholder: t('bpm.message.cancelReasonPlaceholder'),
        showInput: true,
        inputType: 'textarea',
      }
    );
    const reason =
      typeof confirmRes === 'string' && confirmRes.trim() ? confirmRes.trim() : undefined;
    // 后端 cancel_instance 接收 i32 主键 id（非字符串 instance_no）
    await cancelBpmInstance(row.id, reason);
    ElMessage.success(t('bpm.message.cancelSuccess'));
    // 撤回按钮位于监控 tab 的流程实例表内，刷新该列表即可
    fetchProcessInstances();
  } catch (e: unknown) {
    if (isDialogDismissal(e)) return;
    const err = e as Error;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('bpm.message.cancelFailed'));
    }
    logger.error(t('bpm.message.withdrawFailed'), err.message);
  }
};
// a P1-1 修复：接入 getInstanceDetail API 展示流程实例详情
const handleViewProcess = async (row: BPMInstance) => {
  try {
    // 后端 detail 路径参数为实例主键 id（handlers/bpm_handler.rs，
    // services/bpm_ops/instance.rs find_by_id）
    const res = await getBpmInstanceById(String(row.id));
    const d = res.data;
    if (!d) {
      ElMessage.warning(t('bpm.message.instanceDetailNotFound'));
      return;
    }
    const lines = buildDetailLines(d);
    await ElMessageBox.alert(lines.join('\n'), t('bpm.detail.processDetailTitle'), {
      confirmButtonText: t('bpm.message.close'),
    });
  } catch (e) {
    if (!isDialogDismissal(e)) logger.error(String(e));
    const err = e as Error;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('bpm.message.fetchProcessDetailFailed'));
    }
  }
};
// a P1-1 修复：接入 getProcessVisualization API 展示流程图信息
const handleProcessImage = async (row: BPMInstance) => {
  try {
    // 后端 visualization 路径参数为实例主键 id（handlers/bpm_handler.rs find_by_id）
    const res = await getBpmProcessVisualization(String(row.id));
    const d = res.data;
    if (!d) {
      ElMessage.warning(t('bpm.message.processImageNotFound'));
      return;
    }
    // 后端返回嵌套 { instance, definition, tasks, timeline }（handlers/bpm_handler.rs）
    const lines = [
      `${t('bpm.detail.instanceId')}：${d.instance.instance_no}`,
      `${t('bpm.detail.processName')}：${d.definition?.name ?? ''}`,
      `${t('bpm.detail.currentStatus')}：${getProcessStatusText(d.instance.status ?? '')}`,
      `${t('bpm.detail.activityHistory')}：${d.tasks.map(node => node.node_name).join(' → ')}`,
    ];
    await ElMessageBox.alert(
      lines.join('\n'),
      // 面向用户展示实例单号 instance_no（models/bpm_process_instance.rs）
      t('bpm.detail.processImageTitle', { instanceId: row.instance_no }),
      {
        confirmButtonText: t('bpm.message.close'),
      }
    );
  } catch (e) {
    if (!isDialogDismissal(e)) logger.error(String(e));
    const err = e as Error;
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('bpm.message.fetchProcessImageFailed'));
    }
  }
};

onMounted(() => {
  fetchPendingTasks();
  // 顶部统计卡取自全局流程监控面（GET /bpm/monitor/stats，未按发起人收窄）：
  // 无 bpm-monitor:read 的角色（如仅持审批岗键的域经理）开页不发该查询，否则必 403。
  if (canReadMonitorFace.value) fetchMonitorStats();
});
</script>

<style scoped>
.bpm-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  margin-bottom: 24px;
}
.header-left .page-title {
  font-size: 28px;
  font-weight: 600;
  color: var(--bx-text-primary);
  margin: 0 0 12px 0;
}
.stats-row {
  margin-bottom: 20px;
}
.stat-card {
  border-radius: 12px;
  transition: all 0.3s ease;
}
.stat-card:hover {
  transform: translateY(-4px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
}
.stat-card.highlight {
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
}
.stat-card.highlight .stat-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}
.stat-card.highlight .stat-label,
.stat-card.highlight .stat-value {
  color: white;
}
.stat-card.warning {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-warm-end) 0%,
    var(--bx-gradient-warm-start) 100%
  );
}
.stat-card.warning .stat-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}
.stat-card.warning .stat-label,
.stat-card.warning .stat-value {
  color: white;
}
.stat-content {
  display: flex;
  align-items: center;
  gap: 16px;
}
.stat-icon {
  width: 56px;
  height: 56px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 28px;
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
  color: white;
}
.stat-icon.pending-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}
.stat-icon.completed-icon {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-success-start) 0%,
    var(--bx-gradient-success-end) 100%
  );
}
.stat-icon.urgent-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}
.stat-icon.avg-icon {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-cool-start) 0%,
    var(--bx-gradient-cool-end) 100%
  );
}
.stat-info {
  flex: 1;
}
.stat-label {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 4px;
}
.stat-value {
  font-size: 28px;
  font-weight: 700;
  color: var(--bx-text-primary);
  line-height: 1.2;
}
.table-card {
  margin-bottom: 20px;
}
/* 手机卡片（三页签共用，与流程定义表同断点同范式） */
.bpm-mobile {
  min-width: 0;
}
.card-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0;
  list-style: none;
}
.card-item {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.card-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.card-fields > div {
  min-width: 0;
}
.field-emphasis {
  grid-column: 1 / -1;
}
.card-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.card-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.field-emphasis dd {
  font-weight: 600;
}
.card-fields .overdue {
  color: var(--el-color-danger);
  font-weight: 600;
}
.card-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.card-actions .el-button {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
}
.monitor-toolbar {
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
}
.relation-result {
  margin-top: 16px;
}
.overdue {
  color: var(--bx-color-danger);
  font-weight: 600;
}
:deep(.el-tabs__header) {
  margin-bottom: 20px;
}
:deep(.el-card__header) {
  padding: 16px 20px;
  border-bottom: 1px solid var(--bx-border-lighter);
}
:deep(.el-card__body) {
  padding: 20px;
}

@media (max-width: 767px) {
  .bpm-page {
    padding: 12px;
  }
}
</style>
