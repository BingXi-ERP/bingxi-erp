<template>
  <FormPageTemplate>
    <template #notice>
      <text v-if="message" data-test="edit-profile-error">{{ message }}</text>
    </template>

    <view class="edit-profile">
      <WInput
        v-model="realName"
        data-test="edit-profile-name"
        :label="t('profile.realName')"
        :placeholder="t('profile.realNamePlaceholder')"
        clearable
      />
      <WInput
        v-model="email"
        data-test="edit-profile-email"
        :label="t('profile.email')"
        :placeholder="t('profile.emailPlaceholder')"
        type="text"
        clearable
      />
      <WInput
        v-model="phone"
        data-test="edit-profile-phone"
        :label="t('profile.phone')"
        :placeholder="t('profile.phonePlaceholder')"
        type="tel"
        clearable
      />
    </view>

    <template #footer>
      <WButton block data-test="edit-profile-save" :loading="submitting" @click="onSave">
        {{ t('profile.save') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { t } from '../../../../shared/i18n'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import { useEditProfile } from '../../composables/useEditProfile'
import { profileService } from '../../services/profile'

const realName = ref('')
const email = ref('')
const phone = ref('')
const { submitting, message, save } = useEditProfile()

// 进页先读当前资料回填，避免把空值覆盖进后端（PUT 对未提交字段不清空，但回填让用户看到现状）。
onLoad(() => {
  void profileService
    .me()
    .then((profile) => {
      realName.value = profile.real_name ?? ''
      email.value = profile.email ?? ''
      phone.value = profile.phone ?? ''
    })
    .catch(() => {
      // 读取失败保持空表单，提交仍由后端校验兜底；具体错误在 save 时统一提示。
    })
})

async function onSave() {
  const updated = await save({
    real_name: realName.value,
    email: email.value,
    phone: phone.value,
  })
  if (updated) {
    uni.showToast({ title: t('profile.updateSuccess'), icon: 'success' })
    setTimeout(() => uni.navigateBack(), 600)
  }
}
</script>

<style scoped>
.edit-profile {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
</style>
