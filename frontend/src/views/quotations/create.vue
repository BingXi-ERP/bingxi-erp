<!--
  新建报价单页
  - 表单：客户/日期/价格条款/币种/汇率/含税/客户等级/MOQ/交期
  - 明细：QuotationItemEditor（产品/色号/数量/单价/含税）
  - 条款：TermEditor（4 类贸易条款）
  - 操作：保存草稿 / 提交审批
-->
<template>
  <div class="quotation-create">
    <el-card>
      <template #header>
        <div class="card-header">
          <span class="title">{{
            isEdit ? t('quotations.create.titleEdit') : t('quotations.create.titleCreate')
          }}</span>
          <el-button @click="$router.back()">{{ t('quotations.create.back') }}</el-button>
        </div>
      </template>

      <el-form
        ref="formRef"
        v-loading="loading"
        :model="form"
        :rules="rules"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="t('quotations.create.formAriaLabel')"
      >
        <el-row :gutter="20">
          <el-col :span="isPhone ? 24 : 12">
            <el-form-item :label="t('quotations.create.labelCustomer')" prop="customer_id">
              <el-select
                v-model="form.customer_id"
                filterable
                :placeholder="t('quotations.create.selectCustomer')"
                style="width: 100%"
              >
                <el-option
                  v-for="c in customers"
                  :key="c.id"
                  :label="c.customer_name"
                  :value="c.id"
                />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :span="isPhone ? 24 : 12">
            <el-form-item :label="t('quotations.create.labelQuotationDate')" prop="quotation_date">
              <el-date-picker
                v-model="form.quotation_date"
                type="date"
                value-format="YYYY-MM-DD"
                style="width: 100%"
              />
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20">
          <el-col :span="isPhone ? 24 : 12">
            <el-form-item :label="t('quotations.create.labelValidUntil')" prop="valid_until">
              <el-date-picker
                v-model="form.valid_until"
                type="date"
                value-format="YYYY-MM-DD"
                style="width: 100%"
              />
            </el-form-item>
          </el-col>
          <el-col :span="isPhone ? 24 : 12">
            <el-form-item :label="t('quotations.create.labelPriceTerms')" prop="price_terms">
              <el-select
                v-model="form.price_terms"
                placeholder="Incoterms 2020"
                style="width: 100%"
              >
                <el-option
                  v-for="(label, value) in PRICE_TERMS_LABELS"
                  :key="value"
                  :label="label"
                  :value="value"
                />
              </el-select>
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20">
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelCurrency')" prop="currency">
              <el-select v-model="form.currency" style="width: 100%" :disabled="isEdit">
                <el-option
                  v-for="opt in currencySelectOptions"
                  :key="opt.code"
                  :label="opt.label"
                  :value="opt.code"
                />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelExchangeRate')" prop="exchange_rate">
              <NumericInput
                v-model="form.exchange_rate"
                :min="0"
                :precision="6"
                style="width: 100%"
              />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelTaxInclusive')">
              <el-switch v-model="form.tax_inclusive" />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelTaxRate')" prop="tax_rate">
              <NumericInput
                v-model="form.tax_rate"
                :min="0"
                :max="100"
                :precision="2"
                :placeholder="t('quotations.create.taxRatePlaceholder')"
                style="width: 100%"
              />
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20">
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelCustomerLevel')">
              <el-select v-model="form.customer_level" clearable style="width: 100%">
                <el-option :label="t('quotations.create.customerLevelVip')" value="VIP" />
                <el-option :label="t('quotations.create.customerLevelNormal')" value="NORMAL" />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelMoq')">
              <NumericInput v-model="form.moq" :min="0" style="width: 100%" />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="t('quotations.create.labelLeadTime')">
              <NumericInput v-model="form.lead_time_days" :min="0" style="width: 100%" />
            </el-form-item>
          </el-col>
        </el-row>

        <h3 class="section-title">{{ t('quotations.create.sectionItems') }}</h3>
        <!-- rules.items 的校验只有在 prop="items" 的 el-form-item 下才会被 el-form 执行；
             原先只声明规则没有挂载点，明细的数量/单价非法时校验恒通过（第三方工单 BUG-004）。 -->
        <el-form-item prop="items">
          <QuotationItemEditor
            v-model="form.items"
            :currency="form.currency"
            :tax-rate="form.tax_rate"
            :customer-level="form.customer_level"
            :quotation-date="form.quotation_date"
          />
        </el-form-item>

        <h3 class="section-title">{{ t('quotations.create.sectionTerms') }}</h3>
        <TermEditor :model-value="form.terms || []" @update:model-value="onTermsChange" />

        <el-form-item :label="t('quotations.create.labelRemark')" style="margin-top: 16px">
          <el-input
            v-model="form.notes"
            type="textarea"
            :rows="3"
            :placeholder="t('quotations.create.remarkPlaceholder')"
          />
        </el-form-item>

        <!-- 金额合计 -->
        <div class="totals">
          <span
            >{{ t('quotations.create.subtotal') }}{{ form.currency }}
            {{ formatAmount(subtotal) }}</span
          >
          <span
            >{{ t('quotations.create.taxAmount') }}{{ form.currency }}
            {{ formatAmount(taxAmount) }}</span
          >
          <span class="grand-total"
            >{{ t('quotations.create.total') }}{{ form.currency }}
            {{ formatAmount(totalAmount) }}</span
          >
        </div>

        <el-form-item>
          <el-button :loading="submitting" @click="handleSaveDraft">{{
            t('quotations.create.saveDraft')
          }}</el-button>
          <el-button type="primary" :loading="submitting" @click="handleSubmit">
            {{ t('quotations.create.submitApproval') }}
          </el-button>
          <el-button @click="$router.back()">{{ t('quotations.create.cancel') }}</el-button>
        </el-form-item>
      </el-form>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
