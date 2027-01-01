<template>
  <div class="page">
    <el-card shadow="never">
      <template #header>
        <div class="card-header">
          <span>{{ t('fabricInspections.page.title') }}</span>
          <div class="card-header-actions">
            <el-input
              v-model="scanCode"
              class="scan-input"
              clearable
              :placeholder="scanPlaceholder"
              @keyup.enter="onScan"
            />
            <el-button type="primary" @click="openCreate">{{
              t('fabricInspections.page.create')
            }}</el-button>
          </div>
        </div>
      </template>
      <el-table v-loading="loading" :data="inspections" border>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column prop="inspection_no" label="验布单号" width="150" />
        <el-table-column label="状态" width="110">
          <template #default="{ row }">
            <el-tag :type="statusTag(row.status)">{{
              INSPECTION_STATUS_LABEL[row.status] ?? '未知状态'
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          v-for="col in tableColumns"
          :key="col.prop"
          :prop="col.prop"
          :label="t(col.labelKey)"
          :min-width="col.width"
          show-overflow-tooltip
        />
        <el-table-column label="操作" width="360" :fixed="isPhone ? false : 'right'">
          <template #default="{ row }">
            <el-button size="small" @click="openDetail(row)">详情</el-button>
            <el-button
              v-if="row.status === 'pending'"
              size="small"
              type="primary"
              plain
              @click="openEdit(row)"
              >编辑</el-button
            >
            <el-button
              v-if="row.status === 'inspecting'"
              size="small"
              type="warning"
              plain
              @click="openDefect(row)"
              >登记疵点</el-button
            >
            <el-button
              v-if="row.status !== 'closed'"
              size="small"
              type="primary"
              @click="onGrade(row)"
              >定级</el-button
            >
            <el-button
              v-if="row.status === 'graded'"
              size="small"
              type="success"
              @click="openRoll(row)"
              >打卷</el-button
            >
            <!-- 打卷成功即产出染色匹(inventory_piece, piece_type=dyed)，
                 标签入口挂在 rolled 行；打开后按缸号+dyed 过滤真实匹列表逐匹下载 docx。
                 权限键 pieces:print 与后端 URL 段推导一致（constants/permissions.ts 注释） -->
            <el-button
              v-if="row.status === 'rolled'"
              v-permission="PERMISSIONS.INVENTORY_PIECE_PRINT"
              size="small"
              type="primary"
              plain
              @click="openPieceLabelDialog(row)"
              >{{ t('fabricInspections.label.button') }}</el-button
            >
            <el-button
              v-if="['graded', 'rolled'].includes(row.status)"
              size="small"
              type="success"
              @click="onClose(row)"
              >关闭</el-button
            >
            <el-button
              v-if="row.status === 'pending'"
              size="small"
              type="danger"
              plain
              @click="onDelete(row)"
              >删除</el-button
            >
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog
      v-model="dialogVisible"
      class="document-large-dialog"
      :title="editingId ? '编辑验布单' : '新建验布单'"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-form :model="form" label-width="100px" :label-position="isPhone ? 'top' : 'right'">
        <!-- 字段与后端 CreateInspectionRequest 对齐：验布日期必填（缺它后端直接 422）；
             缸号/色号/日期在编辑态不可改（UpdateInspectionRequest 不含这三项） -->
        <el-form-item label="验布日期" required>
          <el-date-picker
            v-model="form.inspection_date"
            type="date"
            value-format="YYYY-MM-DD"
            :disabled="!!editingId"
            class="w-full"
          />
        </el-form-item>
        <el-form-item :label="t('fabricInspections.form.product')">
          <el-select
            v-model="form.product_id"
            filterable
            clearable
            :disabled="!!editingId"
            :placeholder="t('fabricInspections.form.product')"
            @change="onProductChange"
          >
            <el-option
              v-for="p in productOptions"
              :key="p.id"
              :label="`${p.product_code} - ${p.product_name}`"
              :value="p.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('fabricInspections.form.gramWeight')">
          <el-input :model-value="selectedProductGramWeight" readonly />
        </el-form-item>
        <el-form-item label="缸号">
          <el-input v-model="form.dye_lot_no" :disabled="!!editingId" />
        </el-form-item>
        <el-form-item label="色号">
          <!-- 产品存在色号主档时按色号下拉选择（多色号不得默认取首个，避免带错色号）；
               仅一个色号时由 onProductChange 自动带出；产品无色号主档时保留手填输入框 -->
          <el-select
            v-if="productColorOptions.length > 0"
            v-model="form.color_no"
            filterable
            clearable
            :loading="colorLoading"
            :disabled="!!editingId"
            :placeholder="t('fabricInspections.form.colorPlaceholder')"
            class="w-full"
          >
            <el-option
              v-for="c in productColorOptions"
              :key="c.id"
              :label="`${c.color_no} - ${c.color_name}`"
              :value="c.color_no"
            />
          </el-select>
          <el-input v-else v-model="form.color_no" :disabled="!!editingId" />
        </el-form-item>
        <el-form-item :label="t('fabricInspections.form.standard')">
          <el-input :model-value="standardLabel(form.scoring_system)" readonly />
        </el-form-item>
        <el-form-item label="验布员">
          <el-input :model-value="currentInspectorName" readonly />
        </el-form-item>
        <el-form-item label="机台号">
          <el-input v-model="form.machine_no" />
        </el-form-item>
        <el-form-item label="评分制式">
          <el-select v-model="form.scoring_system" class="w-full">
            <el-option
              v-for="opt in FABRIC_SCORING_OPTIONS"
              :key="opt"
              :label="FABRIC_SCORING_LABEL[opt]"
              :value="opt"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="门幅(英寸)">
          <NumericInput v-model="form.fabric_width_inches" :min="0" :precision="2" class="w-full" />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="form.remarks" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="onSave">{{
          editingId ? '更新' : '保存'
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="detailVisible" title="验布单详情" width="600">
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item label="验布单号">{{ detailRow.inspection_no }}</el-descriptions-item>
        <el-descriptions-item label="状态">{{
          t(statusLabelKey(detailRow.status as string))
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('fabricInspections.form.gramWeight')">{{
          detailRowGramWeight
        }}</el-descriptions-item>
        <el-descriptions-item label="缸号">{{ detailRow.dye_lot_no || '-' }}</el-descriptions-item>
        <el-descriptions-item label="色号">{{ detailRow.color_no || '-' }}</el-descriptions-item>
        <el-descriptions-item :label="t('fabricInspections.form.standard')">{{
          standardLabel(detailRow.scoring_system as string)
        }}</el-descriptions-item>
        <el-descriptions-item label="验布日期">{{
          detailRow.inspection_date || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('fabricInspections.detail.inspectedTime')">{{
          detailRow.created_at || '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="验布员">{{
          detailRow.inspector_name || '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="机台">{{ detailRow.machine_no || '-' }}</el-descriptions-item>
        <el-descriptions-item label="评分制式">{{
          FABRIC_SCORING_LABEL[detailRow.scoring_system as FabricScoringValue] ??
          detailRow.scoring_system ??
          '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="门幅(英寸)">{{
          detailRow.fabric_width_inches ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="总扣分">{{
          detailRow.total_defect_points ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="每百平方码分数">{{
          detailRow.points_per_100_sq_yards ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="检验码数">{{
          detailRow.inspected_yards ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('fabricInspections.detail.totalRolls')">{{
          detailRow.total_rolls ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('fabricInspections.detail.totalRollLength')">{{
          detailRow.total_roll_length ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('fabricInspections.detail.totalRollWeight')">{{
          detailRow.total_roll_weight ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="合格率 %">{{
          detailRow.qualification_rate ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item label="等级">{{ detailRow.grade || '-' }}</el-descriptions-item>
        <el-descriptions-item label="备注" :span="2">{{
          detailRow.remarks || '-'
        }}</el-descriptions-item>
      </el-descriptions>

      <h4 class="section-title">疵点明细</h4>
      <el-table
        v-loading="defectListLoading"
        :data="defectList"
        border
        size="small"
        max-height="240"
      >
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column prop="defect_type" label="类型" width="130">
          <template #default="{ row }">{{ defectTypeLabel(row.defect_type) }}</template>
        </el-table-column>
        <el-table-column prop="position_yards" label="位置(码)" width="90" />
        <el-table-column prop="defect_length_inches" label="长度(英寸)" width="100" />
        <el-table-column prop="points" :label="t('fabricInspections.columns.points')" width="80" />
        <el-table-column prop="direction" label="方向" width="70">
          <template #default="{ row }">{{ row.direction || '-' }}</template>
        </el-table-column>
        <el-table-column prop="description" label="描述" min-width="130" show-overflow-tooltip>
          <template #default="{ row }">{{ row.description || '-' }}</template>
        </el-table-column>
        <el-table-column label="操作" width="130" :fixed="isPhone ? false : 'right'">
          <template #default="{ row }">
            <el-button link size="small" @click="viewDefect(row)">查看</el-button>
            <el-button
              v-if="detailRow?.status === 'inspecting'"
              link
              type="danger"
              size="small"
              @click="removeDefect(row)"
              >删除</el-button
            >
          </template>
        </el-table-column>
      </el-table>
      <template #footer>
        <el-button @click="detailVisible = false">关闭</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="rollVisible" title="验布打卷入库" width="500">
      <el-form
        ref="rollFormRef"
        :model="rollForm"
        :rules="rollRules"
        label-width="130px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item label="仓库 ID" prop="warehouse_id" required>
          <NumericInput v-model="rollForm.warehouse_id" :min="1" class="w-full" />
        </el-form-item>
        <el-form-item label="卷长 m" prop="roll_length" required>
          <NumericInput v-model="rollForm.roll_length" :min="0.01" :precision="2" class="w-full" />
        </el-form-item>
        <!-- 裁定 §3：卷重/幅宽/克重由可选改必填，口径与后端 RollFabricRequest
             逐字段一致（validate(required) + >0 范围校验，无上限）；初值为空不预填 0，
             杜绝以假默认值冒充实测值（成品布标签三列 fail-closed 依赖实测值） -->
        <el-form-item label="卷重 kg" prop="roll_weight" required>
          <NumericInput v-model="rollForm.roll_weight" :min="0" :precision="2" class="w-full" />
        </el-form-item>
        <el-form-item label="幅宽 cm" prop="roll_width" required>
          <NumericInput v-model="rollForm.roll_width" :min="0" :precision="1" class="w-full" />
        </el-form-item>
        <el-form-item label="克重 g/m2" prop="roll_gram_weight" required>
          <NumericInput
            v-model="rollForm.roll_gram_weight"
            :min="0"
            :precision="1"
            class="w-full"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="rollVisible = false">取消</el-button>
        <el-button type="primary" :loading="rollSaving" @click="onRollSubmit">提交</el-button>
      </template>
    </el-dialog>

    <!-- 成品布入库标签：数据源为 GET /inventory/pieces 按 缸号+piece_type=dyed
         下推查询的真实匹行（inventory_piece.id 即打印端点入参），不手写死数据 -->
    <el-dialog v-model="labelVisible" :title="t('fabricInspections.label.dialogTitle')" width="760">
      <p class="label-scope">
        {{ t('fabricInspections.label.scope', { dyeLotNo: labelDyeLotNo }) }}
      </p>
      <el-table
        v-loading="labelLoading"
        :data="labelPieces"
        border
        size="small"
        max-height="360"
        :empty-text="t('fabricInspections.label.empty')"
      >
        <el-table-column
          prop="piece_no"
          :label="t('fabricInspections.label.pieceNo')"
          min-width="140"
        />
        <el-table-column :label="t('fabricInspections.label.colorNo')" width="110">
          <template #default="{ row }">{{ row.color_no || '-' }}</template>
        </el-table-column>
        <el-table-column :label="t('fabricInspections.label.length')" width="100">
          <!-- Decimal 序列化为字符串，Number() 归一展示，禁 .toFixed 造数 -->
          <template #default="{ row }">{{ Number(row.length) }}</template>
        </el-table-column>
        <el-table-column :label="t('fabricInspections.label.weight')" width="110">
          <template #default="{ row }">{{
            row.weight === null ? '-' : Number(row.weight)
          }}</template>
        </el-table-column>
        <el-table-column :label="t('fabricInspections.label.width')" min-width="110">
          <template #default="{ row }">{{
            row.width == null ? t('fabricInspections.label.notRecorded') : Number(row.width)
          }}</template>
        </el-table-column>
        <el-table-column :label="t('fabricInspections.label.gramWeight')" min-width="120">
          <template #default="{ row }">{{
            row.gram_weight == null
              ? t('fabricInspections.label.notRecorded')
              : Number(row.gram_weight)
          }}</template>
        </el-table-column>
        <el-table-column :label="t('fabricInspections.label.warehouseInAt')" min-width="170">
          <template #default="{ row }">{{ row.warehouse_in_at || '-' }}</template>
        </el-table-column>
        <el-table-column
          :label="t('fabricInspections.label.action')"
          width="110"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button
              size="small"
              link
              type="primary"
              :loading="printingPieceId === row.id"
              @click="onPrintPieceLabel(row)"
              >{{ t('fabricInspections.label.button') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>
      <template #footer>
        <el-button @click="labelVisible = false">{{ t('common.close') }}</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="defectVisible" title="疵点登记" width="500">
      <el-form :model="defectForm" label-width="130px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item label="疵点类型" required>
          <el-select v-model="defectForm.defect_type" class="w-full">
            <el-option
              v-for="opt in FABRIC_DEFECT_OPTIONS"
              :key="opt.code"
              :label="t(opt.labelKey)"
              :value="opt.code"
            />
          </el-select>
        </el-form-item>
        <el-form-item v-if="selectedDefectMeta" :label="t('fabricInspections.defectMetaLabel')">
          <span class="defect-meta">{{
            t('fabricInspections.defectMetaHint', selectedDefectMeta)
          }}</span>
        </el-form-item>
        <el-form-item label="位置(码)" required>
          <NumericInput
            v-model="defectForm.position_yards"
            :min="0"
            :precision="1"
            class="w-full"
          />
        </el-form-item>
        <el-form-item label="疵点长度(英寸)" required>
          <NumericInput
            v-model="defectForm.defect_length_inches"
            :min="0"
            :precision="1"
            class="w-full"
          />
        </el-form-item>
        <el-form-item label="方向">
          <el-select v-model="defectForm.direction" class="w-full" clearable>
            <el-option label="经向" value="warp" />
            <el-option label="纬向" value="weft" />
          </el-select>
        </el-form-item>
        <el-form-item label="破洞"><el-switch v-model="defectForm.is_hole" /></el-form-item>
        <el-form-item label="连续性疵点"
          ><el-switch v-model="defectForm.is_continuous"
        /></el-form-item>
        <el-form-item label="半幅疵点"
          ><el-switch v-model="defectForm.is_half_width"
        /></el-form-item>
        <el-form-item label="描述"
          ><el-input v-model="defectForm.description" type="textarea" :rows="2"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="defectVisible = false">取消</el-button>
        <el-button type="primary" :loading="defectSaving" @click="onDefectSubmit">提交</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="gradeVisible" title="验布定级" width="440">
      <el-form :model="gradeForm" label-width="120px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item label="检验码数" required>
          <NumericInput
            v-model="gradeForm.inspected_yards"
            :min="0.01"
            :precision="1"
            class="w-full"
          />
        </el-form-item>
        <el-form-item label="合格率 %">
          <NumericInput
            v-model="gradeForm.qualification_rate"
            :min="0"
            :max="100"
            :precision="2"
            class="w-full"
          />
        </el-form-item>
        <el-form-item label="备注">
          <el-input v-model="gradeForm.remarks" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="gradeVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="onGradeSubmit">提交</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { statusLabelKey } from '@/utils/status-display';
import { computed, onMounted, reactive, ref } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useUserStore } from '@/store/user';
import {
  FABRIC_SCORING,
  FABRIC_SCORING_LABEL,
  FABRIC_SCORING_OPTIONS,
  type FabricScoringValue,
} from '@/constants/fabric-scoring';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { msg } from '@/utils/message';
import {
  isAndroidClient,
  labelPrintRoute,
  printLabelToBluetooth,
  resolvePrinterForTarget,
} from '@/utils/bluetooth-print';
import { printHtmlOnAndroid } from '@/utils/system-print';
import { buildPieceLabelFields, buildPieceLabelHtml } from '@/utils/label-print';
import { loadLabelPaper, type LabelFieldKey } from '@/utils/print-settings';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import type { FormInstance, FormRules } from 'element-plus';
import { useI18n } from 'vue-i18n';
import {
  getProductColorList,
  getProductList,
  type Product,
  type ProductColor,
} from '@/api/product';
import { getQualityStandardList, type QualityStandard } from '@/api/quality-standards';
import { PERMISSIONS } from '@/constants/permissions';
import { FABRIC_DEFECT_OPTIONS, fabricDefectLabelKey } from '@/constants/fabric-defect-dictionary';
import {
  extractAppErrorEnvelope,
  listInventoryPieces,
  PIECE_TYPE,
  printInventoryPieceLabelDocx,
  type InventoryPieceRow,
} from '@/api/inventory-transfer';
import NumericInput from '@/components/NumericInput.vue';
import {
  closeFabricInspection,
  createFabricInspection,
  deleteFabricInspection,
  getFabricInspectionByNo,
  getFabricInspectionList,
  gradeFabricInspection,
  getFabricInspectionDetail,
  startFabricInspection,
  updateFabricInspection,
  addFabricRoll,
  createFabricDefect,
  listFabricDefectsByInspection,
  getFabricDefect,
  deleteFabricDefect,
  INSPECTION_STATUS_LABEL,
  type FabricInspection,
} from '@/api/fabric-inspection';
import { triggerBlobDownload } from '@/utils/export';
import { isGlobalErrorShown } from '@/api/request';
import { getSkuMappingList, type SkuMapping } from '@/api/sku-mapping';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const userStore = useUserStore();
const currentInspectorName = computed(
  () => userStore.userInfo?.real_name || userStore.userInfo?.username || ''
);
const isPhone = computed(() => width.value < 768);
const inspections = ref<FabricInspection[]>([]);
const loading = ref(false);
const saving = ref(false);
const dialogVisible = ref(false);
const gradeVisible = ref(false);
const gradingId = ref<number | null>(null);
const gradingStatus = ref<string>('');

const form = reactive({
  inspection_date: '',
  product_id: undefined as number | undefined,
  dye_lot_no: '',
  color_no: '',
  machine_no: '',
  scoring_system: FABRIC_SCORING.fourPoint as string,
  fabric_width_inches: undefined as number | undefined,
  remarks: '',
});

const scanCode = ref('');
const productOptions = ref<Product[]>([]);
const productColorOptions = ref<ProductColor[]>([]);
const colorLoading = ref(false);
const qualityStandards = ref<QualityStandard[]>([]);

/** 扫码框提示文案：新建态提示扫码填充缸号/色号，其余态提示按缸号/单号定位详情 */
const scanPlaceholder = computed(() =>
  dialogVisible.value && !editingId.value
    ? t('fabricInspections.page.scanFillPlaceholder')
    : t('fabricInspections.page.scanPlaceholder')
);

const selectedProduct = computed(() =>
  form.product_id == null ? undefined : productOptions.value.find(p => p.id === form.product_id)
);
const selectedProductGramWeight = computed(() => {
  const p = selectedProduct.value;
  if (!p?.gram_weight) return '-';
  return p.width ? `${p.gram_weight} g/m² · ${p.width} cm` : `${p.gram_weight} g/m²`;
});
const detailRowGramWeight = computed(() => {
  const row = detailRow.value as
    (FabricInspection & { gram_weight?: string | number | null }) | null;
  if (!row) return '-';
  if (row.gram_weight != null) return String(row.gram_weight);
  const p = productOptions.value.find(item => item.id === row.product_id);
  return p?.gram_weight ? `${p.gram_weight} g/m²` : '-';
});
const standardLabel = (scoring: string): string => {
  const code =
    scoring === FABRIC_SCORING.fourPoint
      ? 'US_4_POINT'
      : scoring === FABRIC_SCORING.tenPoint
        ? 'US_10_POINT'
        : '';
  const std = qualityStandards.value.find(s => s.standard_code === code);
  return std
    ? `${std.standard_code} · ${std.standard_name}`
    : FABRIC_SCORING_LABEL[scoring as FabricScoringValue] || scoring || '-';
};
const loadProductColorOptions = async (id: number | undefined): Promise<void> => {
  if (id == null) {
    productColorOptions.value = [];
    return;
  }
  colorLoading.value = true;
  try {
    const res = await getProductColorList(id);
    productColorOptions.value = (res.data || []).filter(c => c.is_active !== false);
  } catch (e) {
    logAuxLoadFailure(t('fabricInspections.page.loadAuxFailed'), e);
  } finally {
    colorLoading.value = false;
  }
};

/**
 * 产品切换：拉取所选产品的色号主档。
 * 口径（测试方第 15 组 C5）：色号不得默认取主档首个有效色号（多色号时带错色号），
 * 仅当该产品只有一个有效色号时才自动带出；多色号时清空已选色号，
 * 由用户在色号下拉中显式选择（表单按 productColorOptions 渲染可搜索下拉）。
 */
const onProductChange = async (id: number | undefined): Promise<void> => {
  await loadProductColorOptions(id);
  if (productColorOptions.value.length === 1 && productColorOptions.value[0]?.color_no) {
    form.color_no = productColorOptions.value[0].color_no;
  } else {
    form.color_no = '';
  }
};
/**
 * 面料布匹二维码定长切分，取位口径与 backend/src/services/inbound_qr_code.rs::parse_inbound_qr 同源：
 * 前 6 字符款号、第 7-13 字符染厂色号（外部编码）、末 3 字符匹号，中间可变长段即缸号。
 * 字符集校验同后端：款号/染厂色号/匹号须全为 ASCII 数字，缸号限 ASCII 字母与数字，
 * 含空白或控制字符一律拒绝（不裁剪、不兜底），不合形返回 null。
 */
const QR_PRODUCT_CODE_LEN = 6;
const QR_EXTERNAL_COLOR_LEN = 7;
const QR_PIECE_NO_LEN = 3;

interface ParsedRollQr {
  productCode: string;
  externalColorNo: string;
  dyeLotNo: string;
  pieceNo: string;
}

const parseRollQr = (code: string): ParsedRollQr | null => {
  const chars = Array.from(code);
  if (chars.length < QR_PRODUCT_CODE_LEN + QR_EXTERNAL_COLOR_LEN + QR_PIECE_NO_LEN) return null;
  if (/\s/.test(code)) return null;
  const productCode = chars.slice(0, QR_PRODUCT_CODE_LEN).join('');
  const externalColorNo = chars
    .slice(QR_PRODUCT_CODE_LEN, QR_PRODUCT_CODE_LEN + QR_EXTERNAL_COLOR_LEN)
    .join('');
  const dyeLotStart = QR_PRODUCT_CODE_LEN + QR_EXTERNAL_COLOR_LEN;
  const dyeLotNo = chars.slice(dyeLotStart, chars.length - QR_PIECE_NO_LEN).join('');
  const pieceNo = chars.slice(-QR_PIECE_NO_LEN).join('');
  if (!/^[0-9]+$/.test(productCode)) return null;
  if (!/^[0-9]+$/.test(externalColorNo)) return null;
  if (!/^[A-Za-z0-9]+$/.test(dyeLotNo)) return null;
  if (!/^[0-9]+$/.test(pieceNo)) return null;
  return { productCode, externalColorNo, dyeLotNo, pieceNo };
};

/**
 * 解析扫码内容里的键值结构（形如 `LOT:xxx;COLOR:yyy`，分号/逗号/换行/& 分隔，
 * 键名大小写不敏感，兼容 DYE/DYE_LOT 等缸号键名），返回空字符串表示该段未出现。
 * plainDyeLotFallback 为真且未解析出任何键值时，按纯缸号口径把整串当作缸号
 * （定长布匹二维码走 parseRollQr，不进入本兜底，避免把整串码当缸号落单）。
 */
const parseScanCode = (
  code: string,
  plainDyeLotFallback = true
): { dyeLotNo: string; colorNo: string } => {
  const pairs: Record<string, string> = {};
  const kvRe = /([A-Za-z_]+)\s*[:=]\s*([^;,&\n]*)/g;
  let m: RegExpExecArray | null;
  while ((m = kvRe.exec(code)) !== null) {
    pairs[m[1].trim().toLowerCase()] = m[2].trim();
  }
  const lotKeys = ['lot', 'dye', 'dye_lot', 'dye_lot_no', 'lot_no'];
  const colorKeys = ['color', 'color_no'];
  const dyeLotNo = lotKeys.map(k => pairs[k]).find(v => v) ?? '';
  const colorNo = colorKeys.map(k => pairs[k]).find(v => v) ?? '';
  if (!dyeLotNo && !colorNo && plainDyeLotFallback) {
    return { dyeLotNo: code.trim(), colorNo: '' };
  }
  return { dyeLotNo, colorNo };
};

/**
 * 染厂色号是外部编码，须经供应商 SKU 对照换成本系统内部色号，口径与
 * backend/src/services/scan_inbound.rs::resolve_internal_color 同源：
 * 候选内部色号去重后不是恰好一个就不落色号，绝不排序取第一条（对照未收敛时交现场手选，避免带错色号）。
 * 产品主数据不在已加载选项内（或对照查询失败）时返回空串，交界面提示后手选。
 */
const resolveRollQrColorNo = async (roll: ParsedRollQr): Promise<string> => {
  const product = productOptions.value.find(p => p.product_code === roll.productCode);
  if (!product) return '';
  try {
    const res = await getSkuMappingList({
      product_id: product.id,
      is_enabled: true,
      page_size: 100,
    });
    const candidates = (res.data?.items || [])
      .filter((m: SkuMapping) => m.supplier_color_no === roll.externalColorNo && m.color_no)
      .map((m: SkuMapping) => m.color_no as string);
    return new Set(candidates).size === 1 ? (candidates[0] ?? '') : '';
  } catch (e) {
    logAuxLoadFailure(t('fabricInspections.page.loadAuxFailed'), e);
    return '';
  }
};

/**
 * 新建态扫码填充：用布匹二维码内容快速填充新建验布单的缸号与色号，不定位已有单据、不建单。
 * 批次号口径：验布单只承载缸号（dye_lot_no），扫码与表单均不补批次号，按只留缸号口径落单。
 */
const fillInspectionFormFromScan = async (code: string): Promise<void> => {
  const roll = parseRollQr(code);
  const { dyeLotNo, colorNo } = parseScanCode(code, !roll);
  if (roll) {
    form.dye_lot_no = roll.dyeLotNo;
  } else if (dyeLotNo) {
    form.dye_lot_no = dyeLotNo;
  }
  const filledColor = roll ? await resolveRollQrColorNo(roll) : colorNo;
  if (filledColor) {
    form.color_no = filledColor;
  }
  scanCode.value = '';
  if (filledColor) {
    ElMessage.success(t('fabricInspections.page.scanFilled'));
  } else {
    ElMessage.warning(t('fabricInspections.page.scanColorUnresolved'));
  }
};

const onScan = async (): Promise<void> => {
  const code = scanCode.value.trim();
  if (!code) return;
  try {
    // 新建态：扫码用于快速填充新建验布单的缸号与色号，不定位已有单据
    if (dialogVisible.value && !editingId.value) {
      await fillInspectionFormFromScan(code);
      return;
    }
    if (code.startsWith('FIR')) {
      const row = await getFabricInspectionByNo(code);
      const target = (row as unknown as { data?: FabricInspection }).data;
      if (target?.id) {
        openDetail(target);
        ElMessage.success(t('fabricInspections.page.scanLoaded'));
        return;
      }
    }
    const list = unwrapList(await getFabricInspectionList({ dye_lot_no: code }));
    if (list.length > 0) {
      openDetail(list[0]);
      ElMessage.success(t('fabricInspections.page.scanLoaded'));
    } else {
      ElMessage.warning(t('fabricInspections.page.scanNotFound'));
    }
  } catch (e) {
    logger.error('验布扫码识别失败', e);
    ElMessage.warning(t('fabricInspections.page.scanNotFound'));
  }
};
const loadAuxData = async (): Promise<void> => {
  try {
    const [productsRes, standardsRes] = await Promise.all([
      getProductList({ page: 1, page_size: 100 }),
      getQualityStandardList({ status: 'active', page: 1, page_size: 100 }),
    ]);
    productOptions.value = productsRes.data?.items || [];
    qualityStandards.value = standardsRes.data || [];
  } catch (e) {
    logAuxLoadFailure(t('fabricInspections.page.loadAuxFailed'), e);
  }
};

/** 后端 inspection_date 是 NaiveDate（必填，缺即 422），界面按当天预填、用户可改 */
const todayIso = () => new Date().toISOString().split('T')[0];
const gradeForm = reactive({
  inspected_yards: undefined as number | undefined,
  qualification_rate: undefined as number | undefined,
  remarks: '',
});

const unwrapList = (p: unknown): FabricInspection[] =>
  (p as { data: { items: FabricInspection[] } }).data.items;

const statusTag = (s: string) =>
  (
    ({
      pending: 'info',
      inspecting: 'warning',
      graded: 'success',
      rolled: 'success',
      closed: '',
    }) as Record<string, string>
  )[s] ?? 'info';

// 列集合与次序显式钉死，对齐 fabric_inspection_record::Model 真实键；
// 表头一律走中英词条，不再用 Object.keys 派生或把 snake_case 列名当英文表头展示。
const tableColumns: { prop: string; labelKey: string; width: number }[] = [
  { prop: 'inspection_date', labelKey: 'fabricInspections.columns.inspectionDate', width: 120 },
  { prop: 'dye_lot_no', labelKey: 'fabricInspections.columns.dyeLotNo', width: 130 },
  { prop: 'color_no', labelKey: 'fabricInspections.columns.colorNo', width: 100 },
  { prop: 'scoring_system', labelKey: 'fabricInspections.columns.scoringSystem', width: 110 },
  { prop: 'inspected_yards', labelKey: 'fabricInspections.columns.inspectedYards', width: 120 },
  {
    prop: 'fabric_width_inches',
    labelKey: 'fabricInspections.columns.fabricWidthInches',
    width: 130,
  },
  {
    prop: 'total_defect_points',
    labelKey: 'fabricInspections.columns.totalDefectPoints',
    width: 110,
  },
  { prop: 'grade', labelKey: 'fabricInspections.columns.grade', width: 90 },
  { prop: 'inspector_name', labelKey: 'fabricInspections.columns.inspectorName', width: 110 },
];

async function load() {
  loading.value = true;
  try {
    inspections.value = unwrapList(await getFabricInspectionList());
  } catch (e) {
    logAuxLoadFailure(t('fabricInspections.procConfirm.loadListFailed'), e);
  } finally {
    loading.value = false;
  }
}

function openCreate() {
  editingId.value = null;
  scanCode.value = '';
  productColorOptions.value = [];
  Object.assign(form, {
    inspection_date: todayIso(),
    product_id: undefined,
    dye_lot_no: '',
    color_no: '',
    machine_no: '',
    scoring_system: FABRIC_SCORING.fourPoint as string,
    fabric_width_inches: undefined,
    remarks: '',
  });
  dialogVisible.value = true;
}

async function onCreate() {
  saving.value = true;
  try {
    await createFabricInspection({
      inspection_date: form.inspection_date,
      product_id: form.product_id ?? undefined,
      product_name: selectedProduct.value?.product_name,
      dye_lot_no: form.dye_lot_no || undefined,
      color_no: form.color_no || undefined,
      machine_no: form.machine_no || undefined,
      scoring_system: form.scoring_system || undefined,
      fabric_width_inches: form.fabric_width_inches ?? undefined,
      remarks: form.remarks || undefined,
    });
    msg.success('legacyNotice143');
    dialogVisible.value = false;
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error(
        (e as { response?: { data?: { message?: string } } })?.response?.data?.message ?? '创建失败'
      );
  } finally {
    saving.value = false;
  }
}

// ===== 编辑（pending 态，updateFabricInspection） =====
const editingId = ref<number | null>(null);

function openEdit(row: FabricInspection) {
  editingId.value = row.id;
  Object.assign(form, {
    inspection_date: (row.inspection_date as string) || todayIso(),
    product_id: (row.product_id as number | undefined) ?? undefined,
    dye_lot_no: (row.dye_lot_no as string) || '',
    color_no: (row.color_no as string) || '',
    machine_no: (row.machine_no as string) || '',
    scoring_system: (row.scoring_system as string) || FABRIC_SCORING.fourPoint,
    fabric_width_inches: (row.fabric_width_inches as number | undefined) ?? undefined,
    remarks: row.remarks || '',
  });
  // 编辑态保留单据已保存的 color_no，仅加载色号主档以在下拉中回显（不得默认改写成首色）
  void loadProductColorOptions((row.product_id as number | undefined) ?? undefined);
  dialogVisible.value = true;
}

async function onSave() {
  if (editingId.value) {
    saving.value = true;
    try {
      await updateFabricInspection(editingId.value, {
        machine_no: form.machine_no || undefined,
        scoring_system: form.scoring_system || undefined,
        fabric_width_inches: form.fabric_width_inches ?? undefined,
        remarks: form.remarks || undefined,
      });
      msg.success('legacyNotice144');
      dialogVisible.value = false;
      editingId.value = null;
      await load();
    } catch (e) {
      if (!isGlobalErrorShown(e))
        ElMessage.error(
          (e as { response?: { data?: { message?: string } } })?.response?.data?.message ??
            '更新失败'
        );
    } finally {
      saving.value = false;
    }
  } else {
    await onCreate();
  }
}

// ===== 详情回源（getFabricInspectionDetail）+ 疵点明细（list/get/deleteFabricDefect） =====
const detailVisible = ref(false);
const detailRow = ref<Record<string, unknown> | null>(null);
const defectList = ref<Array<Record<string, unknown>>>([]);
const defectListLoading = ref(false);

async function openDetail(row: FabricInspection) {
  detailRow.value = row as unknown as Record<string, unknown>;
  detailVisible.value = true;
  try {
    // 回源接口未声明返回类型，调用处按 ApiResponse 结构标注
    const res = (await getFabricInspectionDetail(row.id)) as { data?: FabricInspection };
    if (res.data) {
      detailRow.value = res.data;
      detailVisible.value = true;
    }
  } catch (error) {
    logger.error(t('message.loadFabricInspectionDetailFailed'), error);
  }
  defectListLoading.value = true;
  try {
    const res = (await listFabricDefectsByInspection(row.id)) as { data?: unknown };
    const d = res.data;
    defectList.value = Array.isArray(d)
      ? d
      : ((d as { items?: Array<Record<string, unknown>> })?.items ?? []);
  } catch (error) {
    logger.error(t('message.loadFabricDefectsFailed'), error);
    defectList.value = [];
  } finally {
    defectListLoading.value = false;
  }
}

// 疵点详情回源
async function viewDefect(row: Record<string, unknown>) {
  try {
    const res = (await getFabricDefect(row.id as number)) as { data?: Record<string, unknown> };
    const d = res.data ?? {};
    ElMessageBox.alert(
      Object.entries(d)
        .map(([k, v]) => `${k}: ${v ?? '-'}`)
        .join('\n'),
      `疵点 #${row.id}`
    );
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error((e as Error).message || t('common.message.operationFailed'));
  }
}

// 疵点删除（仅 inspecting 态）
async function removeDefect(row: Record<string, unknown>) {
  try {
    await ElMessageBox.confirm(
      t('fabricInspections.procConfirm.deleteDefectConfirm', { id: row.id }),
      t('fabricInspections.procConfirm.deleteTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('fabricInspections.removeDefect', error);
  }
  try {
    await deleteFabricDefect(row.id as number);
    msg.success('legacyNotice81');
    if (detailRow.value?.id) await openDetail({ id: detailRow.value.id } as FabricInspection);
  } catch (e) {
    if (!isDialogDismissal(e))
      if (!isGlobalErrorShown(e))
        ElMessage.error((e as Error).message || t('common.message.operationFailed'));
  }
}

// ===== 打卷入库（addFabricRoll，仅 graded 态） =====
const rollVisible = ref(false);
const rollSaving = ref(false);
const rollingId = ref<number | null>(null);
const rollFormRef = ref<FormInstance>();
// 三实测值必填且无假默认——初值为空（undefined），置空即"未填"，不以 0 冒充实测值
const rollForm = reactive({
  warehouse_id: undefined as number | undefined,
  roll_length: undefined as number | undefined,
  roll_weight: undefined as number | undefined,
  roll_width: undefined as number | undefined,
  roll_gram_weight: undefined as number | undefined,
});

/**
 * >0 范围校验：与后端 validate_roll_preconditions（打卷长度/重量/幅宽/克重均须 >0）
 * 同口径——required + 正数，无上限、无精度收紧（前端校验严于后端是缺陷）。
 * 空值交给同字段的 required 规则提示"必须填写"，本规则只拦 0/负数/非有限数
 * （async-validator 的 required 对数字 0 视为有效值，拦不住 0，必须补本条）。
 */
const positiveValidator =
  (message: string) => (_rule: unknown, value: unknown, callback: (err?: Error) => void) => {
    if (value === undefined || value === null) {
      callback();
      return;
    }
    const num = Number(value);
    if (Number.isFinite(num) && num > 0) callback();
    else callback(new Error(message));
  };

const rollRules: FormRules = {
  warehouse_id: [
    { required: true, message: t('fabricInspections.roll.warehouseRequired'), trigger: 'change' },
  ],
  roll_length: [
    { required: true, message: t('fabricInspections.roll.lengthRequired'), trigger: 'change' },
    {
      validator: positiveValidator(t('fabricInspections.roll.lengthPositive')),
      trigger: 'change',
    },
  ],
  roll_weight: [
    { required: true, message: t('fabricInspections.roll.weightRequired'), trigger: 'change' },
    {
      validator: positiveValidator(t('fabricInspections.roll.weightPositive')),
      trigger: 'change',
    },
  ],
  roll_width: [
    { required: true, message: t('fabricInspections.roll.widthRequired'), trigger: 'change' },
    {
      validator: positiveValidator(t('fabricInspections.roll.widthPositive')),
      trigger: 'change',
    },
  ],
  roll_gram_weight: [
    { required: true, message: t('fabricInspections.roll.gramWeightRequired'), trigger: 'change' },
    {
      validator: positiveValidator(t('fabricInspections.roll.gramWeightPositive')),
      trigger: 'change',
    },
  ],
};

function openRoll(row: FabricInspection) {
  rollingId.value = row.id;
  Object.assign(rollForm, {
    warehouse_id: undefined,
    roll_length: undefined,
    roll_weight: undefined,
    roll_width: undefined,
    roll_gram_weight: undefined,
  });
  // 重开对话框不带上一单的校验红字/残值
  rollFormRef.value?.clearValidate();
  rollVisible.value = true;
}

async function onRollSubmit() {
  if (!rollingId.value) return;
  const formEl = rollFormRef.value;
  if (!formEl) return;
  try {
    await formEl.validate();
  } catch (invalidFields) {
    // ElForm.validate() 的 reject 必须在此接住：未捕获会沿 Promise 冒成整页
    // "页面加载出错"（本仓实证崩溃族）。给出用户可懂的补全提示并留日志。
    logger.error(t('fabricInspections.roll.validateFailed'), invalidFields);
    ElMessage.warning(t('fabricInspections.roll.formIncomplete'));
    return;
  }
  // 提交前守卫：与 rules 同口径（必填 + >0）。rules 通过后 TS 并不收窄类型，
  // 此处显式拒发异常值（校验被绕过属真缺陷），不做 ?? 兜底掩盖。
  const { warehouse_id, roll_length, roll_weight, roll_width, roll_gram_weight } = rollForm;
  if (
    !warehouse_id ||
    roll_length === undefined ||
    roll_length <= 0 ||
    roll_weight === undefined ||
    roll_weight <= 0 ||
    roll_width === undefined ||
    roll_width <= 0 ||
    roll_gram_weight === undefined ||
    roll_gram_weight <= 0
  ) {
    logger.error(t('fabricInspections.roll.formIncomplete'), { ...rollForm });
    ElMessage.warning(t('fabricInspections.roll.formIncomplete'));
    return;
  }
  rollSaving.value = true;
  try {
    await addFabricRoll(rollingId.value, {
      warehouse_id,
      roll_length,
      roll_weight,
      roll_width,
      roll_gram_weight,
    });
    msg.success('legacyNotice69');
    rollVisible.value = false;
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error((e as Error).message || t('common.message.operationFailed'));
  } finally {
    rollSaving.value = false;
  }
}

// ===== 成品布入库标签打印（rolled 态入口，权限码 pieces:print 见 constants/permissions.ts） =====
const labelVisible = ref(false);
const labelLoading = ref(false);
const labelPieces = ref<InventoryPieceRow[]>([]);
const labelDyeLotNo = ref('');
const printingPieceId = ref<number | null>(null);

/**
 * 打开标签清单：验布打卷产出的是染色匹（后端 build_piece_active_model
 * piece_type="dyed"，fabric_inspection_service.rs），按 dye_lot_no + piece_type=dyed
 * 下推 GET /inventory/pieces（词表值引自 api/inventory-transfer.ts::PIECE_TYPE，
 * 与 piece_domain_service.rs 逐字符相同）。
 * 后端列表无 inspection_id 过滤维度，清单范围=该缸号全部染色匹：其中委外收回/拆匹
 * 来源的匹三实测列为 NULL，打印会被后端 fail-closed 逐列点名拒绝——这是后端报告 §⑤
 * 声明的既有真实现状（后续"收回确认补录"另行立项），前端不预先隐藏也不掩饰提示。
 */
async function openPieceLabelDialog(row: FabricInspection) {
  const dyeLotNo = row.dye_lot_no;
  if (typeof dyeLotNo !== 'string' || dyeLotNo.trim() === '') {
    // rolled 验布单必有缸号（后端打卷前置校验），走到这里即契约异状：显式报错，不发空参查询
    logger.error(t('fabricInspections.label.noDyeLot'), row);
    ElMessage.warning(t('fabricInspections.label.noDyeLot'));
    return;
  }
  labelDyeLotNo.value = dyeLotNo;
  labelPieces.value = [];
  labelVisible.value = true;
  labelLoading.value = true;
  try {
    const res = await listInventoryPieces({
      dye_lot_no: dyeLotNo,
      piece_type: PIECE_TYPE.DYED,
      page: 1,
      page_size: 100,
    });
    // 后端返回 ApiResponse<PaginatedResponse>，列表键恒为 data.items；缺键即抛，
    // 不用 || [] 把契约漂移静默成"清单恒空"
    const items = res.data?.items;
    if (!Array.isArray(items)) {
      throw new Error(`GET /inventory/pieces 响应缺少 data.items 数组：${JSON.stringify(res)}`);
    }
    labelPieces.value = items;
  } catch (error) {
    logger.error(t('fabricInspections.label.loadFailed'), error);
    if (!isGlobalErrorShown(error)) ElMessage.error(t('fabricInspections.label.loadFailed'));
  } finally {
    labelLoading.value = false;
  }
}

/** 标签字段名称映射，键与打印设置里的可选字段一致。 */
const labelTexts = (): Record<LabelFieldKey, string> => ({
  piece_no: t('fabricInspections.label.pieceNo'),
  dye_lot_no: t('fabricInspections.label.dyeLotNo'),
  color_no: t('fabricInspections.label.colorNo'),
  length: t('fabricInspections.label.length'),
  weight: t('fabricInspections.label.weight'),
  width: t('fabricInspections.label.width'),
  gram_weight: t('fabricInspections.label.gramWeight'),
  barcode: t('fabricInspections.label.barcode'),
  warehouse_in_at: t('fabricInspections.label.warehouseInAt'),
});

/**
 * 打印单匹标签：安卓端按标签设置直出，桌面端下载后端 docx（不做批量，后端端点即单匹形状）。
 * 安卓端配了标签打印机时走蓝牙文本，未配置则按标签纸张与字段生成页面交系统打印。
 * 桌面端失败分支对齐后端 fail-closed 文案族（拒绝口径见 backend/src/services/print_service.rs::get_inventory_piece_label_print_data）：
 * - BUSINESS_ERROR：出参脱敏为固定文案，真实原因仅服务端日志——前端只陈述公开规则，
 *   不臆造后端原因（样布/非染色匹门控即此族）；
 * - VALIDATION_ERROR（缺维逐列点名）等可外显信封：message 本身即用户可读文案，原样展示；
 * - 信封不可解析（非 JSON 体/网络层失败）：通用失败文案并留 status/原始错误日志，
 *   绝不"解析失败当成功"或静默。
 */
async function onPrintPieceLabel(row: InventoryPieceRow) {
  printingPieceId.value = row.id;
  try {
    if (isAndroidClient()) {
      const title = t('fabricInspections.label.dialogTitle');
      const paper = loadLabelPaper();
      const fields = buildPieceLabelFields(row, labelTexts(), paper.fields);
      const target = labelPrintRoute('fabric_piece');
      if (resolvePrinterForTarget(target)) {
        const printed = await printLabelToBluetooth(title, fields, {
          target,
          paperWidthMm: paper.widthMm,
        });
        if (printed) {
          logger.info('[fabric-inspections] 标签已发送到蓝牙打印机', { pieceNo: row.piece_no });
        }
        return;
      }
      try {
        await printHtmlOnAndroid(buildPieceLabelHtml(title, fields, paper), title);
        msg.success('printSystemOpened');
        logger.info('[fabric-inspections] 标签已交系统打印', { pieceNo: row.piece_no });
      } catch (error) {
        const detail = error instanceof Error ? error.message : String(error);
        if (!isGlobalErrorShown(error))
          ElMessage.error(`${msg.translate('printSystemFailed')}，${detail}`);
      }
      return;
    }
    const blob = await printInventoryPieceLabelDocx(row.id);
    triggerBlobDownload(blob, `${row.piece_no}.docx`);
    // 后端已记 OperationType::Print 审计留痕；前端侧留成功回执日志（logger.info 仅开发态，
    // 可观测主链路在服务端审计，不双写假账）
    logger.info(t('fabricInspections.label.printSuccess'), { pieceNo: row.piece_no });
    ElMessage.success(t('fabricInspections.label.printSuccess'));
  } catch (e) {
    const status = (e as { response?: { status?: number } })?.response?.status;
    const envelope = await extractAppErrorEnvelope(e);
    if (envelope && envelope.code === 'BUSINESS_ERROR') {
      logger.error(t('fabricInspections.label.printBusinessRejected'), {
        pieceNo: row.piece_no,
        traceId: envelope.trace_id,
        status,
      });
      if (!isGlobalErrorShown(e))
        ElMessage.error(t('fabricInspections.label.printBusinessRejected'));
    } else if (envelope) {
      logger.error(envelope.message, {
        pieceNo: row.piece_no,
        code: envelope.code,
        traceId: envelope.trace_id,
        status,
        error: e,
      });
      if (!isGlobalErrorShown(e)) ElMessage.error(envelope.message);
    } else {
      logger.error(t('fabricInspections.label.printFailed'), {
        pieceNo: row.piece_no,
        status,
        error: e,
      });
      if (!isGlobalErrorShown(e)) ElMessage.error(t('fabricInspections.label.printFailed'));
    }
  } finally {
    printingPieceId.value = null;
  }
}

// ===== 疵点登记（createFabricDefect，inspecting 态） =====
const DEFECT_SEVERITY_LABEL_KEYS = {
  minor: 'fabricInspections.defectSeverity.minor',
  major: 'fabricInspections.defectSeverity.major',
  critical: 'fabricInspections.defectSeverity.critical',
} as const;

const defectTypeLabel = (code: unknown): string => {
  const key = fabricDefectLabelKey(typeof code === 'string' ? code : undefined);
  return key ? t(key) : String(code ?? '');
};

const selectedDefectMeta = computed(() => {
  const opt = FABRIC_DEFECT_OPTIONS.find(o => o.code === defectForm.defect_type);
  if (!opt) return null;
  return {
    points: opt.defaultPoints,
    severity: t(DEFECT_SEVERITY_LABEL_KEYS[opt.severity]),
    cut: t(
      opt.requiresCutDowngrade
        ? 'fabricInspections.defectCut.yes'
        : 'fabricInspections.defectCut.no'
    ),
  };
});

const defectVisible = ref(false);
const defectSaving = ref(false);
const defectTargetId = ref<number | null>(null);
const defectForm = reactive({
  defect_type: 'broken_end',
  position_yards: undefined as number | undefined,
  defect_length_inches: undefined as number | undefined,
  direction: '',
  is_hole: false,
  is_continuous: false,
  is_half_width: false,
  description: '',
});

function openDefect(row: FabricInspection) {
  defectTargetId.value = row.id;
  Object.assign(defectForm, {
    defect_type: 'broken_end',
    position_yards: undefined,
    defect_length_inches: undefined,
    direction: '',
    is_hole: false,
    is_continuous: false,
    is_half_width: false,
    description: '',
  });
  defectVisible.value = true;
}

async function onDefectSubmit() {
  if (!defectTargetId.value) {
    msg.warning('legacyNotice128');
    return;
  }
  if (
    !defectForm.defect_type ||
    defectForm.position_yards == null ||
    defectForm.defect_length_inches == null
  ) {
    msg.warning('legacyNotice110');
    return;
  }
  defectSaving.value = true;
  try {
    await createFabricDefect({
      inspection_id: defectTargetId.value,
      defect_type: defectForm.defect_type,
      position_yards: defectForm.position_yards,
      defect_length_inches: defectForm.defect_length_inches,
      direction: defectForm.direction || undefined,
      is_hole: defectForm.is_hole || undefined,
      is_continuous: defectForm.is_continuous || undefined,
      is_half_width: defectForm.is_half_width || undefined,
      description: defectForm.description || undefined,
    });
    msg.success('legacyNotice82');
    defectVisible.value = false;
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error((e as Error).message || t('common.message.operationFailed'));
  } finally {
    defectSaving.value = false;
  }
}

function onGrade(row: FabricInspection) {
  gradingId.value = row.id;
  gradingStatus.value = row.status;
  gradeForm.inspected_yards = undefined;
  gradeForm.qualification_rate = undefined;
  gradeForm.remarks = '';
  gradeVisible.value = true;
}

async function onGradeSubmit() {
  if (gradingId.value === null) return;
  if (!gradeForm.inspected_yards) {
    msg.warning('legacyNotice107');
    return;
  }
  saving.value = true;
  try {
    if (gradingStatus.value === 'pending') {
      await startFabricInspection(gradingId.value);
    }
    await gradeFabricInspection(gradingId.value, {
      inspected_yards: gradeForm.inspected_yards,
      qualification_rate: gradeForm.qualification_rate ?? undefined,
    });
    msg.success('legacyNotice49');
    gradeVisible.value = false;
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error(
        (e as { response?: { data?: { message?: string } } })?.response?.data?.message ?? '定级失败'
      );
  } finally {
    saving.value = false;
  }
}

async function onClose(row: FabricInspection) {
  try {
    await ElMessageBox.confirm(
      t('fabricInspections.procConfirm.closeConfirm'),
      t('fabricInspections.procConfirm.closeTitle')
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('fabricInspections.onClose', error);
  }
  try {
    await closeFabricInspection(row.id);
    msg.success('legacyNotice52');
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error(
        (e as { response?: { data?: { message?: string } } })?.response?.data?.message ??
          t('fabricInspections.procConfirm.closeFailed')
      );
  }
}

async function onDelete(row: FabricInspection) {
  try {
    await ElMessageBox.confirm(
      t('fabricInspections.procConfirm.deleteConfirm'),
      t('fabricInspections.procConfirm.deleteTitle')
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('fabricInspections.onDelete', error);
  }
  try {
    await deleteFabricInspection(row.id);
    msg.success('legacyNotice55');
    await load();
  } catch (e) {
    if (!isGlobalErrorShown(e))
      ElMessage.error(
        (e as { response?: { data?: { message?: string } } })?.response?.data?.message ?? '删除失败'
      );
  }
}

onMounted(() => {
  void load();
  void loadAuxData();
});
</script>

<style scoped>
.section-title {
  margin: 14px 0 8px;
  font-size: 14px;
}
.card-header-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
.scan-input {
  width: 220px;
  max-width: 100%;
}
.label-scope {
  margin: 0 0 10px;
  font-size: 14px;
  color: var(--bx-text-regular);
}
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.w-full {
  width: 100%;
}
</style>
