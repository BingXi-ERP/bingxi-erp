use crate::container::AppState;
use crate::models::sales_order;
use crate::models::status::sales_order as so_status;
use crate::utils::error::AppError;
use crate::utils::response::ApiResponse;
use axum::{
    Json,
    extract::{Path, Query, State},
};
use rust_decimal::Decimal;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};

use crate::services::business_trace_service::{
    BusinessTraceService, TRACE_BILL_KIND_SALES, TraceChainEnrichedRow,
};

/// 追溯链响应
#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct TraceChainResponse {
    pub id: i32,
    pub trace_chain_id: String,
    pub five_dimension_id: String,
    pub product_id: i32,
    pub batch_no: String,
    pub color_no: String,
    pub dye_lot_no: Option<String>,
    pub grade: String,
    pub current_stage: String,
    pub current_bill_type: String,
    pub current_bill_no: String,
    pub quantity_meters: Decimal,
    pub quantity_kg: Decimal,
    pub warehouse_id: i32,
    pub supplier_id: Option<i32>,
    pub customer_id: Option<i32>,
    pub trace_status: String,
    pub stage_occurred_at: Option<chrono::DateTime<chrono::Utc>>,
    pub stage_purpose: Option<String>,
    pub process_params: Option<serde_json::Value>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// 全链路单据反查所需的主数据名称与匹号（单次 LEFT JOIN / 批量富化，无 N+1）
    pub product_name: Option<String>,
    pub supplier_name: Option<String>,
    pub customer_name: Option<String>,
    pub warehouse_name: Option<String>,
    pub piece_no: Option<String>,
}

/// 完整追溯链响应
#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct FullTraceChainResponse {
    pub trace_chain_id: String,
    pub five_dimension_id: String,
    pub product_id: i32,
    pub batch_no: String,
    pub color_no: String,
    pub grade: String,
    pub stages: Vec<TraceStageDetail>,
    pub total_stages: usize,
    pub start_time: chrono::DateTime<chrono::Utc>,
    pub end_time: Option<chrono::DateTime<chrono::Utc>>,
}

/// 追溯环节详情
#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct TraceStageDetail {
    pub stage_id: i32,
    pub stage_name: String,
    pub stage_type: String,
    pub bill_type: String,
    pub bill_no: String,
    pub quantity_meters: Decimal,
    pub quantity_kg: Decimal,
    pub warehouse_id: i32,
    pub warehouse_name: Option<String>,
    pub supplier_name: Option<String>,
    pub customer_name: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl From<TraceChainEnrichedRow> for TraceChainResponse {
    fn from(t: TraceChainEnrichedRow) -> Self {
        Self {
            id: t.id,
            trace_chain_id: t.trace_chain_id,
            five_dimension_id: t.five_dimension_id,
            product_id: t.product_id,
            batch_no: t.batch_no,
            color_no: t.color_no,
            dye_lot_no: t.dye_lot_no,
            grade: t.grade,
            current_stage: t.current_stage,
            current_bill_type: t.current_bill_type,
            current_bill_no: t.current_bill_no,
            quantity_meters: t.quantity_meters,
            quantity_kg: t.quantity_kg,
            warehouse_id: t.warehouse_id,
            supplier_id: t.supplier_id,
            customer_id: t.customer_id,
            trace_status: t.trace_status,
            stage_occurred_at: t.stage_occurred_at,
            stage_purpose: t.stage_purpose,
            process_params: t.process_params,
            created_at: t.created_at,
            product_name: t.product_name,
            supplier_name: t.supplier_name,
            customer_name: t.customer_name,
            warehouse_name: t.warehouse_name,
            piece_no: t.piece_no,
        }
    }
}

/// 单据号追溯参数
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct ByBillTraceParams {
    /// 单据类型：delivery_no / purchase_no / sales_no / waybill_no / customer_code /
    /// production_no / quality_no / return_no / invoice_no / voucher_no
    pub kind: String,
    /// 单据号（客户编码时为 customer_code 值）
    pub no: String,
}

/// 正向追溯参数
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct ForwardTraceParams {
    pub supplier_id: i32,
    pub batch_no: String,
}

/// 反向追溯参数
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct BackwardTraceParams {
    pub customer_id: i32,
    pub batch_no: String,
}

/// 追溯列表响应
#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct TraceListResponse {
    pub traces: Vec<TraceChainResponse>,
    pub total: u64,
}

