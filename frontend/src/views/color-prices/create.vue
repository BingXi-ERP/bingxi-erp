<!--
  面料多色号定价扩展 - 新建价格页
  提交后调用 color-price.ts:createColorPrice，成功后跳转到列表页
  创建时间: 2026-06-19
  关联 spec: .2
-->
<template>
  <div class="color-price-create">
    <el-card>
      <template #header>
        <span>{{ $t('colorPrices.create.title') }}</span>
      </template>

      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
        style="max-width: 800px"
        :aria-label="$t('colorPrices.create.formAriaLabel')"
      >
        <el-form-item :label="$t('colorPrices.create.productId')" prop="product_id">
          <el-input
            v-model="form.product_id"
            inputmode="numeric"
            :placeholder="$t('colorPrices.create.productId')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.colorId')" prop="color_id">
          <el-input
            v-model="form.color_id"
            inputmode="numeric"
            :placeholder="$t('colorPrices.create.colorId')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.currency')" prop="currency">
          <el-select
            v-model="form.currency"
            :placeholder="$t('colorPrices.common.pleaseSelect')"
            style="width: 100%"
          >
            <el-option :label="$t('colorPrices.currencyLabel.CNY')" value="CNY" />
            <el-option :label="$t('colorPrices.currencyLabel.USD')" value="USD" />
            <el-option :label="$t('colorPrices.currencyLabel.EUR')" value="EUR" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.basePrice')" prop="base_price">
          <el-input
            v-model="form.base_price"
            inputmode="decimal"
            :placeholder="$t('colorPrices.create.basePrice')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.effectiveFrom')" prop="effective_from">
          <el-date-picker
            v-model="form.effective_from"
            type="date"
            value-format="YYYY-MM-DD"
            :placeholder="$t('colorPrices.create.effectiveFromPlaceholder')"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.effectiveTo')">
          <el-date-picker
            v-model="form.effective_to"
            type="date"
            value-format="YYYY-MM-DD"
            :placeholder="$t('colorPrices.create.effectiveToPlaceholder')"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.customerLevel')">
          <el-select
            v-model="form.customer_level"
            :placeholder="$t('colorPrices.create.customerLevelPlaceholder')"
            clearable
            style="width: 100%"
          >
            <el-option :label="$t('colorPrices.customerLevel.VIP')" value="VIP" />
            <el-option :label="$t('colorPrices.customerLevel.GOLD')" value="GOLD" />
            <el-option :label="$t('colorPrices.customerLevel.SILVER')" value="SILVER" />
            <el-option :label="$t('colorPrices.customerLevel.NORMAL')" value="NORMAL" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.season')">
          <el-select
            v-model="form.season"
            :placeholder="$t('colorPrices.create.seasonPlaceholder')"
            clearable
            style="width: 100%"
          >
            <el-option :label="$t('colorPrices.season.SS')" value="SS" />
            <el-option :label="$t('colorPrices.season.AW')" value="AW" />
            <el-option :label="$t('colorPrices.season.HOLIDAY')" value="HOLIDAY" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.customerId')" prop="customer_id">
          <el-input
            v-model="form.customer_id"
            inputmode="numeric"
            :placeholder="$t('colorPrices.create.customerIdPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.minQuantity')" prop="min_quantity">
          <el-input
            v-model="form.min_quantity"
            inputmode="decimal"
            :placeholder="$t('colorPrices.create.minQuantityPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.maxQuantity')" prop="max_quantity">
          <el-input
            v-model="form.max_quantity"
            inputmode="decimal"
            :placeholder="$t('colorPrices.create.maxQuantityPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.priority')" prop="priority">
          <el-input v-model="form.priority" inputmode="numeric" style="width: 100%" />
        </el-form-item>
        <el-form-item :label="$t('colorPrices.create.notes')">
          <el-input
            v-model="form.notes"
            type="textarea"
            :rows="3"
            :placeholder="$t('colorPrices.create.notesPlaceholder')"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="submitting" @click="handleSubmit">{{
            $t('colorPrices.create.submit')
          }}</el-button>
          <el-button @click="$router.back()">{{ $t('colorPrices.common.cancel') }}</el-button>
        </el-form-item>
      </el-form>

      <el-alert v-if="createdPrice" type="success" :closable="false" style="margin-top: 24px">
        <template #title>
          {{
            $t('colorPrices.message.createSuccessWithPrice', {
              price: formatPrice(createdPrice.base_price, createdPrice.currency),
            })
          }}
        </template>
        <div style="margin-top: 8px">
          <el-button type="primary" size="small" @click="goViewDetail">{{
            $t('colorPrices.message.viewDetail')
          }}</el-button>
          <el-button
            size="small"
            @click="$router.push('/color-cards/list?workspace_tab=color-prices')"
            >{{ $t('colorPrices.message.backToList') }}</el-button
          >
        </div>
      </el-alert>
    </el-card>
  </div>
</template>

<script setup lang="ts">
// 新建色号价格页
// 提交逻辑：调用 createColorPrice 后按响应 ID 回读详情，确认色价与提交一致再提示成功
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ref, reactive, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { ElMessage, type FormInstance, type FormRules } from 'element-plus';
import {
  createColorPrice,
  formatPrice,
  getColorPrice,
  type ColorPriceDetail,
  type CreateColorPriceDto,
} from '@/api/color-price';
import { logger } from '@/utils/logger';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  numberInputRules,
  validateNumberInput,
  type NumberInputRuleOptions,
} from '@/utils/number-input';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
const router = useRouter();
const formRef = ref<FormInstance>();
const submitting = ref(false);
// 创建成功后的整价回读结果（含 base_price），是成功提示与跳转的唯一数据源
const createdPrice = ref<ColorPriceDetail | null>(null);

