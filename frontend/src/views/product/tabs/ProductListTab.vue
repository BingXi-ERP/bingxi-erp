<!--
  ProductListTab.vue - 产品列表 Tab
  来源：原 product/index.vue 中 列表/统计/过滤内容
  拆分日期：2026-06-15 B3-4
  D05  Group B：接入 useI18n
-->
<template>
  <div class="product-list">
    <el-row :gutter="20" class="stats-row">
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card">
          <div class="stat-content">
            <div class="stat-icon total-icon">
              <el-icon><Goods /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('product.productListTab.statTotalProducts') }}</div>
              <div class="stat-value">{{ stats.totalProducts }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card highlight">
          <div class="stat-content">
            <div class="stat-icon active-icon">
              <el-icon><CircleCheck /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('product.productListTab.statActiveProducts') }}</div>
              <div class="stat-value">{{ stats.activeProducts }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card
          shadow="hover"
          class="stat-card warning"
          style="cursor: pointer"
          @click="emit('openCategory')"
        >
          <div class="stat-content">
            <div class="stat-icon category-icon">
              <el-icon><Collection /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('product.productListTab.statTotalCategories') }}</div>
              <div class="stat-value">{{ stats.totalCategories }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card">
          <div class="stat-content">
            <div class="stat-icon price-icon">
              <el-icon><Money /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('product.productListTab.statAvgPrice') }}</div>
              <div class="stat-value">{{ formatCurrency(stats.avgPrice) }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <el-card shadow="hover" class="filter-card">
      <el-form
        :inline="true"
        :model="queryParams"
        class="filter-form"
        :aria-label="t('product.productListTab.filterAriaLabel')"
      >
        <el-form-item :label="t('product.productListTab.labelKeyword')">
          <el-input
            v-model="queryParams.keyword"
            :placeholder="t('product.productListTab.placeholderKeyword')"
            clearable
          />
        </el-form-item>
        <el-form-item :label="t('product.productListTab.labelCategory')">
          <el-cascader
            v-model="queryParams.category_id"
            :options="categoryTree"
            :props="{ checkStrictly: true, emitPath: false }"
            :placeholder="t('product.productListTab.placeholderCategory')"
            clearable
          />
        </el-form-item>
        <el-form-item :label="t('product.productListTab.labelStatus')">
          <el-select
            v-model="queryParams.status"
            :placeholder="t('product.productListTab.placeholderStatus')"
            clearable
          >
            <el-option :label="t('product.productListTab.statusActive')" value="active" />
            <el-option :label="t('product.productListTab.statusInactive')" value="inactive" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleQuery">{{
            t('product.productListTab.buttonSearch')
          }}</el-button>
          <el-button @click="handleReset">{{ t('product.productListTab.buttonReset') }}</el-button>
          <!-- P2-10 修复（ v1 复审）：补齐 v-permission 按钮权限 -->
          <el-button
            v-permission="PERMISSIONS.PRODUCT_CREATE"
            type="primary"
            @click="emit('openForm', 'create', null)"
          >
            <el-icon><Plus /></el-icon>{{ t('product.productListTab.buttonCreate') }}
          </el-button>
          <el-button @click="emit('openImport')">
            <el-icon><Upload /></el-icon>{{ t('product.productListTab.buttonImport') }}
          </el-button>
          <el-button @click="openBatchProduct('create')">
            {{ t('product.productListTab.batchProductTitle') }}
          </el-button>
          <!-- 产品属敏感导出，只能发起审批申请；无申请权限的角色不渲染该入口 -->
          <el-button v-permission="'export-approvals:create'" @click="openExportDialog">
            <el-icon><Download /></el-icon>{{ t('common.export') }}
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="hover" class="table-card">
      <!-- 手机卡片（<768 与 BPM 审批手机卡片同断点同范式） -->
      <section v-if="isPhone" v-loading="loading" class="product-mobile">
        <ul class="product-list" :aria-label="t('product.productListTab.mobileCardAriaLabel')">
          <li v-for="row in products" :key="row.id" class="product-card">
            <dl class="product-fields">
              <div class="product-number">
                <dt>{{ t('product.productListTab.colProductCode') }}</dt>
                <dd>{{ row.product_code }}</dd>
              </div>
              <div>
                <dt>{{ t('product.productListTab.colProductName') }}</dt>
                <dd>{{ row.product_name }}</dd>
              </div>
              <div>
                <dt>{{ t('product.productListTab.colCategory') }}</dt>
                <dd>
                  <el-tag v-if="row.category_name" type="info" size="small">{{
                    row.category_name
                  }}</el-tag>
                  <span v-else>-</span>
                </dd>
              </div>
              <div>
                <dt>{{ t('product.productListTab.colSpecification') }}</dt>
                <dd>{{ row.specification || '-' }}</dd>
              </div>
              <div>
                <dt>{{ t('product.productListTab.colPrice') }}</dt>
                <dd>
                  {{
                    row.price !== null && row.price !== undefined ? formatCurrency(row.price) : '-'
                  }}
                </dd>
              </div>
              <div>
                <dt>{{ t('product.productListTab.colStatus') }}</dt>
                <dd>
                  <el-tag :type="row.is_active ? 'success' : 'info'" size="small">
                    {{
                      row.is_active
                        ? t('product.productListTab.statusActive')
                        : t('product.productListTab.statusInactive')
                    }}
                  </el-tag>
                </dd>
              </div>
            </dl>
            <div class="product-actions">
              <el-button type="primary" @click="emit('openForm', 'view', row)">{{
                t('product.productListTab.buttonDetail')
              }}</el-button>
              <el-button type="primary" @click="emit('openForm', 'edit', row)">{{
                t('product.productListTab.buttonEdit')
              }}</el-button>
              <el-button type="warning" @click="openColorDialog(row)">{{
                t('product.productListTab.buttonColors')
              }}</el-button>
              <el-button type="danger" @click="handleDelete(row)">{{
                t('product.productListTab.buttonDelete')
              }}</el-button>
            </div>
          </li>
        </ul>
        <ElEmpty
          v-if="!loading && products.length === 0"
          :description="t('components.v2Table.empty')"
        />
        <ElPagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50]"
          :total="total"
          layout="total, sizes, prev, next"
          :aria-label="t('product.productListTab.paginationAriaLabel')"
          @size-change="handleSizeChange"
          @current-change="handlePageChange"
        />
      </section>
      <el-table
        v-else
        v-loading="loading"
        :data="products"
        stripe
        :aria-label="t('product.productListTab.tableAriaLabel')"
        @selection-change="handleSelectionChange"
        @sort-change="handleSortChange"
      >
        <el-table-column type="selection" width="45" align="center" />
        <el-table-column
          prop="product_code"
          :label="t('product.productListTab.colProductCode')"
          width="140"
          fixed
          sortable="custom"
        />
        <el-table-column
          prop="product_name"
          :label="t('product.productListTab.colProductName')"
          min-width="180"
          fixed
          sortable="custom"
        />
        <el-table-column
          prop="category_name"
          :label="t('product.productListTab.colCategory')"
          width="120"
        >
          <template #default="{ row }">
            <el-tag v-if="row.category_name" type="info" size="small">{{
              row.category_name
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="specification"
          :label="t('product.productListTab.colSpecification')"
          width="120"
          show-overflow-tooltip
        />
        <el-table-column prop="unit" :label="t('product.productListTab.colUnit')" width="80" />
        <el-table-column
          prop="price"
          :label="t('product.productListTab.colPrice')"
          width="100"
          align="right"
          sortable="custom"
        >
          <template #default="{ row }">
            <span v-if="row.price !== null && row.price !== undefined">
              {{ formatCurrency(row.price) }}
            </span>
            <span v-else>-</span>
          </template>
        </el-table-column>
        <el-table-column
          prop="cost_price"
          :label="t('product.productListTab.colCostPrice')"
          width="100"
          align="right"
          sortable="custom"
        >
          <template #default="{ row }">
            <span v-if="row.cost_price">{{ formatCurrency(row.cost_price) }}</span>
            <span v-else>-</span>
          </template>
        </el-table-column>
        <el-table-column
          prop="barcode"
          :label="t('product.productListTab.colBarcode')"
          width="140"
        />
        <el-table-column
          prop="is_active"
          :label="t('product.productListTab.colStatus')"
          width="100"
        >
          <template #default="{ row }">
            <el-tag :type="row.is_active ? 'success' : 'info'" size="small">
              {{
                row.is_active
                  ? t('product.productListTab.statusActive')
                  : t('product.productListTab.statusInactive')
              }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('product.productListTab.colActions')" width="260" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="emit('openForm', 'view', row)">{{
              t('product.productListTab.buttonDetail')
            }}</el-button>
            <el-button type="primary" link size="small" @click="emit('openForm', 'edit', row)">{{
              t('product.productListTab.buttonEdit')
            }}</el-button>
            <el-button type="warning" link size="small" @click="openColorDialog(row)">
              {{ t('product.productListTab.buttonColors') }}
            </el-button>
            <el-button type="danger" link size="small" @click="handleDelete(row)">{{
              t('product.productListTab.buttonDelete')
            }}</el-button>
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-wrapper">
        <el-button v-if="selectedIds.length" type="danger" size="small" @click="handleBatchDelete">
          {{ t('product.productListTab.buttonBatchDelete') }}（{{ selectedIds.length }}）
        </el-button>
        <el-pagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="t('product.productListTab.paginationAriaLabel')"
          @size-change="handleSizeChange"
          @current-change="handlePageChange"
        />
      </div>
    </el-card>

    <!-- 产品色号管理对话框（createProductColor/updateProductColor/deleteProductColor/batchCreateProductColors） -->
    <el-dialog
      v-model="colorDialogVisible"
      :title="`${t('product.productListTab.buttonColors')} - ${colorProduct?.product_name || ''}`"
      width="920"
    >
      <el-form :model="colorForm" :inline="true" class="color-form">
        <el-form-item :label="t('product.productListTab.colColorNo')">
          <el-input v-model="colorForm.color_no" style="width: 140px" />
        </el-form-item>
        <el-form-item :label="t('product.productListTab.colColorName')">
          <el-input v-model="colorForm.color_name" style="width: 160px" />
        </el-form-item>
        <el-form-item :label="t('product.productListTab.colColorExtraCost')">
          <!-- 数值录入用纯文本输入框（全项目禁加减步进控件），范围与精度由提交前校验点名拒绝 -->
          <el-input v-model="colorForm.extra_cost" style="width: 140px" />
        </el-form-item>
        <el-form-item :label="t('product.productListTab.colColorFastness')">
          <!-- 色牢度等级词表与后端 color_fastness 同源（GB 18401 九档，含半级），留空即未考核 -->
          <el-select
            v-model="colorForm.color_fastness_grade"
            clearable
            :placeholder="t('product.productListTab.placeholderColorFastness')"
            style="width: 140px"
          >
            <el-option
              v-for="grade in COLOR_FASTNESS_GRADE_VALUES"
              :key="grade"
              :label="grade"
              :value="grade"
            />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="colorSubmitting" @click="submitColor">
            {{
              colorEditingId
                ? t('product.productListTab.buttonSave')
                : t('product.productListTab.buttonAdd')
            }}
          </el-button>
          <el-button v-if="colorEditingId" @click="colorEditingId = null">
            {{ t('common.cancel') }}
          </el-button>
        </el-form-item>
      </el-form>

      <el-table :data="colorRows" border size="small" max-height="260">
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column
          prop="color_no"
          :label="t('product.productListTab.colColorNo')"
          width="120"
        />
        <el-table-column
          prop="color_name"
          :label="t('product.productListTab.colColorName')"
          min-width="120"
        />
        <el-table-column
          prop="color_fastness_grade"
          :label="t('product.productListTab.colColorFastness')"
          width="110"
        />
        <el-table-column
          :label="t('product.productListTab.colOperation')"
          width="140"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button link type="primary" size="small" @click="editColor(row)">{{
              t('product.productListTab.buttonEdit')
            }}</el-button>
            <el-button link type="danger" size="small" @click="handleDeleteColor(row)">{{
              t('product.productListTab.buttonDelete')
            }}</el-button>
          </template>
        </el-table-column>
      </el-table>

      <div class="batch-color-editor">
        <div class="batch-color-toolbar">
          <el-button size="small" @click="addBatchColorRow">{{
            t('product.productListTab.batchColorAddRow')
          }}</el-button>
          <el-button size="small" @click="duplicateBatchColorRow">{{
            t('product.productListTab.batchColorCopyRow')
          }}</el-button>
          <span class="batch-color-hint">{{
            t('product.productListTab.batchColorPasteHint')
          }}</span>
        </div>
        <el-table
          :data="batchColorRows"
          border
          size="small"
          class="batch-color-table"
          :aria-label="t('product.productListTab.batchColorTableAria')"
        >
          <el-table-column type="index" label="#" width="48" align="center" />
          <el-table-column :label="t('product.productListTab.colColorNo')" min-width="140">
            <template #default="{ row, $index }">
              <el-input
                v-model="row.color_no"
                :class="{ 'is-invalid': row.colorNoError }"
                :placeholder="t('product.productListTab.colColorNo')"
                @paste="onBatchColorPaste($event, $index)"
                @input="row.colorNoError = ''"
              />
              <div v-if="row.colorNoError" class="batch-color-error">
                {{ row.colorNoError }}
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('product.productListTab.colColorName')" min-width="140">
            <template #default="{ row }">
              <el-input
                v-model="row.color_name"
                :class="{ 'is-invalid': row.colorNameError }"
                :placeholder="t('product.productListTab.colColorName')"
                @input="row.colorNameError = ''"
              />
              <div v-if="row.colorNameError" class="batch-color-error">
                {{ row.colorNameError }}
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('product.productListTab.colColorExtraCost')" min-width="130">
            <template #default="{ row }">
              <el-input
                v-model="row.extra_cost"
                :class="{ 'is-invalid': row.extraCostError }"
                inputmode="decimal"
                @input="row.extraCostError = ''"
              />
              <div v-if="row.extraCostError" class="batch-color-error">
                {{ row.extraCostError }}
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="t('product.productListTab.colColorFastness')" min-width="130">
            <template #default="{ row }">
              <el-select
                v-model="row.color_fastness_grade"
                clearable
                :placeholder="t('product.productListTab.placeholderColorFastness')"
                style="width: 100%"
              >
                <el-option
                  v-for="grade in COLOR_FASTNESS_GRADE_VALUES"
                  :key="grade"
                  :label="grade"
                  :value="grade"
                />
              </el-select>
            </template>
          </el-table-column>
          <el-table-column
            :label="t('product.productListTab.colOperation')"
            width="90"
            align="center"
          >
            <template #default="{ $index }">
              <el-button
                link
                type="danger"
                size="small"
                :disabled="batchColorRows.length === 1"
                @click="removeBatchColorRow($index)"
                >{{ t('common.delete') }}</el-button
              >
            </template>
          </el-table-column>
        </el-table>
        <div class="batch-color-actions">
          <el-button type="primary" plain :loading="batchColorSaving" @click="handleBatchColors">
            {{ t('product.productListTab.buttonBatchColors') }}
          </el-button>
        </div>
      </div>
    </el-dialog>

    <!-- 批量维护产品（batchCreateProducts / batchUpdateProducts） -->
    <el-dialog
      v-model="batchProductVisible"
      :title="t('product.productListTab.batchProductTitle')"
      width="780"
    >
      <el-radio-group v-model="batchProductMode" style="margin-bottom: 8px">
        <el-radio value="create">{{ t('product.productListTab.batchProductCreate') }}</el-radio>
        <el-radio value="update">{{ t('product.productListTab.batchProductUpdate') }}</el-radio>
      </el-radio-group>
      <div class="batch-toolbar">
        <el-button size="small" @click="addProductBatchRow">{{
          t('product.productListTab.batchProductAddRow')
        }}</el-button>
        <el-button size="small" @click="copyProductBatchRow">{{
          t('product.productListTab.batchProductCopyRow')
        }}</el-button>
        <span class="batch-hint">{{ t('product.productListTab.batchProductPasteHint') }}</span>
      </div>
      <el-table
        :data="productBatchRows"
        border
        size="small"
        class="batch-product-table"
        :aria-label="t('product.productListTab.batchProductAria')"
      >
        <el-table-column type="index" label="#" width="48" align="center" />
        <el-table-column
          v-if="batchProductMode === 'update'"
          :label="t('product.productListTab.batchProductId')"
          min-width="100"
        >
          <template #default="{ row }">
            <el-input
              v-model="row.id"
              inputmode="numeric"
              :class="{ 'is-invalid': row.errors.id }"
              @input="row.errors.id = ''"
            />
            <div v-if="row.errors.id" class="batch-row-error">
              {{ row.errors.id }}
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="t('product.productListTab.batchProductCode')" min-width="130">
          <template #default="{ row }">
            <el-input
              v-model="row.product_code"
              :class="{ 'is-invalid': row.errors.product_code }"
              @input="row.errors.product_code = ''"
            />
            <div v-if="row.errors.product_code" class="batch-row-error">
              {{ row.errors.product_code }}
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="t('product.productListTab.batchProductName')" min-width="130">
          <template #default="{ row }">
            <el-input
              v-model="row.product_name"
              :class="{ 'is-invalid': row.errors.product_name }"
              @input="row.errors.product_name = ''"
            />
            <div v-if="row.errors.product_name" class="batch-row-error">
              {{ row.errors.product_name }}
            </div>
          </template>
        </el-table-column>
        <el-table-column :label="t('product.productListTab.batchProductPrice')" min-width="110">
          <template #default="{ row }">
            <el-input v-model="row.price" inputmode="decimal" />
          </template>
        </el-table-column>
        <el-table-column :label="t('product.productListTab.batchProductUnit')" min-width="90">
          <template #default="{ row }">
            <el-input v-model="row.unit" />
          </template>
        </el-table-column>
        <el-table-column
          :label="t('product.productListTab.batchProductOperation')"
          width="76"
          align="center"
        >
          <template #default="{ $index }">
            <el-button link type="danger" size="small" @click="removeProductBatchRow($index)">
              {{ t('product.productListTab.batchProductDeleteRow') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
      <div v-if="productBatchGeneralError" class="batch-row-error">
        {{ productBatchGeneralError }}
      </div>
      <template #footer>
        <el-button @click="batchProductVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="batchProductSaving" @click="handleBatchProduct">
          {{ t('common.confirm') }}
        </el-button>
      </template>
    </el-dialog>

    <!-- 产品导出申请（敏感导出：先申请审批，通过后凭一次性令牌下载） -->
    <el-dialog
      v-model="exportDialogVisible"
      :title="t('product.productListTab.exportRequestTitle')"
      width="720"
    >
      <el-alert
        :closable="false"
        type="info"
        :title="t('product.productListTab.exportSensitiveNotice')"
      />
      <el-form
        class="export-request-form"
        label-width="110px"
        :aria-label="t('product.productListTab.exportFormAriaLabel')"
      >
        <el-form-item :label="t('product.productListTab.exportFormatLabel')">
          <el-radio-group v-model="exportForm.file_format">
            <el-radio value="xlsx">{{ t('product.productListTab.exportFormatXlsx') }}</el-radio>
            <el-radio value="docx">{{ t('product.productListTab.exportFormatDocx') }}</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="t('product.productListTab.exportEstimatedRowsLabel')">
          <span class="export-estimated-rows">{{ total }}</span>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="exportSubmitting" @click="handleSubmitExportRequest">
            {{ t('product.productListTab.buttonSubmitRequest') }}
          </el-button>
        </el-form-item>
      </el-form>

      <el-divider />

      <div class="export-requests-head">
        <span class="export-requests-title">
          {{ t('product.productListTab.exportMyRequestsTitle') }}
        </span>
        <el-button text size="small" :loading="exportRequestsLoading" @click="loadMyExportRequests">
          {{ t('common.refresh') }}
        </el-button>
      </div>
      <el-table
        v-loading="exportRequestsLoading"
        :data="myExportRequests"
        size="small"
        border
        max-height="280"
        :aria-label="t('product.productListTab.exportRequestsTableAriaLabel')"
      >
        <el-table-column prop="created_at" :label="t('exportApprovals.colCreatedAt')" width="170" />
        <el-table-column
          prop="file_format"
          :label="t('product.productListTab.exportFormatLabel')"
          width="90"
        />
        <el-table-column :label="t('exportApprovals.colStatus')" width="110">
          <template #default="{ row }">
            <StatusTag :type="exportApprovalStatusTagType(row.status)" size="small">
              {{ t(exportApprovalStatusLabelKey(row.status)) }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column :label="t('common.action')" min-width="180">
          <template #default="{ row }">
            <el-button
              v-if="canDownloadExportApproval(row)"
              type="primary"
              size="small"
              :loading="downloadingApprovalId === row.id"
              @click="handleDownloadWithToken(row)"
            >
              {{ t('product.productListTab.buttonDownload') }}
            </el-button>
            <span v-else-if="row.status === 'approved'" class="export-token-hint">
              {{ t('product.productListTab.exportTokenConsumed') }}
            </span>
            <span
              v-else-if="row.status === 'pending' || row.status === 'pending_l2'"
              class="export-token-hint"
            >
              {{ t('product.productListTab.exportDownloadAfterApproved') }}
            </span>
            <span v-else class="export-token-hint">
              {{ t('product.productListTab.exportApplyAgainHint') }}
            </span>
          </template>
        </el-table-column>
      </el-table>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { PERMISSIONS } from '@/constants/permissions';
import { formatCurrency } from '@/utils';
import StatusTag from '@/components/StatusTag.vue';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { msg } from '@/utils/message';
// ：迁移到 useTableApi composable，移除手写分页逻辑
import { ref, reactive, watch, onMounted, computed, defineEmits, defineExpose } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, ElEmpty, ElPagination } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import { isGlobalErrorShown } from '@/api/global-error-mark';
import {
  Plus,
  Upload,
  Download,
  Goods,
  CircleCheck,
  Collection,
  Money,
} from '@element-plus/icons-vue';
import {
  getProductCategoryList,
  getProductCategoryTree,
  deleteProduct,
  batchDeleteProducts,
  batchCreateProducts,
  batchUpdateProducts,
  createProductColor,
  updateProductColor,
  deleteProductColor,
  batchCreateProductColors,
  type ExportProductsQuery,
  type Product,
  type ProductCategory,
  type ProductColor,
  type CreateProductColorPayload,
} from '@/api/product';
import { createApproval, listApprovals, type ExportApprovalRequest } from '@/api/export-approvals';
import { COLOR_FASTNESS_GRADE_VALUES } from '@/constants/product-spec-vocab';
import {
  exportApprovalStatusLabelKey,
  exportApprovalStatusTagType,
} from '@/constants/export-approval';
import { useUserStore } from '@/store/user';
import { useTableApi } from '@/composables/useTableApi';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { canDownloadExportApproval, downloadExportRequest } from '@/composables/useExportApproval';

const { t } = useI18n({ useScope: 'global' });

// 手机卡片断点（<768 与 BPM 审批手机卡片同断点）
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const emit = defineEmits<{
  openForm: [mode: 'create' | 'edit' | 'view', row: Product | null];
  openImport: [];
  openCategory: [];
}>();

// ：使用 useTableApi 管理列表分页/筛选/loading/total 状态，自动 watch 分页变化并初始加载
const {
  data: products,
  total,
  loading,
  page,
  pageSize,
  queryParams,
  refresh: fetchData,
  setQueryParam,
} = useTableApi<Product>({
  url: '/products',
  defaultParams: {
    keyword: '',
    category_id: undefined as number | undefined,
    status: undefined as 'active' | 'inactive' | undefined,
  },
  onError: (err: unknown) => {
    // ：类型守卫处理错误，避免直接 as Error 强转
    const message =
      err instanceof Error ? err.message : t('product.productListTab.messageFetchFailed');
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(message);
    }
  },
});

// 分类树与列表（fetchCategories 仍手写，与列表分页无关）
const categories = ref<ProductCategory[]>([]);
const categoryTree = ref<ProductCategory[]>([]);

const stats = reactive({
  totalProducts: 0,
  activeProducts: 0,
  totalCategories: 0,
  avgPrice: 0,
});

// ：watch data 自动更新统计指标（原 fetchData 内联逻辑迁移至此）
watch([products, total], () => {
  stats.totalProducts = total.value;
  stats.activeProducts = products.value.filter(p => p.is_active).length;
  // 出参 price 是 DECIMAL 字符串（NULL→null），聚合前先 Number 归一再求和；
  // 缺值与非数字归 0，与原来 price||0 的口径一致，避免字符串混进加法把均价算成 NaN
  stats.avgPrice =
    products.value.length > 0
      ? products.value.reduce((sum, p) => sum + (Number(p.price) || 0), 0) / products.value.length
      : 0;
});

// countNodes：递归统计树节点数（用于统计指标）
const countNodes = (nodes: ProductCategory[]): number =>
  nodes.reduce((sum, n) => sum + 1 + countNodes(n.children || []), 0);

const fetchCategories = async () => {
  try {
    const [flatRes, treeRes] = await Promise.all([
      getProductCategoryList(),
      getProductCategoryTree(),
    ]);
    // 后端 list 是 {items,total} 信封；此前把该对象当数组用，本 tab 的分类下拉恒空
    categories.value = flatRes.data.items;
    categoryTree.value = (treeRes.data as ProductCategory[] | undefined) || [];
    stats.totalCategories = countNodes(categoryTree.value);
  } catch (error) {
    logAuxLoadFailure(t('product.productListTab.messageFetchCategoriesFailed'), error);
  }
};

// ：将 queryParams 筛选字段同步到 setQueryParam，确保请求参数生效
const syncQueryParams = () => {
  setQueryParam('search', queryParams.value.keyword);
  setQueryParam('category_id', queryParams.value.category_id);
  setQueryParam('status', queryParams.value.status);
  setQueryParam('sort_by', queryParams.value.sort_by);
  setQueryParam('sort_dir', queryParams.value.sort_dir);
};

// 前端列 prop → 后端排序键白名单（与后端 sort_by 白名单逐字对齐，未知列不下发）
const SORT_KEY_BY_PROP: Record<string, string> = {
  product_code: 'code',
  product_name: 'name',
  price: 'standard_price',
  cost_price: 'cost_price',
};

// 表格排序变化：映射后端排序键后同步参数并回第一页重载，
// 清排序（order 为 null）时清空排序键，不残留
const handleSortChange = ({
  prop,
  order,
}: {
  prop: string;
  order: 'ascending' | 'descending' | null;
}) => {
  const sortBy = prop && SORT_KEY_BY_PROP[prop] ? SORT_KEY_BY_PROP[prop] : undefined;
  const sortDir = order === 'descending' ? 'desc' : order === 'ascending' ? 'asc' : undefined;
  queryParams.value = { ...queryParams.value, sort_by: sortBy, sort_dir: sortDir };
  syncQueryParams();
  page.value = 1;
  fetchData();
};

// ：分页页码变化处理（由 useTableApi watch 自动触发重载）
const handlePageChange = (p: number) => {
  page.value = p;
};

// ：分页每页条数变化处理（由 useTableApi watch 自动触发重载）
const handleSizeChange = (s: number) => {
  pageSize.value = s;
};

const handleQuery = () => {
  // ：同步筛选参数并回到首页重载
  syncQueryParams();
  page.value = 1;
  fetchData();
};
const handleReset = () => {
  queryParams.value.keyword = '';
  queryParams.value.category_id = undefined;
  queryParams.value.status = undefined;
  handleQuery();
};

// 产品清单属敏感导出：后端 products/export 强制 download_token（fail-closed），
// 直连导出必 403。这里改为「申请 至 审批 至 凭一次性令牌下载」的申请人侧流程，
// 申请走 api/export-approvals 的 createApproval，下载走 exportProducts 携带令牌。
const exportDialogVisible = ref(false);
const exportSubmitting = ref(false);
const exportRequestsLoading = ref(false);
const downloadingApprovalId = ref<number | null>(null);
const myExportRequests = ref<ExportApprovalRequest[]>([]);
// 后端 create 校验 file_format 仅接受 xlsx/docx（export_approval_service validate 分支）
const exportForm = reactive({ file_format: 'xlsx' as 'xlsx' | 'docx' });

const userStore = useUserStore();

const openExportDialog = () => {
  exportDialogVisible.value = true;
  void loadMyExportRequests();
};

// 当前筛选映射为后端 ExportProductsQuery 键名（keyword 对应 search，空值不上送）；
// 同一形状同时作为审批申请的 export_params 落库，下载时按申请时刻的参数复原。
// queryParams 是 Record<string, unknown>，逐键 typeof 收窄，不整体强转
const currentExportQuery = (): ExportProductsQuery => {
  const raw = queryParams.value;
  const q: ExportProductsQuery = {};
  if (typeof raw.category_id === 'number') {
    q.category_id = raw.category_id;
  }
  if (typeof raw.status === 'string' && raw.status !== '') {
    q.status = raw.status;
  }
  if (typeof raw.keyword === 'string' && raw.keyword.trim() !== '') {
    q.search = raw.keyword;
  }
  return q;
};

const handleSubmitExportRequest = async () => {
  if (exportSubmitting.value) return;
  exportSubmitting.value = true;
  try {
    const res = await createApproval({
      resource_type: 'product',
      export_params: { ...currentExportQuery() },
      estimated_rows: total.value,
      file_format: exportForm.file_format,
    });
    const created = res.data;
    logger.info(t('product.productListTab.exportRequestCreatedLog', { id: created.id }));
    msg.success('exportRequestSubmitted', {
      status: t(exportApprovalStatusLabelKey(created.status)),
    });
    await loadMyExportRequests();
  } catch (error) {
    // 失败文案由 request 拦截器统一按后端原始 message 外显（不吞不兜底），此处留显式日志
    logger.error(t('product.productListTab.exportRequestFailedLog'), error);
  } finally {
    exportSubmitting.value = false;
  }
};

// 我发起的产品导出申请：listApprovals 传本人 applicant_user_id（非 admin 后端本就强制
// 只看自己，admin 传该参数同样收敛到本人视角）
const loadMyExportRequests = async () => {
  exportRequestsLoading.value = true;
  try {
    const res = await listApprovals({
      page: 1,
      page_size: 20,
      resource_type: 'product',
      applicant_user_id: userStore.userInfo?.id,
    });
    myExportRequests.value = res.data.items;
  } catch (error) {
    logAuxLoadFailure(t('product.productListTab.exportRequestsLoadFailed'), error);
  } finally {
    exportRequestsLoading.value = false;
  }
};

// 令牌明文在 /export-approvals 出参恒为 null（masked_json），只经 token-once/rotate
// 一次性交付；下载入口因此按后端真实状态字段判定并走 useExportApproval 统一取令牌链路。
const handleDownloadWithToken = async (row: ExportApprovalRequest) => {
  downloadingApprovalId.value = row.id;
  try {
    await downloadExportRequest(row);
  } finally {
    // 下载后回源刷新令牌真实状态（已消费、已用尽或已过期），绝不静默重试掩盖 403
    await loadMyExportRequests();
    downloadingApprovalId.value = null;
  }
};

const handleDelete = async (row: Product) => {
  try {
    await ElMessageBox.confirm(
      t('product.productListTab.messageDeleteConfirm', { productName: row.product_name }),
      t('product.productListTab.messageDeleteTitle'),
      { type: 'warning' }
    );
    await deleteProduct(row.id);
    await fetchData();
    ElMessage.success(t('product.productListTab.messageDeleteSuccess'));
  } catch (error) {
    if (!isDialogDismissal(error) && !isGlobalErrorShown(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error as Error).message || t('product.productListTab.messageDeleteFailed')
        );
      }
    }
  }
};

