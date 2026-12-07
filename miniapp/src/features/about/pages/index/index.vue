<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="profile" class="about">
        <view class="about__header">
          <image v-if="profile.logo" class="about__logo" :src="profile.logo" mode="aspectFit" />
          <text class="about__name" data-test="about-name">{{ profile.name }}</text>
          <text v-if="profile.short_name" class="about__short">{{ profile.short_name }}</text>
        </view>

        <view class="about__rows">
          <view class="about__row" data-test="about-version">
            <text class="about__label">{{ t('about.version') }}</text>
            <text class="about__value">{{ version || t('about.versionUnavailable') }}</text>
          </view>
          <view class="about__row">
            <text class="about__label">{{ t('about.description') }}</text>
            <text class="about__value">{{ t('app.description') }}</text>
          </view>
        </view>
      </view>
    </StateView>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import { readAppVersion, useAbout } from '../../composables/useAbout'

const { profile, status, message, load } = useAbout()
const version = readAppVersion()

onLoad(() => {
  void load()
})
</script>

<style scoped>
.about {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.about__header {
  align-items: center;
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-5, 24px);
}

.about__logo {
  height: 120rpx;
  width: 200rpx;
}

.about__name {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.about__short {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.about__rows {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  padding: 0 var(--space-4);
}

.about__row {
  align-items: center;
  border-bottom: var(--hairline) solid var(--color-border);
  display: flex;
  justify-content: space-between;
  padding: var(--space-3) 0;
}

.about__row:last-child {
  border-bottom: none;
}

.about__label {
  color: var(--color-text-secondary);
  font-size: var(--font-md);
}

.about__value {
  color: var(--color-text);
  font-size: var(--font-md);
}
</style>
