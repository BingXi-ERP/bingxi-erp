<template>
  <div class="color-card-list">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>{{ $t('colorCards.list.title') }}</span>
          <div>
            <el-button type="primary" :icon="Plus" @click="$router.push('/color-cards/create')">
              {{ $t('colorCards.list.create') }}
            </el-button>
            <el-button :icon="Box" @click="$router.push('/color-cards/list?workspace_tab=issues')">
              {{ $t('colorCards.list.issueManagement') }}
            </el-button>
          </div>
        </div>
      </template>

      <!-- 筛选 -->
      <el-form
        :inline="true"
        :model="filterForm"
        class="filter-form"
        :aria-label="$t('colorCards.filter.ariaLabel')"
      >
        <el-form-item :label="$t('colorCards.filter.cardType')">
          <el-select
            v-model="filterForm.card_type"
            :placeholder="$t('colorCards.filter.all')"
            clearable
            style="width: 140px"
          >
            <el-option
              v-for="value in cardTypeKeys"
              :key="value"
              :label="getCardTypeLabel(value)"
              :value="value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorCards.filter.season')">
          <el-select
            v-model="filterForm.season"
            :placeholder="$t('colorCards.filter.all')"
            clearable
            style="width: 140px"
          >
            <el-option
              v-for="value in seasonKeys"
              :key="value"
              :label="getSeasonLabel(value)"
              :value="value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorCards.filter.status')">
          <el-select
            v-model="filterForm.status"
            :placeholder="$t('colorCards.filter.all')"
            clearable
            style="width: 120px"
          >
            <el-option
              v-for="value in statusKeys"
              :key="value"
              :label="getStatusLabel(value)"
              :value="value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('colorCards.filter.keyword')">
          <el-input
            v-model="filterForm.keyword"
            :placeholder="$t('colorCards.filter.keywordPlaceholder')"
            clearable
            style="width: 180px"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :icon="Search" @click="handleSearch">{{
            $t('colorCards.filter.query')
          }}</el-button>
          <el-button :icon="Refresh" @click="handleReset">{{
            $t('colorCards.filter.reset')
          }}</el-button>
        </el-form-item>
      </el-form>

      <!-- 列表 -->
      <!-- 手机端：单列卡片，字段与动作与桌面表格等价 -->
      <section v-if="isPhone" v-loading="loading" class="ccard-mobile">
        <ul class="card-list" :aria-label="$t('colorCards.table.ariaLabel')">
          <li v-for="(row, index) in tableData" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ $t('colorCards.table.cardNo') }}</dt>
                <dd>{{ row.card_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.table.cardName') }}</dt>
                <dd>{{ row.card_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.table.type') }}</dt>
                <dd>{{ getCardTypeLabel(row.card_type) || row.card_type }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.filter.season') }}</dt>
                <dd>{{ row.season ? getSeasonLabel(row.season) || row.season : '-' }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.table.brand') }}</dt>
                <dd>{{ row.brand || '-' }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.table.totalColors') }}</dt>
                <dd>{{ row.total_colors }}</dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.table.status') }}</dt>
                <dd>
                  <el-tag :type="tagType(row.status)">
                    {{ getStatusLabel(row.status) }}
                  </el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ $t('colorCards.table.createdAt') }}</dt>
                <dd>{{ formatDate(row.created_at) }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="handleView(row)">
                {{ $t('colorCards.table.detail') }}
              </el-button>
              <el-button
                v-permission-detail="{ resource: 'color-cards', action: 'update' }"
                @click="handleEdit(row)"
              >
                {{ $t('colorCards.table.edit') }}
              </el-button>
              <el-button
                v-if="normalizeColorCardStatus(row.status) === DRAFT"
                type="danger"
                @click="handleArchive(row)"
              >
                {{ $t('colorCards.table.archive') }}
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="loading"
        :data="tableData"
        border
        stripe
        :aria-label="$t('colorCards.table.ariaLabel')"
      >
        <el-table-column
          prop="card_no"
          :label="$t('colorCards.table.cardNo')"
          width="160"
          show-overflow-tooltip
        />
        <el-table-column
          prop="card_name"
          :label="$t('colorCards.table.cardName')"
          min-width="180"
          show-overflow-tooltip
        />
        <el-table-column :label="$t('colorCards.table.type')" width="120">
          <template #default="{ row }">
            {{ getCardTypeLabel(row.card_type) || row.card_type }}
          </template>
        </el-table-column>
        <el-table-column :label="$t('colorCards.filter.season')" width="120">
          <template #default="{ row }">
            {{ row.season ? getSeasonLabel(row.season) || row.season : '-' }}
          </template>
        </el-table-column>
        <el-table-column :label="$t('colorCards.table.brand')" width="120">
          <template #default="{ row }">{{ row.brand || '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="total_colors"
          :label="$t('colorCards.table.totalColors')"
          width="80"
          align="center"
        />
        <el-table-column :label="$t('colorCards.table.status')" width="120">
          <template #default="{ row }">
            <el-tag :type="tagType(row.status)">
              {{ getStatusLabel(row.status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="created_at"
          :label="$t('colorCards.table.createdAt')"
          width="160"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ formatDate(row.created_at) }}</template>
        </el-table-column>
        <el-table-column :label="$t('colorCards.table.operation')" width="240" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="handleView(row)">{{
              $t('colorCards.table.detail')
            }}</el-button>
            <!-- 编辑入口与后端更新端点的状态门同源，只有草稿态色卡可改卡面信息，
                 非草稿态不渲染入口，避免留下点了必被"当前状态不允许此操作"拒掉的假可用。
                 权限键取后端按 URL 派生且已在资源册内登记的 color-cards 更新键，
                 由 v-permission-detail 判定，未持该键的角色不渲染本入口 -->
            <el-button
              v-if="normalizeColorCardStatus(row.status) === DRAFT"
              v-permission-detail="{ resource: 'color-cards', action: 'update' }"
              link
              type="primary"
              @click="handleEdit(row)"
              >{{ $t('colorCards.table.edit') }}</el-button
            >
            <el-button
              v-if="normalizeColorCardStatus(row.status) === DRAFT"
              link
              type="danger"
              @click="handleArchive(row)"
              >{{ $t('colorCards.table.archive') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>

      <!-- 分页 -->
      <div class="pagination-wrapper">
        <el-pagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :total="total"
          :page-sizes="[10, 20, 50, 100]"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="$t('colorCards.table.paginationAriaLabel')"
          @size-change="handleSizeChange"
          @current-change="handleCurrentChange"
        />
      </div>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { reactive, computed } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Plus, Search, Refresh, Box } from '@element-plus/icons-vue';
import {
  archiveColorCard,
  COLOR_CARD_TYPE,
  SEASON_LABELS,
  type ColorCardListItem,
} from '@/api/color-card';
import { useTableApi } from '@/composables/useTableApi';
import {
  colorCardStatusLabelKey,
  colorCardStatusTagType,
  COLOR_CARD_STATUS_TOKENS,
  normalizeColorCardStatus,
  type ColorCardStatusToken,
  type ColorCardTagType,
} from '@/utils/color-card-status';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const router = useRouter();

// 枚举键（响应式：随语言切换自动更新标签），状态单一词表在 utils/color-card-status.ts
const cardTypeKeys = Object.keys(COLOR_CARD_TYPE);
const statusKeys = COLOR_CARD_STATUS_TOKENS;
const seasonKeys = Object.keys(SEASON_LABELS);

// 状态码 → 本地化标签（响应式）
const getCardTypeLabel = (key: string) => t(`colorCards.cardType.${key}`);
const getSeasonLabel = (key: string) => t(`colorCards.season.${key}`);
const getStatusLabel = (key: string) => {
  const labelKey = colorCardStatusLabelKey(key);
  return labelKey ? t(labelKey) : '';
};

// 行内入口的状态门 token 锁定在色卡权威状态表的键上（键集与后端色卡状态
// CHECK 约束全集同源，值为标签），拼错即编译期红，不再往模板里散写第二套状态字面量
const DRAFT: ColorCardStatusToken = 'draft';

// ：接入 useTableApi，消除手写 tableData/total/loading/filterForm.page/page_size + loadData 重复
// useTableApi 自动管理分页状态、数据加载，自动 watch page/pageSize 变化触发重载
const {
  data: tableData,
  loading,
  page,
  pageSize,
  total,
  refresh: loadData,
  setQueryParam,
} = useTableApi<ColorCardListItem>({
  url: '/color-cards',
  listKey: 'items',
  onError: (err: unknown) => {
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(t('colorCards.message.loadListFailed'));
    }
  },
});

const filterForm = reactive({
  card_type: '',
  season: '',
  status: '',
  keyword: '',
});

// ：同步筛选条件到 useTableApi.queryParams 并刷新
// useTableApi 自动 watch page/pageSize 变化触发重载，无需手动 loadData
const syncQueryParams = () => {
  setQueryParam('card_type', filterForm.card_type || undefined);
  setQueryParam('season', filterForm.season || undefined);
  setQueryParam('status', filterForm.status || undefined);
  setQueryParam('keyword', filterForm.keyword || undefined);
};

const handleSearch = () => {
  syncQueryParams();
  page.value = 1;
  loadData();
};

const handleReset = () => {
  filterForm.card_type = '';
  filterForm.season = '';
  filterForm.status = '';
  filterForm.keyword = '';
  syncQueryParams();
  page.value = 1;
  loadData();
};

// 分页（useTableApi 自动 watch page/pageSize 变化触发重载）
const handleSizeChange = (s: number) => {
  pageSize.value = s;
  page.value = 1;
};

const handleCurrentChange = (p: number) => {
  page.value = p;
};

const handleView = (row: ColorCardListItem) => {
  router.push(`/color-cards/detail/${row.id}`);
};

// 编辑入口把编辑意图交给详情页的 edit 参数，详情页读到该参数才进编辑态，
// 与 handleView 的差别只在这一个参数，进入编辑态后详情页回显库里真值并可改卡面信息
const handleEdit = (row: ColorCardListItem) => {
  router.push(`/color-cards/detail/${row.id}?edit=1`);
};

const handleArchive = async (row: ColorCardListItem) => {
  try {
    await ElMessageBox.confirm(
      t('colorCards.message.archiveConfirm', { name: row.card_name }),
      t('colorCards.message.archiveConfirmTitle'),
      {
        type: 'warning',
      }
    );
    await archiveColorCard(row.id);
    ElMessage.success(t('colorCards.message.archiveSuccess'));
    loadData();
  } catch (e: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (e: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(e))
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          t('colorCards.message.archiveFailed') +
            ': ' +
            (e instanceof Error ? e.message : String(e))
        );
      }
  }
};

const formatDate = (s: string) => {
  if (!s) return '-';
  return new Date(s).toLocaleString('zh-CN');
};

/** 根据色卡状态返回对应的 el-tag 类型（与详情页共用同一映射） */
const tagType = (status: string): ColorCardTagType => colorCardStatusTagType(status);

// ：useTableApi 构造时自动初始加载，无需 onMounted 调用 loadData
</script>

<style scoped>
.color-card-list {
  padding: 16px;
}
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.filter-form {
  margin-bottom: 16px;
}
.pagination-wrapper {
  margin-top: 16px;
  text-align: right;
}

.ccard-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.ccard-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.ccard-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.ccard-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.ccard-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.ccard-mobile .field-emphasis dd {
  font-weight: 500;
}

.ccard-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.ccard-mobile .card-actions .el-button {
  margin: 0;
}
</style>
