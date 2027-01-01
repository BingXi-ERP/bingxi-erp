<script lang="ts">
export interface MaterialItemRow {
  material_code: string;
  material_name: string;
  concentration: string;
  amount: string;
  unit: string;
  category: string;
  errors: Partial<Record<keyof Omit<MaterialItemRow, 'errors'>, string>>;
}

export function createMaterialItemRow(): MaterialItemRow {
  return {
    material_code: '',
    material_name: '',
    concentration: '',
    amount: '',
    unit: '',
    category: '',
    errors: {},
  };
}

export function mapMaterialRows(
  rows: MaterialItemRow[],
  withConcentration: boolean
): Array<{
  material_code: string;
  material_name: string;
  concentration?: number;
  unit: string;
  amount: number;
  category: string;
}> {
  return rows.map(row => {
    const item: {
      material_code: string;
      material_name: string;
      concentration?: number;
      unit: string;
      amount: number;
      category: string;
    } = {
      material_code: row.material_code.trim(),
      material_name: row.material_name.trim(),
      unit: row.unit.trim(),
      amount: Number(row.amount),
      category: row.category.trim(),
    };
    if (withConcentration) item.concentration = Number(row.concentration);
    return item;
  });
}
</script>

<template>
  <div class="material-items-editor">
    <div class="material-items-toolbar">
      <el-button size="small" @click="addRow">{{
        t('productionRecipes.materialItems.addRow')
      }}</el-button>
      <el-button size="small" @click="copyRow">{{
        t('productionRecipes.materialItems.copyRow')
      }}</el-button>
      <span class="material-items-hint">{{ t('productionRecipes.materialItems.pasteHint') }}</span>
    </div>
    <el-table
      :data="rows"
      border
      size="small"
      class="material-items-table"
      :aria-label="t('productionRecipes.materialItems.aria')"
    >
      <el-table-column type="index" label="#" width="48" align="center" />
      <el-table-column :label="t('productionRecipes.materialItems.materialCode')" min-width="130">
        <template #default="{ row, $index }">
          <el-input
            v-model="row.material_code"
            :class="{ 'is-invalid': row.errors.material_code }"
            @input="row.errors.material_code = ''"
            @paste="onPaste($event, $index)"
          />
          <div v-if="row.errors.material_code" class="material-items-error">
            {{ row.errors.material_code }}
          </div>
        </template>
      </el-table-column>
      <el-table-column :label="t('productionRecipes.materialItems.materialName')" min-width="130">
        <template #default="{ row, $index }">
          <el-input
            v-model="row.material_name"
            :class="{ 'is-invalid': row.errors.material_name }"
            @input="row.errors.material_name = ''"
            @paste="onPaste($event, $index)"
          />
          <div v-if="row.errors.material_name" class="material-items-error">
            {{ row.errors.material_name }}
          </div>
        </template>
      </el-table-column>
      <el-table-column
        v-if="showConcentration"
        :label="t('productionRecipes.materialItems.concentration')"
        min-width="110"
      >
        <template #default="{ row, $index }">
          <el-input
            v-model="row.concentration"
            inputmode="decimal"
            :class="{ 'is-invalid': row.errors.concentration }"
            @input="row.errors.concentration = ''"
            @paste="onPaste($event, $index)"
          />
          <div v-if="row.errors.concentration" class="material-items-error">
            {{ row.errors.concentration }}
          </div>
        </template>
      </el-table-column>
      <el-table-column :label="t('productionRecipes.materialItems.amount')" min-width="100">
        <template #default="{ row, $index }">
          <el-input
            v-model="row.amount"
            inputmode="decimal"
            :class="{ 'is-invalid': row.errors.amount }"
            @input="row.errors.amount = ''"
            @paste="onPaste($event, $index)"
          />
          <div v-if="row.errors.amount" class="material-items-error">
            {{ row.errors.amount }}
          </div>
        </template>
      </el-table-column>
      <el-table-column :label="t('productionRecipes.materialItems.unit')" min-width="90">
        <template #default="{ row, $index }">
          <el-input
            v-model="row.unit"
            :class="{ 'is-invalid': row.errors.unit }"
            @input="row.errors.unit = ''"
            @paste="onPaste($event, $index)"
          />
          <div v-if="row.errors.unit" class="material-items-error">
            {{ row.errors.unit }}
          </div>
        </template>
      </el-table-column>
      <el-table-column :label="t('productionRecipes.materialItems.category')" min-width="110">
        <template #default="{ row, $index }">
          <el-input
            v-model="row.category"
            :class="{ 'is-invalid': row.errors.category }"
            @input="row.errors.category = ''"
            @paste="onPaste($event, $index)"
          />
          <div v-if="row.errors.category" class="material-items-error">
            {{ row.errors.category }}
          </div>
        </template>
      </el-table-column>
      <el-table-column
        :label="t('productionRecipes.materialItems.operation')"
        width="76"
        align="center"
      >
        <template #default="{ $index }">
          <el-button link type="danger" size="small" @click="removeRow($index)">
            {{ t('productionRecipes.materialItems.deleteRow') }}
          </el-button>
        </template>
      </el-table-column>
    </el-table>
    <div v-if="generalError" class="material-items-error">{{ generalError }}</div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { logger } from '@/utils/logger';