// 新建/编辑报价单页脚本
// - 接受 quotationId prop 时为编辑模式，否则为新建
// - query.copyFrom 存在时为"复制为新单"：复用按 id 载入详情预填表头/明细，但仍保持新建态（isEdit=false），
//   单号由新建流程生成、明细/条款剥离源行 id，保存走 POST 生成新单，不覆盖源单
// - 加载客户列表
// - 提交保存草稿 / 提交审批
import { ref, reactive, computed, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { useRouter, useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ElMessage, type FormInstance, type FormRules } from 'element-plus';
import {
  createQuotation,
  updateQuotation,
  submitQuotation,
  getQuotation,
  PRICE_TERMS_LABELS,
  quotationToWire,
  type CreateQuotationTermDto,
  type PriceTerms,
  type CurrencyCode,
  type CustomerLevel,
  type QuotationResponseDto,
  type QuotationItemResponseDto,
  type QuotationTermResponseDto,
  type QuotationEditForm,
  type QuotationItemEditForm,
  type TierPricingEditItem,
} from '@/api/quotation';
import { getCustomerList } from '@/api/customer';
import { getCurrencyList, type Currency } from '@/api/currency';
import { useUserStore } from '@/store/user';
import { decimalWireToNumber, formatDecimalAmount } from '@/utils/money';
import { toLocalDateString } from '@/utils';
import QuotationItemEditor from './components/QuotationItemEditor.vue';
import TermEditor from './components/TermEditor.vue';
import NumericInput from '@/components/NumericInput.vue';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const props = defineProps<{
  quotationId?: number | string;
}>();

const router = useRouter();
const route = useRoute();
const userStore = useUserStore();
const formRef = ref<FormInstance>();
const loading = ref(false);
const submitting = ref(false);

const isEdit = computed(() => !!props.quotationId || !!route.params.id);

/** 复制来源报价单 id（来自 query.copyFrom，非编辑目标，故 isEdit 保持 false） */
const copyFromId = computed(() => {
  const raw = route.query.copyFrom;
  const value = Array.isArray(raw) ? raw[0] : raw;
  const id = Number(value);
  return Number.isFinite(id) && id > 0 ? id : 0;
});

/** 当前日期 YYYY-MM-DD（本地时区；禁止 toISOString 取 UTC 日期导致东八区凌晨错一天）。 */
function todayStr(): string {
  return toLocalDateString();
}

/** 默认 30 天后（本地时区，同 todayStr 口径） */
function defaultValidUntil(): string {
  return toLocalDateString(new Date(Date.now() + 30 * 24 * 60 * 60 * 1000));
}

/** 表单数据（编辑态：金额/数量/税率为 number 与 NumericInput 双向绑定；提交前 quotationToWire 转后端 DecimalWire string） */
const form = reactive<QuotationEditForm>({
  //   P2-1 修复：undefined as any 改为类型断言
  customer_id: undefined as unknown as number,
  sales_user_id: 0,
  quotation_date: todayStr(),
  valid_until: defaultValidUntil(),
  currency: 'CNY',
  exchange_rate: 1.0,
  base_currency: 'CNY',
  price_terms: 'FOB',
  incoterms_version: '2020',
  incoterm_location: '',
  tax_inclusive: true,
  // 税率不预填任何档位，新建时留空由人工填写（编辑态由后端单据已存值带出），
  // 系统税率来源接入后改由后端派生带出，前端不持有档位字面量
  tax_rate: undefined,
  moq: undefined,
  lead_time_days: undefined,
  customer_level: 'NORMAL',
  notes: '',
  items: [] as QuotationItemEditForm[],
  terms: [] as CreateQuotationTermDto[],
});

/** 表单校验规则 */
const rules: FormRules = {
  customer_id: [
    { required: true, message: t('quotations.create.validateCustomer'), trigger: 'change' },
  ],
  quotation_date: [
    { required: true, message: t('quotations.create.validateQuotationDate'), trigger: 'change' },
  ],
  valid_until: [
    { required: true, message: t('quotations.create.validateValidUntil'), trigger: 'change' },
  ],
  price_terms: [
    { required: true, message: t('quotations.create.validatePriceTerms'), trigger: 'change' },
  ],
  currency: [
    { required: true, message: t('quotations.create.validateCurrency'), trigger: 'change' },
  ],
  exchange_rate: [
    { required: true, message: t('quotations.create.validateExchangeRate'), trigger: 'blur' },
  ],
  tax_rate: [
    {
      required: true,
      message: t('quotations.create.validateTaxRateRequired'),
      trigger: 'change',
    },
  ],
  items: [
    {
      //   P2-1 修复：validator 参数类型化（FormItemRule validator 签名）
      validator: (_rule: unknown, value: QuotationItemEditForm[], cb: (error?: Error) => void) => {
        if (!value || value.length === 0) {
          cb(new Error(t('quotations.create.validateItemsRequired')));
          return;
        }
        const invalid = value.find(
          i =>
            !i.product_id ||
            !i.unit ||
            i.quantity <= 0 ||
            i.unit_price == null ||
            i.unit_price_with_tax == null ||
            i.unit_price < 0
        );
        if (invalid) {
          if (invalid.unit_price == null || invalid.unit_price_with_tax == null) {
            cb(new Error(t('quotations.create.validateItemsPriceRequired')));
            return;
          }
          cb(new Error(t('quotations.create.validateItemsInvalid')));
          return;
        }
        const seenPrice = new Map<number, [number, number, number]>();
        let rowIdx = 0;
        for (const i of value) {
          const key = i.product_id as number;
          const price = seenPrice.get(key);
          if (!price) {
            seenPrice.set(key, [rowIdx, i.unit_price as number, i.unit_price_with_tax as number]);
            rowIdx++;
            continue;
          }
          if (price[1] !== i.unit_price || price[2] !== i.unit_price_with_tax) {
            cb(
              new Error(
                t('quotations.create.validateSameProductPriceRows', {
                  first: price[0] + 1,
                  current: rowIdx + 1,
                })
              )
            );
            return;
          }
          rowIdx++;
        }
        cb();
      },
      trigger: 'change',
    },
  ],
};

const customers = ref<Array<{ id: number; customer_name: string }>>([]);

/** 金额计算：编辑态 quantity/unit_price/tax_rate 是 number，直接算得本地展示值；提交时才转字符串 */
const subtotal = computed(
  () =>
    form.items.reduce(
      (sum: number, i: QuotationItemEditForm) => sum + (i.quantity || 0) * (i.unit_price || 0),
      0
    ) || 0
);
/** 含税金额合计：含税录入态下各行 qty × unit_price_with_tax 是录入事实，总额取此累加（口径与后端行腿 amount_with_tax 一致） */
const inclusiveSubtotal = computed(
  () =>
    form.items.reduce(
      (sum: number, i: QuotationItemEditForm) =>
        sum + (i.quantity || 0) * (i.unit_price_with_tax || 0),
      0
    ) || 0
);
/** 税额展示：含税态取"含税总额减净额小计"的差额并与含税钩稽，禁止用乘法造含税；
 *  不含税时按单据税率（百分数）算，税率未填不出数（不做数字兜底） */
const taxAmount = computed(() => {
  if (form.tax_rate === undefined) return 0;
  if (form.tax_inclusive) return inclusiveSubtotal.value - subtotal.value;
  return (subtotal.value * form.tax_rate) / 100;
});
/** 总额：含税态取含税事实累加，不含税态取净额小计加税额 */
const totalAmount = computed(() =>
  form.tax_inclusive ? inclusiveSubtotal.value : subtotal.value + taxAmount.value
);

/** 加载客户下拉 */
async function loadCustomers() {
  try {
    const res = await getCustomerList({ page: 1, page_size: 1000 });
    // 后端 list_customers 以 PaginatedResponse::new 构造，api 层已定型
    // ApiResponse<{items,total}>：分页唯一承载键是 items，不再试探 list，
    // 也不用 || {} 掩盖缺 data。
    if (!Array.isArray(res.data?.items)) {
      throw new Error(
        `客户列表出参缺少 items 数组，实际：${JSON.stringify(res.data).slice(0, 200)}`
      );
    }
    customers.value = res.data.items.map(c => ({
      id: c.id,
      customer_name: c.customer_name,
    }));
  } catch (error) {
    logAuxLoadFailure(t('quotations.create.customerLoadFailed'), error);
    customers.value = [];
  }
}

/** 由报价详情构建表头字段（编辑态与复制态共用；不含明细/条款）
 *  后端 rust_decimal 出参形态是 JSON 十进制字符串，回填 数值录入控件 前经 utils/money 归一 */
function buildQuotationHeader(data: QuotationResponseDto) {
  return {
    customer_id: data.customer_id,
    sales_user_id: data.sales_user_id,
    quotation_date: data.quotation_date,
    valid_until: data.valid_until,
    currency: data.currency as CurrencyCode,
    exchange_rate: decimalWireToNumber(data.exchange_rate),
    base_currency: data.base_currency || 'CNY',
    price_terms: data.price_terms as PriceTerms,
    incoterms_version: data.incoterms_version || '2020',
    incoterm_location: data.incoterm_location || '',
    tax_inclusive: data.tax_inclusive,
    tax_rate: decimalWireToNumber(data.tax_rate),
    moq: data.moq == null ? undefined : decimalWireToNumber(data.moq),
    lead_time_days: data.lead_time_days,
    customer_level: (data.customer_level as CustomerLevel) || 'NORMAL',
    notes: data.notes || '',
  };
}

/** 阶梯价后端出参（DecimalWire 字符串）→ 编辑态 number；Option 出参 null/undefined 均视为缺值 */
function mapTierPricingForEdit(
  items?: QuotationItemResponseDto['tier_pricing']
): TierPricingEditItem[] | undefined {
  if (!items) return undefined;
  return items.map(t => ({
    min_quantity: decimalWireToNumber(t.min_quantity),
    ...(t.max_quantity != null ? { max_quantity: decimalWireToNumber(t.max_quantity) } : {}),
    unit_price: decimalWireToNumber(t.unit_price),
    ...(t.unit_price_with_tax != null
      ? { unit_price_with_tax: decimalWireToNumber(t.unit_price_with_tax) }
      : {}),
  }));
}

/** 复制/编辑回填：后端明细响应（DecimalWire 字符串）→ 编辑态 number */
function mapQuotationItemToEditForm(i: QuotationItemResponseDto): QuotationItemEditForm {
  const tier = mapTierPricingForEdit(i.tier_pricing);
  return {
    product_id: i.product_id,
    color_id: i.color_id,
    specification: i.specification,
    unit: i.unit,
    quantity: decimalWireToNumber(i.quantity),
    unit_price: decimalWireToNumber(i.unit_price),
    ...(i.guide_price != null ? { guide_price: i.guide_price } : {}),
    unit_price_with_tax: decimalWireToNumber(i.unit_price_with_tax),
    ...(tier ? { tier_pricing: tier } : {}),
    ...(i.discount_rate != null ? { discount_rate: decimalWireToNumber(i.discount_rate) } : {}),
    notes: i.notes,
  };
}

/** 复制明细：按新建处理，剥离源行 id/序列/金额等响应字段，并回填为编辑态数值 */
function mapQuotationItemsForCopy(items: QuotationItemResponseDto[]): QuotationItemEditForm[] {
  return items.map(mapQuotationItemToEditForm);
}

/** 复制条款：按新建处理，剥离源条款 id，仅保留 CreateQuotationTermDto 字段 */
function mapQuotationTermsForCopy(terms: QuotationTermResponseDto[]): CreateQuotationTermDto[] {
  return terms.map(term => ({
    term_type: term.term_type,
    term_key: term.term_key,
    term_value: term.term_value,
    sequence: term.sequence,
  }));
}

/** 编辑模式：加载已有数据 */
async function loadExisting() {
  const id = Number(props.quotationId || route.params.id);
  if (!id) return;
  loading.value = true;
  try {
    const res = await getQuotation(id);
    const data = res.data;
    if (data) {
      Object.assign(form, buildQuotationHeader(data), {
        items: (data.items || []).map(mapQuotationItemToEditForm),
        terms: (data.terms || []) as CreateQuotationTermDto[],
      });
    }
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('quotations.create.loadFailed')
      );
    }
  } finally {
    loading.value = false;
  }
}