// 产品色号管理（createProductColor/updateProductColor）弹窗
const colorDialogVisible = ref(false);
const colorProduct = ref<Product | null>(null);
const colorRows = ref<ProductColor[]>([]);
// 后端 CreateProductColorRequest 必填 color_no/color_name/color_type/extra_cost，
// 建单请求此前缺 color_type/extra_cost 必 422（缺非 Option 必填）。
// color_type 全仓唯一确证取值为 DB 列默认 'STANDARD'（无后端枚举/迁移种子给出其余取值，
// 完整取值域已列待决策），建/改固定提交 'STANDARD'；extra_cost 表单以输入框文本采集（默认 '0'），
// 提交前经校验器点名拒绝非数字与超位小数，再归一为 Number 发给后端 f64 入参。
const COLOR_TYPE_STANDARD = 'STANDARD';
const colorForm = reactive({
  color_no: '',
  color_name: '',
  extra_cost: '0',
  color_fastness_grade: '',
});
// 加价文本判据：非负十进制、最多两位小数（与后端 extra_cost DECIMAL 列精度一致），负号与非法字符直接判不合格
const COLOR_EXTRA_COST_PATTERN = /^\d+(\.\d{1,2})?$/;
const colorEditingId = ref<number | null>(null);
const colorSubmitting = ref(false);

