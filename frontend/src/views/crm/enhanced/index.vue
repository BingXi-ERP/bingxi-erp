<template>
  <div class="crm-enhanced-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('crmEnhanced.page.title') }}</h2>
      </div>

      <el-tabs v-model="activeTab" @tab-change="handleTabChange">
        <!-- 页签一：销售漏斗 -->
        <el-tab-pane :label="t('crmEnhanced.page.tabFunnel')" name="funnel">
          <div class="toolbar">
            <el-date-picker
              v-model="funnelDateRange"
              type="daterange"
              value-format="YYYY-MM-DD"
              :start-placeholder="t('crmEnhanced.page.startDate')"
              :end-placeholder="t('crmEnhanced.page.endDate')"
              :style="{ width: isPhone ? '100%' : '260px' }"
            />
            <el-button type="primary" :loading="funnelLoading" @click="loadSalesFunnel">
              {{ t('crmEnhanced.page.queryFunnel') }}
            </el-button>
            <el-button :loading="forecastLoading" @click="loadWeightedForecast">{{
              t('crmEnhanced.page.weightedForecast')
            }}</el-button>
          </div>

          <el-table v-loading="funnelLoading" :data="funnelRows" border>
            <el-table-column prop="stage" :label="t('crmEnhanced.page.colStage')" min-width="140" />
            <el-table-column
              prop="count"
              :label="t('crmEnhanced.page.colCount')"
              width="120"
              align="right"
            >
              <template #default="{ row }">{{ row.count ?? '-' }}</template>
            </el-table-column>
            <el-table-column :label="t('crmEnhanced.page.colAmount')" width="180" align="right">
              <template #default="{ row }">{{ fmtAmount(row.amount) }}</template>
            </el-table-column>
            <el-table-column
              :label="t('crmEnhanced.page.colConversionRate')"
              width="140"
              align="right"
            >
              <template #default="{ row }">{{ fmtRate(row.rate) }}</template>
            </el-table-column>
          </el-table>

          <h3 class="section-title">{{ t('crmEnhanced.page.weightedSalesForecast') }}</h3>
          <el-descriptions v-if="forecast" :column="isPhone ? 1 : 3" border class="block-gap">
            <el-descriptions-item :label="t('crmEnhanced.page.totalOpportunities')">
              {{ forecast.total_opportunities }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.estimatedTotal')">
              {{ fmtAmount(forecast.total_estimated_amount) }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.weightedTotal')">
              {{ fmtAmount(forecast.total_weighted_amount) }}
            </el-descriptions-item>
          </el-descriptions>
          <el-table v-loading="forecastLoading" :data="forecastRows" border>
            <el-table-column
              prop="opportunity_no"
              :label="t('crmEnhanced.page.colOpportunityNo')"
              min-width="140"
            />
            <el-table-column
              prop="opportunity_name"
              :label="t('crmEnhanced.page.colOpportunityName')"
              min-width="160"
              show-overflow-tooltip
            />
            <el-table-column prop="stage" :label="t('crmEnhanced.page.colStage')" width="150" />
            <el-table-column
              :label="t('crmEnhanced.page.colEstimatedAmount')"
              width="140"
              align="right"
            >
              <template #default="{ row }">{{ fmtAmount(row.estimated_amount) }}</template>
            </el-table-column>
            <el-table-column :label="t('crmEnhanced.page.colWinRate')" width="100" align="right">
              <template #default="{ row }">{{ fmtRate(row.win_probability) }}</template>
            </el-table-column>
            <el-table-column
              :label="t('crmEnhanced.page.colWeightedAmount')"
              width="140"
              align="right"
            >
              <template #default="{ row }">{{ fmtAmount(row.weighted_amount) }}</template>
            </el-table-column>
            <el-table-column :label="t('crmEnhanced.page.colExpectedCloseDate')" width="130">
              <template #default="{ row }">{{ row.expected_close_date || '-' }}</template>
            </el-table-column>
          </el-table>
        </el-tab-pane>

        <!-- 页签二：线索工具 -->
        <el-tab-pane :label="t('crmEnhanced.page.tabTools')" name="tools">
          <h3 class="section-title">{{ t('crmEnhanced.page.duplicateLeadDetection') }}</h3>
          <div class="toolbar">
            <el-input
              v-model="dupMobile"
              :placeholder="t('crmEnhanced.page.phonePlaceholder')"
              clearable
              style="width: 200px"
            />
            <el-input
              v-model="dupCompany"
              :placeholder="t('crmEnhanced.page.companyPlaceholder')"
              clearable
              style="width: 200px"
            />
            <el-button type="primary" :loading="dupLoading" @click="handleDetectDuplicates">
              {{ t('crmEnhanced.page.detectDuplicates') }}
            </el-button>
          </div>
          <el-table v-loading="dupLoading" :data="dupGroups" border>
            <el-table-column
              prop="match_key"
              :label="t('crmEnhanced.page.colMatchKey')"
              min-width="140"
            />
            <el-table-column
              prop="match_type"
              :label="t('crmEnhanced.page.colMatchType')"
              width="130"
            />
            <el-table-column
              prop="count"
              :label="t('crmEnhanced.page.colDuplicateCount')"
              width="90"
              align="center"
            />
            <el-table-column :label="t('crmEnhanced.page.colLeadNo')" min-width="160">
              <template #default="{ row }">{{ (row.lead_nos ?? []).join('、') || '-' }}</template>
            </el-table-column>
            <el-table-column :label="t('crmEnhanced.page.colCompanyName')" min-width="160">
              <template #default="{ row }">
                {{ (row.company_names ?? []).join('、') || '-' }}
              </template>
            </el-table-column>
            <el-table-column
              :label="t('crmEnhanced.page.colActions')"
              width="100"
              :fixed="isPhone ? false : 'right'"
            >
              <template #default="{ row }">
                <el-button size="small" link type="primary" @click="openMergeDialog(row)">
                  {{ t('crmEnhanced.page.merge') }}
                </el-button>
              </template>
            </el-table-column>
          </el-table>

          <h3 class="section-title">{{ t('crmEnhanced.page.leadFunnelReport') }}</h3>
          <div class="toolbar">
            <el-date-picker
              v-model="reportDateRange"
              type="daterange"
              value-format="YYYY-MM-DD"
              :start-placeholder="t('crmEnhanced.page.startDate')"
              :end-placeholder="t('crmEnhanced.page.endDate')"
              :style="{ width: isPhone ? '100%' : '260px' }"
            />
            <el-button type="primary" :loading="reportLoading" @click="loadLeadFunnelReport">
              {{ t('crmEnhanced.page.funnelReport') }}
            </el-button>
          </div>
          <el-descriptions
            v-if="leadFunnelReport"
            :column="isPhone ? 1 : 2"
            border
            class="block-gap"
          >
            <el-descriptions-item :label="t('crmEnhanced.page.totalLeads')">{{
              leadFunnelReport.total_leads
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.convertedLeads')">
              {{ leadFunnelReport.converted_leads }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.totalOpportunities')">
              {{ leadFunnelReport.total_opportunities }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.wonOpportunities')">
              {{ leadFunnelReport.won_opportunities }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.totalCustomers')">
              {{ leadFunnelReport.total_customers }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.totalOrders')">{{
              leadFunnelReport.total_orders
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.leadToOpportunity')">
              {{ fmtRate(leadFunnelReport.lead_to_opp_rate) }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.opportunityToCustomer')">
              {{ fmtRate(leadFunnelReport.opp_to_customer_rate) }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.opportunityToOrder')">
              {{ fmtRate(leadFunnelReport.opp_to_order_rate) }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.overallConversionRate')">
              {{ fmtRate(leadFunnelReport.overall_conversion_rate) }}
            </el-descriptions-item>
          </el-descriptions>
        </el-tab-pane>

        <!-- 页签三：客户价值 -->
        <el-tab-pane :label="t('crmEnhanced.page.tabClv')" name="clv">
          <div class="toolbar">
            <NumericInput
              v-model="clvCustomerId"
              :placeholder="t('crmEnhanced.page.customerIdPlaceholder')"
              style="width: 180px"
              :min="1"
              :integer="true"
            />
            <el-select
              v-model="auditOperation"
              :placeholder="t('crmEnhanced.page.allOperations')"
              clearable
              style="width: 140px"
              @change="handleAuditOperationChange"
            >
              <el-option v-for="op in operationOptions" :key="op" :label="op" :value="op" />
            </el-select>
            <el-button type="primary" :loading="clvLoading" @click="loadCustomerValue">
              {{ t('crmEnhanced.page.query') }}
            </el-button>
            <el-button :loading="clvCalculating" @click="handleCalculateClv">{{
              t('crmEnhanced.page.calcClv')
            }}</el-button>
            <el-button :loading="creditLoading" @click="handleCreditQuery">{{
              t('crmEnhanced.page.queryCredit')
            }}</el-button>
            <el-button :loading="rfmLoading" @click="handleRfmScore">{{
              t('crmEnhanced.page.rfmScore')
            }}</el-button>
            <el-button :loading="assignmentLoading" @click="loadAssignmentHistory">
              {{ t('crmEnhanced.page.assignmentHistory') }}
            </el-button>
          </div>

          <!-- 信用额度信息 -->
          <el-descriptions
            v-if="creditInfo"
            :column="isPhone ? 1 : 3"
            border
            style="margin-bottom: 16px"
          >
            <el-descriptions-item :label="t('crmEnhanced.page.creditLimit')">{{
              fmtAmount(creditInfo.credit_limit)
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.usedCredit')">{{
              fmtAmount(creditInfo.used_credit)
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.availableCredit')">{{
              fmtAmount(creditInfo.available_credit)
            }}</el-descriptions-item>
          </el-descriptions>

          <!-- RFM 评分结果（后端 RfmScoreDetail：三个分项各 1-5，恒有值 ⇒ 不做占位掩盖） -->
          <el-descriptions
            v-if="rfmRow"
            :column="isPhone ? 1 : 3"
            border
            style="margin-bottom: 16px"
          >
            <el-descriptions-item :label="t('crmEnhanced.page.recency')">{{
              rfmRow.recency
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.frequency')">{{
              rfmRow.frequency
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.monetary')">{{
              rfmRow.monetary
            }}</el-descriptions-item>
          </el-descriptions>

          <!-- {{ t('crmEnhanced.page.assignmentHistory') }} -->
          <el-table
            v-if="assignmentHistory.length"
            :data="assignmentHistory"
            border
            size="small"
            style="margin-bottom: 16px"
          >
            <el-table-column prop="id" label="ID" width="70" />
            <el-table-column prop="action" :label="t('crmEnhanced.page.colAction')" width="120" />
            <el-table-column prop="created_at" :label="t('crmEnhanced.page.colTime')" width="170" />
          </el-table>

          <h3 class="section-title">{{ t('crmEnhanced.page.customerLifetimeValue') }}</h3>
          <el-empty v-if="!clv" :description="t('crmEnhanced.page.noClvData')" :image-size="60" />
          <el-descriptions v-else :column="isPhone ? 1 : 3" border>
            <el-descriptions-item :label="t('crmEnhanced.page.totalOrders')">{{
              clv.total_orders
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.totalRevenue')">{{
              fmtAmount(clv.total_revenue)
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.averageOrderValue')">
              {{ fmtAmount(clv.avg_order_value) }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.firstOrderDate')">{{
              clv.first_order_date || '-'
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.lastOrderDate')">
              {{ clv.last_order_date || '-' }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.lifetimeDays')">
              {{ clv.customer_lifespan_days }}
            </el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.purchaseFrequency')">{{
              clv.purchase_frequency
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.clvScore')">{{
              clv.clv_score
            }}</el-descriptions-item>
            <el-descriptions-item :label="t('crmEnhanced.page.customerTier')">
              <el-tag>{{ clv.segment || '-' }}</el-tag>
            </el-descriptions-item>
          </el-descriptions>

          <h3 class="section-title">{{ t('crmEnhanced.page.addressBook') }}</h3>
          <div class="toolbar" style="margin-bottom: 8px">
            <el-button type="primary" plain size="small" @click="openCreateAddress">
              {{ t('crmEnhanced.page.addAddress') }}
            </el-button>
          </div>
          <el-table v-loading="clvLoading" :data="addresses" border>
            <el-table-column
              prop="contact_name"
              :label="t('crmEnhanced.page.colContactName')"
              width="110"
            />
            <el-table-column
              prop="contact_phone"
              :label="t('crmEnhanced.page.colContactPhone')"
              width="130"
            />
            <el-table-column :label="t('crmEnhanced.page.colRegion')" min-width="150">
              <template #default="{ row }">
                {{ [row.province, row.city, row.district].filter(Boolean).join(' / ') || '-' }}
              </template>
            </el-table-column>
            <el-table-column
              :label="t('crmEnhanced.page.colDetailedAddress')"
              min-width="180"
              show-overflow-tooltip
            >
              <!-- 非 admin 会话后端不下发 address 键（无查看权限，见 api/customer.ts::CustomerAddress），
                   与同表 postal_code/remark 两列同形态地以 '-' 表示"无值可显示" -->
              <template #default="{ row }">{{ row.address || '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="postal_code"
              :label="t('crmEnhanced.page.colPostalCode')"
              width="100"
            >
              <template #default="{ row }">{{ row.postal_code || '-' }}</template>
            </el-table-column>
            <el-table-column
              :label="t('crmEnhanced.page.colDefaultAddress')"
              width="100"
              align="center"
            >
              <template #default="{ row }">
                <el-tag v-if="row.is_default" type="success" size="small">{{
                  t('crmEnhanced.page.defaultTag')
                }}</el-tag>
                <span v-else>-</span>
              </template>
            </el-table-column>
            <el-table-column
              prop="remark"
              :label="t('crmEnhanced.page.colRemark')"
              min-width="140"
              show-overflow-tooltip
            >
              <template #default="{ row }">{{ row.remark || '-' }}</template>
            </el-table-column>
            <el-table-column :label="t('crmEnhanced.page.colActions')" width="130" fixed="right">
              <template #default="{ row }">
                <el-button link type="primary" size="small" @click="openEditAddress(row)">{{
                  t('crmEnhanced.page.edit')
                }}</el-button>
                <el-button link type="danger" size="small" @click="handleDeleteAddress(row)">{{
                  t('crmEnhanced.page.delete')
                }}</el-button>
              </template>
            </el-table-column>
          </el-table>

          <h3 class="section-title">{{ t('crmEnhanced.page.auditLog') }}</h3>
          <div class="toolbar" style="margin-bottom: 8px">
            <el-button type="primary" plain size="small" @click="openCreateAuditLog">
              {{ t('crmEnhanced.page.registerLog') }}
            </el-button>
          </div>
          <el-table v-loading="clvLoading" :data="auditLogs" border>
            <el-table-column
              prop="operation"
              :label="t('crmEnhanced.page.colOperationType')"
              width="110"
            />
            <el-table-column prop="field_name" :label="t('crmEnhanced.page.colField')" width="130">
              <template #default="{ row }">{{ row.field_name || '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="old_value"
              :label="t('crmEnhanced.page.colOldValue')"
              min-width="130"
              show-overflow-tooltip
            >
              <template #default="{ row }">{{ row.old_value || '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="new_value"
              :label="t('crmEnhanced.page.colNewValue')"
              min-width="130"
              show-overflow-tooltip
            >
              <template #default="{ row }">{{ row.new_value || '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="user_name"
              :label="t('crmEnhanced.page.colOperator')"
              width="110"
            />
            <el-table-column
              prop="ip_address"
              :label="t('crmEnhanced.page.colIpAddress')"
              width="130"
            >
              <template #default="{ row }">{{ row.ip_address || '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="created_at"
              :label="t('crmEnhanced.page.colOperationTime')"
              min-width="178"
            >
              <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
            </el-table-column>
          </el-table>
        </el-tab-pane>

        <!-- 页签四：客户分级（原 /crm 的 RFM 页签迁入，保留唯一入口） -->
        <el-tab-pane :label="t('crmEnhanced.page.tabRfm')" name="rfm">
          <RfmTab />
        </el-tab-pane>
      </el-tabs>
    </el-card>

    <!-- {{ t('crmEnhanced.page.merge') }}重复线索弹窗 -->
    <el-dialog v-model="mergeVisible" :title="t('crmEnhanced.page.mergeDialogTitle')" width="440px">
      <el-form label-width="100px">
        <el-form-item :label="t('crmEnhanced.page.primaryLead')">
          <el-select
            v-model="mergePrimaryId"
            :placeholder="t('crmEnhanced.page.primaryLeadPlaceholder')"
            style="width: 100%"
          >
            <el-option
              v-for="item in mergeOptions"
              :key="item.id"
              :label="item.label"
              :value="item.id"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="mergeVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="mergeLoading" @click="submitMerge">{{
          t('crmEnhanced.page.confirmMerge')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 新增/编辑地址弹窗 -->
    <el-dialog
      v-model="addressDialogVisible"
      :title="editingAddress ? t('crmEnhanced.page.editAddress') : t('crmEnhanced.page.addAddress')"
      width="520px"
    >
      <el-form :model="addressForm" label-width="100px">
        <el-form-item :label="t('crmEnhanced.page.colContactName')" required>
          <el-input v-model="addressForm.contact_name" />
        </el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colContactPhone')" required>
          <el-input v-model="addressForm.contact_phone" />
        </el-form-item>
        <el-form-item :label="t('crmEnhanced.page.province')"
          ><el-input v-model="addressForm.province"
        /></el-form-item>
        <el-form-item :label="t('crmEnhanced.page.city')"
          ><el-input v-model="addressForm.city"
        /></el-form-item>
        <el-form-item :label="t('crmEnhanced.page.district')"
          ><el-input v-model="addressForm.district"
        /></el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colDetailedAddress')" required>
          <el-input v-model="addressForm.address" type="textarea" :rows="2" />
        </el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colPostalCode')"
          ><el-input v-model="addressForm.postal_code"
        /></el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colDefaultAddress')">
          <el-switch v-model="addressForm.is_default" />
        </el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colRemark')"
          ><el-input v-model="addressForm.remark"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="addressDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="addressSaving" @click="handleSaveAddress">
          {{ t('common.confirm') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- 登记审计日志弹窗 -->
    <el-dialog
      v-model="auditDialogVisible"
      :title="t('crmEnhanced.page.auditDialogTitle')"
      width="480px"
    >
      <el-form :model="auditForm" label-width="100px">
        <el-form-item :label="t('crmEnhanced.page.colOperationType')" required>
          <el-select v-model="auditForm.operation" style="width: 100%">
            <el-option v-for="op in operationOptions" :key="op" :label="op" :value="op" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colField')"
          ><el-input v-model="auditForm.field_name"
        /></el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colOldValue')"
          ><el-input v-model="auditForm.old_value"
        /></el-form-item>
        <el-form-item :label="t('crmEnhanced.page.colNewValue')"
          ><el-input v-model="auditForm.new_value"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="auditDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="auditSaving" @click="handleSaveAuditLog">
          {{ t('common.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { computed, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { msg } from '@/utils/message';
import { formatDateTime } from '@/utils';
import NumericInput from '@/components/NumericInput.vue';
import { useRoute, useRouter } from 'vue-router';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import {
  detectDuplicateLeads,
  getLeadFunnelReport,
  getSalesFunnel,
  getWeightedForecast,
  mergeLeads,
  type DuplicateLeadGroup,
  type LeadFunnelReport,
  type SalesFunnelReport,
  type WeightedForecastResult,
} from '@/api/crm';
import {
  getCustomerAddressList,
  getCustomerAuditLogs,
  getCustomerClv,
  createCustomerAddress,
  updateCustomerAddress,
  deleteCustomerAddress,
  calculateCustomerClv,
  getCustomerCreditInfo,
  createCustomerAuditLog,
  type CustomerAddress,
  type CustomerAddressUpdate,
  type CustomerAuditLog,
  type CustomerClv,
  type CustomerCreditInfo,
} from '@/api/customer';
import {
  getCustomerRfmScore,
  getCustomerAssignmentHistory,
  type RfmScore,
  type AssignmentRecord,
} from '@/api/crm-enhanced';
import { useBreakpoint } from '@/composables/useBreakpoint';
import RfmTab from '../tabs/RfmTab.vue';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const CRM_ENHANCED_TABS = ['funnel', 'tools', 'clv', 'rfm'] as const;
type CrmEnhancedTab = (typeof CRM_ENHANCED_TABS)[number];

const route = useRoute();
const router = useRouter();

const normalizeTab = (tab: unknown): CrmEnhancedTab =>
  CRM_ENHANCED_TABS.includes(tab as CrmEnhancedTab) ? (tab as CrmEnhancedTab) : 'funnel';

// 页签状态以 route.query.tab 为唯一真相；客户分级页签由已撤销的 /crm 容器迁入
const activeTab = ref<CrmEnhancedTab>(normalizeTab(route.query.tab));

watch(
  () => route.query.tab,
  tab => {
    activeTab.value = normalizeTab(tab);
  }
);

const handleTabChange = (tab: string | number) => {
  router.replace({ query: { ...route.query, tab: String(tab) } });
};

/** 响应解包防御：兼容数组 / { items } / { history } 包装，避免 el-table "r is not iterable" */
const unwrapList = <T,>(payload: unknown): T[] => {
  if (Array.isArray(payload)) return payload as T[];
  const paged = payload as { items?: T[]; history?: T[] } | null;
  return paged?.items ?? paged?.history ?? [];
};

// 金额按真实可空语义显示：null/空串 = 无值 → '-' 占位（不伪装成 0.00，
// 后端已不再用 unwrap_or(0) 伪造金额）；Decimal 出参为 JSON 字符串，须经 Number 归一
const fmtAmount = (value: string | number | null | undefined): string =>
  value === null || value === undefined || value === ''
    ? '-'
    : Number(value).toLocaleString('zh-CN', { minimumFractionDigits: 2 });

// 比率既有 f64 出参（number），也有 Decimal 出参（如加权预测明细 win_probability，
// 后端 opp.rs → JSON 字符串），统一经 Number 归一后格式化
const fmtRate = (value: string | number | null | undefined): string =>
  value == null || value === '' ? '-' : `${Number(value).toFixed(1)}%`;

// ============== 页签一：销售漏斗 ==============

const funnelDateRange = ref<[string, string] | null>(null);
const funnelLoading = ref(false);
const funnelReport = ref<SalesFunnelReport | null>(null);

interface FunnelRow {
  stage: string;
  count: number | null;
  // 漏斗金额列为后端 Decimal → JSON 字符串，经 fmtAmount 归一展示
  amount: string | number | null;
  rate: number | null;
}

const funnelRows = computed<FunnelRow[]>(() => {
  const r = funnelReport.value;
  if (!r) return [];
  return [
    {
      stage: t('crmEnhanced.page.stageLead'),
      count: r.lead_count,
      amount: null,
      rate: r.lead_to_opp_rate,
    },
    {
      stage: t('crmEnhanced.page.stageOpportunity'),
      count: r.opportunity_count,
      amount: r.opportunity_amount,
      rate: r.opp_to_quotation_rate,
    },
    {
      stage: t('crmEnhanced.page.stageQuotation'),
      count: r.quotation_count,
      amount: null,
      rate: r.opp_to_order_rate,
    },
    { stage: t('crmEnhanced.page.stageWon'), count: r.won_count, amount: r.won_amount, rate: null },
    {
      stage: t('crmEnhanced.page.stageOrder'),
      count: r.order_count,
      amount: r.order_amount,
      rate: r.order_to_collection_rate,
    },
    {
      stage: t('crmEnhanced.page.stageCollection'),
      count: null,
      amount: r.collected_amount,
      rate: null,
    },
  ];
});

const loadSalesFunnel = async () => {
  funnelLoading.value = true;
  try {
    const res = await getSalesFunnel({
      start_date: funnelDateRange.value?.[0],
      end_date: funnelDateRange.value?.[1],
    });
    funnelReport.value = res.data ?? null;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice37');
    }
  } finally {
    funnelLoading.value = false;
  }
};

const forecastLoading = ref(false);
const forecast = ref<WeightedForecastResult | null>(null);
const forecastRows = computed(() => forecast.value?.details ?? []);

const loadWeightedForecast = async () => {
  forecastLoading.value = true;
  try {
    const res = await getWeightedForecast();
    forecast.value = res.data ?? null;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice23');
    }
  } finally {
    forecastLoading.value = false;
  }
};

// ============== 页签二：线索工具 ==============

const dupMobile = ref('');
const dupCompany = ref('');
const dupLoading = ref(false);
const dupGroups = ref<DuplicateLeadGroup[]>([]);

const handleDetectDuplicates = async () => {
  if (!dupMobile.value && !dupCompany.value) {
    msg.warning('legacyNotice121');
    return;
  }
  dupLoading.value = true;
  try {
    const res = await detectDuplicateLeads({
      mobile_phone: dupMobile.value || undefined,
      company_name: dupCompany.value || undefined,
    });
    dupGroups.value = unwrapList<DuplicateLeadGroup>(res.data);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice137');
    }
  } finally {
    dupLoading.value = false;
  }
};

const mergeVisible = ref(false);
const mergeLoading = ref(false);
const mergeGroup = ref<DuplicateLeadGroup | null>(null);
const mergePrimaryId = ref<number | undefined>(undefined);

const mergeOptions = computed(() => {
  const group = mergeGroup.value;
  if (!group) return [];
  return group.lead_ids.map((id, idx) => ({
    id,
    label: `${group.lead_nos[idx] ?? `#${id}`} ${group.company_names[idx] ?? ''}`.trim(),
  }));
});

const openMergeDialog = (group: DuplicateLeadGroup) => {
  mergeGroup.value = group;
  mergePrimaryId.value = group.lead_ids[0];
  mergeVisible.value = true;
};

const submitMerge = async () => {
  const group = mergeGroup.value;
  const primaryId = mergePrimaryId.value;
  if (!group || !primaryId) {
    msg.warning('legacyNotice126');
    return;
  }
  const duplicateIds = group.lead_ids.filter(id => id !== primaryId);
  if (duplicateIds.length === 0) {
    msg.warning('legacyNotice94');
    return;
  }
  mergeLoading.value = true;
  try {
    const res = await mergeLeads({ primary_id: primaryId, duplicate_ids: duplicateIds });
    ElMessage.success(
      t('crmEnhanced.page.mergeSuccess', {
        count: res.data?.merged_count ?? 0,
        master: res.data?.master_lead_no ?? '',
      })
    );
    mergeVisible.value = false;
    await handleDetectDuplicates();
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice45');
    }
  } finally {
    mergeLoading.value = false;
  }
};

const reportDateRange = ref<[string, string] | null>(null);
const reportLoading = ref(false);
const leadFunnelReport = ref<LeadFunnelReport | null>(null);

const loadLeadFunnelReport = async () => {
  reportLoading.value = true;
  try {
    const res = await getLeadFunnelReport({
      start_date: reportDateRange.value?.[0],
      end_date: reportDateRange.value?.[1],
    });
    leadFunnelReport.value = res.data ?? null;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice33');
    }
  } finally {
    reportLoading.value = false;
  }
};

// ============== 页签三：客户价值 ==============

const operationOptions = ['create', 'update', 'delete', 'view', 'export'];
const clvCustomerId = ref<number | undefined>(undefined);
const auditOperation = ref('');
const clvLoading = ref(false);
const clv = ref<CustomerClv | null>(null);
const addresses = ref<CustomerAddress[]>([]);
const auditLogs = ref<CustomerAuditLog[]>([]);

const loadCustomerValue = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) {
    msg.warning('legacyNotice124');
    return;
  }
  clvLoading.value = true;
  const tasks = [
    getCustomerClv(customerId)
      .then(res => {
        clv.value = res.data ?? null;
      })
      .catch(error => {
        if (!isGlobalErrorShown(error)) {
          msg.error('legacyNotice30');
        }
      }),
    getCustomerAddressList(customerId)
      .then(res => {
        addresses.value = unwrapList<CustomerAddress>(res.data);
      })
      .catch(error => {
        if (!isGlobalErrorShown(error)) {
          msg.error('legacyNotice27');
        }
      }),
    getCustomerAuditLogs(customerId, { operation: auditOperation.value || undefined })
      .then(res => {
        auditLogs.value = unwrapList<CustomerAuditLog>(res.data);
      })
      .catch(error => {
        if (!isGlobalErrorShown(error)) {
          msg.error('legacyNotice29');
        }
      }),
  ];
  await Promise.all(tasks);
  clvLoading.value = false;
};

const handleAuditOperationChange = () => {
  if (clvCustomerId.value) loadCustomerValue();
};

// ===== CLV 计算 =====
const clvCalculating = ref(false);
const handleCalculateClv = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) {
    msg.warning('legacyNotice124');
    return;
  }
  clvCalculating.value = true;
  try {
    const res = await calculateCustomerClv(customerId);
    clv.value = res.data ?? null;
    msg.success('legacyNotice2');
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice3');
    }
  } finally {
    clvCalculating.value = false;
  }
};

// ===== 客户信用 =====
const creditLoading = ref(false);
// 载荷形状由 api/customer.ts::CustomerCreditInfo 对齐后端实体，金额列是 Decimal 的
// JSON 字符串（rust_decimal 未启 serde-float），展示一律走 fmtAmount 归一
const creditInfo = ref<CustomerCreditInfo | null>(null);
const handleCreditQuery = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) {
    msg.warning('legacyNotice124');
    return;
  }
  creditLoading.value = true;
  try {
    const res = await getCustomerCreditInfo(customerId);
    // 后端无评级行时以 AppError::not_found 返回（customer_credit_handler.rs），
    // 2xx 的 data 恒是实体本体，不存在 null 分支，故不写 `?? null` 兜底
    creditInfo.value = res.data;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice78');
    }
  } finally {
    creditLoading.value = false;
  }
};

// ===== 地址簿管理 =====
const addressDialogVisible = ref(false);
// 编辑目标：地址 id 与"打开弹窗时读回的真实行"同生同灭。
// 分两个 ref 会出现"有 id 无基准行"的中间态，而提交前必须有基准行才能算出改动集。
const editingAddress = ref<{ id: number; base: CustomerAddress } | null>(null);
const addressSaving = ref(false);
const addressForm = ref({
  contact_name: '',
  contact_phone: '',
  province: '',
  city: '',
  district: '',
  address: '',
  postal_code: '',
  is_default: false,
  remark: '',
});

/**
 * el-input 的模型只接受 string：把后端可空列（null）与"无查看权限、整键不下发"的列
 * （undefined）都落成输入框的空态。
 * 本函数只做控件初始化，不是数据层兜底：某列是否写回后端由
 * `buildAddressUpdatePayload` 的改动集决定，空态未被用户重新填写就不会被下发，
 * 库内原值不受影响。
 */
const inputText = (value: string | null | undefined): string =>
  typeof value === 'string' ? value : '';

const openCreateAddress = () => {
  if (!clvCustomerId.value) {
    msg.warning('legacyNotice124');
    return;
  }
  editingAddress.value = null;
  addressForm.value = {
    contact_name: '',
    contact_phone: '',
    province: '',
    city: '',
    district: '',
    address: '',
    postal_code: '',
    is_default: false,
    remark: '',
  };
  addressDialogVisible.value = true;
};

const openEditAddress = (row: CustomerAddress) => {
  editingAddress.value = { id: row.id, base: row };
  addressForm.value = {
    contact_name: row.contact_name,
    // 非 admin 会话这里就是后端下发的打码值（138****8888 形态），按原样呈现，不伪造原文
    contact_phone: row.contact_phone,
    province: inputText(row.province),
    city: inputText(row.city),
    district: inputText(row.district),
    // 非 admin 会话后端不下发 address 键 ⇒ 空态；不重新填写就不会进提交载荷，库内地址不变
    address: inputText(row.address),
    postal_code: inputText(row.postal_code),
    is_default: row.is_default,
    remark: inputText(row.remark),
  };
  addressDialogVisible.value = true;
};

/**
 * 编辑提交只含"真正改动过的键"。后端 UpdateCustomerAddressDto 逐列 `if let Some` 更新，
 * 缺键=该列不改（见 handlers/customer_address_handler.rs::update_customer_address），
 * 因此整表单原样提交会有两类真实写坏：
 * - contact_phone 读回的是打码值 ⇒ 原样提交等于把 "138****8888" 写进库；
 * - address 读回时键可能根本不存在（无查看权限）⇒ 原样提交等于把真实地址清成空串。
 * 判据：
 * - contact_phone / address 两列仅在"用户填入非空、且与读回态不同"时下发；
 * - 其余列按与读回态是否不同下发（可空列的 null 与输入框空态同为"未填"，不算改动）。
 */
const buildAddressUpdatePayload = (base: CustomerAddress): CustomerAddressUpdate => {
  const form = addressForm.value;
  const payload: CustomerAddressUpdate = {};
  if (form.contact_name !== base.contact_name) payload.contact_name = form.contact_name;
  if (form.contact_phone !== base.contact_phone && form.contact_phone.trim() !== '')
    payload.contact_phone = form.contact_phone;
  if (form.address !== inputText(base.address) && form.address.trim() !== '')
    payload.address = form.address;
  if (form.province !== inputText(base.province)) payload.province = form.province;
  if (form.city !== inputText(base.city)) payload.city = form.city;
  if (form.district !== inputText(base.district)) payload.district = form.district;
  if (form.postal_code !== inputText(base.postal_code)) payload.postal_code = form.postal_code;
  if (form.is_default !== base.is_default) payload.is_default = form.is_default;
  if (form.remark !== inputText(base.remark)) payload.remark = form.remark;
  return payload;
};

const handleSaveAddress = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) {
    msg.warning('legacyNotice124');
    return;
  }
  const target = editingAddress.value;
  // contact_name 不在脱敏列集合内（任何角色都下发明文），空值在两种入口都不成立：
  // 新建时后端 CreateCustomerAddressDto 必填，编辑时清空同样拒绝（改造前后一致）。
  // 电话/详细地址只在"新建"这一必填态卡非空：编辑时非 admin 读回的是打码值或缺键，
  // 输入框空态表示"未改动"而非"待填"，是否下发由 buildAddressUpdatePayload 的改动集决定。
  if (
    !addressForm.value.contact_name ||
    (!target && (!addressForm.value.contact_phone || !addressForm.value.address))
  ) {
    msg.warning('legacyNotice106');
    return;
  }
  addressSaving.value = true;
  try {
    if (target) {
      const payload = buildAddressUpdatePayload(target.base);
      // 改动集为空 ⇒ 不打后端、也不宣称"已更新"（无任何写动作发生）
      if (Object.keys(payload).length > 0) {
        await updateCustomerAddress(customerId, target.id, payload);
        msg.success('legacyNotice47');
      }
    } else {
      await createCustomerAddress(customerId, addressForm.value);
      msg.success('legacyNotice48');
    }
    addressDialogVisible.value = false;
    const res = await getCustomerAddressList(customerId);
    addresses.value = unwrapList<CustomerAddress>(res.data);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice7');
    }
  } finally {
    addressSaving.value = false;
  }
};

const handleDeleteAddress = async (row: CustomerAddress) => {
  const customerId = clvCustomerId.value;
  if (!customerId) return;
  try {
    await ElMessageBox.confirm(
      t('crmEnhanced.message.deleteAddressConfirm', { id: row.id }),
      t('common.confirm'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('crmEnhanced.handleDeleteAddress', error);
  }
  try {
    await deleteCustomerAddress(customerId, row.id);
    msg.success('legacyNotice46');
    const res = await getCustomerAddressList(customerId);
    addresses.value = unwrapList<CustomerAddress>(res.data);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice15');
    }
  }
};

// ===== 审计日志登记 =====
const auditDialogVisible = ref(false);
const auditSaving = ref(false);
const auditForm = ref({
  operation: 'update',
  field_name: '',
  old_value: '',
  new_value: '',
});

const openCreateAuditLog = () => {
  if (!clvCustomerId.value) {
    msg.warning('legacyNotice124');
    return;
  }
  auditForm.value = { operation: 'update', field_name: '', old_value: '', new_value: '' };
  auditDialogVisible.value = true;
};

const handleSaveAuditLog = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) return;
  auditSaving.value = true;
  try {
    await createCustomerAuditLog(customerId, {
      operation: auditForm.value.operation,
      field_name: auditForm.value.field_name || undefined,
      old_value: auditForm.value.old_value || undefined,
      new_value: auditForm.value.new_value || undefined,
    });
    msg.success('legacyNotice75');
    auditDialogVisible.value = false;
    const res = await getCustomerAuditLogs(customerId);
    auditLogs.value = unwrapList<CustomerAuditLog>(res.data);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice83');
    }
  } finally {
    auditSaving.value = false;
  }
};