const props = withDefaults(
  defineProps<{
    rows: MaterialItemRow[];
    showConcentration?: boolean;
  }>(),
  { showConcentration: false }
);

const emit = defineEmits<{
  'update:rows': [rows: MaterialItemRow[]];
}>();

const { t } = useI18n({ useScope: 'global' });
const generalError = ref('');

const FIELD_KEYS = {
  material_code: 'productionRecipes.materialItems.materialCode',
  material_name: 'productionRecipes.materialItems.materialName',
  concentration: 'productionRecipes.materialItems.concentration',
  amount: 'productionRecipes.materialItems.amount',
  unit: 'productionRecipes.materialItems.unit',
  category: 'productionRecipes.materialItems.category',
} as const;

type FieldKey = keyof typeof FIELD_KEYS;

const addRow = () => {
  generalError.value = '';
  emit('update:rows', [...props.rows, createMaterialItemRow()]);
};

const copyRow = () => {
  generalError.value = '';
  const last = props.rows[props.rows.length - 1];
  const copy = last
    ? {
        material_code: last.material_code,
        material_name: last.material_name,
        concentration: last.concentration,
        amount: last.amount,
        unit: last.unit,
        category: last.category,
        errors: {},
      }
    : createMaterialItemRow();
  emit('update:rows', [...props.rows, copy]);
};

const removeRow = (index: number) => {
  generalError.value = '';
  const next = props.rows.filter((_, i) => i !== index);
  emit('update:rows', next.length ? next : [createMaterialItemRow()]);
};

const pasteColumns: FieldKey[] = props.showConcentration
  ? ['material_code', 'material_name', 'concentration', 'amount', 'unit', 'category']
  : ['material_code', 'material_name', 'amount', 'unit', 'category'];

const onPaste = (event: ClipboardEvent, startIndex: number) => {
  const text = event.clipboardData?.getData('text');
  if (!text) return;
  const lines = text
    .replace(/\r\n/g, '\n')
    .split('\n')
    .filter(line => line.trim() !== '');
  if (lines.length === 0) return;
  const parsed = lines.map(line =>
    (line.includes('\t') ? line.split('\t') : line.split(',')).map(cell => cell.trim())
  );
  if (parsed.length === 1 && parsed[0].length === 1) return;
  event.preventDefault();
  generalError.value = '';
  const next = props.rows.map(row => ({
    ...row,
    errors: {} as MaterialItemRow['errors'],
  }));
  parsed.forEach((cells, offset) => {
    const index = startIndex + offset;
    while (next.length <= index) next.push(createMaterialItemRow());
    pasteColumns.forEach((field, col) => {
      if (cells[col] !== undefined) next[index][field] = cells[col];
    });
  });
  emit('update:rows', next);
  logger.info('[MaterialItemsTable] pasted rows', parsed.length);
};

const validate = (): boolean => {
  generalError.value = '';
  if (!props.rows.length) {
    generalError.value = t('productionRecipes.materialItems.atLeastOneRow');
    return false;
  }
  let valid = true;
  props.rows.forEach((row, index) => {
    row.errors = {};
    const fields: FieldKey[] = props.showConcentration
      ? ['material_code', 'material_name', 'concentration', 'amount', 'unit', 'category']
      : ['material_code', 'material_name', 'amount', 'unit', 'category'];
    for (const field of fields) {
      const value = String(row[field] ?? '').trim();
      const label = t(FIELD_KEYS[field]);
      if (!value) {
        row.errors[field] = t('productionRecipes.materialItems.rowRequired', {
          row: index + 1,
          field: label,
        });
        valid = false;
        continue;
      }
      if (field === 'amount' || (field === 'concentration' && props.showConcentration)) {
        if (!Number.isFinite(Number(value)) || Number(value) < 0) {
          row.errors[field] = t('productionRecipes.materialItems.rowInvalidNumber', {
            row: index + 1,
            field: label,
          });
          valid = false;
        }
      }
    }
  });
  return valid;
};

defineExpose({ validate });
</script>

<style scoped>
.material-items-editor {
  width: 100%;
}
.material-items-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.material-items-hint {
  font-size: 12px;
  color: var(--el-text-color-secondary);
}
.material-items-table {
  width: 100%;
}
.material-items-table :deep(.el-input.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}
.material-items-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
</style>