const openColorDialog = async (row: Product) => {
  colorProduct.value = row;
  colorEditingId.value = null;
  colorForm.color_no = '';
  colorForm.color_name = '';
  colorForm.extra_cost = '0';
  colorForm.color_fastness_grade = '';
  colorDialogVisible.value = true;
  resetBatchColorRows();
  try {
    const { getProductColorList } = await import('@/api/product');
    const res = await getProductColorList(row.id);
    colorRows.value = (res.data as unknown as ProductColor[]) || [];
  } catch (error) {
    logAuxLoadFailure(t('product.productListTab.messageFetchColorsFailed'), error);
    colorRows.value = [];
  }
};

const submitColor = async () => {
  if (!colorProduct.value) return;
  if (!colorForm.color_no.trim()) {
    ElMessage.warning(t('product.productListTab.messageColorNoRequired'));
    return;
  }
  const extraCostText = colorForm.extra_cost.trim();
  if (extraCostText === '' || !COLOR_EXTRA_COST_PATTERN.test(extraCostText)) {
    ElMessage.warning(t('product.productListTab.messageColorExtraCostInvalid'));
    return;
  }
  const extraCost = Number(extraCostText);
  colorSubmitting.value = true;
  try {
    if (colorEditingId.value) {
      // 更新契约（UpdateProductColorRequest）无 color_no，且 color_type 非用户可编辑项——
      // 省略即不改，避免把已有色号的非标准 color_type 覆盖成 STANDARD
      // color_fastness_grade 始终随发：后端把去空白后的空串当作清空该列，有效档位覆盖
      await updateProductColor(colorProduct.value.id, colorEditingId.value, {
        color_name: colorForm.color_name,
        extra_cost: extraCost,
        color_fastness_grade: colorForm.color_fastness_grade,
      });
    } else {
      // 新建时色牢度留空即摘除该键（后端单层 Option 缺键落 NULL），不发空串以免撞 DB CHECK
      await createProductColor(colorProduct.value.id, {
        color_no: colorForm.color_no,
        color_name: colorForm.color_name,
        color_type: COLOR_TYPE_STANDARD,
        extra_cost: extraCost,
        color_fastness_grade: colorForm.color_fastness_grade.trim() || undefined,
      });
    }
    ElMessage.success(t('common.success'));
    colorEditingId.value = null;
    colorForm.color_no = '';
    colorForm.color_name = '';
    colorForm.extra_cost = '0';
    colorForm.color_fastness_grade = '';
    const { getProductColorList } = await import('@/api/product');
    const res = await getProductColorList(colorProduct.value.id);
    colorRows.value = (res.data as unknown as ProductColor[]) || [];
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    colorSubmitting.value = false;
  }
};

