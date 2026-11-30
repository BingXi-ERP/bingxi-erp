<template>
  <view class="product-color-editor" data-test="product-color-editor">
    <WInput v-model="form.color_no" :label="t('catalog.colorCode')" required />
    <WInput v-model="form.color_name" :label="t('catalog.colorName')" required />
    <WInput v-model="form.color_type" :label="t('catalog.productColorType')" required />
    <WInput v-model="form.pantone_code" :label="t('catalog.pantoneCode')" />
    <WInput v-model="form.dye_formula" :label="t('catalog.dyeFormula')" />
    <WInput v-model="form.extra_cost" :label="t('catalog.extraCost')" type="digit" required />
    <WSelect
      v-model="form.color_fastness_grade"
      :label="t('catalog.colorFastness')"
      :options="gradeOptions"
      clearable
    />
    <WSelect v-model="form.active" :label="t('catalog.status')" :options="activeOptions" />
    <view v-if="error" class="product-color-editor__error" data-test="product-color-editor-error">
      {{ error }}
    </view>
    <view class="product-color-editor__actions">
      <WButton size="small" @click="emit('cancel')">{{ t('catalog.cancel') }}</WButton>
      <WButton size="small" type="primary" :loading="submitting" @click="submit">
        {{ t('catalog.save') }}
      </WButton>
    </view>
  </view>
</template>

<script setup lang="ts">
import { reactive, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import WButton from '../../../shared/ui/wot/WButton.vue'
import WInput from '../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../shared/ui/wot/WSelect.vue'
import { COLOR_FASTNESS_GRADES } from '../constants'
import { productService } from '../services/products'
import type { ProductColor, ProductColorInput } from '../types'

const props = withDefaults(defineProps<{ productId: number; color?: ProductColor | null }>(), {
  color: null,
})
const emit = defineEmits<{ saved: []; cancel: [] }>()

const form = reactive({
  color_no: '',
  color_name: '',
  color_type: '',
  pantone_code: '',
  dye_formula: '',
  extra_cost: '0.00',
  color_fastness_grade: '',
  active: 'active',
})
const submitting = ref(false)
const error = ref('')
const gradeOptions = COLOR_FASTNESS_GRADES.map((value) => ({ value, label: value }))
const activeOptions = [
  { value: 'active', label: t('catalog.colorActive') },
  { value: 'inactive', label: t('catalog.colorInactive') },
]

if (props.color) {
  form.color_no = props.color.color_no
  form.color_name = props.color.color_name
  form.color_type = props.color.color_type
  form.pantone_code = props.color.pantone_code ?? ''
  form.dye_formula = props.color.dye_formula ?? ''
  form.extra_cost = props.color.extra_cost
  form.color_fastness_grade = props.color.color_fastness_grade ?? ''
  form.active = props.color.is_active ? 'active' : 'inactive'
}

async function submit() {
  if (submitting.value) return
  error.value = ''
  if (!form.color_no.trim() || !form.color_name.trim() || !form.color_type.trim()) {
    error.value = t('catalog.colorRequired')
    return
  }
  if (!/^\d{1,8}(?:\.\d{1,2})?$/.test(form.extra_cost.trim())) {
    error.value = t('catalog.decimalInvalid')
    return
  }
  submitting.value = true
  try {
    const payload: ProductColorInput = {
      color_no: form.color_no.trim(),
      color_name: form.color_name.trim(),
      color_type: form.color_type.trim(),
      extra_cost: form.extra_cost.trim(),
    }
    const pantone = form.pantone_code.trim()
    const dyeFormula = form.dye_formula.trim()
    if (props.color) {
      await productService.updateColor(props.productId, props.color.id, {
        ...payload,
        pantone_code: pantone,
        dye_formula: dyeFormula,
        color_fastness_grade: form.color_fastness_grade,
        is_active: form.active === 'active',
      })
    } else {
      const optionalFields: ProductColorInput = payload
      if (pantone) optionalFields.pantone_code = pantone
      if (dyeFormula) optionalFields.dye_formula = dyeFormula
      if (form.color_fastness_grade) optionalFields.color_fastness_grade = form.color_fastness_grade
      await productService.createColor(props.productId, optionalFields)
    }
    uni.showToast({ title: t('catalog.saved'), icon: 'success' })
    emit('saved')
    logger.info('products.color_saved', { productId: props.productId, colorId: props.color?.id })
  } catch (saveError) {
    error.value = isAppError(saveError) ? saveError.message : t('catalog.saveFailed')
    logger.error('products.color_submit_failed', {
      code: isAppError(saveError) ? saveError.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.product-color-editor {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}

.product-color-editor__actions {
  display: flex;
  gap: var(--space-2);
}

.product-color-editor__error {
  color: var(--color-danger);
  margin-top: var(--space-3);
}
</style>
