<template>
  <ListPageTemplate>
    <template #filter>
      <view class="workspace__header">{{ t('workspace.title') }}</view>
    </template>

    <StateView :status="status" :message="message" :retry="load">
      <view class="workspace__content">
        <view class="workspace__user" data-test="workspace-user">
          <view class="workspace__user-label">{{ t('workspace.currentUser') }}</view>
          <view class="workspace__user-name">{{ session.user?.username }}</view>
        </view>

        <!-- 概览指标单独占一个状态槽：概览 403/失败只影响指标区，入口与用户信息照常可达。 -->
        <StateView :status="overviewStatus" :message="overviewMessage" :retry="loadDashboard">
          <view v-if="overview" class="workspace__metrics">
            <view class="workspace__metric" data-test="metric-orders">
              <text class="workspace__metric-label">{{ t('workspace.totalOrders') }}</text>
              <text class="workspace__metric-value">{{ overview.total_orders }}</text>
            </view>
            <view class="workspace__metric" data-test="metric-sales">
              <text class="workspace__metric-label">{{ t('workspace.totalSales') }}</text>
              <MoneyText :value="overview.total_sales" currency />
            </view>
            <view class="workspace__metric" data-test="metric-customers">
              <text class="workspace__metric-label">{{ t('workspace.totalCustomers') }}</text>
              <text class="workspace__metric-value">{{ overview.customer_count }}</text>
            </view>
            <view class="workspace__metric" data-test="metric-pending">
              <text class="workspace__metric-label">{{ t('workspace.pendingOrders') }}</text>
              <text class="workspace__metric-value">{{ overview.pending_orders }}</text>
            </view>
          </view>
        </StateView>

        <view
          class="workspace__entry"
          data-test="workspace-notifications"
          @click="openNotifications"
        >
          <text>{{ t('notifications.title') }}</text>
          <text
            v-if="unreadCount !== null && unreadCount > 0"
            class="workspace__badge"
            data-test="workspace-unread-badge"
          >
            {{ unreadCount }}
          </text>
        </view>

        <PermissionButton
          permission="orders:read"
          :can="session.can"
          data-permission="orders:read"
          block
          @click="openOrders"
        >
          {{ t('workspace.ordersRead') }}
        </PermissionButton>
        <PermissionButton
          :permission="SEARCH_READ_PERMISSIONS"
          :can="session.can"
          data-test="workspace-search"
          block
          @click="openSearch"
        >
          {{ t('workspace.search') }}
        </PermissionButton>
        <PermissionButton
          permission="print-tasks:read"
          :can="session.can"
          data-test="workspace-print-tasks"
          block
          @click="openPrintTasks"
        >
          {{ t('printing.listTitle') }}
        </PermissionButton>
        <PermissionButton
          permission="material-shortage:read"
          :can="session.can"
          data-test="workspace-restock"
          block
          @click="openRestock"
        >
          {{ t('restock.title') }}
        </PermissionButton>
        <PermissionButton
          permission="products:read"
          :can="session.can"
          data-test="workspace-product-compare"
          block
          @click="openProductCompare"
        >
          {{ t('productCompare.title') }}
        </PermissionButton>
        <WButton data-test="workspace-about" block @click="openAbout">
          {{ t('about.title') }}
        </WButton>
        <WButton
          v-if="canReadDataCenter(session.can)"
          data-test="workspace-data-center"
          block
          @click="openDataCenter"
        >
          {{ t('workspace.dataCenter') }}
        </WButton>
        <PermissionButton
          permission="orders:create"
          :can="session.can"
          data-permission="orders:create"
          block
          @click="createOrder"
        >
          {{ t('workspace.ordersCreate') }}
        </PermissionButton>
        <PermissionButton
          permission="payments:read"
          :can="session.can"
          data-permission="payments:read"
          block
          @click="openPayments"
        >
          {{ t('workspace.paymentsRead') }}
        </PermissionButton>
        <PermissionButton
          permission="sales-returns:read"
          :can="session.can"
          data-permission="sales-returns:read"
          block
          @click="openSalesReturns"
        >
          {{ t('workspace.salesReturnsRead') }}
        </PermissionButton>
        <WButton data-test="workspace-profile" block @click="openProfile">
          {{ t('profile.title') }}
        </WButton>
      </view>
    </StateView>

    <template #footer><AppTabBar /></template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onShow, onUnload } from '@dcloudio/uni-app'