const editColor = (row: ProductColor) => {
  colorEditingId.value = row.id;
  colorForm.color_no = row.color_no || '';
  colorForm.color_name = row.color_name || '';
  // extra_cost 为 rust_decimal 出参字符串（"0.00"），原样转文本回填输入框，不做数值往返
  colorForm.extra_cost = String(row.extra_cost ?? '0');
  // 色牢度等级出参为字符串或 null，回填 null 归一空串（下拉回到占位符态）
  colorForm.color_fastness_grade = row.color_fastness_grade ?? '';
};

// 删除色号（deleteProductColor）
const handleDeleteColor = async (row: ProductColor) => {
  if (!colorProduct.value) return;
  try {
    await ElMessageBox.confirm(
      t('product.productListTab.colorDeleteConfirm', { no: row.color_no }),
      t('product.productListTab.colorDeleteTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('product.handleDeleteColor', error);
  }
  try {
    await deleteProductColor(colorProduct.value.id, row.id);
    ElMessage.success(t('common.success'));
    const { getProductColorList } = await import('@/api/product');
    const res = await getProductColorList(colorProduct.value.id);
    colorRows.value = (res.data as unknown as ProductColor[]) || [];
  } catch (e) {
    if (!isDialogDismissal(e)) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error((e as { message?: string }).message || t('common.failed'));
      }
    }
  }
};