/**
 * 复制为新单：复用"按 id 载入详情"逻辑预填表头/明细/条款，但保持新建态。
 * - 不设置 editingId、isEdit 仍为 false，保存走 createQuotation(POST) 生成新单；
 * - 表单本身不含 quotation_no/status/id 字段，单号由新建流程重新生成、状态为新草稿；
 * - 明细/条款剥离源行 id，避免被当更新或污染源单。
 */
async function loadForCopy() {
  const id = copyFromId.value;
  if (!id) return;
  loading.value = true;
  try {
    const res = await getQuotation(id);
    const data = res.data;
    if (data) {
      Object.assign(form, buildQuotationHeader(data), {
        items: mapQuotationItemsForCopy(data.items || []),
        terms: mapQuotationTermsForCopy(data.terms || []),
      });
      // 复制的新单归属当前操作人：清零源单销售员，交由 ensureSalesUserId 按当前用户填充（与空白新建一致）
      form.sales_user_id = 0;
    }
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('quotations.create.loadFailed')
      );
    }
  } finally {
    loading.value = false;
  }
}

/**
 * 确保有 sales_user_id（默认当前用户）。
 * 兼容 localStorage 缓存路径：路由守卫在 store 已有 permissions 缓存时跳过 fetchUserInfo，
 * 导致 userInfo 对象可能仅有 permissions 而无 id/username；此处主动补刷以获取完整 id。
 */
