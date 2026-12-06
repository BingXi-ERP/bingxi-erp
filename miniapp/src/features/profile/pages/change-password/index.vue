<template>
  <FormPageTemplate>
    <template #notice>
      <text v-if="status === 'error'" data-test="change-password-error">{{ message }}</text>
    </template>

    <view class="change-password">
      <WInput
        v-model="oldPassword"
        data-test="change-password-old"
        :label="t('profile.oldPassword')"
        :placeholder="t('profile.oldPasswordPlaceholder')"
        type="safe-password"
        show-password
        clearable
      />
      <WInput
        v-model="newPassword"
        data-test="change-password-new"
        :label="t('profile.newPassword')"
        :placeholder="t('profile.newPasswordPlaceholder')"
        type="safe-password"
        show-password
        clearable
      />
      <WInput
        v-model="confirmPassword"
        data-test="change-password-confirm"
        :label="t('profile.confirmPassword')"
        :placeholder="t('profile.confirmPasswordPlaceholder')"
        type="safe-password"
        show-password
        clearable
      />
      <text class="change-password__hint">{{ t('profile.passwordRule') }}</text>
    </view>

    <template #footer>
      <WButton data-test="change-password-submit" :loading="submitting" @click="onSubmit">
        {{ t('profile.submit') }}
      </WButton>
    </template>
  </FormPageTemplate>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { t } from '../../../../shared/i18n'
import FormPageTemplate from '../../../../shared/ui/templates/FormPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import WInput from '../../../../shared/ui/wot/WInput.vue'
import { useChangePassword } from '../../composables/useChangePassword'

const oldPassword = ref('')
const newPassword = ref('')
const confirmPassword = ref('')
const { submitting, status, message, submit } = useChangePassword()

async function onSubmit() {
  if (submitting.value) return
  if (oldPassword.value.length === 0 || newPassword.value.length === 0) {
    uni.showToast({ title: t('profile.passwordRequired'), icon: 'none' })
    return
  }
  if (newPassword.value !== confirmPassword.value) {
    uni.showToast({ title: t('profile.passwordMismatch'), icon: 'none' })
    return
  }
  const ok = await submit(oldPassword.value, newPassword.value)
  if (ok) {
    uni.showToast({ title: t('profile.passwordChanged'), icon: 'success' })
    setTimeout(() => uni.navigateBack(), 600)
  }
}
</script>

<style scoped>
.change-password {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.change-password__hint {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}
</style>