// 批量添加色号（batchCreateProductColors：可编辑表格逐行录入，支持 Excel 多行粘贴自动拆列）
const batchColorSaving = ref(false);

interface BatchColorRow {
  color_no: string;
  color_name: string;
  extra_cost: string;
  color_fastness_grade: string;
  colorNoError: string;
  colorNameError: string;
  extraCostError: string;
}

const createBatchColorRow = (): BatchColorRow => ({
  color_no: '',
  color_name: '',
  extra_cost: '',
  color_fastness_grade: '',
  colorNoError: '',
  colorNameError: '',
  extraCostError: '',
});

const batchColorRows = ref<BatchColorRow[]>([
  createBatchColorRow(),
  createBatchColorRow(),
  createBatchColorRow(),
]);

const resetBatchColorRows = (): void => {
  batchColorRows.value = [createBatchColorRow(), createBatchColorRow(), createBatchColorRow()];
};

const addBatchColorRow = (): void => {
  batchColorRows.value.push(createBatchColorRow());
};

const duplicateBatchColorRow = (): void => {
  batchColorRows.value.push({ ...createBatchColorRow() });
};

const removeBatchColorRow = (index: number): void => {
  batchColorRows.value.splice(index, 1);
};

const isBatchRowEmpty = (row: BatchColorRow): boolean =>
  [row.color_no, row.color_name, row.extra_cost, row.color_fastness_grade]
    .map(v => v.trim())
    .every(v => v === '');