// 表单状态：与 CreateColorPriceDto 对齐
type ColorPriceForm = {
  product_id: string;
  color_id: string;
  currency: string;
  base_price: string;
  effective_from: string;
  effective_to: string | null;
  customer_level: string | null;
  season: string | null;
  customer_id: string;
  min_quantity: string;
  max_quantity: string;
  priority: string;
  notes: string | null;
};

const form = reactive<ColorPriceForm>({
  product_id: '',
  color_id: '',
  currency: 'CNY',
  base_price: '',
  effective_from: '',
  effective_to: null,
  customer_level: null,
  season: null,
  customer_id: '',
  min_quantity: '',
  max_quantity: '',
  priority: '0',
  notes: null,
});

// 表单校验规则（响应式：随语言切换自动更新提示文案）
type NumericField =
  | 'product_id'
  | 'color_id'
  | 'base_price'
  | 'customer_id'
  | 'min_quantity'
  | 'max_quantity'
  | 'priority';

const numericFieldRules = computed<Record<NumericField, NumberInputRuleOptions>>(() => ({
  product_id: {
    label: t('colorPrices.create.productId'),
    required: true,
    min: 1,
    integer: true,
  },
  color_id: {
    label: t('colorPrices.create.colorId'),
    required: true,
    min: 1,
    integer: true,
  },
  base_price: {
    label: t('colorPrices.create.basePrice'),
    required: true,
    min: 0,
    precision: 2,
  },
  customer_id: {
    label: t('colorPrices.create.customerId'),
    min: 1,
    integer: true,
  },
  min_quantity: {
    label: t('colorPrices.create.minQuantity'),
    min: 0,
    precision: 2,
  },
  max_quantity: {
    label: t('colorPrices.create.maxQuantity'),
    min: 0,
    precision: 2,
  },
  priority: {
    label: t('colorPrices.create.priority'),
    required: true,
    min: 0,
    max: 1000,
    integer: true,
  },
}));

const rules = computed<FormRules>(() => ({
  product_id: numberInputRules(numericFieldRules.value.product_id),
  color_id: numberInputRules(numericFieldRules.value.color_id),
  currency: [
    { required: true, message: t('colorPrices.validation.currencyRequired'), trigger: 'change' },
  ],
  base_price: numberInputRules(numericFieldRules.value.base_price),
  effective_from: [
    {
      required: true,
      message: t('colorPrices.validation.effectiveFromRequired'),
      trigger: 'change',
    },
  ],
  customer_id: numberInputRules(numericFieldRules.value.customer_id),
  min_quantity: numberInputRules(numericFieldRules.value.min_quantity),
  max_quantity: numberInputRules(numericFieldRules.value.max_quantity),
  priority: numberInputRules(numericFieldRules.value.priority),
}));

// 提交处理：调用创建 API，按 ID 回读确认色价落库后再提示成功
const handleSubmit = async () => {
  if (!formRef.value) return;
  const valid = await formRef.value.validate().catch(() => false);
  if (!valid) return;
  for (const field of Object.keys(numericFieldRules.value) as NumericField[]) {
    const message = validateNumberInput(form[field], numericFieldRules.value[field]);
    if (message) {
      ElMessage.error(message);
      return;
    }
  }
  submitting.value = true;
  try {
    const payload: CreateColorPriceDto = {
      product_id: Number(form.product_id),
      color_id: Number(form.color_id),
      currency: form.currency,
      base_price: Number(form.base_price),
      effective_from: form.effective_from,
      effective_to: form.effective_to,
      customer_level: form.customer_level,
      season: form.season,
      customer_id: form.customer_id.trim() === '' ? null : Number(form.customer_id),
      min_quantity: form.min_quantity.trim() === '' ? null : Number(form.min_quantity),
      max_quantity: form.max_quantity.trim() === '' ? null : Number(form.max_quantity),
      priority: Number(form.priority),
      notes: form.notes,
    };
    const created = await createColorPrice(payload);
    const createdId = created.data?.id;
    if (createdId === undefined) {
      logger.error('createColorPrice response has no price id', created);
      ElMessage.error(t('colorPrices.message.readbackMismatch', { field: 'id' }));
      return;
    }
    // 不信任 POST 响应体形状，按 ID 整价回读，色价以库里的真值确认后再报成功
    const detailRes = await getColorPrice(createdId);
    const detail = detailRes.data;
    const submittedPrice = Number(form.base_price);
    if (Number(detail.base_price) !== submittedPrice) {
      logger.error('color price readback mismatch after create', {
        id: createdId,
        base_price: detail.base_price,
        submittedPrice,
      });
      ElMessage.error(t('colorPrices.message.readbackMismatch', { field: 'base_price' }));
      return;
    }
    createdPrice.value = detail;
    ElMessage.success(
      t('colorPrices.message.createSuccessWithPrice', {
        price: formatPrice(detail.base_price, detail.currency),
      })
    );
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        t('colorPrices.message.createFailed', {
          msg: e instanceof Error ? e.message : t('colorPrices.message.unknownError'),
        })
      );
    }
  } finally {
    submitting.value = false;
  }
};

const goViewDetail = () => {
  if (createdPrice.value) {
    router.push(`/color-prices/detail/${createdPrice.value.id}`);
  }
};
</script>

<style scoped>
.color-price-create {
  padding: 20px;
}
</style>