// RFM 评分{{ t('crmEnhanced.page.query') }}（getCustomerRfmScore，与 CLV 同客户 ID）
const rfmLoading = ref(false);
const rfmRow = ref<RfmScore | null>(null);
const handleRfmScore = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) {
    msg.warning('legacyNotice124');
    return;
  }
  rfmLoading.value = true;
  try {
    const res = await getCustomerRfmScore(customerId);
    rfmRow.value = res.data ?? null;
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.message.operationFailed'));
    }
  } finally {
    rfmLoading.value = false;
  }
};

// 客户{{ t('crmEnhanced.page.assignmentHistory') }}（getCustomerAssignmentHistory）
const assignmentHistory = ref<AssignmentRecord[]>([]);
const assignmentLoading = ref(false);
const loadAssignmentHistory = async () => {
  const customerId = clvCustomerId.value;
  if (!customerId) {
    msg.warning('legacyNotice124');
    return;
  }
  assignmentLoading.value = true;
  try {
    // 后端 AssignmentHistoryQuery 的按客户过滤字段是 lead_id（此前误传 customer_id，被 Axum 静默丢弃，
    // 导致{{ t('crmEnhanced.page.assignmentHistory') }}永不受该输入约束）。
    const res = await getCustomerAssignmentHistory({ lead_id: customerId });
    assignmentHistory.value = res.data.items;
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.message.operationFailed'));
    }
  } finally {
    assignmentLoading.value = false;
  }
};

onMounted(() => {
  loadSalesFunnel();
  loadWeightedForecast();
});
</script>

<style scoped>
.crm-enhanced-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}

.page-header h2 {
  margin: 0;
  font-size: 20px;
}

.section-title {
  margin: 20px 0 12px;
  font-size: 16px;
  font-weight: 600;
}

.toolbar {
  display: flex;
  gap: 12px;
  align-items: center;
  margin-bottom: 12px;
}

.block-gap {
  margin-bottom: 12px;
}

@media (max-width: 767px) {
  .crm-enhanced-page {
    padding: 12px;
  }

  .toolbar {
    flex-wrap: wrap;
  }

  .toolbar > * {
    max-width: 100%;
  }
}
</style>