const onBatchColorPaste = (event: ClipboardEvent, startIndex: number): void => {
  const text = event.clipboardData?.getData('text/plain');
  if (!text || !text.includes('\n')) return;
  event.preventDefault();
  const lines = text
    .replace(/\r\n?/g, '\n')
    .split('\n')
    .map(line => line.trim())
    .filter(Boolean);
  const parsed = lines.map(line => {
    const cells = line.split(/\t|,/).map(cell => cell.replace(/^["']|["']$/g, '').trim());
    return {
      color_no: cells[0] || '',
      color_name: cells[1] || '',
      extra_cost: cells[2] || '',
      color_fastness_grade: cells[3] || '',
    };
  });
  const target = batchColorRows.value;
  const fillCount = Math.min(parsed.length, target.length - startIndex);
  parsed.slice(0, fillCount).forEach((item, i) => {
    Object.assign(target[startIndex + i], item, {
      colorNoError: '',
      colorNameError: '',
      extraCostError: '',
    });
  });
  for (let i = fillCount; i < parsed.length; i += 1) {
    target.push({ ...createBatchColorRow(), ...parsed[i] });
  }
  logger.info(`色号批量粘贴 ${parsed.length} 行（自第 ${startIndex + 1} 行起填充）`);
};

const validateBatchColorRows = (): boolean => {
  batchColorRows.value.forEach(row => {
    row.colorNoError = '';
    row.colorNameError = '';
    row.extraCostError = '';
  });
  const seen = new Set<string>();
  let valid = true;
  batchColorRows.value.forEach((row, index) => {
    if (isBatchRowEmpty(row)) return;
    const rowNo = index + 1;
    if (!row.color_no.trim()) {
      row.colorNoError = t('product.productListTab.batchColorRowNoRequired', { row: rowNo });
      valid = false;
    }
    if (!row.color_name.trim()) {
      row.colorNameError = t('product.productListTab.batchColorRowNameRequired', {
        row: rowNo,
      });
      valid = false;
    }
    const extra = row.extra_cost.trim();
    if (extra !== '' && !COLOR_EXTRA_COST_PATTERN.test(extra)) {
      row.extraCostError = t('product.productListTab.batchColorRowCostInvalid', { row: rowNo });
      valid = false;
    }
    if (row.color_no.trim()) {
      const key = row.color_no.trim().toLowerCase();
      if (seen.has(key)) {
        row.colorNoError = t('product.productListTab.batchColorRowDuplicate', {
          row: rowNo,
          value: row.color_no.trim(),
        });
        valid = false;
      }
      seen.add(key);
    }
  });
  return valid;
};

const handleBatchColors = async () => {
  if (!colorProduct.value) return;
  const payloads: CreateProductColorPayload[] = batchColorRows.value
    .filter(row => !isBatchRowEmpty(row))
    .map(row => ({
      color_no: row.color_no.trim(),
      color_name: row.color_name.trim(),
      color_type: 'STANDARD',
      extra_cost: row.extra_cost.trim() === '' ? 0 : Number(row.extra_cost),
      color_fastness_grade: row.color_fastness_grade || undefined,
    }));
  if (payloads.length === 0) {
    ElMessage.warning(t('product.productListTab.batchColorEmpty'));
    return;
  }
  if (!validateBatchColorRows()) {
    ElMessage.warning(t('product.productListTab.batchColorInvalidRow'));
    return;
  }
  batchColorSaving.value = true;
  try {
    await batchCreateProductColors(colorProduct.value.id, payloads);
    const { getProductColorList } = await import('@/api/product');
    const res = await getProductColorList(colorProduct.value.id);
    colorRows.value = (res.data as unknown as ProductColor[]) || [];
    ElMessage.success(t('product.productListTab.batchColorSuccess', { count: payloads.length }));
    resetBatchColorRows();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as { message?: string }).message || t('common.failed'));
    }
    logger.error('色号批量添加失败（已保留用户已填行）', e);
  } finally {
    batchColorSaving.value = false;
  }
};

