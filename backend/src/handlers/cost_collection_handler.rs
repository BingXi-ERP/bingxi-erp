//! 成本归集 Handler
//!
//! HTTP 接口层

use axum::{
    Json,
    extract::{Query, State},
};
use chrono::NaiveDate;
use sea_orm::{ColumnTrait, EntityTrait, Order, QueryFilter, QueryOrder};
use serde::Deserialize;
use std::sync::Arc;
use tracing::{info, warn};

use crate::container::AppState;
use crate::middleware::auth_context::AuthContext;
use crate::models::audit_log::{OperationType, Severity};
use crate::models::cost_collection;
use crate::services::audit_log_service::{AuditEvent, AuditLogService};
use crate::services::cost_collection_service::{
    BatchCostAnalysis, CostAnalysisSummary, CostCollectionService, CreateCostCollectionRequest,
};
use crate::utils::data_scope::{DataScopeContext, apply_data_scope};
use crate::utils::error::AppError;
use crate::utils::response::ApiResponse;
use crate::utils::xlsx_export::{WatermarkConfig, XlsxTable, build_xlsx_response_with_watermark};
use rust_decimal::Decimal;

/// 查询参数
// V15 P0-S12 修复（Batch 475e）：派生 Clone，export_collections 需要 clone 后覆盖分页参数用于全量导出
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Clone, Deserialize)]
pub struct CostCollectionQuery {
    /// 成本归集单号模糊筛选（对应前端列表页该筛选框，下推为查询条件）
    pub collection_no: Option<String>,
    pub batch_no: Option<String>,
    pub color_no: Option<String>,
    /// 状态筛选（draft/approved/rejected，等值匹配 cost_collection.status 真实列）
    pub status: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

/// 创建请求
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]

pub struct CreateCostCollectionRequestDto {
    pub collection_date: String,
    pub cost_object_type: Option<String>,
    pub cost_object_id: Option<i32>,
    pub cost_object_no: Option<String>,
    pub batch_no: Option<String>,
    pub color_no: Option<String>,
    // v14 批次 422 T-P1-6：按缸号核算成本
    pub dye_lot_no: Option<String>,
    pub workshop: Option<String>,
    pub direct_material: Decimal,
    pub direct_labor: Decimal,
    pub manufacturing_overhead: Decimal,
    pub processing_fee: Decimal,
    pub dyeing_fee: Decimal,
    pub output_quantity_meters: Option<Decimal>,
    pub output_quantity_kg: Option<Decimal>,
}

