<template>
  <wd-textarea
    v-bind="$attrs"
    v-model="value"
    :label="label"
    :maxlength="maxlength"
    :readonly="readonly"
    :clearable="clearable"
    :show-word-limit="showWordLimit"
  />
</template>

<script setup lang="ts">
defineOptions({ inheritAttrs: false })
const value = defineModel<string>({ default: '' })

withDefaults(
  defineProps<{
    label?: string
    maxlength?: number
    readonly?: boolean
    clearable?: boolean
    showWordLimit?: boolean
  }>(),
  {
    label: '',
    readonly: false,
    clearable: false,
    showWordLimit: false,
  },
)
</script>
