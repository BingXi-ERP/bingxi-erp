<template>
  <ListPageTemplate>
    <template #filter>
      <view class="sales-returns__filter">
        <WInput v-model="filters.return_no" :placeholder="t('salesReturns.search')" />
        <WButton size="small" @click="load">{{ t('catalog.search') }}</WButton>
      </view>
    </template>

    <StateView :status="status" :message="message" :retry="load">
      <view class="sales-returns__list">
        <view
          v-for="item in items"
          :key="item.id"
          class="sales-returns__card"
          data-test="sales-return-card"
          @click="openReturn(item.id)"
        >
          <view class="sales-returns__card-main">
            <text class="sales-returns__no">{{ item.return_no }}</text>
            <StatusTag domain="sales-return" :value="item.status" />
          </view>
          <view class="sales-returns__meta">
            <text v-if="item.customer_name">{{ item.customer_name }}</text>
            <MoneyText :value="item.total_amount" currency />
          </view>
        </view>
      </view>
      <WButton v-if="hasMore" block :loading="loading" @click="loadMore">
        {{ t('stateView.loading') }}
      </WButton>
    </StateView>

    <template #footer>
      <PermissionButton
        permission="sales-returns:create"
        :can="session.can"
        block
        @click="createReturn"
      >
        {{ t('salesReturns.create') }}
      </PermissionButton>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad, onReachBottom } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import { mergeUniqueById, normalizePageQuery } from '../../../../shared/trade'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import { salesReturnService, type SalesReturnListQuery } from '../../services/salesReturns'
import type { SalesReturn } from '../../types'

const session = useSessionStore()
const items = ref<SalesReturn[]>([])
const filters = ref<SalesReturnListQuery>({ return_no: '' })
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const page = ref(1)
const pageSize = ref(10)
const total = ref(0)
const loading = computed(() => status.value === 'loading')
const hasMore = computed(() => page.value * pageSize.value < total.value)

onLoad(() => void load())
onReachBottom(() => void loadMore())

async function load() {
  status.value = 'loading'
  message.value = ''
  try {
    const query = normalizePageQuery({ page: 1, page_size: pageSize.value })
    const result = await salesReturnService.list({ ...query, ...filters.value })
    items.value = result.items
    page.value = result.page
    pageSize.value = result.page_size
    total.value = result.total
    status.value = result.items.length === 0 ? 'empty' : 'success'
    logger.info('sales_returns.loaded', { total: result.total, page: result.page })
  } catch (error) {
    items.value = []
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('salesReturns.loadFailed')
    logger.error('sales_returns.load_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

async function loadMore() {
  if (loading.value || !hasMore.value) return
  status.value = 'loading'
  try {
    const query = normalizePageQuery({ page: page.value + 1, page_size: pageSize.value })
    const result = await salesReturnService.list({ ...query, ...filters.value })
    items.value = mergeUniqueById(items.value, result.items)
    page.value = result.page
    pageSize.value = result.page_size
    total.value = result.total
    status.value = 'success'
  } catch (error) {
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('salesReturns.loadFailed')
    logger.error('sales_returns.load_more_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

function openReturn(id: number) {
  uni.navigateTo({ url: `/features/sales-returns/pages/detail/index?id=${id}` })
}

function createReturn() {
  uni.navigateTo({ url: '/features/orders/pages/list/index?mode=select-return' })
}
</script>

<style scoped>
.sales-returns__filter,
.sales-returns__card-main,
.sales-returns__meta {
  display: flex;
  gap: var(--space-2);
  justify-content: space-between;
}

.sales-returns__card-main,
.sales-returns__meta {
  align-items: center;
}

.sales-returns__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.sales-returns__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  padding: var(--space-4);
}

.sales-returns__meta {
  color: var(--color-text-secondary);
  margin-top: var(--space-2);
}

.sales-returns__no {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}
</style>
