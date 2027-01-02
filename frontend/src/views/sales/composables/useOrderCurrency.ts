import { ref } from 'vue';
import { getCurrencyList, type Currency } from '@/api/currency';
import { formatCurrencyAmount } from '@/utils/money';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { msg } from '@/utils/message';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/utils/permissions';

const currencies = ref<Currency[]>([]);
let inflight: Promise<void> | null = null;

export function loadOrderCurrencies(): Promise<void> {
  const userStore = useUserStore();
  // 币种主数据（/currencies → currencies:read）属辅助展示取数，无读权不发请求
  if (!hasRoutePermission('currencies:read', userStore.userInfo?.permissions || [])) {
    return Promise.resolve();
  }
  if (currencies.value.length > 0) return Promise.resolve();
  if (!inflight) {
    inflight = (async () => {
      try {
        const res = await getCurrencyList();
        currencies.value = (res.data ?? []).filter(c => c.is_active !== false);
        logger.info('Order currency list loaded');
      } catch (error) {
        msg.loadFail();
        logAuxLoadFailure('Order currency list load failed', error);
      } finally {
        inflight = null;
      }
    })();
  }
  return inflight;
}

export function formatOrderAmount(
  value: string | number | null | undefined,
  currencyCode?: string | null
): string {
  const hit = currencyCode ? currencies.value.find(c => c.code === currencyCode) : undefined;
  return formatCurrencyAmount(value, hit?.symbol, hit?.name);
}