/// 查询成本归集列表
pub async fn list_collections(
    Query(params): Query<CostCollectionQuery>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<cost_collection::Model>>>, AppError> {
    info!("用户 {} 查询成本归集列表", auth.username);

    let service = CostCollectionService::new(state.db.clone());
    // 行级数据权限：取当前用户的归属上下文下推到 service 列表查询（与导出、详情、审核同源）。
    let data_scope_ctx = auth.to_data_scope_context();
    let (collections, total) = service
        .get_list(
            params.collection_no,
            params.batch_no,
            params.color_no,
            params.status,
            params.page.unwrap_or(1).clamp(1, 1000), // 批次 95 P3-3~8：分页 clamp 防 DoS
            params.page_size.unwrap_or(20).clamp(1, 100),
            Some(&data_scope_ctx),
        )
        .await?;

    info!("用户 {} 查询成本归集成功，共 {} 条", auth.username, total);

    Ok(Json(ApiResponse::success(collections)))
}

/// 校验单项成本分量或产量非负（HTTP 写腿准入门）
///
/// 调用方：create_collection 与 update_collection 两条写腿，在交给 service 落库之前逐列把关；
/// 能耗分摊与工资归集等内部自动写腿不走本函数（其入参来自库内既有行累加，不是终端提交值）。
/// 入参：label 是用户可读的列名、value 是本次提交值（更新腿只在键提交时调用）。
/// 传给谁：负值产出 AppError（HTTP 400、code=VALIDATION_ERROR）沿请求链上抛，文案只点名列名与
/// 规则，不含记录 ID；非负值原样返回 Ok，本函数不改写提交值。
/// 存什么/存哪里：本函数不写库；cost_collections 五枚成本分量与两枚产量列在库侧均无非负 CHECK，
/// 这里是负额落库前的唯一准入门。
fn ensure_non_negative(label: &str, value: Decimal) -> Result<(), AppError> {
    if value < Decimal::ZERO {
        warn!("成本归集入参 {} 为负数，已拒绝", label);
        return Err(AppError::validation_displayable(format!(
            "{}不能为负数",
            label
        )));
    }
    Ok(())
}

/// 创建成本归集
#[axum::debug_handler]
pub async fn create_collection(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateCostCollectionRequestDto>,
) -> Result<Json<ApiResponse<cost_collection::Model>>, AppError> {
    info!(
        "用户 {} 创建成本归集，批次：{:?}",
        auth.username, req.batch_no
    );

    ensure_non_negative("直接材料", req.direct_material)?;
    ensure_non_negative("直接人工", req.direct_labor)?;
    ensure_non_negative("制造费用", req.manufacturing_overhead)?;
    ensure_non_negative("加工费", req.processing_fee)?;
    ensure_non_negative("染费", req.dyeing_fee)?;
    if let Some(qty) = req.output_quantity_meters {
        ensure_non_negative("产量(米)", qty)?;
    }
    if let Some(qty) = req.output_quantity_kg {
        ensure_non_negative("产量(公斤)", qty)?;
    }

    let collection_date = req.collection_date.parse().map_err(|e| {
        warn!("用户 {} 成本日期格式错误：{}", auth.username, e);
        AppError::validation_displayable("成本日期格式错误")
    })?;

    let create_req = CreateCostCollectionRequest {
        collection_date,
        cost_object_type: req.cost_object_type,
        cost_object_id: req.cost_object_id,
        cost_object_no: req.cost_object_no,
        batch_no: req.batch_no,
        color_no: req.color_no,
        // v14 批次 422 T-P1-6：按缸号核算成本
        dye_lot_no: req.dye_lot_no,
        workshop: req.workshop,
        direct_material: req.direct_material,
        direct_labor: req.direct_labor,
        manufacturing_overhead: req.manufacturing_overhead,
        processing_fee: req.processing_fee,
        dyeing_fee: req.dyeing_fee,
        output_quantity_meters: req.output_quantity_meters,
        output_quantity_kg: req.output_quantity_kg,
    };

    let service = CostCollectionService::new(state.db.clone());
    let collection = service.create(create_req, auth.user_id).await?;
    info!(
        "用户 {} 创建成本归集成功：{}",
        auth.username, collection.collection_no
    );
    record_collection_create_audit(&state, &auth, &collection);

    Ok(Json(ApiResponse::success_with_message(
        collection,
        "成本归集创建成功",
    )))
}

use crate::services::cost_collection_service::UpdateCostCollectionRequest;
use axum::extract::Path;
use serde_json::Value as JsonValue;

/// 获取成本归集详情
pub async fn get_collection(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<JsonValue>>, AppError> {
    let service = CostCollectionService::new(state.db.clone());
    // 行级数据权限：详情按归属门把关，越权或归属人为 NULL 的历史行一律拒绝（判据与列表同源）。
    let data_scope_ctx = auth.to_data_scope_context();
    let collection = service.get_by_id(id, Some(&data_scope_ctx)).await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(
        collection,
    )?)))
}

/// 更新成本归集
pub async fn update_collection(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdateCostCollectionRequest>,
) -> Result<Json<ApiResponse<JsonValue>>, AppError> {
    if let Some(amt) = req.direct_material {
        ensure_non_negative("直接材料", amt)?;
    }
    if let Some(amt) = req.direct_labor {
        ensure_non_negative("直接人工", amt)?;
    }
    if let Some(amt) = req.manufacturing_overhead {
        ensure_non_negative("制造费用", amt)?;
    }
    if let Some(amt) = req.processing_fee {
        ensure_non_negative("加工费", amt)?;
    }
    if let Some(amt) = req.dyeing_fee {
        ensure_non_negative("染费", amt)?;
    }
    if let Some(qty) = req.output_quantity_meters {
        ensure_non_negative("产量(米)", qty)?;
    }
    if let Some(qty) = req.output_quantity_kg {
        ensure_non_negative("产量(公斤)", qty)?;
    }

    let service = CostCollectionService::new(state.db.clone());
    let collection = service.update(id, req, auth.user_id).await?;
    Ok(Json(ApiResponse::success_with_message(
        serde_json::to_value(collection)?,
        "成本归集更新成功",
    )))
}

/// 删除成本归集
pub async fn delete_collection(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let service = CostCollectionService::new(state.db.clone());
    service.delete(id, auth.user_id).await?;
    Ok(Json(ApiResponse::success_with_message(
        (),
        "成本归集删除成功",
    )))
}