// 批量删除（勾选行 batchDeleteProducts）
const selectedIds = ref<number[]>([]);
const handleSelectionChange = (rows: Product[]) => {
  selectedIds.value = rows.map(r => r.id);
};
// ===== 批量维护产品（batchCreateProducts / batchUpdateProducts，可编辑明细表格） =====
const batchProductVisible = ref(false);
const batchProductSaving = ref(false);
const batchProductMode = ref<'create' | 'update'>('create');

interface ProductBatchRow {
  id: string;
  product_code: string;
  product_name: string;
  price: string;
  unit: string;
  errors: {
    id?: string;
    product_code?: string;
    product_name?: string;
  };
}

const createProductBatchRow = (): ProductBatchRow => ({
  id: '',
  product_code: '',
  product_name: '',
  price: '',
  unit: '',
  errors: {},
});

const productBatchRows = ref<ProductBatchRow[]>([
  createProductBatchRow(),
  createProductBatchRow(),
  createProductBatchRow(),
]);
const productBatchGeneralError = ref('');

const openBatchProduct = (mode: 'create' | 'update') => {
  batchProductMode.value = mode;
  productBatchRows.value = [
    createProductBatchRow(),
    createProductBatchRow(),
    createProductBatchRow(),
  ];
  productBatchGeneralError.value = '';
  batchProductVisible.value = true;
};

const addProductBatchRow = () => {
  productBatchGeneralError.value = '';
  productBatchRows.value = [...productBatchRows.value, createProductBatchRow()];
};

const copyProductBatchRow = () => {
  productBatchGeneralError.value = '';
  const last = productBatchRows.value[productBatchRows.value.length - 1] ?? createProductBatchRow();
  productBatchRows.value = [
    ...productBatchRows.value,
    {
      id: last.id,
      product_code: last.product_code,
      product_name: last.product_name,
      price: last.price,
      unit: last.unit,
      errors: {},
    },
  ];
};

const removeProductBatchRow = (index: number) => {
  productBatchGeneralError.value = '';
  const next = productBatchRows.value.filter((_, i) => i !== index);
  productBatchRows.value = next.length ? next : [createProductBatchRow()];
};

const validateProductBatchRows = (): boolean => {
  productBatchGeneralError.value = '';
  if (!productBatchRows.value.length) {
    productBatchGeneralError.value = t('product.productListTab.batchProductAtLeastOneRow');
    return false;
  }
  const codes = new Set<string>();
  let valid = true;
  productBatchRows.value.forEach((row, index) => {
    row.errors = {};
    const required = (field: keyof ProductBatchRow['errors'], message: string) => {
      row.errors[field] = t('product.productListTab.batchProductRowRequired', {
        row: index + 1,
        message,
      });
      valid = false;
    };
    if (batchProductMode.value === 'update') {
      if (!Number.isInteger(Number(row.id)) || Number(row.id) <= 0) {
        required('id', t('product.productListTab.batchProductIdRequired'));
      }
    }
    if (!row.product_code.trim()) {
      required('product_code', t('product.productListTab.batchProductCodeRequired'));
    }
    if (!row.product_name.trim()) {
      required('product_name', t('product.productListTab.batchProductNameRequired'));
    }
    if (row.product_code.trim()) {
      if (codes.has(row.product_code.trim())) {
        required('product_code', t('product.productListTab.batchProductCodeDuplicate'));
      } else {
        codes.add(row.product_code.trim());
      }
    }
  });
  return valid;
};

