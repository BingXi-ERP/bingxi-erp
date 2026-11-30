<template>
  <FormPageTemplate>
    <view class="product-form" data-test="product-form">
      <view class="product-form__group">
        <WInput v-model="form.text.name" :label="t('catalog.name')" required />
        <WInput
          v-if="!isEdit"
          v-model="form.text.code"
          :label="t('catalog.productCode')"
          :placeholder="t('catalog.codeAuto')"
        />
        <WInput v-model="form.text.barcode" :label="t('catalog.barcode')" />
        <WSelect
          v-model="form.product_type"
          :label="t('catalog.productType')"
          :options="typeOptions"
        />
        <WSelect v-model="form.status" :label="t('catalog.status')" :options="statusOpts" />
        <WInput v-model="form.text.unit" :label="t('catalog.unit')" />
        <WInput
          v-model="form.decimals.standard_price"
          :label="t('catalog.standardPrice')"
          type="digit"
        />
        <WInput v-model="form.decimals.cost_price" :label="t('catalog.costPrice')" type="digit" />
        <WInput v-model="form.text.specification" :label="t('catalog.specification')" />
        <WInput v-model="form.text.description" :label="t('catalog.description')" />
      </view>

      <view class="product-form__group">
        <WSelect
          v-model="form.product_grade"
          :label="t('catalog.productGrade')"
          :options="gradeOptions"
          clearable
        />
        <WSelect
          v-model="form.safety_category"
          :label="t('catalog.safetyCategory')"
          :options="safetyOptions"
          clearable
        />
        <WInput v-model="form.text.fabric_composition" :label="t('catalog.fabricComposition')" />
        <WInput v-model="form.text.yarn_count" :label="t('catalog.yarnCount')" />
        <WInput v-model="form.text.density" :label="t('catalog.density')" />
        <WInput v-model="form.decimals.width" :label="t('catalog.width')" type="digit" />
        <WInput v-model="form.decimals.gram_weight" :label="t('catalog.gramWeight')" type="digit" />
        <WInput v-model="form.text.structure" :label="t('catalog.structure')" />
        <WInput v-model="form.text.finish" :label="t('catalog.finish')" />
        <WInput
          v-model="form.decimals.width_needle_included_cm"
          :label="t('catalog.widthNeedleIncludedCm')"
          type="digit"
        />
        <WInput
          v-model="form.decimals.weight_tolerance"
          :label="t('catalog.weightTolerance')"
          type="digit"
        />
        <WInput
          v-model="form.decimals.spandex_percent"
          :label="t('catalog.spandexPercent')"
          type="digit"
        />
        <WInput v-model="form.text.usage" :label="t('catalog.usage')" />
        <WInput
          v-model="form.decimals.min_order_quantity"
          :label="t('catalog.minOrderQuantity')"
          type="digit"
        />
        <WInput v-model="form.numbers.lead_time" :label="t('catalog.leadTime')" type="number" />
        <WInput v-model="form.text.execution_standard" :label="t('catalog.executionStandard')" />
        <WInput v-model="form.text.factory_name" :label="t('catalog.factoryName')" />
        <WInput v-model="form.text.factory_address" :label="t('catalog.factoryAddress')" />
      </view>

      <view v-if="error" class="product-form__error" data-test="product-form-error">
        {{ error }}
      </view>
    </view>

    <template #footer>
      <WButton block :loading="submitting" data-test="product-form-save" @click="submit">
        {{ t('catalog.save') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { t } from '../../../../shared/i18n'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../../shared/ui/wot/WSelect.vue'
import { useProductForm } from '../../composables/useProductForm'
import {
  productGradeOptions,
  productStatusOptions,
  productTypeOptions,
  safetyClassOptions,
} from '../../product-form'

const { form, submitting, error, isEdit, loadForEdit, submit } = useProductForm()
const typeOptions = productTypeOptions()
const gradeOptions = productGradeOptions()
const safetyOptions = safetyClassOptions()
const statusOpts = productStatusOptions()

onLoad((query) => {
  if (query?.id !== undefined) {
    void loadForEdit(Number(query.id))
  }
})
</script>

<style scoped>
.product-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.product-form__group {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}

.product-form__error {
  color: var(--color-danger);
}
</style>
