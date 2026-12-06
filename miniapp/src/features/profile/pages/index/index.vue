<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="profile" class="profile">
        <view class="profile__header" data-test="profile-header">
          <image
            v-if="profile.avatar"
            class="profile__avatar"
            :src="profile.avatar"
            mode="aspectFill"
          />
          <view v-else class="profile__avatar profile__avatar--empty">
            <text>{{ avatarInitial }}</text>
          </view>
          <view class="profile__identity">
            <text class="profile__name">{{ displayName }}</text>
            <text class="profile__username">{{ profile.username }}</text>
          </view>
        </view>

        <view class="profile__rows">
          <view class="profile__row" data-test="profile-real-name">
            <text class="profile__label">{{ t('profile.realName') }}</text>
            <text class="profile__value">{{ profile.real_name ?? '-' }}</text>
          </view>
          <view class="profile__row" data-test="profile-role">
            <text class="profile__label">{{ t('profile.role') }}</text>
            <text class="profile__value">{{ roleText }}</text>
          </view>
          <view class="profile__row" data-test="profile-department">
            <text class="profile__label">{{ t('profile.department') }}</text>
            <text class="profile__value">{{ profile.department_name ?? '-' }}</text>
          </view>
          <view class="profile__row" data-test="profile-phone">
            <text class="profile__label">{{ t('profile.phone') }}</text>
            <text class="profile__value">{{ profile.phone ?? '-' }}</text>
          </view>
          <view class="profile__row" data-test="profile-email">
            <text class="profile__label">{{ t('profile.email') }}</text>
            <text class="profile__value">{{ profile.email ?? '-' }}</text>
          </view>
        </view>
      </view>
    </StateView>

    <template #footer>
      <view class="profile__actions">
        <WButton data-test="profile-edit" @click="openEdit">
          {{ t('profile.edit') }}
        </WButton>
        <WButton data-test="profile-change-avatar" :loading="uploading" @click="changeAvatar">
          {{ t('profile.changeAvatar') }}
        </WButton>
        <WButton data-test="profile-change-password" @click="openChangePassword">
          {{ t('profile.changePassword') }}
        </WButton>
      </view>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { useProfile } from '../../composables/useProfile'
import { profileService } from '../../services/profile'

const { profile, status, message, load } = useProfile()
const uploading = ref(false)

const displayName = computed(() =>
  profile.value && profile.value.real_name
    ? profile.value.real_name
    : (profile.value?.username ?? ''),
)
const avatarInitial = computed(() => displayName.value.slice(0, 1).toUpperCase())
const roleText = computed(() => {
  const names = profile.value?.role_names ?? []
  return names.length > 0 ? names.join('、') : '-'
})

onShow(() => {
  void load()
})

function openChangePassword() {
  uni.navigateTo({ url: '/features/profile/pages/change-password/index' })
}

function openEdit() {
  uni.navigateTo({ url: '/features/profile/pages/edit/index' })
}

function changeAvatar() {
  if (uploading.value) return
  uni.chooseImage({
    count: 1,
    sizeType: ['compressed'],
    sourceType: ['album', 'camera'],
    success: (res) => {
      const filePath = res.tempFilePaths[0]
      if (!filePath) {
        logger.warn('profile.avatar_no_file')
        return
      }
      void upload(filePath)
    },
    fail: (error) => {
      logger.warn('profile.avatar_choose_failed', { error: error.errMsg })
    },
  })
}

async function upload(filePath: string) {
  uploading.value = true
  try {
    await profileService.uploadAvatar(filePath)
    logger.info('profile.avatar_uploaded')
    uni.showToast({ title: t('profile.avatarUpdated'), icon: 'success' })
    await load()
  } catch (error) {
    const text = isAppError(error) ? error.message : t('profile.avatarUploadFailed')
    logger.error('profile.avatar_upload_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
    uni.showToast({ title: text, icon: 'none' })
  } finally {
    uploading.value = false
  }
}
</script>

<style scoped>
.profile {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.profile__header {
  align-items: center;
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  gap: var(--space-3);
  padding: var(--space-4);
}

.profile__avatar {
  border-radius: 50%;
  height: 120rpx;
  width: 120rpx;
}

.profile__avatar--empty {
  align-items: center;
  background: var(--color-primary-light);
  color: var(--color-primary);
  display: flex;
  font-size: var(--font-lg);
  justify-content: center;
}

.profile__identity {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.profile__name {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.profile__username {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.profile__rows {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  padding: 0 var(--space-4);
}

.profile__row {
  align-items: center;
  border-bottom: var(--hairline) solid var(--color-border);
  display: flex;
  justify-content: space-between;
  padding: var(--space-3) 0;
}

.profile__row:last-child {
  border-bottom: none;
}

.profile__label {
  color: var(--color-text-secondary);
  font-size: var(--font-md);
}

.profile__value {
  color: var(--color-text);
  font-size: var(--font-md);
}

.profile__actions {
  display: flex;
  gap: var(--space-2);
  width: 100%;
}
</style>
