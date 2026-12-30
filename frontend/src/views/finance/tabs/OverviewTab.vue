<template>
  <section v-loading="loading" :aria-label="t('finance.index.tabOverview')">
    <div class="overview-toolbar">
      <p>{{ t('finance.overview.scope', { start: startDate, end: endDate }) }}</p>
      <el-button :disabled="loading" @click="loadStatistics">
        {{ t('finance.overview.retry') }}
      </el-button>
    </div>
    <el-empty v-if="visibleCards.length === 0" :description="t('finance.overview.noPermission')" />
    <div class="overview-grid">
      <button
        v-for="card in visibleCards"
        :key="card.id"
        v-permission="card.permission"
        class="overview-card"
        type="button"
        :disabled="loading || amounts[card.id] === undefined || !canDrillDown(card)"
        @click="drillDown(card)"
      >
        <span>{{ t(card.labelKey) }}</span>
        <strong v-if="amounts[card.id] !== undefined">{{ formatAmount(amounts[card.id]) }}</strong>
        <span v-else-if="failed[card.id]" role="alert">{{ t('finance.overview.loadFailed') }}</span>
        <el-skeleton v-else :rows="1" animated />
        <span class="overview-link">{{ t('finance.overview.details') }}</span>
      </button>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { getARStatisticsReport } from '@/api/ar';
import { getAPBalanceSummary } from '@/api/ap';
import { getCashFlowStatement, getProfitStatement } from '@/api/finance-report';
import { PERMISSIONS } from '@/constants/permissions';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/utils/permissions';
import { formatDecimalText as formatAmount } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });
const router = useRouter();
const userStore = useUserStore();
const endDate = new Date().toISOString().slice(0, 10);
const startDate = `${endDate.slice(0, 7)}-01`;
const dateRange = { start_date: startDate, end_date: endDate };
const loading = ref(false);
const amounts = reactive<Record<string, string>>({});
const failed = reactive<Record<string, boolean>>({});
const canRead = (permission: string) => {
  const permissions = userStore.userInfo?.permissions;
  return permissions !== undefined && hasRoutePermission(permission, permissions);
};

const cards = [
  {
    id: 'receivable',
    labelKey: 'finance.overview.receivable',
    permission: PERMISSIONS.AR_STATISTICS_READ,
    detailPermission: PERMISSIONS.AR_INVOICE_READ,
    path: '/ar',
  },
  {
    id: 'payable',
    labelKey: 'finance.overview.payable',
    permission: PERMISSIONS.AP_INVOICE_READ,
    detailPermission: PERMISSIONS.AP_INVOICE_READ,
    path: '/ap',
  },
  {
    id: 'cash',
    labelKey: 'finance.overview.cash',
    permission: PERMISSIONS.FINANCE_CASH_FLOW_READ,
    detailPermission: PERMISSIONS.FINANCE_CASH_FLOW_READ,
    path: '/finance-report',
    reportType: 'cash_flow',
  },
  {
    id: 'revenue',
    labelKey: 'finance.overview.revenue',
    permission: PERMISSIONS.FINANCE_INCOME_STATEMENT_READ,
    detailPermission: PERMISSIONS.FINANCE_INCOME_STATEMENT_READ,
    path: '/finance-report',
    reportType: 'income_statement',
  },
  {
    id: 'cost',
    labelKey: 'finance.overview.cost',
    permission: PERMISSIONS.FINANCE_INCOME_STATEMENT_READ,
    detailPermission: PERMISSIONS.FINANCE_INCOME_STATEMENT_READ,
    path: '/finance-report',
    reportType: 'income_statement',
  },
];
const visibleCards = computed(() => cards.filter(card => canRead(card.permission)));
const canDrillDown = (card: (typeof cards)[number]) =>
  canRead(card.detailPermission) &&
  (card.path !== '/finance-report' || canRead(PERMISSIONS.REPORT_READ));

function setAmount(id: string, value: unknown) {
  if (
    typeof value !== 'string' ||
    !/^-?\d+(\.\d+)?$/.test(value) ||
    !Number.isFinite(Number(value))
  ) {
    throw new Error(`Invalid finance overview amount: ${id}`);
  }
  amounts[id] = value;
}

async function loadStatistics() {
  loading.value = true;
  for (const card of cards) {
    delete amounts[card.id];
    delete failed[card.id];
  }
  const sources = [
    {
      permission: PERMISSIONS.AR_STATISTICS_READ,
      ids: ['receivable'],
      load: async () => {
        const response = await getARStatisticsReport();
        setAmount('receivable', response.data.unpaid_amount);
      },
    },
    {
      permission: PERMISSIONS.AP_INVOICE_READ,
      ids: ['payable'],
      load: async () => {
        const response = await getAPBalanceSummary();
        setAmount('payable', response.data.total_unpaid_amount);
      },
    },
    {
      permission: PERMISSIONS.FINANCE_CASH_FLOW_READ,
      ids: ['cash'],
      load: async () => {
        const response = await getCashFlowStatement(dateRange);
        setAmount('cash', response.data.ending_cash);
      },
    },
    {
      permission: PERMISSIONS.FINANCE_INCOME_STATEMENT_READ,
      ids: ['revenue', 'cost'],
      load: async () => {
        const response = await getProfitStatement(dateRange);
        setAmount('revenue', response.data.total_revenue);
        setAmount('cost', response.data.cost_of_goods_sold);
      },
    },
  ];
  try {
    await Promise.all(
      sources
        .filter(source => canRead(source.permission))
        .map(async source => {
          try {
            await source.load();
            logger.info('Finance overview statistics loaded', { metrics: source.ids });
          } catch (error) {
            for (const id of source.ids) {
              delete amounts[id];
              failed[id] = true;
            }
            logger.error('Finance overview statistics failed', { metrics: source.ids, error });
          }
        })
    );
  } finally {
    loading.value = false;
  }
}

async function drillDown(card: (typeof cards)[number]) {
  if (!canRead(card.permission) || !canDrillDown(card)) return;
  try {
    await router.push({
      path: card.path,
      query: card.reportType
        ? {
            workspace_tab: 'reports',
            report_type: card.reportType,
            period: endDate.slice(0, 7),
          }
        : { workspace_tab: 'main' },
    });
    logger.info('Finance overview drilldown opened', { metric: card.id });
  } catch (error) {
    logger.error('Finance overview drilldown failed', error);
  }
}

onMounted(loadStatistics);
</script>

<style scoped>
.overview-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 20px;
}
.overview-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr));
  gap: 16px;
}
.overview-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 16px;
  padding: 24px;
  border: 1px solid var(--el-border-color);
  border-radius: 8px;
  background: var(--el-bg-color);
  color: var(--bx-text-primary);
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.overview-card strong {
  font-size: 24px;
  overflow-wrap: anywhere;
}
.overview-card:disabled {
  cursor: default;
}
.overview-card:not(:disabled):hover,
.overview-card:focus-visible {
  border-color: var(--el-color-primary);
}
.overview-link {
  color: var(--el-color-primary);
}
@media (max-width: 767px) {
  .overview-toolbar {
    flex-direction: column;
    align-items: flex-start;
  }
}
</style>