async function ensureSalesUserId() {
  if (form.sales_user_id) return;
  if (!userStore.userInfo?.id) {
    // 缓存态不完整：主动获取用户信息（cookie 有效时 API 正常返回）
    try {
      await userStore.fetchUserInfo();
    } catch {
      // 网络/API 失败不阻塞保存流程，后端会根据 session 取当前用户
    }
  }
  if (userStore.userInfo?.id) {
    form.sales_user_id = userStore.userInfo.id;
  }
}

/** 保存草稿 */
async function handleSaveDraft() {
  if (!formRef.value) return;
  try {
    await formRef.value.validate();
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('quotations.create.validateForm'));
    }
    return;
  }
  await ensureSalesUserId();
  submitting.value = true;
  const payload = quotationToWire(form);
  try {
    if (isEdit.value) {
      const id = Number(props.quotationId || route.params.id);
      const res = await updateQuotation(id, payload);
      ElMessage.success(t('quotations.create.draftUpdated'));
      //   P2-1 修复：res.data as any 改为 QuotationResponseDto
      router.push(`/quotations/${res.data?.id ?? id}`);
    } else {
      const res = await createQuotation(payload);
      ElMessage.success(t('quotations.create.draftSaved'));
      router.push(`/quotations/${res.data?.id ?? ''}`);
    }
  } catch (e: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (e: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('quotations.create.saveFailed')
      );
    }
  } finally {
    submitting.value = false;
  }
}

