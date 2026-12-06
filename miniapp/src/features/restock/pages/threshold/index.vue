<template>
  <FormPageTemplate>
    <template #notice>
      <text v-if="status === 'error'" data-test="restock-threshold-error">{{ message }}</text>
    </template>

    <StateView :status="status" :message="message" :retry="load">
      <view class="restock-threshold">
        <WInput
          v-model="config.safety_factor"
          data-test="restock-safety-factor"
          :label="t('restock.safetyFactor')"
          :placeholder="t('restock.thresholdInputPlaceholder')"
          type="digit"
        />
        <WInput
          v-model="config.critical_threshold"
          data-test="restock-critical"
          :label="t('restock.criticalThreshold')"
          :placeholder="t('restock.thresholdInputPlaceholder')"
          type="digit"
        />
        <WInput
          v-model="config.severe_threshold"
          data-test="restock-severe"
          :label="t('restock.severeThreshold')"
          :placeholder="t('restock.thresholdInputPlaceholder')"
          type="digit"
        />
      </view>
    </StateView>

    <template #footer>
      <WButton block data-test="restock-save" :loading="submitting" @click="onSave">
        {{ t('restock.save') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import { useRestockThreshold } from '../../composables/useRestockThreshold'

const { config, status, message, submitting, load, save } = useRestockThreshold()

onLoad(() => {
  void load()
})

async function onSave() {
  const ok = await save()
  if (ok) {
    uni.showToast({ title: t('restock.saveSuccess'), icon: 'success' })
  } else {
    uni.showToast({ title: message.value, icon: 'none' })
  }
}
</script>

<style scoped>
.restock-threshold {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
</style>
