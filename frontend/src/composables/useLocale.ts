/* 语言切换 composable - issue #1565 BIL-01 */
import { computed } from 'vue';
import { i18n, setLocale, SUPPORTED_LOCALES } from '@/i18n';
import type { LocaleCode } from '@/i18n';

export function useLocale() {
  const current = computed<LocaleCode>(() => i18n.global.locale.value as LocaleCode);
  const options = computed(() =>
    SUPPORTED_LOCALES.map(l => ({ code: l.code, nativeName: l.nativeName }))
  );
  const apply = (code: LocaleCode) => setLocale(code);
  return { current, options, apply };
}
