<template>
  <FormPageTemplate>
    <view class="color-card-form" data-test="color-card-form">
      <WInput v-if="!cardId" v-model="form.card_no" :label="t('catalog.cardNo')" required />
      <WInput v-model="form.card_name" :label="t('catalog.cardName')" required />
      <WInput v-model="form.card_type" :label="t('catalog.cardType')" required />
      <WInput v-model="form.season" :label="t('catalog.season')" />
      <WInput v-model="form.brand" :label="t('catalog.brand')" />
      <WInput v-model="form.description" :label="t('catalog.description')" />
      <WInput v-model="form.cover_image_url" :label="t('catalog.coverUrl')" />
      <WInput
        v-if="cardId"
        v-model="form.stock_quantity"
        :label="t('catalog.stockQuantity')"
        type="number"
      />
      <view v-if="error" class="color-card-form__error" data-test="color-card-form-error">
        {{ error }}
      </view>
    </view>
    <template #footer>
      <WButton block :loading="submitting" data-test="color-card-form-save" @click="submit">
        {{ t('catalog.save') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { reactive, ref } from 'vue'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import { colorCardService } from '../../services/colorCards'
import type { CreateColorCardInput, UpdateColorCardInput } from '../../types'

const form = reactive({
  card_no: '',
  card_name: '',
  card_type: '',
  season: '',
  brand: '',
  description: '',
  cover_image_url: '',
  stock_quantity: '',
})
const cardId = ref(0)
const issuedQuantity = ref(0)
const submitting = ref(false)
const error = ref('')

onLoad((query) => {
  if (query?.id === undefined) return
  const id = Number(query.id)
  if (!Number.isSafeInteger(id) || id <= 0) {
    error.value = t('catalog.invalidColorCardId')
    return
  }
  cardId.value = id
  void load()
})

async function load() {
  try {
    const card = await colorCardService.detail(cardId.value)
    if (card.status === 'archived') {
      error.value = t('catalog.archivedReadOnly')
      return
    }
    form.card_no = card.card_no
    form.card_name = card.card_name
    form.card_type = card.card_type
    form.season = card.season ?? ''
    form.brand = card.brand ?? ''
    form.description = card.description ?? ''
    form.cover_image_url = card.cover_image_url ?? ''
    form.stock_quantity = String(card.stock_quantity)
    issuedQuantity.value = card.issued_quantity
  } catch (loadError) {
    error.value = isAppError(loadError) ? loadError.message : t('catalog.loadFailed')
    logger.error('color_cards.form_load_failed', {
      code: isAppError(loadError) ? loadError.code : 'UNKNOWN_ERROR',
    })
  }
}

function optionalText(value: string) {
  const normalized = value.trim()
  return normalized === '' ? '' : normalized
}

async function submit() {
  if (submitting.value) return
  error.value = ''
  if (!form.card_name.trim()) {
    error.value = t('catalog.cardNameRequired')
    return
  }
  if (!form.card_type.trim()) {
    error.value = t('catalog.cardTypeRequired')
    return
  }
  if (cardId.value && !/^\d+$/.test(form.stock_quantity.trim())) {
    error.value = t('catalog.stockInvalid')
    return
  }
  const stockQuantity = Number(form.stock_quantity)
  if (
    cardId.value &&
    (!Number.isSafeInteger(stockQuantity) || stockQuantity < issuedQuantity.value)
  ) {
    error.value = t('catalog.stockInvalid')
    return
  }

  submitting.value = true
  try {
    let id = cardId.value
    if (id) {
      const payload: UpdateColorCardInput = {
        card_name: form.card_name.trim(),
        card_type: form.card_type.trim(),
        season: optionalText(form.season),
        brand: optionalText(form.brand),
        description: optionalText(form.description),
        cover_image_url: optionalText(form.cover_image_url),
        stock_quantity: stockQuantity,
      }
      await colorCardService.update(id, payload)
    } else {
      if (!form.card_no.trim()) {
        error.value = t('catalog.cardNo')
        return
      }
      const payload: CreateColorCardInput = {
        card_no: form.card_no.trim(),
        card_name: form.card_name.trim(),
        card_type: form.card_type.trim(),
      }
      const season = optionalText(form.season)
      const brand = optionalText(form.brand)
      const description = optionalText(form.description)
      const coverImageUrl = optionalText(form.cover_image_url)
      if (season) payload.season = season
      if (brand) payload.brand = brand
      if (description) payload.description = description
      if (coverImageUrl) payload.cover_image_url = coverImageUrl
      const created = await colorCardService.create(payload)
      id = created.id
    }
    uni.showToast({ title: t('catalog.colorCardSaved'), icon: 'success' })
    uni.redirectTo({ url: `/features/catalog/pages/color-cards/detail?id=${id}` })
    logger.info('color_cards.form_saved', { id })
  } catch (saveError) {
    error.value = isAppError(saveError) ? saveError.message : t('catalog.colorCardSaveFailed')
    logger.error('color_cards.form_submit_failed', {
      code: isAppError(saveError) ? saveError.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.color-card-form {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}

.color-card-form__error {
  color: var(--color-danger);
  margin-top: var(--space-3);
}
</style>
