<template>
  <ListPageTemplate>
    <template #filter>
      <SearchForm
        v-if="allowedTypes.length > 0"
        v-model:type="type"
        v-model:keyword="keyword"
        :types="allowedTypes"
        :error-key="inputErrorKey"
        @submit="openResults({ type, keyword })"
      />
      <StateView v-else status="error" :message="t('search.forbidden')" />
      <text v-if="actionError" class="search__error" role="alert">{{ actionError }}</text>
    </template>
    <StateView
      v-if="session.can('doc-types:read')"
      :status="docStatus"
      :message="docMessage"
      :retry="loadDocTypes"
    >
      <ChartPanel :rows="docRows" title-key="search.docCounts" />
    </StateView>
    <template v-if="allowedTypes.length > 0" #footer>
      <!-- 两枚入口都只声明"能力现状"，不假装能搜图/查记录：目标页是显式不可用说明页。 -->
      <WButton data-test="search-image-info" block @click="openImageInfo">
        {{ t('search.imageInfo') }}
      </WButton>
      <WButton data-test="search-records-info" block @click="openRecordsInfo">
        {{ t('search.recordsInfo') }}
      </WButton>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { useSessionStore } from '../../../auth'
import ChartPanel from '../../../../shared/components/ChartPanel.vue'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import SearchForm from '../../components/SearchForm.vue'
import { useSearch } from '../../composables/useSearch'

const session = useSessionStore()
const {
  allowedTypes,
  inputErrorKey,
  actionError,
  openResults,
  openImageInfo,
  openRecordsInfo,
  docStatus,
  docMessage,
  docRows,
  loadDocTypes,
} = useSearch(session.can)
const type = ref<string | number>(allowedTypes.value[0]?.value ?? '')
const keyword = ref<string | number>('')
onLoad(() => {
  uni.setNavigationBarTitle({ title: t('search.title') })
  void loadDocTypes()
})
</script>

<style scoped>
.search__error {
  color: var(--color-danger);
  font-size: var(--font-sm);
}
</style>
