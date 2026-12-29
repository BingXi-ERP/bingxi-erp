/**
 * useQualityLookups - 质检页共享的产品主数据
 *
 * quality_inspection_records 只存 product_id；检验人姓名由后端在列表/详情出参富化为
 * inspector_name，不再需要前端拉用户主数据逐行映射。本 composable 仅保留产品主数据，
 * 记录子 tab 与父页面共用一份缓存。
 */
import { computed, ref } from 'vue';
import { getProductList, type Product } from '@/api/product';
import { logger } from '@/utils/logger';
import { i18n } from '@/i18n';

const products = ref<Product[]>([]);
let loading: Promise<void> | null = null;

export function useQualityLookups() {
  const load = async (): Promise<void> => {
    if (!loading) {
      loading = (async () => {
        try {
          const productRes = await getProductList({ page: 1, page_size: 1000 });
          products.value = productRes.data.items ?? [];
        } catch (err: unknown) {
          // 失败后允许下一次挂载重试，不把失败的 Promise 永久缓存
          loading = null;
          logger.warn(i18n.global.t('quality.message.loadProductMasterFailed'), {
            error: String(err),
          });
        }
      })();
    }
    return loading;
  };

  const productOptions = computed(() =>
    products.value.map(p => ({ value: p.id, label: p.product_name || p.product_code }))
  );

  const productName = (id: number): string => {
    const hit = productOptions.value.find(p => p.value === id);
    if (!hit) {
      logger.warn(i18n.global.t('quality.message.productNotInMasterData'), { product_id: id });
      return String(id);
    }
    return hit.label;
  };

  return { load, productOptions, productName };
}
