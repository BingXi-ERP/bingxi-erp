<template>
  <ListPageTemplate>
    <template #filter>
      <view v-if="sections.length > 0">
        <FieldGroup label-key="dataCenter.metric">
          <WSelect
            v-model="section"
            :options="sectionOptions"
            :title="t('dataCenter.metric')"
            data-test="metric"
          />
        </FieldGroup>
        <template v-if="section === 'sales' || section === 'pageViews'">
          <FieldGroup label-key="dataCenter.startDate" required>
            <WInput
              v-model="startDate"
              :placeholder="t('dataCenter.datePlaceholder')"
              data-test="start-date"
            />
          </FieldGroup>
          <FieldGroup label-key="dataCenter.endDate" required>
            <WInput
              v-model="endDate"
              :placeholder="t('dataCenter.datePlaceholder')"
              data-test="end-date"
            />
          </FieldGroup>
        </template>
        <FieldGroup v-if="section === 'sales'" label-key="dataCenter.granularity">
          <WSelect
            v-model="granularity"
            :options="granularityOptions"
            :title="t('dataCenter.granularity')"
            data-test="granularity"
          />
        </FieldGroup>
        <FieldGroup v-if="section === 'colorCards'" label-key="dataCenter.date" required>
          <WInput
            v-model="date"
            :placeholder="t('dataCenter.datePlaceholder')"
            data-test="daily-date"
          />
        </FieldGroup>
        <WButton block data-test="data-center-load" @click="submit">{{
          t('dataCenter.submit')
        }}</WButton>
      </view>
    </template>
    <StateView v-if="sections.length === 0" status="error" :message="t('dataCenter.forbidden')" />
    <template v-else>
      <view v-if="section === 'dashboard'" class="data-center__note">{{
        t('dataCenter.dashboardNote')
      }}</view>
      <view v-if="section === 'colorCards'" class="data-center__note">{{
        t('dataCenter.colorCardNote')
      }}</view>
      <StateView :status="status" :message="message" :retry="retry">
        <view class="data-center__panels">
          <ChartPanel
            v-for="group in groups"
            :key="group.key"
            :title-key="group.titleKey"
            :rows="group.rows"
          />
        </view>
      </StateView>
    </template>
    <text v-if="actionError" role="alert" class="data-center__error">{{ actionError }}</text>
    <template v-if="session.can('bi-analysis:read')" #footer>
      <WButton block data-test="data-center-ranking" @click="openRanking">{{
        t('dataCenter.ranking')
      }}</WButton>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { onLoad } from '@dcloudio/uni-app'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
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
const { sections, groups, status, message, actionError, load, retry, openRanking } = useDataCenter(
  session.can,
)
const section = ref<string | number>('')
const now = new Date()
const yearMonth = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`
const today = `${yearMonth}-${String(now.getDate()).padStart(2, '0')}`
const startDate = ref<string | number>(`${yearMonth}-01`)
const endDate = ref<string | number>(today)
const date = ref<string | number>(today)
const granularity = ref<string | number>('day')
const sectionOptions = computed(() =>
  sections.value.map((item) => ({ value: item.value, label: t(item.labelKey) })),
)
const granularityOptions = (['day', 'week', 'month', 'quarter', 'year'] as const).map((value) => ({
  value,
  label: t(`dataCenter.${value}`),
}))

async function submit(): Promise<void> {
  if (section.value === 'sales') {
    await load(section.value, {
      start_date: startDate.value,
      end_date: endDate.value,
      granularity: granularity.value,
    })
  } else if (section.value === 'pageViews') {
    await load(section.value, { start_date: startDate.value, end_date: endDate.value })
  } else if (section.value === 'colorCards') {
    await load(section.value, { date: date.value })
  } else {
    await load(section.value)
  }
}
onLoad((query) => {
  uni.setNavigationBarTitle({ title: t('dataCenter.title') })
  if (sections.value.length === 0) {
    logger.warn('data_center.no_read_permission')
    return
  }
  section.value = query?.section === undefined ? sections.value[0]!.value : query.section
  void submit()
})
</script>

<style scoped>
.data-center__panels {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  width: 100%;
}
.data-center__note {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding: var(--space-3);
}
.data-center__error {
  color: var(--color-danger);
  font-size: var(--font-sm);
}
</style>