/// 成本分析查询参数
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct CostAnalysisQuery {
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// 按调用方归属范围取成本归集行：汇总与按批次分析共用列表/导出端点的同一可见集合，
/// 过滤在读取与聚合之前下推，范围外行不进入任何金额合计。
async fn fetch_scoped_cost_collections(
    state: &AppState,
    ctx: &DataScopeContext,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    batch_no: Option<String>,
) -> Result<Vec<cost_collection::Model>, AppError> {
    let mut query = apply_data_scope(
        cost_collection::Entity::find(),
        ctx,
        cost_collection::Column::CreatedBy,
        cost_collection::Column::CreatedBy,
    );
    if let Some(start) = start_date {
        query = query.filter(cost_collection::Column::CollectionDate.gte(start));
    }
    if let Some(end) = end_date {
        query = query.filter(cost_collection::Column::CollectionDate.lte(end));
    }
    if let Some(batch) = batch_no {
        query = query.filter(cost_collection::Column::BatchNo.eq(batch));
    }
    Ok(query
        .order_by(cost_collection::Column::CollectionDate, Order::Desc)
        .all(&*state.db)
        .await?)
}

#[derive(Default)]
struct ScopedCostTotals {
    record_count: i32,
    direct_material: Decimal,
    direct_labor: Decimal,
    overhead: Decimal,
    processing: Decimal,
    dyeing: Decimal,
    cost: Decimal,
    output_meters: Decimal,
    output_kg: Decimal,
}

/// 汇总口径与成本分析 service 完全一致，输入仅限已按归属范围过滤的行。
fn summarize_scoped_costs(collections: &[cost_collection::Model]) -> CostAnalysisSummary {
    let mut totals = ScopedCostTotals::default();
    for c in collections {
        totals.direct_material += c.direct_material;
        totals.direct_labor += c.direct_labor;
        totals.overhead += c.manufacturing_overhead;
        totals.processing += c.processing_fee;
        totals.dyeing += c.dyeing_fee;
        totals.cost += c.total_cost;
        if let Some(m) = c.output_quantity_meters {
            totals.output_meters += m;
        }
        if let Some(k) = c.output_quantity_kg {
            totals.output_kg += k;
        }
        totals.record_count += 1;
    }
    CostAnalysisSummary {
        record_count: totals.record_count,
        total_direct_material: totals.direct_material,
        total_direct_labor: totals.direct_labor,
        total_overhead: totals.overhead,
        total_processing: totals.processing,
        total_dyeing: totals.dyeing,
        total_cost: totals.cost,
        total_output_meters: totals.output_meters,
        total_output_kg: totals.output_kg,
        avg_unit_cost_meters: (totals.output_meters > Decimal::ZERO)
            .then(|| totals.cost / totals.output_meters),
        avg_unit_cost_kg: (totals.output_kg > Decimal::ZERO)
            .then(|| totals.cost / totals.output_kg),
        material_ratio: (totals.cost > Decimal::ZERO).then(|| totals.direct_material / totals.cost),
        labor_ratio: (totals.cost > Decimal::ZERO).then(|| totals.direct_labor / totals.cost),
        overhead_ratio: (totals.cost > Decimal::ZERO).then(|| totals.overhead / totals.cost),
    }
}

/// 获取成本分析汇总
pub async fn get_cost_analysis_summary(
    Query(params): Query<CostAnalysisQuery>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let start_date: Option<NaiveDate> = params.start_date.and_then(|s| s.parse().ok());
    let end_date: Option<NaiveDate> = params.end_date.and_then(|s| s.parse().ok());
    let ctx = auth.to_data_scope_context();
    let collections =
        fetch_scoped_cost_collections(&state, &ctx, start_date, end_date, None).await?;
    let summary = summarize_scoped_costs(&collections);

    Ok(Json(ApiResponse::success(serde_json::to_value(summary)?)))
}

/// 按批次查询成本参数
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct CostByBatchQuery {
    pub batch_no: Option<String>,
}

/// 按批次获取成本分析
pub async fn get_cost_by_batch(
    Query(params): Query<CostByBatchQuery>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<
    Json<ApiResponse<Vec<crate::services::cost_collection_service::BatchCostAnalysis>>>,
    AppError,
> {
    let ctx = auth.to_data_scope_context();
    let collections =
        fetch_scoped_cost_collections(&state, &ctx, None, None, params.batch_no).await?;
    let analyses: Vec<BatchCostAnalysis> = collections
        .into_iter()
        .map(|c| BatchCostAnalysis {
            collection_no: c.collection_no,
            batch_no: c.batch_no,
            color_no: c.color_no,
            collection_date: Some(c.collection_date),
            direct_material: c.direct_material,
            direct_labor: c.direct_labor,
            manufacturing_overhead: c.manufacturing_overhead,
            processing_fee: c.processing_fee,
            dyeing_fee: c.dyeing_fee,
            total_cost: c.total_cost,
            output_quantity_meters: c.output_quantity_meters,
            output_quantity_kg: c.output_quantity_kg,
            unit_cost_meters: c.unit_cost_meters,
            unit_cost_kg: c.unit_cost_kg,
            status: c.status,
        })
        .collect();

    Ok(Json(ApiResponse::success(analyses)))
}

/// 审核成本归集
pub async fn audit_collection(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AuditCostRequest>,
) -> Result<Json<ApiResponse<JsonValue>>, AppError> {
    let service = CostCollectionService::new(state.db.clone());
    // 行级数据权限：审核是写操作，归属门下推到 service 在落库前把关（判据与列表/详情同源）。
    let data_scope_ctx = auth.to_data_scope_context();
    let collection = service
        .audit(
            id,
            req.approved,
            req.comment,
            auth.user_id,
            Some(&data_scope_ctx),
        )
        .await?;

    Ok(Json(ApiResponse::success_with_message(
        serde_json::to_value(collection)?,
        if req.approved {
            "成本归集审核通过"
        } else {
            "成本归集已拒绝"
        },
    )))
}

/// 审核请求
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct AuditCostRequest {
    pub approved: bool,
    pub comment: Option<String>,
}

/// 成本归集导出表头（17 列）
fn collections_export_headers() -> Vec<String> {
    vec![
        "ID".to_string(),
        "归集单号".to_string(),
        "归集日期".to_string(),
        "成本对象类型".to_string(),
        "批次号".to_string(),
        "缸号".to_string(),
        "色号".to_string(),
        "车间".to_string(),
        "直接材料".to_string(),
        "直接人工".to_string(),
        "制造费用".to_string(),
        "加工费".to_string(),
        "染色费".to_string(),
        "产量(米)".to_string(),
        "产量(公斤)".to_string(),
        "状态".to_string(),
        "创建时间".to_string(),
    ]
}

/// 从 serde_json::Value 提取成本归集行数据
fn build_collection_row(i: &serde_json::Value) -> Vec<String> {
    let get_str = |key: &str| -> String {
        i.get(key)
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else if v.is_string() {
                    v.as_str().unwrap_or("").to_string()
                } else {
                    v.to_string()
                }
            })
            .unwrap_or_default()
    };
    vec![
        get_str("id"),
        get_str("collection_no"),
        get_str("collection_date"),
        get_str("cost_object_type"),
        get_str("batch_no"),
        get_str("dye_lot_no"),
        get_str("color_no"),
        get_str("workshop"),
        get_str("direct_material"),
        get_str("direct_labor"),
        get_str("manufacturing_overhead"),
        get_str("processing_fee"),
        get_str("dyeing_fee"),
        get_str("output_quantity_meters"),
        get_str("output_quantity_kg"),
        get_str("status"),
        get_str("created_at"),
    ]
}