import { onMounted, ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { canReadDataCenter } from '../../../data-center'
import { SEARCH_READ_PERMISSIONS } from '../../../search'
import { notificationService } from '../../../notifications'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import AppTabBar from '../../../../shared/ui/AppTabBar.vue'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { useDashboard } from '../../composables/useDashboard'

const session = useSessionStore()
// 会话校验状态与概览加载状态必须分开：概览 403/失败只该关掉指标区，
// 不能连带把用户信息与搜索入口一起藏进 StateView 的错误分支。
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const {
  status: overviewStatus,
  message: overviewMessage,
  overview,
  load: loadDashboard,
} = useDashboard()
// null 表示尚未取到或未取到未读数，不能拿 0 冒充“已知无未读”。
const unreadCount = ref<number | null>(null)
const NOTIFICATIONS_CHANGED = 'notifications:changed'
let shown = false

async function loadUnreadCount() {
  try {
    const count = await notificationService.unreadCount()
    unreadCount.value = count
    logger.info('workspace.unread_count_loaded', { count })
  } catch (error) {
    unreadCount.value = null
    logger.error('workspace.unread_count_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

function onNotificationsChanged() {
  void loadUnreadCount()
}

function openNotifications() {
  uni.navigateTo({ url: '/features/notifications/pages/center/index' })
}

function openOrders() {
  uni.navigateTo({ url: '/features/orders/pages/list/index' })
}

function openSearch() {
  uni.navigateTo({ url: '/features/search/pages/index/index' })
}

function openProfile() {
  uni.navigateTo({ url: '/features/profile/pages/index/index' })
}

function openPrintTasks() {
  uni.navigateTo({ url: '/features/printing/pages/list/index' })
}

function openRestock() {
  uni.navigateTo({ url: '/features/restock/pages/suggestions/index' })
}

function openProductCompare() {
  uni.navigateTo({ url: '/features/product-compare/pages/index/index' })
}

function openAbout() {
  uni.navigateTo({ url: '/features/about/pages/index/index' })
}

function openDataCenter() {
  uni.navigateTo({ url: '/features/data-center/pages/index/index' })
}

function createOrder() {
  uni.navigateTo({ url: '/features/orders/pages/create/index' })
}

function openPayments() {
  uni.navigateTo({ url: '/features/payments/pages/list/index' })
}

function openSalesReturns() {
  uni.navigateTo({ url: '/features/sales-returns/pages/list/index' })
}

function returnToLogin() {
  uni.reLaunch({ url: '/pages/login/index' })
}

async function load() {
  status.value = 'loading'
  message.value = ''
  try {
    const result = await session.verify()
    if (result === 'valid') {
      status.value = 'success'
      await loadDashboard()
      await loadUnreadCount()
      logger.info('workspace.session_verified')
      return
    }
    if (result === 'none' || result === 'invalid') {
      status.value = 'empty'
      message.value = t('workspace.sessionInvalid')
      logger.warn('workspace.session_invalid', { result })
      returnToLogin()
      return
    }
    status.value = 'error'
    message.value = t('workspace.verifyFailed')
    logger.warn('workspace.session_verification_failed', { result })
  } catch (error) {
    status.value = 'error'
    message.value = t('workspace.verifyRejected')
    logger.error('workspace.session_verification_rejected', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}

onMounted(load)
onShow(() => {
  // 首次 onShow 紧随 onMounted，只有再次出现才需要回读未读数。
  if (!shown) {
    shown = true
    return
  }
  void loadUnreadCount()
})
uni.$on(NOTIFICATIONS_CHANGED, onNotificationsChanged)
onUnload(() => uni.$off(NOTIFICATIONS_CHANGED, onNotificationsChanged))
</script>

<style scoped>
.workspace__header {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.workspace__content {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding-bottom: var(--space-4);
}

.workspace__user {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.workspace__user-label {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.workspace__user-name {
  color: var(--color-text);
  font-size: var(--font-lg);
  margin-top: var(--space-1);
}

.workspace__metrics {
  display: grid;
  gap: var(--space-3);
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.workspace__metric {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4);
}

.workspace__metric-label {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.workspace__metric-value {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.workspace__entry {
  align-items: center;
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  gap: var(--space-2);
  justify-content: space-between;
  padding: var(--space-4);
}

.workspace__badge {
  background: var(--color-danger);
  border-radius: var(--radius-sm);
  color: var(--color-surface);
  font-size: var(--font-sm);
  padding: 0 var(--space-2);
}
</style>