/** 提交审批 */
async function handleSubmit() {
  if (!formRef.value) return;
  try {
    await formRef.value.validate();
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('quotations.create.validateForm'));
    }
    return;
  }
  await ensureSalesUserId();
  submitting.value = true;
  const payload = quotationToWire(form);
  try {
    let quotationId: number;
    if (isEdit.value) {
      const id = Number(props.quotationId || route.params.id);
      const res = await updateQuotation(id, payload);
      //   P2-1 修复：res.data as any 改为 QuotationResponseDto
      quotationId = res.data?.id ?? id;
    } else {
      const res = await createQuotation(payload);
      quotationId = res.data?.id ?? 0;
    }
    await submitQuotation(quotationId);
    ElMessage.success(t('quotations.create.submitSuccess'));
    router.push(`/quotations/${quotationId}`);
  } catch (e: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (e: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('quotations.create.submitFailed')
      );
    }
  } finally {
    submitting.value = false;
  }
}

function formatAmount(value: number): string {
  return formatDecimalAmount(value);
}

/** 贸易条款变化（处理可选字段） */
function onTermsChange(value: CreateQuotationTermDto[]) {
  form.terms = value;
}

/** 结算币种选项：币种管理在册启用项优先（符号与名称取自主数据）；
 *  币种管理尚未配置（列表为空）时沿用既有三项，避免阻断既有报价流程。 */
