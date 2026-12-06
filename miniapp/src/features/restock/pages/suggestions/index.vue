<template>
  <ListPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="total > 0" class="restock__summary" data-test="restock-total">
        {{ t('restock.totalSuggestions', { count: total }) }}
      </view>
      <view class="restock__list">
        <view
          v-for="item in items"
          :key="item.material_id"
          class="restock__card"
          data-test="restock-card"
        >
          <view class="restock__card-main">
            <text class="restock__name">{{ item.material_name }}</text>
            <text class="restock__code">{{ item.material_code }}</text>
          </view>
          <view class="restock__card-rows">
            <view class="restock__row">
              <text>{{ t('restock.shortage') }}</text>
              <MoneyText :value="item.shortage_quantity" :currency="false" />
            </view>
            <view class="restock__row" data-test="restock-suggest">
              <text>{{ t('restock.suggest') }}</text>
              <MoneyText :value="item.suggested_quantity" :currency="false" />
            </view>
          </view>
          <view class="restock__card-foot">
            <text class="restock__priority">{{ t('restock.priority') }}: {{ item.priority }}</text>
            <text v-if="item.affected_orders_count" class="restock__affected">
              {{ t('restock.affectedOrders') }}: {{ item.affected_orders_count }}
            </text>
          </view>
        </view>
      </view>
    </StateView>

    <template #footer>
      <WButton block data-test="restock-refresh" :loading="loading" @click="load">
        {{ t('printing.refresh') }}
      </WButton>
    </template>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { t } from '../../../../shared/i18n'
import MoneyText from '../../../../shared/ui/MoneyText.vue'
import StateView from '../../../../shared/ui/StateView.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { useRestockSuggestions } from '../../composables/useRestockSuggestions'

const { items, total, status, message, load } = useRestockSuggestions()
const loading = computed(() => status.value === 'loading')

onShow(() => {
  void load()
})
</script>

<style scoped>
.restock__summary {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding: 0 var(--space-1) var(--space-2);
}

.restock__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.restock__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
}

.restock__card-main {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.restock__name {
  color: var(--color-text);
  font-size: var(--font-md);
  font-weight: 600;
}

.restock__code {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.restock__card-rows {
  display: flex;
  gap: var(--space-4);
}

.restock__row {
  align-items: center;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.restock__row text:first-child {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}

.restock__card-foot {
  align-items: flex-end;
  display: flex;
  justify-content: space-between;
}

.restock__priority,
.restock__affected {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
}
</style>
