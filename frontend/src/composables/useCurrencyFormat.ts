import { ref } from 'vue';
import { getCurrencyList, type Currency } from '@/api/currency';
import { formatCurrencyAmount } from '@/utils/money';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { msg } from '@/utils/message';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/utils/permissions';

export function formatWithCurrencyList(
  list: readonly Currency[],
  value: string | number | null | undefined,
  code?: string | null
): string {
  const hit = code ? list.find(c => c.code === code) : undefined;
  return formatCurrencyAmount(value, hit?.symbol, hit?.name);
}

const sharedCurrencies = ref<Currency[]>([]);
let inflight: Promise<void> | null = null;

export function useCurrencyFormat() {
  const userStore = useUserStore();
  async function loadCurrencies(): Promise<void> {
    if (sharedCurrencies.value.length > 0) return;
    // 币种主数据（/currencies → currencies:read）属辅助展示取数，无读权不发请求
    if (!hasRoutePermission('currencies:read', userStore.userInfo?.permissions || [])) return;
    if (!inflight) {
      inflight = (async () => {
        try {
          const res = await getCurrencyList();
          sharedCurrencies.value = (res.data ?? []).filter(c => c.is_active !== false);
          logger.info('Currency list loaded for amount formatting');
        } catch (error) {
          msg.loadFail();
          logAuxLoadFailure('Currency list load failed', error);
        } finally {
          inflight = null;
        }
      })();
    }
    await inflight;
  }

  function formatAmount(value: string | number | null | undefined, code?: string | null): string {
    return formatWithCurrencyList(sharedCurrencies.value, value, code);
  }

  return { currencies: sharedCurrencies, loadCurrencies, formatAmount };
}
