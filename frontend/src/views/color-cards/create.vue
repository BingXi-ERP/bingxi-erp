<template>
  <div class="color-card-create">
    <el-card>
      <template #header>
        <span>{{ $t('colorCards.create.title') }}</span>
      </template>

      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
        style="max-width: 800px"
        :aria-label="$t('colorCards.create.formAriaLabel')"
      >
        <el-form-item :label="$t('colorCards.create.cardNo')" prop="card_no">
          <el-input
            v-model="form.card_no"
            :placeholder="$t('colorCards.create.cardNoPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorCards.create.cardName')" prop="card_name">
          <el-input
            v-model="form.card_name"
            :placeholder="$t('colorCards.create.cardNamePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorCards.create.cardType')" prop="card_type">
          <el-select
            v-model="form.card_type"
            :placeholder="$t('colorCards.create.pleaseSelect')"
            style="width: 100%"
          >
            <el-option
              v-for="(label, value) in COLOR_CARD_TYPE_LABELS"
              :key="value"
              :label="label"
              :value="value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorCards.filter.season')">
          <el-select
            v-model="form.season"
            :placeholder="$t('colorCards.create.optional')"
            clearable
            style="width: 100%"
          >
            <el-option
              v-for="(label, value) in SEASON_LABELS"
              :key="value"
              :label="label"
              :value="value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorCards.create.brand')">
          <el-input v-model="form.brand" :placeholder="$t('colorCards.create.brandPlaceholder')" />
        </el-form-item>
        <el-form-item :label="$t('colorCards.create.coverImageUrl')">
          <el-input
            v-model="form.cover_image_url"
            :placeholder="$t('colorCards.create.coverImageUrlPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('colorCards.create.description')">
          <el-input
            v-model="form.description"
            type="textarea"
            :rows="3"
            :placeholder="$t('colorCards.create.descriptionPlaceholder')"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="submitting" @click="handleSubmit">{{
            $t('colorCards.create.submit')
          }}</el-button>
          <el-button @click="$router.back()">{{ $t('colorCards.create.cancel') }}</el-button>
        </el-form-item>
      </el-form>

      <el-alert v-if="createdCard" type="success" :closable="false" style="margin-top: 24px">
        <template #title>
          {{
            $t('colorCards.create.successAlertWithStatus', {
              id: createdCard.id,
              status: createdStatusLabel,
              brand: createdCard.brand || '-',
            })
          }}
        </template>
        <div style="margin-top: 8px">
          <el-button type="primary" size="small" @click="goViewDetail">{{
            $t('colorCards.create.viewDetail')
          }}</el-button>
          <el-button type="primary" size="small" @click="goAddItems">{{
            $t('colorCards.create.addItems')
          }}</el-button>
          <el-button size="small" @click="resetForm">{{
            $t('colorCards.create.continueCreate')
          }}</el-button>
        </div>
      </el-alert>
    </el-card>
  </div>
</template>

<script setup lang="ts">
// 新建色卡页
// 提交逻辑：调用 createColorCard 后按响应 ID 回读详情，确认状态/品牌已落库再提示成功
import { ref, reactive, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useRouter } from 'vue-router';
import { ElMessage, FormInstance, FormRules } from 'element-plus';
import {
  createColorCard,
  getColorCard,
  COLOR_CARD_TYPE_LABELS,
  SEASON_LABELS,
  type ColorCardDetail,
} from '@/api/color-card';
import { colorCardStatusLabelKey, normalizeColorCardStatus } from '@/utils/color-card-status';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const router = useRouter();
const formRef = ref<FormInstance>();
const submitting = ref(false);
// 创建成功后的整卡回读结果（含状态/品牌），是成功提示与跳转的唯一数据源
const createdCard = ref<ColorCardDetail | null>(null);

// 回读后的状态标签走完整 i18n 键路径，取不到词表 token 的 status 会在归一化处显式报错
const createdStatusLabel = computed(() => {
  if (!createdCard.value) return '';
  const labelKey = colorCardStatusLabelKey(createdCard.value.status);
  return labelKey ? t(labelKey) : '';
});

const form = reactive({
  card_no: '',
  card_name: '',
  card_type: 'CUSTOM',
  season: '',
  brand: '',
  description: '',
  cover_image_url: '',
});

// 表单校验规则（响应式：随语言切换自动更新提示文案）
const rules = computed<FormRules>(() => ({
  card_no: [
    { required: true, message: t('colorCards.validation.cardNoRequired'), trigger: 'blur' },
  ],
  card_name: [
    { required: true, message: t('colorCards.validation.cardNameRequired'), trigger: 'blur' },
  ],
  card_type: [
    { required: true, message: t('colorCards.validation.cardTypeRequired'), trigger: 'change' },
  ],
}));

const handleSubmit = async () => {
  if (!formRef.value) return;
  await formRef.value.validate(async valid => {
    if (!valid) return;
    submitting.value = true;
    try {
      const res: Awaited<ReturnType<typeof createColorCard>> = await createColorCard({
        card_no: form.card_no,
        card_name: form.card_name,
        card_type: form.card_type,
        season: form.season || undefined,
        brand: form.brand || undefined,
        description: form.description || undefined,
        cover_image_url: form.cover_image_url || undefined,
      });
      const createdId = res.data?.id;
      if (createdId === undefined) {
        logger.error('createColorCard response has no card id', res);
        ElMessage.error(t('colorCards.create.readbackMismatch', { field: 'id' }));
        return;
      }
      // 不信任 POST 响应体形状，按 ID 整卡回读，状态与品牌以库里的真值确认后再报成功
      const detailRes = (await getColorCard(createdId)) as { data: ColorCardDetail };
      const detail = detailRes.data;
      if (!detail) {
        logger.error('getColorCard returned empty data after create', {
          cardId: createdId,
          detailRes,
        });
        ElMessage.error(t('colorCards.create.readbackMismatch', { field: 'id' }));
        return;
      }
      const submittedBrand = form.brand.trim() || '';
      const readBackBrand = (detail.brand ?? '').trim();
      if (normalizeColorCardStatus(detail.status) !== 'draft' || readBackBrand !== submittedBrand) {
        const mismatchField =
          normalizeColorCardStatus(detail.status) !== 'draft' ? 'status' : 'brand';
        logger.error('color card readback mismatch after create', {
          id: createdId,
          status: detail.status,
          brand: detail.brand,
          submittedBrand,
        });
        ElMessage.error(t('colorCards.create.readbackMismatch', { field: mismatchField }));
        return;
      }
      createdCard.value = detail;
      ElMessage.success(t('colorCards.create.createSuccess'));
    } catch (e: unknown) {
      // 失败提示由请求拦截器统一外显（含后端点名口径），此处只留痕，不重复弹一条
      logger.error('color card create or readback failed', e);
    } finally {
      submitting.value = false;
    }
  });
};

const goViewDetail = () => {
  if (createdCard.value) {
    router.push(`/color-cards/detail/${createdCard.value.id}`);
  }
};

const goAddItems = () => {
  if (createdCard.value) {
    router.push(`/color-cards/detail/${createdCard.value.id}?tab=items`);
  }
};

const resetForm = () => {
  form.card_no = '';
  form.card_name = '';
  form.card_type = 'CUSTOM';
  form.season = '';
  form.brand = '';
  form.description = '';
  form.cover_image_url = '';
  createdCard.value = null;
};
</script>

<style scoped>
.color-card-create {
  padding: 16px;
}
</style>