const mapProductBatchRows = (): Partial<Product>[] =>
  productBatchRows.value.map(row => {
    const item: Partial<Product> = {
      product_code: row.product_code.trim(),
      product_name: row.product_name.trim(),
    };
    if (batchProductMode.value === 'update' && Number(row.id) > 0) {
      item.id = Number(row.id);
    }
    if (row.price.trim() !== '') item.price = Number(row.price);
    if (row.unit.trim() !== '') item.unit = row.unit.trim();
    return item;
  });

const handleBatchProduct = async () => {
  if (!validateProductBatchRows()) return;
  const payload = mapProductBatchRows();
  batchProductSaving.value = true;
  try {
    const res =
      batchProductMode.value === 'create'
        ? await batchCreateProducts(payload)
        : await batchUpdateProducts(payload);
    // 后端批量接口逐行校验失败时仍返回 HTTP 200（success=false, failed=N, errors 明细），
    // 未消费会导致“操作成功”假象；仅 success=true 才关闭并刷新。
    const result = res.data;
    if (!result?.success) {
      const detail = result?.errors?.join('; ');
      ElMessage.error(detail || t('common.failed'));
      return;
    }
    ElMessage.success(t('common.success'));
    batchProductVisible.value = false;
    productBatchRows.value = [
      createProductBatchRow(),
      createProductBatchRow(),
      createProductBatchRow(),
    ];
    fetchData();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as { message?: string }).message || t('common.failed'));
    }
  } finally {
    batchProductSaving.value = false;
  }
};

const handleBatchDelete = async () => {
  if (!selectedIds.value.length) {
    ElMessage.warning(t('product.productListTab.messageSelectFirst'));
    return;
  }
  try {
    await ElMessageBox.confirm(
      t('product.productListTab.messageBatchDeleteConfirm', { count: selectedIds.value.length }),
      t('product.productListTab.messageDeleteTitle'),
      { type: 'warning' }
    );
    await batchDeleteProducts(selectedIds.value);
    selectedIds.value = [];
    await fetchData();
    ElMessage.success(t('product.productListTab.messageDeleteSuccess'));
  } catch (error) {
    if (!isDialogDismissal(error) && !isGlobalErrorShown(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error as Error).message || t('product.productListTab.messageDeleteFailed')
        );
      }
    }
  }
};

defineExpose({ fetchData, fetchCategories });
// ：useTableApi 自动初始加载列表，onMounted 仅调用 fetchCategories 获取分类树
onMounted(() => {
  fetchCategories();
});
</script>

<style scoped>
/* 手机卡片（范式与 BPM 审批手机卡片一致） */
.product-mobile {
  min-width: 0;
}
.product-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0 0 16px;
  list-style: none;
}
.product-card {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.product-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.product-fields > div {
  min-width: 0;
}
.product-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.product-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.product-number dd {
  font-weight: 600;
}
.product-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.product-actions .el-button {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
}
.product-mobile :deep(.el-pagination) {
  flex-wrap: wrap;
  gap: 8px;
  justify-content: center;
}
.product-mobile :deep(.el-pagination button),
.product-mobile :deep(.el-pager li),
.product-mobile :deep(.el-pagination__sizes .el-select__wrapper) {
  min-width: 44px;
  min-height: 44px;
}

.stats-row {
  margin-bottom: 20px;
}
.stat-card {
  border-radius: 12px;
  transition: all 0.3s;
}
.stat-card:hover {
  transform: translateY(-4px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
}
.stat-card.highlight {
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
}
.stat-card.highlight :deep(.stat-icon) {
  background: rgba(255, 255, 255, 0.2);
}
.stat-card.warning {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-warm-end) 0%,
    var(--bx-gradient-warm-start) 100%
  );
}
.stat-card.warning :deep(.stat-icon) {
  background: rgba(255, 255, 255, 0.2);
}
.stat-card.highlight :deep(.stat-label),
.stat-card.highlight :deep(.stat-value),
.stat-card.warning :deep(.stat-label),
.stat-card.warning :deep(.stat-value) {
  color: white;
}
:deep(.stat-content) {
  display: flex;
  align-items: center;
  gap: 16px;
}
:deep(.stat-icon) {
  width: 56px;
  height: 56px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 28px;
  color: white;
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
}
:deep(.stat-icon.total-icon) {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-success-start) 0%,
    var(--bx-gradient-success-end) 100%
  );
}
:deep(.stat-icon.active-icon),
:deep(.stat-icon.category-icon) {
  background: rgba(255, 255, 255, 0.2);
}
:deep(.stat-icon.price-icon) {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-cool-start) 0%,
    var(--bx-gradient-cool-end) 100%
  );
}
:deep(.stat-info) {
  flex: 1;
}
:deep(.stat-label) {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 4px;
}
:deep(.stat-value) {
  font-size: 28px;
  font-weight: 700;
  color: var(--bx-text-primary);
  line-height: 1.2;
}
.filter-card {
  margin-bottom: 20px;
}
.table-card {
  margin-bottom: 20px;
}
.pagination-wrapper {
  margin-top: 20px;
  display: flex;
  justify-content: flex-end;
}
.batch-color-bar {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 12px;
}
.batch-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.batch-hint {
  font-size: 12px;
  color: var(--el-text-color-secondary);
}
.batch-product-table {
  width: 100%;
}
.batch-row-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
.batch-product-table :deep(.el-input.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}
.export-requests-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}
.export-requests-title,
.export-estimated-rows {
  font-weight: 600;
}
.export-token-hint {
  color: var(--el-text-color-secondary);
  font-size: 12px;
}

.batch-color-editor {
  margin-top: 12px;
}
.batch-color-toolbar {
  margin-bottom: 8px;
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}
.batch-color-hint {
  color: var(--el-text-color-secondary);
  font-size: 13px;
  margin-left: 10px;
  white-space: pre-wrap;
}
.batch-color-table {
  margin-top: 8px;
  max-height: 340px;
  overflow: auto;
}
.batch-color-error {
  color: var(--el-color-danger);
  font-size: 12px;
  margin-top: 2px;
}
.batch-color-actions {
  margin-top: 10px;
}
.is-invalid {
  outline-color: var(--el-color-danger);
  caret-color: var(--el-color-danger);
}
</style>
