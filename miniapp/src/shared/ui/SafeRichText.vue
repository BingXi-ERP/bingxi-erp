<template>
  <rich-text :nodes="nodes" />
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { sanitizeRichText } from '../utils/rich-text'

const props = defineProps<{ content: string }>()
const nodes = computed(() => sanitizeRichText(props.content))
</script>
