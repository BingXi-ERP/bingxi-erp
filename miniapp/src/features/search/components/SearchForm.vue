<template>
  <view class="search-form">
    <FieldGroup label-key="search.type">
      <WSelect v-model="type" :options="options" :title="t('search.type')" />
    </FieldGroup>
    <FieldGroup label-key="search.keyword" :error-key="errorKey" required>
      <WInput v-model="keyword" :placeholder="t('search.placeholder')" @confirm="emit('submit')" />
    </FieldGroup>
    <WButton data-test="search-submit" block @click="emit('submit')">{{
      t('search.submit')
    }}</WButton>
  </view>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import FieldGroup from '../../../shared/components/FieldGroup.vue'
import { t, type MessageKey } from '../../../shared/i18n'
import WButton from '../../../shared/ui/wot/WButton.vue'
import WInput from '../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../shared/ui/wot/WSelect.vue'
import type { SearchType } from '../types'

const props = defineProps<{
  types: ReadonlyArray<{ value: SearchType; labelKey: MessageKey }>
  errorKey?: MessageKey
}>()
const type = defineModel<string | number>('type', { required: true })
const keyword = defineModel<string | number>('keyword', { required: true })
const emit = defineEmits<{ submit: [] }>()
const options = computed(() =>
  props.types.map((type) => ({ value: type.value, label: t(type.labelKey) })),
)
</script>
