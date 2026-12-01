<template>
  <DetailPageTemplate>
    <StateView status="error" :message="t('search.recordsUnavailable')" />
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { logger } from '../../../../shared/api/logger'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'

// No search-record read endpoint exists; local history must not impersonate server records.
onLoad(() => {
  uni.setNavigationBarTitle({ title: t('search.recordsTitle') })
  logger.warn('search.records_unavailable', { code: 'NOT_IMPLEMENTED' })
})
</script>
