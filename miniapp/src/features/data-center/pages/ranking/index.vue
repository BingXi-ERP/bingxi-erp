<template>
  <ListPageTemplate>
    <template #filter>
      <view v-if="allowed">
        <FieldGroup label-key="dataCenter.rankingType">
          <WSelect
            v-model="type"
            :options="typeOptions"
            :title="t('dataCenter.rankingType')"
            data-test="ranking-type"
          />
        </FieldGroup>
        <FieldGroup label-key="dataCenter.rankingLimit" required>
          <WInput v-model="limit" type="number" data-test="ranking-limit" />
        </FieldGroup>
        <WButton block data-test="ranking-load" @click="submit">{{
          t('dataCenter.submit')
        }}</WButton>
      </view>
    </template>
    <StateView v-if="!allowed" status="error" :message="t('dataCenter.forbidden')" />
    <template v-else>
      <view class="ranking__note">{{ t('dataCenter.rankingNote') }}</view>
      <StateView :status="status" :message="message" :retry="retry">
        <view class="ranking__panels">
          <ChartPanel
            v-for="group in groups"
            :key="group.key"
            :title-key="group.titleKey"
            :rows="group.rows"
          />
        </view>
      </StateView>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { onLoad } from '@dcloudio/uni-app'
import { useSessionStore } from '../../../auth'
import ChartPanel from '../../../../shared/components/ChartPanel.vue'
import FieldGroup from '../../../../shared/components/FieldGroup.vue'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import WSelect from '../../../../shared/ui/wot/WSelect.vue'
import { useDataCenter } from '../../composables/useDataCenter'

const session = useSessionStore()
const { groups, status, message, loadRanking, retry } = useDataCenter(session.can)
const allowed = computed(() => session.can('bi-analysis:read'))
const type = ref<string | number>('customers')
const limit = ref<string | number>(10)
const typeOptions = [
  { value: 'customers', label: t('dataCenter.customers') },
  { value: 'products', label: t('dataCenter.products') },
]

async function submit(): Promise<void> {
  // The text input yields a string; Number() is the explicit boundary before schema validation.
  await loadRanking({ type: type.value, limit: Number(limit.value) })
}
onLoad((query) => {
  uni.setNavigationBarTitle({ title: t('dataCenter.ranking') })
  if (!allowed.value) return
  if (query?.type !== undefined) type.value = query.type
  void submit()
})
</script>

<style scoped>
.ranking__panels {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  width: 100%;
}
.ranking__note {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding: var(--space-3);
}
</style>