/// 构造成本归集列表 xlsx 表格
fn build_collections_table(collections_json: &[serde_json::Value]) -> XlsxTable {
    XlsxTable {
        sheet_name: "成本归集".to_string(),
        headers: collections_export_headers(),
        rows: collections_json.iter().map(build_collection_row).collect(),
    }
}

/// 记录成本归集建单（CREATE）审计事件
///
/// 调用方：create_collection 在 service.create 落库成功之后、组装响应之前调用一次。
/// 入参：state 提供审计库连接，auth 提供操作人 user_id 与 username，collection 为刚落库的整行模型。
/// 传给谁：AuditEvent 交给 AuditLogService::record_async 的进程级消费者 task 落库，不阻塞响应，
/// 与本文件的导出审计同一条写路径。
/// 存什么：operation_type 为 CREATE、resource_type 为 cost_collection（与 delete_with_audit
/// 与本文件导出审计共用同一写入方字面量，不自造新 token）、resource_id 为归集单主键字符串、
/// resource_name 为归集单号，before_snapshot 为空（创建无前镜像），after_snapshot 存五费用列、
/// total_cost、status、批次与缸号，使建单留痕可按单号与缸号回溯。
/// 存哪里：audit_logs 表的 user_id/username/operation_type/resource_type/resource_id/
/// resource_name/description/request_method/request_path/after_snapshot/severity/created_at 列。
fn record_collection_create_audit(
    state: &AppState,
    auth: &AuthContext,
    collection: &cost_collection::Model,
) {
    let svc = Arc::new(AuditLogService::new(state.db.clone()));
    let event = AuditEvent {
        user_id: Some(auth.user_id),
        username: Some(auth.username.clone()),
        operation_type: OperationType::Create,
        severity: Severity::Info,
        resource_type: Some("cost_collection".to_string()),
        resource_id: Some(collection.id.to_string()),
        resource_name: Some(collection.collection_no.clone()),
        description: Some(format!(
            "用户 {} 创建成本归集 {}（批次 {:?}，缸号 {:?}）",
            auth.username, collection.collection_no, collection.batch_no, collection.dye_lot_no
        )),
        request_method: Some("POST".to_string()),
        request_path: Some("/api/v1/erp/production/cost-collections".to_string()),
        before_snapshot: None,
        after_snapshot: Some(serde_json::json!({
            "id": collection.id,
            "collection_no": collection.collection_no,
            "batch_no": collection.batch_no,
            "dye_lot_no": collection.dye_lot_no,
            "direct_material": collection.direct_material,
            "direct_labor": collection.direct_labor,
            "manufacturing_overhead": collection.manufacturing_overhead,
            "processing_fee": collection.processing_fee,
            "dyeing_fee": collection.dyeing_fee,
            "total_cost": collection.total_cost,
            "status": collection.status,
        })),
    };
    svc.record_async(event, None);
}

