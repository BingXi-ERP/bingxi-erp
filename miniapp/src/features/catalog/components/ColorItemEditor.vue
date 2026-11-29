<template>
  <view class="color-item-editor" data-test="color-item-editor">
    <WInput v-model="form.color_code" :label="t('catalog.colorCode')" required />
    <WInput v-model="form.color_name" :label="t('catalog.colorName')" required />
    <view class="color-item-editor__row">
      <WInput v-model="form.rgb_r" :label="t('catalog.red')" type="number" />
      <WInput v-model="form.rgb_g" :label="t('catalog.green')" type="number" />
      <WInput v-model="form.rgb_b" :label="t('catalog.blue')" type="number" />
    </view>
    <WInput :model-value="hexValue" :label="t('catalog.hexValue')" readonly />
    <WInput v-model="form.cmyk_c" :label="`${t('catalog.cmyk')} C`" type="digit" />
    <WInput v-model="form.cmyk_m" :label="`${t('catalog.cmyk')} M`" type="digit" />
    <WInput v-model="form.cmyk_y" :label="`${t('catalog.cmyk')} Y`" type="digit" />
    <WInput v-model="form.cmyk_k" :label="`${t('catalog.cmyk')} K`" type="digit" />
    <WInput v-model="form.lab_l" :label="`${t('catalog.lab')} L`" type="digit" />
    <WInput v-model="form.lab_a" :label="`${t('catalog.lab')} a`" type="digit" />
    <WInput v-model="form.lab_b" :label="`${t('catalog.lab')} b`" type="digit" />
    <WInput v-model="form.pantone_code" :label="t('catalog.pantoneCode')" />
    <WInput v-model="form.cncs_code" :label="t('catalog.cncsCode')" />
    <WInput v-model="form.custom_code" :label="t('catalog.customCode')" />
    <WInput v-model="form.dye_recipe_id" :label="t('catalog.dyeRecipeId')" type="number" />
    <WInput
      v-model="form.product_color_price_id"
      :label="t('catalog.colorPriceId')"
      type="number"
    />
    <WInput v-model="form.swatch_image_url" :label="t('catalog.swatchUrl')" />
    <WInput v-model="form.sequence" :label="t('catalog.sequence')" type="number" />
    <view v-if="error" class="color-item-editor__error" data-test="color-item-editor-error">
      {{ error }}
    </view>
    <view class="color-item-editor__actions">
      <WButton size="small" @click="emit('cancel')">{{ t('catalog.cancel') }}</WButton>
      <WButton size="small" type="primary" :loading="submitting" @click="submit">
        {{ t('catalog.save') }}
      </WButton>
    </view>
  </view>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import WButton from '../../../shared/ui/wot/WButton.vue'
import WInput from '../../../shared/ui/wot/WInput.vue'
import { colorCardService } from '../services/colorCards'
import type { ColorCardItem, ColorItemInput } from '../types'

const props = withDefaults(defineProps<{ cardId: number; item?: ColorCardItem | null }>(), {
  item: null,
})
const emit = defineEmits<{ saved: []; cancel: [] }>()

const form = reactive({
  color_code: '',
  color_name: '',
  rgb_r: '',
  rgb_g: '',
  rgb_b: '',
  cmyk_c: '',
  cmyk_m: '',
  cmyk_y: '',
  cmyk_k: '',
  lab_l: '',
  lab_a: '',
  lab_b: '',
  pantone_code: '',
  cncs_code: '',
  custom_code: '',
  dye_recipe_id: '',
  product_color_price_id: '',
  swatch_image_url: '',
  sequence: '',
})
const submitting = ref(false)
const error = ref('')

if (props.item) {
  form.color_code = props.item.color_code
  form.color_name = props.item.color_name
  form.rgb_r = String(props.item.rgb_r)
  form.rgb_g = String(props.item.rgb_g)
  form.rgb_b = String(props.item.rgb_b)
  form.cmyk_c = props.item.cmyk_c ?? ''
  form.cmyk_m = props.item.cmyk_m ?? ''
  form.cmyk_y = props.item.cmyk_y ?? ''
  form.cmyk_k = props.item.cmyk_k ?? ''
  form.lab_l = props.item.lab_l ?? ''
  form.lab_a = props.item.lab_a ?? ''
  form.lab_b = props.item.lab_b ?? ''
  form.pantone_code = props.item.pantone_code ?? ''
  form.cncs_code = props.item.cncs_code ?? ''
  form.custom_code = props.item.custom_code ?? ''
  form.dye_recipe_id = props.item.dye_recipe_id ? String(props.item.dye_recipe_id) : ''
  form.product_color_price_id = props.item.product_color_price_id
    ? String(props.item.product_color_price_id)
    : ''
  form.swatch_image_url = props.item.swatch_image_url ?? ''
  form.sequence = String(props.item.sequence)
}