const currencyOptions = ref<Currency[]>([]);
const currencySelectOptions = computed(() => {
  if (currencyOptions.value.length > 0) {
    return currencyOptions.value.map(c => ({
      code: c.code,
      label: `${c.symbol ? c.symbol + ' ' : ''}${c.code} ${c.name}`,
    }));
  }
  return [
    { code: 'CNY', label: t('quotations.create.currencyCny') },
    { code: 'USD', label: t('quotations.create.currencyUsd') },
    { code: 'EUR', label: t('quotations.create.currencyEur') },
  ];
});

async function loadCurrencies() {
  try {
    const res = await getCurrencyList();
    currencyOptions.value = (res.data ?? []).filter(c => c.is_active !== false);
  } catch (error) {
    logAuxLoadFailure(t('quotations.create.currencyLoadFailed'), error);
    currencyOptions.value = [];
  }
}

onMounted(async () => {
  await loadCurrencies();
  await loadCustomers();
  if (isEdit.value) {
    await loadExisting();
  } else if (copyFromId.value) {
    await loadForCopy();
  }
});
</script>

<style scoped>
.quotation-create {
  padding: 16px;
}
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.title {
  font-size: 20px;
  font-weight: 600;
}
.section-title {
  margin: 24px 0 12px 0;
  font-size: 16px;
  font-weight: 600;
  color: var(--bx-text-primary);
  border-left: 3px solid var(--bx-color-primary);
  padding-left: 8px;
}
.totals {
  text-align: right;
  margin: 20px 0;
  font-size: 16px;
  display: flex;
  justify-content: flex-end;
  gap: 24px;
}
.totals .grand-total {
  font-weight: bold;
  color: var(--bx-color-danger);
  font-size: 20px;
}
</style>