/// 异步记录成本归集导出操作（审计自身，best-effort 不阻塞响应）
fn record_collections_export_audit(
    state: &AppState,
    auth: &AuthContext,
    row_count: usize,
    filename: &str,
) {
    let svc = Arc::new(AuditLogService::new(state.db.clone()));
    let event = AuditEvent {
        user_id: Some(auth.user_id),
        username: Some(auth.username.clone()),
        operation_type: OperationType::Export,
        severity: Severity::Info,
        resource_type: Some("cost_collection".to_string()),
        resource_id: None,
        resource_name: Some(format!("{}.xlsx", filename)),
        description: Some(format!(
            "用户 {} 导出成本归集列表（共 {} 条）",
            auth.username, row_count
        )),
        request_method: Some("GET".to_string()),
        request_path: Some("/api/v1/erp/cost-collections/export".to_string()),
        before_snapshot: None,
        after_snapshot: Some(serde_json::json!({
            "format": "xlsx",
            "total": row_count,
        })),
    };
    svc.record_async(event, None);
}

/// GET /api/v1/erp/cost-collections/export - 导出成本归集列表（xlsx，带操作人/时间水印 + 异步审计日志）。
///
/// 与列表端点复用同一 service.get_list 并传入同一行级数据权限上下文：导出可见行、列表
/// 可见行、分页总数三者源自同一条已下推权限的查询，口径完全一致（cost_collections 无
/// department_id，按 created_by 归属过滤，范围外行不进入导出）。page_size 取全量上限，
/// 用于覆盖当前权限范围内的全部行。
pub async fn export_collections(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<CostCollectionQuery>,
) -> Result<axum::response::Response, AppError> {
    let service = CostCollectionService::new(state.db.clone());
    let data_scope_ctx = auth.to_data_scope_context();
    let (collections, _total) = service
        .get_list(
            query.collection_no,
            query.batch_no,
            query.color_no,
            query.status,
            1,
            10000,
            Some(&data_scope_ctx),
        )
        .await?;
    let row_count = collections.len();
    let collections_json: Vec<serde_json::Value> = collections
        .into_iter()
        .map(|i| serde_json::to_value(i).map_err(AppError::from))
        .collect::<Result<Vec<_>, _>>()?;
    let table = build_collections_table(&collections_json);
    let filename = format!(
        "cost_collections_export_{}",
        chrono::Utc::now().format("%Y%m%d_%H%M%S")
    );
    record_collections_export_audit(&state, &auth, row_count, &filename);
    let watermark = WatermarkConfig {
        operator: Some(auth.username.clone()),
        ip_address: None,
        exported_at: Some(chrono::Utc::now().to_rfc3339()),
        extra: Some(format!("成本归集导出（共 {} 条）", row_count)),
    };
    build_xlsx_response_with_watermark(&table, &filename, &watermark)
}