const hexValue = computed(() => {
  const channels = [form.rgb_r, form.rgb_g, form.rgb_b].map((value) => Number(value))
  if (channels.some((value) => !Number.isInteger(value) || value < 0 || value > 255)) return ''
  return `#${channels
    .map((value) => value.toString(16).padStart(2, '0'))
    .join('')
    .toUpperCase()}`
})

function optionalText(value: string) {
  const normalized = value.trim()
  return normalized || undefined
}

function optionalDecimal(value: string) {
  const normalized = value.trim()
  return normalized || undefined
}

function optionalId(value: string) {
  const normalized = value.trim()
  if (!normalized) return undefined
  const id = Number(normalized)
  if (!Number.isSafeInteger(id) || id <= 0) throw new Error('INVALID_OPTIONAL_ID')
  return id
}

async function submit() {
  if (submitting.value) return
  error.value = ''
  if (!form.color_code.trim() || !form.color_name.trim()) {
    error.value = t('catalog.colorRequired')
    return
  }
  const rgb = [form.rgb_r, form.rgb_g, form.rgb_b].map(Number)
  const [red, green, blue] = rgb
  if (
    red === undefined ||
    green === undefined ||
    blue === undefined ||
    rgb.some((value) => !Number.isInteger(value) || value < 0 || value > 255)
  ) {
    error.value = t('catalog.rgbInvalid')
    return
  }
  for (const value of [
    form.cmyk_c,
    form.cmyk_m,
    form.cmyk_y,
    form.cmyk_k,
    form.lab_l,
    form.lab_a,
    form.lab_b,
  ]) {
    if (value.trim() && !/^-?\d+(?:\.\d+)?$/.test(value.trim())) {
      error.value = t('catalog.decimalInvalid')
      return
    }
  }

  submitting.value = true
  try {
    const payload: ColorItemInput = {
      color_code: form.color_code.trim(),
      color_name: form.color_name.trim(),
      rgb_r: red,
      rgb_g: green,
      rgb_b: blue,
      hex_value: hexValue.value,
    }
    const cmyk = [form.cmyk_c, form.cmyk_m, form.cmyk_y, form.cmyk_k].map(optionalDecimal)
    const lab = [form.lab_l, form.lab_a, form.lab_b].map(optionalDecimal)
    if (cmyk[0]) payload.cmyk_c = cmyk[0]
    if (cmyk[1]) payload.cmyk_m = cmyk[1]
    if (cmyk[2]) payload.cmyk_y = cmyk[2]
    if (cmyk[3]) payload.cmyk_k = cmyk[3]
    if (lab[0]) payload.lab_l = lab[0]
    if (lab[1]) payload.lab_a = lab[1]
    if (lab[2]) payload.lab_b = lab[2]
    const pantone = optionalText(form.pantone_code)
    const cncs = optionalText(form.cncs_code)
    const custom = optionalText(form.custom_code)
    const swatch = optionalText(form.swatch_image_url)
    if (pantone) payload.pantone_code = pantone
    if (cncs) payload.cncs_code = cncs
    if (custom) payload.custom_code = custom
    if (swatch) payload.swatch_image_url = swatch
    const dyeRecipeId = optionalId(form.dye_recipe_id)
    const colorPriceId = optionalId(form.product_color_price_id)
    if (dyeRecipeId) payload.dye_recipe_id = dyeRecipeId
    if (colorPriceId) payload.product_color_price_id = colorPriceId
    if (form.sequence.trim()) {
      const sequence = Number(form.sequence)
      if (!Number.isSafeInteger(sequence) || sequence < 0) throw new Error('INVALID_SEQUENCE')
      payload.sequence = sequence
    }
    if (props.item) {
      await colorCardService.updateItem(props.cardId, props.item.id, payload)
    } else {
      await colorCardService.createItem(props.cardId, payload)
    }
    uni.showToast({ title: t('catalog.colorCardSaved'), icon: 'success' })
    emit('saved')
    logger.info('color_cards.item_saved', { cardId: props.cardId, itemId: props.item?.id })
  } catch (saveError) {
    if (saveError instanceof Error && saveError.message === 'INVALID_OPTIONAL_ID') {
      error.value = t('catalog.optionalIdInvalid')
    } else if (saveError instanceof Error && saveError.message === 'INVALID_SEQUENCE') {
      error.value = t('catalog.integerInvalid')
    } else {
      error.value = isAppError(saveError) ? saveError.message : t('catalog.colorCardSaveFailed')
    }
    logger.error('color_cards.item_submit_failed', {
      code: isAppError(saveError) ? saveError.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.color-item-editor {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}

.color-item-editor__row,
.color-item-editor__actions {
  display: flex;
  gap: var(--space-2);
}

.color-item-editor__error {
  color: var(--color-danger);
  margin-top: var(--space-3);
}
</style>
