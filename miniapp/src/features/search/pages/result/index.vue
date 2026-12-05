<template>
  <ListPageTemplate>
    <template #filter>
      <SearchForm
        v-if="allowedTypes.length > 0"
        v-model:type="type"
        v-model:keyword="keyword"
        :types="allowedTypes"
        :error-key="inputErrorKey"
        @submit="load({ type, keyword })"
      />
    </template>
    <StateView :status="status" :message="message" :retry="canRetry ? retry : undefined">
      <view class="search__results">
        <view v-for="entry in entries" :key="entry.key" class="search__card">
          <WButton
            v-if="canOpen(entry)"
            data-test="search-result"
            block
            :disabled="opening"
            @click="openEntry(entry)"
          >
            {{ entry.title }} · {{ entry.subtitle }}
          </WButton>
          <view v-else data-test="search-result-readonly">
            <text>{{ entry.title }}</text> · <text>{{ entry.subtitle }}</text>
          </view>
        </view>
      </view>
    </StateView>
    <text v-if="actionError" class="search__error" role="alert" data-test="search-action-error">{{
      actionError
    }}</text>
    <template v-if="status === 'success' || status === 'empty'" #pagination>
      <!-- Page numbers are a UI-only projection. The search service receives only from/size. -->
      <PaginationBar
        :page="page"
        :page_size="size"
        :total="total"
        @update:page="changePage"
        @update:page_size="changeSize"
      />
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { useSessionStore } from '../../../auth'
import PaginationBar from '../../../../shared/components/PaginationBar.vue'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import SearchForm from '../../components/SearchForm.vue'
import { decodeRouteKeyword, useSearch } from '../../composables/useSearch'

const session = useSessionStore()
const {
  allowedTypes,
  entries,
  total,
  size,
  status,
  message,
  inputErrorKey,
  actionError,
  opening,
  page,
  canRetry,
  load,
  retry,
  changePage,
  changeSize,
  canOpen,
  openEntry,
} = useSearch(session.can)
const type = ref<string | number>('')
const keyword = ref<string | number>('')
onLoad((query) => {
  uni.setNavigationBarTitle({ title: t('search.resultsTitle') })
  type.value = typeof query?.type === 'string' ? query.type : ''
  const decoded = decodeRouteKeyword(query?.keyword)
  if (!decoded.ok) {
    // 非法编码：不把乱码当关键词发出去，也不猜测原文；空关键词直接走无效查询分支进错误态。
    keyword.value = ''
    void load({ type: type.value, keyword: '' })
    return
  }
  keyword.value = decoded.keyword
  void load({ type: type.value, keyword: keyword.value })
})
</script>

<style scoped>
.search__results {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  width: 100%;
}
.search__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-3);
}
.search__error {
  color: var(--color-danger);
  font-size: var(--font-sm);
  padding: var(--space-3);
}
</style>
