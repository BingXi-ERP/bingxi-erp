<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="card" class="catalog__detail">
        <view class="catalog__detail-title">
          <text class="catalog__name">{{ card.card_name }}</text>
          <StatusTag domain="color-card" :value="card.status" />
        </view>
        <view class="catalog__detail-row">
          <text>{{ t('catalog.cardNo') }}</text>
          <text>{{ card.card_no }}</text>
        </view>
        <view class="catalog__detail-row">
          <text>{{ t('catalog.available') }}</text>
          <text>{{ card.stock_quantity - card.issued_quantity }}</text>
        </view>
        <view class="catalog__colors">
          <view class="catalog__colors-title">
            <text class="catalog__section-title">{{ t('catalog.colors') }}</text>
            <PermissionButton
              v-if="card.status !== 'archived'"
              permission="color-cards:update"
              :can="session.can"
              size="small"
              @click="addColor"
            >
              {{ t('catalog.addColor') }}
            </PermissionButton>
          </view>
          <view v-for="item in card.items" :key="item.id" class="catalog__color">
            <view>
              <text>{{ item.color_code }} {{ item.color_name }}</text>
              <text>{{ item.hex_value }}</text>
            </view>
            <view class="catalog__color-actions">
              <PermissionButton
                v-if="card.status !== 'archived'"
                permission="color-cards:update"
                :can="session.can"
                size="small"
                @click="editColor(item)"
              >
                {{ t('catalog.editColor') }}
              </PermissionButton>
              <PermissionButton
                v-if="card.status !== 'archived'"
                permission="color-cards:update"
                :can="session.can"
                size="small"
                @click="deleteColor(item)"
              >
                {{ t('catalog.deleteColor') }}
              </PermissionButton>
            </view>
          </view>
        </view>
        <ColorItemEditor
          v-if="editorOpen"
          :card-id="card.id"
          :item="editingItem"
          @saved="onColorSaved"
          @cancel="editorOpen = false"
        />
      </view>
    </StateView>

    <template #footer>
      <PermissionButton
        v-if="card && card.status !== 'archived'"
        permission="color-cards:update"
        :can="session.can"
        block
        @click="editCard"
      >
        {{ t('catalog.editColorCard') }}
      </PermissionButton>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { useSessionStore } from '../../../auth'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import PermissionButton from '../../../../shared/ui/PermissionButton.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import ColorItemEditor from '../../components/ColorItemEditor.vue'
import { colorCardService } from '../../services/colorCards'
import type { ColorCardDetail, ColorCardItem } from '../../types'

const card = ref<ColorCardDetail | null>(null)
const session = useSessionStore()
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const cardId = ref(0)
const editorOpen = ref(false)
const editingItem = ref<ColorCardItem | null>(null)

onLoad((query) => {
  cardId.value = Number(query?.id)
  void load()
})

function editCard() {
  if (!card.value) return
  uni.navigateTo({ url: `/features/catalog/pages/color-cards/form?id=${card.value.id}` })
}

function addColor() {
  editingItem.value = null
  editorOpen.value = true
}

function editColor(item: ColorCardItem) {
  editingItem.value = item
  editorOpen.value = true
}

async function onColorSaved() {
  editorOpen.value = false
  editingItem.value = null
  await load()
}

function deleteColor(item: ColorCardItem) {
  uni.showModal({
    content: t('catalog.deleteColorConfirm'),
    success: async (result) => {
      if (!result.confirm) return
      try {
        await colorCardService.deleteItem(cardId.value, item.id)
        uni.showToast({ title: t('catalog.colorDeleted'), icon: 'success' })
        await load()
      } catch (error) {
        message.value = isAppError(error) ? error.message : t('catalog.colorDeleteFailed')
        logger.error('color_cards.item_delete_failed', {
          code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
        })
      }
    },
  })
}

async function load() {
  status.value = 'loading'
  message.value = ''
  try {
    card.value = await colorCardService.detail(cardId.value)
    status.value = 'success'
  } catch (error) {
    card.value = null
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('catalog.loadFailed')
    logger.error('color_cards.detail_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  }
}
</script>

<style scoped>
.catalog__detail {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.catalog__detail-title,
.catalog__detail-row,
.catalog__color {
  display: flex;
  gap: var(--space-3);
  justify-content: space-between;
}

.catalog__detail-title,
.catalog__color {
  align-items: center;
}

.catalog__detail-row,
.catalog__color {
  border-top: var(--hairline) solid var(--color-border);
  color: var(--color-text-secondary);
  padding: var(--space-3) 0;
}

.catalog__name {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.catalog__colors {
  margin-top: var(--space-3);
}

.catalog__colors-title,
.catalog__color-actions {
  display: flex;
  gap: var(--space-2);
}

.catalog__colors-title {
  align-items: center;
  justify-content: space-between;
}

.catalog__section-title {
  color: var(--color-text);
  font-weight: 600;
}
</style>