/// 按五维 ID 查询追溯链
pub async fn get_trace_by_five_dimension(
    State(state): State<AppState>,
    Path(five_dimension_id): Path<String>,
) -> Result<Json<ApiResponse<FullTraceChainResponse>>, AppError> {
    let service = BusinessTraceService::new(state.db.clone());

    let traces = service
        .find_trace_chain_by_five_dimension(&five_dimension_id)
        .await?;

    let first_trace = traces
        .first()
        .ok_or_else(|| AppError::not_found("未找到追溯链"))?;
    let last_trace = traces
        .last()
        .ok_or_else(|| AppError::not_found("未找到追溯链"))?;
    let total_stages = traces.len();

    // 克隆需要的字段，避免借用冲突
    let trace_chain_id = first_trace.trace_chain_id.clone();
    let five_dimension_id_val = first_trace.five_dimension_id.clone();
    let product_id = first_trace.product_id;
    let batch_no = first_trace.batch_no.clone();
    let color_no = first_trace.color_no.clone();
    let grade = first_trace.grade.clone();
    let start_time = first_trace.created_at;
    let end_time = Some(last_trace.created_at);

    let stages: Vec<TraceStageDetail> = traces
        .into_iter()
        .map(|t| TraceStageDetail {
            stage_id: t.id,
            stage_name: get_stage_name(&t.current_stage),
            stage_type: t.current_stage,
            bill_type: t.current_bill_type,
            bill_no: t.current_bill_no,
            quantity_meters: t.quantity_meters,
            quantity_kg: t.quantity_kg,
            warehouse_id: t.warehouse_id,
            warehouse_name: None,
            supplier_name: None,
            customer_name: None,
            created_at: t.created_at,
        })
        .collect();

    let response = FullTraceChainResponse {
        trace_chain_id,
        five_dimension_id: five_dimension_id_val,
        product_id,
        batch_no,
        color_no,
        grade,
        stages,
        total_stages,
        start_time,
        end_time,
    };

    Ok(Json(ApiResponse::success_with_message(
        response,
        "追溯链查询成功",
    )))
}

/// 正向追溯
/// 单据号追溯（销售单号/出货单号/运单号/客户编码/采购单号/生产订单号/质检单号/
/// 退货单号/应收单号/凭证号）
///
/// 单号先解析为该批货的追溯链锚点，再返回完整链节点（含各环节）。
/// 未命中返回 404，避免前端把空结果当"成功但无数据"。
pub async fn trace_by_bill(
    State(state): State<AppState>,
    Query(params): Query<ByBillTraceParams>,
) -> Result<Json<ApiResponse<TraceListResponse>>, AppError> {
    let service = BusinessTraceService::new(state.db.clone());

    let traces = service
        .resolve_trace_by_bill(&params.kind, &params.no)
        .await?;

    // 单据本身不存在才 404；已建单据但下游节点尚未发生（如已审批未发货）返回空链与友好提示，
    // 避免把真实单据误报成「资源不存在」。
    if traces.is_empty() && !service.bill_exists(&params.kind, &params.no).await? {
        return Err(AppError::not_found_displayable(format!(
            "未找到单据 {}={}，请核对单据号",
            params.kind, params.no
        )));
    }

    let trace_responses: Vec<TraceChainResponse> =
        traces.into_iter().map(TraceChainResponse::from).collect();

    let total = trace_responses.len() as u64;
    let message = if trace_responses.is_empty() {
        // 销售单号且链节点缺失时，查订单实际状态如实说明：已发货/部分发货的订单
        // 链节点缺失属于写入异常（非「尚未发货」），避免把系统写入失败误导成业务未发生。
        if params.kind == TRACE_BILL_KIND_SALES {
            let order_status = sales_order::Entity::find()
                .filter(sales_order::Column::OrderNo.eq(&params.no))
                .one(&*state.db)
                .await?
                .map(|o| o.status);
            match order_status {
                Some(status)
                    if status == so_status::SHIPPED || status == so_status::PARTIAL_SHIPPED =>
                {
                    "该订单已发货，但追溯链节点缺失（写入未成功），请核对发货时间与系统日志"
                        .to_string()
                }
                _ => {
                    "该单据已建立，但尚未产生追溯链节点（如未发货/未入库），相关环节发生后即可追溯"
                        .to_string()
                }
            }
        } else {
            "该单据已建立，但尚未产生追溯链节点（如未发货/未入库），相关环节发生后即可追溯"
                .to_string()
        }
    } else {
        "单据号追溯完成".to_string()
    };

    Ok(Json(ApiResponse::success_with_message(
        TraceListResponse {
            traces: trace_responses,
            total,
        },
        &message,
    )))
}

