<template>
  <DetailPageTemplate>
    <StateView status="error" :message="t('search.imageUnavailable')" />
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { logger } from '../../../../shared/api/logger'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'

// No upload or recognition route exists: do not present an actionable image-search entry.
onLoad(() => {
  uni.setNavigationBarTitle({ title: t('search.imageTitle') })
  logger.warn('search.image_unavailable', { code: 'NOT_IMPLEMENTED' })
})
</script>