pub async fn forward_trace(
    State(state): State<AppState>,
    Query(params): Query<ForwardTraceParams>,
) -> Result<Json<ApiResponse<TraceListResponse>>, AppError> {
    let service = BusinessTraceService::new(state.db.clone());

    let traces = service
        .forward_trace(params.supplier_id, &params.batch_no)
        .await?;

    let trace_responses: Vec<TraceChainResponse> = traces
        .into_iter()
        .map(|t| TraceChainResponse {
            id: t.id,
            trace_chain_id: t.trace_chain_id,
            five_dimension_id: t.five_dimension_id,
            product_id: t.product_id,
            batch_no: t.batch_no,
            color_no: t.color_no,
            dye_lot_no: t.dye_lot_no,
            grade: t.grade,
            current_stage: t.current_stage,
            current_bill_type: t.current_bill_type,
            current_bill_no: t.current_bill_no,
            quantity_meters: t.quantity_meters,
            quantity_kg: t.quantity_kg,
            warehouse_id: t.warehouse_id,
            supplier_id: t.supplier_id,
            customer_id: t.customer_id,
            trace_status: t.trace_status,
            stage_occurred_at: t.stage_occurred_at,
            stage_purpose: t.stage_purpose,
            process_params: t.process_params,
            created_at: t.created_at,
            product_name: None,
            supplier_name: None,
            customer_name: None,
            warehouse_name: None,
            piece_no: None,
        })
        .collect();

    // v9 P1-C 修复：当前接口全量返回无分页，total=len 正确。
    // 注意：若后续添加分页，需改为 COUNT(*) 查询，否则 total 退化为当前页条数。
    let total = trace_responses.len() as u64;

    Ok(Json(ApiResponse::success_with_message(
        TraceListResponse {
            traces: trace_responses,
            total,
        },
        "正向追溯完成",
    )))
}

/// 反向追溯
pub async fn backward_trace(
    State(state): State<AppState>,
    Query(params): Query<BackwardTraceParams>,
) -> Result<Json<ApiResponse<TraceListResponse>>, AppError> {
    let service = BusinessTraceService::new(state.db.clone());

    let traces = service
        .backward_trace(params.customer_id, &params.batch_no)
        .await?;

    let trace_responses: Vec<TraceChainResponse> = traces
        .into_iter()
        .map(|t| TraceChainResponse {
            id: t.id,
            trace_chain_id: t.trace_chain_id,
            five_dimension_id: t.five_dimension_id,
            product_id: t.product_id,
            batch_no: t.batch_no,
            color_no: t.color_no,
            dye_lot_no: t.dye_lot_no,
            grade: t.grade,
            current_stage: t.current_stage,
            current_bill_type: t.current_bill_type,
            current_bill_no: t.current_bill_no,
            quantity_meters: t.quantity_meters,
            quantity_kg: t.quantity_kg,
            warehouse_id: t.warehouse_id,
            supplier_id: t.supplier_id,
            customer_id: t.customer_id,
            trace_status: t.trace_status,
            stage_occurred_at: t.stage_occurred_at,
            stage_purpose: t.stage_purpose,
            process_params: t.process_params,
            created_at: t.created_at,
            product_name: None,
            supplier_name: None,
            customer_name: None,
            warehouse_name: None,
            piece_no: None,
        })
        .collect();

    // v9 P1-C 修复：当前接口全量返回无分页，total=len 正确。
    // 注意：若后续添加分页，需改为 COUNT(*) 查询，否则 total 退化为当前页条数。
    let total = trace_responses.len() as u64;

    Ok(Json(ApiResponse::success_with_message(
        TraceListResponse {
            traces: trace_responses,
            total,
        },
        "反向追溯完成",
    )))
}

/// 创建追溯快照
pub async fn create_trace_snapshot(
    State(state): State<AppState>,
    Path(trace_chain_id): Path<String>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BusinessTraceService::new(state.db.clone());

    let snapshot = service.create_snapshot(&trace_chain_id).await?;

    Ok(Json(ApiResponse::success_with_message(
        format!("追溯快照创建成功，快照 ID: {}", snapshot.id),
        "追溯快照创建成功",
    )))
}

/// 获取环节名称
pub fn get_stage_name(stage: &str) -> String {
    match stage {
        "PURCHASE_RECEIPT" => "采购收货".to_string(),
        "INVENTORY_IN" => "入库".to_string(),
        "INVENTORY_OUT" => "出库".to_string(),
        "PRODUCTION_INPUT" => "生产投入".to_string(),
        "PRODUCTION_OUTPUT" => "生产产出".to_string(),
        "SALES_DELIVERY" => "销售发货".to_string(),
        "QUALITY_INSPECTION" => "质量检验".to_string(),
        "SALES_RETURN" => "销售退货".to_string(),
        _ => format!("未知环节 ({})", stage),
    }
}
