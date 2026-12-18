//! 通用打印 Handler

use std::sync::Arc;

use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, EntityTrait, IntoActiveModel, Order, PaginatorTrait,
    QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::Deserialize;
use validator::Validate;

use crate::container::AppState;
use crate::handlers::print_task_handler::{
    CreatePrintTaskRequest, PrintTaskJobRef, submit_print_task,
};
use crate::middleware::auth_context::AuthContext;
use crate::models::audit_log::{OperationType, Severity};
use crate::models::inventory_piece;
use crate::models::print_task;
use crate::models::print_template;
use crate::models::status::print::print_template_status;
use crate::services::audit_log_service::{AuditEvent, AuditLogService};
use crate::services::print_service::{PrintService, SUPPORTED_DOC_TYPES};
use crate::utils::error::AppError;
use crate::utils::html_escape::{escape_html, sanitize_css_block};
use crate::utils::optional_json::OptionalJson;
use crate::utils::response::ApiResponse;
use axum::{
    Json,
    extract::{Path, Query, State},
    response::Response,
};
use tracing::{info, warn};

/// 按单据类型渲染打印 docx：先装配打印数据（字段缺失/业务门控以既有 400 形态暴露，
/// `PRINT_SCOPE_GATED` 单据的行级归属门在取数入口生效，越权 403），
/// 再取持久化模板布局（经 [`print_task_handler::resolve_print_docx_layout`] 单一来源解析，
/// 无可用模板行时 404，绝不以内置默认值代渲染），最后生成 docx 响应。
/// 入参 `auth` 为当前请求者身份，用于构造数据范围上下文传给取数门。
async fn render_print_docx(
    state: &AppState,
    auth: &AuthContext,
    doc_type: &str,
    doc_id: i32,
) -> Result<Response, AppError> {
    let service = PrintService::new(state.db.clone());
    // 先装配打印数据：行级归属门与字段缺失/业务门控在此暴露（先于模板存在性判断）。
    let scope_ctx = auth.to_data_scope_context();
    let print_data = service.get_print_data(&scope_ctx, doc_type, doc_id).await?;
    // 再取持久化模板布局：与打印任务受理链路共用同一解析入口（单一事实来源）。
    let layout =
        crate::handlers::print_task_handler::resolve_print_docx_layout(&*state.db, doc_type)
            .await?;
    let bytes = service.generate_docx(&print_data, &layout).await?;
    let filename = format!("{}_{}", doc_type, doc_id);
    Ok(crate::utils::docx_export::docx_response(bytes, &filename))
}

/// V15 P1-1-5：异步记录打印操作审计（best-effort，不阻塞响应）
fn record_print_audit(state: &AppState, auth: &AuthContext, doc_type: &str, doc_id: i32) {
    let event = AuditEvent {
        user_id: Some(auth.user_id),
        username: Some(auth.username.clone()),
        operation_type: OperationType::Print,
        severity: Severity::Info,
        resource_type: Some(doc_type.to_string()),
        resource_id: Some(doc_id.to_string()),
        resource_name: Some(format!("{}_print.docx", doc_type)),
        description: Some(format!(
            "用户 {} 打印 {} #{}",
            auth.username, doc_type, doc_id
        )),
        request_method: Some("GET".to_string()),
        request_path: Some(format!("/api/v1/erp/{}/{}", doc_type, doc_id)),
        before_snapshot: None,
        after_snapshot: Some(serde_json::json!({
            "doc_type": doc_type,
            "doc_id": doc_id,
            "format": "docx",
        })),
    };
    let svc = Arc::new(AuditLogService::new(state.db.clone()));
    svc.record_async(event, None);
}

/// 成品布入库打印标签（doc_type inventory_piece_label，路由 /inventory/pieces/{id}/print）
/// 数据装配与 fail-closed 校验（非 dyed/样布业务族拒绝、缺字段逐列点名 VALIDATION 族）
/// 全部收敛在 PrintService::get_inventory_piece_label_print_data，本 handler 仅走既有渲染+审计范式
pub async fn inventory_piece_label_print_docx(
    Path(piece_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "inventory_piece_label", piece_id).await?;
    record_print_audit(&state, &auth, "inventory_piece_label", piece_id);
    Ok(resp)
}

pub async fn sales_order_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "sales_order", doc_id).await?;
    record_print_audit(&state, &auth, "sales_order", doc_id);
    Ok(resp)
}

pub async fn sales_contract_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "sales_contract", doc_id).await?;
    record_print_audit(&state, &auth, "sales_contract", doc_id);
    Ok(resp)
}

pub async fn purchase_order_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "purchase_order", doc_id).await?;
    record_print_audit(&state, &auth, "purchase_order", doc_id);
    Ok(resp)
}

pub async fn purchase_receipt_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "purchase_receipt", doc_id).await?;
    record_print_audit(&state, &auth, "purchase_receipt", doc_id);
    Ok(resp)
}

pub async fn inventory_transfer_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "inventory_transfer", doc_id).await?;
    record_print_audit(&state, &auth, "inventory_transfer", doc_id);
    Ok(resp)
}

/// 会计凭证打印（docx 成品，规则 3 合规）；service 数据层与模板已就绪，A0 补路由接入
pub async fn voucher_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "voucher", doc_id).await?;
    record_print_audit(&state, &auth, "voucher", doc_id);
    Ok(resp)
}

pub async fn after_sales_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "after_sales", doc_id as i32).await?;
    record_print_audit(&state, &auth, "after_sales", doc_id as i32);
    Ok(resp)
}
pub async fn ap_invoice_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ap_invoice", doc_id).await?;
    record_print_audit(&state, &auth, "ap_invoice", doc_id);
    Ok(resp)
}
pub async fn ap_payment_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ap_payment", doc_id).await?;
    record_print_audit(&state, &auth, "ap_payment", doc_id);
    Ok(resp)
}
pub async fn ap_payment_request_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ap_payment_request", doc_id).await?;
    record_print_audit(&state, &auth, "ap_payment_request", doc_id);
    Ok(resp)
}
pub async fn ap_reconciliation_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ap_reconciliation", doc_id).await?;
    record_print_audit(&state, &auth, "ap_reconciliation", doc_id);
    Ok(resp)
}
pub async fn ar_collection_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ar_collection", doc_id).await?;
    record_print_audit(&state, &auth, "ar_collection", doc_id);
    Ok(resp)
}
pub async fn ar_reconciliation_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ar_reconciliation", doc_id).await?;
    record_print_audit(&state, &auth, "ar_reconciliation", doc_id);
    Ok(resp)
}
pub async fn bad_debt_writeoff_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "bad_debt_writeoff", doc_id as i32).await?;
    record_print_audit(&state, &auth, "bad_debt_writeoff", doc_id as i32);
    Ok(resp)
}
pub async fn bulk_color_approval_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "bulk_color_approval", doc_id as i32).await?;
    record_print_audit(&state, &auth, "bulk_color_approval", doc_id as i32);
    Ok(resp)
}
pub async fn certificate_of_origin_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "certificate_of_origin", doc_id).await?;
    record_print_audit(&state, &auth, "certificate_of_origin", doc_id);
    Ok(resp)
}
pub async fn chemical_requisition_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "chemical_requisition", doc_id).await?;
    record_print_audit(&state, &auth, "chemical_requisition", doc_id);
    Ok(resp)
}
pub async fn color_card_issue_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "color_card_issue", doc_id as i32).await?;
    record_print_audit(&state, &auth, "color_card_issue", doc_id as i32);
    Ok(resp)
}
pub async fn custom_order_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "custom_order", doc_id as i32).await?;
    record_print_audit(&state, &auth, "custom_order", doc_id as i32);
    Ok(resp)
}
pub async fn customer_credit_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "customer_credit", doc_id).await?;
    record_print_audit(&state, &auth, "customer_credit", doc_id);
    Ok(resp)
}
pub async fn dye_batch_card_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "dye_batch_card", doc_id).await?;
    record_print_audit(&state, &auth, "dye_batch_card", doc_id);
    Ok(resp)
}
pub async fn dye_batch_rework_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "dye_batch_rework", doc_id).await?;
    record_print_audit(&state, &auth, "dye_batch_rework", doc_id);
    Ok(resp)
}
pub async fn energy_consumption_record_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "energy_consumption_record", doc_id).await?;
    record_print_audit(&state, &auth, "energy_consumption_record", doc_id);
    Ok(resp)
}
pub async fn export_customs_declaration_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "export_customs_declaration", doc_id).await?;
    record_print_audit(&state, &auth, "export_customs_declaration", doc_id);
    Ok(resp)
}
pub async fn export_inspection_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "export_inspection", doc_id).await?;
    record_print_audit(&state, &auth, "export_inspection", doc_id);
    Ok(resp)
}
pub async fn export_refund_declaration_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "export_refund_declaration", doc_id).await?;
    record_print_audit(&state, &auth, "export_refund_declaration", doc_id);
    Ok(resp)
}
pub async fn fabric_inspection_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "fabric_inspection", doc_id).await?;
    record_print_audit(&state, &auth, "fabric_inspection", doc_id);
    Ok(resp)
}
pub async fn fixed_asset_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "fixed_asset", doc_id).await?;
    record_print_audit(&state, &auth, "fixed_asset", doc_id);
    Ok(resp)
}
pub async fn fixed_asset_count_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "fixed_asset_count", doc_id).await?;
    record_print_audit(&state, &auth, "fixed_asset_count", doc_id);
    Ok(resp)
}
pub async fn foreign_exchange_verification_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "foreign_exchange_verification", doc_id).await?;
    record_print_audit(&state, &auth, "foreign_exchange_verification", doc_id);
    Ok(resp)
}
pub async fn inventory_adjustment_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "inventory_adjustment", doc_id).await?;
    record_print_audit(&state, &auth, "inventory_adjustment", doc_id);
    Ok(resp)
}
pub async fn inventory_write_down_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "inventory_write_down", doc_id).await?;
    record_print_audit(&state, &auth, "inventory_write_down", doc_id);
    Ok(resp)
}
pub async fn lab_dip_request_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "lab_dip_request", doc_id).await?;
    record_print_audit(&state, &auth, "lab_dip_request", doc_id);
    Ok(resp)
}
pub async fn labor_contract_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "labor_contract", doc_id).await?;
    record_print_audit(&state, &auth, "labor_contract", doc_id);
    Ok(resp)
}
pub async fn logistics_waybill_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "logistics_waybill", doc_id).await?;
    record_print_audit(&state, &auth, "logistics_waybill", doc_id);
    Ok(resp)
}
pub async fn material_shortage_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "material_shortage", doc_id as i32).await?;
    record_print_audit(&state, &auth, "material_shortage", doc_id as i32);
    Ok(resp)
}
pub async fn occupational_hazard_monitoring_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "occupational_hazard_monitoring", doc_id).await?;
    record_print_audit(&state, &auth, "occupational_hazard_monitoring", doc_id);
    Ok(resp)
}
pub async fn occupational_health_exam_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "occupational_health_exam", doc_id).await?;
    record_print_audit(&state, &auth, "occupational_health_exam", doc_id);
    Ok(resp)
}
pub async fn outsourcing_order_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "outsourcing_order", doc_id).await?;
    record_print_audit(&state, &auth, "outsourcing_order", doc_id);
    Ok(resp)
}
pub async fn outsourcing_receipt_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "outsourcing_receipt", doc_id).await?;
    record_print_audit(&state, &auth, "outsourcing_receipt", doc_id);
    Ok(resp)
}
pub async fn pollution_permit_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "pollution_permit", doc_id).await?;
    record_print_audit(&state, &auth, "pollution_permit", doc_id);
    Ok(resp)
}
pub async fn ppe_distribution_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "ppe_distribution", doc_id).await?;
    record_print_audit(&state, &auth, "ppe_distribution", doc_id);
    Ok(resp)
}
pub async fn process_route_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "process_route", doc_id).await?;
    record_print_audit(&state, &auth, "process_route", doc_id);
    Ok(resp)
}
pub async fn production_flow_card_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "production_flow_card", doc_id).await?;
    record_print_audit(&state, &auth, "production_flow_card", doc_id);
    Ok(resp)
}
pub async fn production_order_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "production_order", doc_id).await?;
    record_print_audit(&state, &auth, "production_order", doc_id);
    Ok(resp)
}
pub async fn production_recipe_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "production_recipe", doc_id).await?;
    record_print_audit(&state, &auth, "production_recipe", doc_id);
    Ok(resp)
}
pub async fn purchase_contract_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "purchase_contract", doc_id).await?;
    record_print_audit(&state, &auth, "purchase_contract", doc_id);
    Ok(resp)
}
pub async fn purchase_inspection_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "purchase_inspection", doc_id).await?;
    record_print_audit(&state, &auth, "purchase_inspection", doc_id);
    Ok(resp)
}
pub async fn purchase_return_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "purchase_return", doc_id).await?;
    record_print_audit(&state, &auth, "purchase_return", doc_id);
    Ok(resp)
}
pub async fn quality_8d_report_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "quality_8d_report", doc_id as i32).await?;
    record_print_audit(&state, &auth, "quality_8d_report", doc_id as i32);
    Ok(resp)
}
pub async fn quality_inspection_record_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "quality_inspection_record", doc_id).await?;
    record_print_audit(&state, &auth, "quality_inspection_record", doc_id);
    Ok(resp)
}
pub async fn quality_issue_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "quality_issue", doc_id as i32).await?;
    record_print_audit(&state, &auth, "quality_issue", doc_id as i32);
    Ok(resp)
}
pub async fn safety_accident_report_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "safety_accident_report", doc_id).await?;
    record_print_audit(&state, &auth, "safety_accident_report", doc_id);
    Ok(resp)
}
pub async fn sales_delivery_print_docx(
    // 路由为 /orders/{id}/deliveries/{delivery_id}/print（两段参数），
    // axum Path 单值提取多段路径会 500，必须用 tuple 提取并取第二段
    Path((_order_id, delivery_id)): Path<(i32, i32)>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "sales_delivery", delivery_id).await?;
    record_print_audit(&state, &auth, "sales_delivery", delivery_id);
    Ok(resp)
}

/// 销售域 xlsx 打印腿审计（与 docx 版同一事件形状，格式标记 xlsx）
fn record_print_xlsx_audit(state: &AppState, auth: &AuthContext, doc_type: &str, doc_id: i32) {
    let event = AuditEvent {
        user_id: Some(auth.user_id),
        username: Some(auth.username.clone()),
        operation_type: OperationType::Print,
        severity: Severity::Info,
        resource_type: Some(doc_type.to_string()),
        resource_id: Some(doc_id.to_string()),
        resource_name: Some(format!("{}_print.xlsx", doc_type)),
        description: Some(format!(
            "用户 {} 打印 {} #{} (xlsx)",
            auth.username, doc_type, doc_id
        )),
        request_method: Some("GET".to_string()),
        request_path: Some(format!("/api/v1/erp/{}/{}", doc_type, doc_id)),
        before_snapshot: None,
        after_snapshot: Some(serde_json::json!({
            "doc_type": doc_type,
            "doc_id": doc_id,
            "format": "xlsx",
        })),
    };
    let svc = Arc::new(AuditLogService::new(state.db.clone()));
    svc.record_async(event, None);
}

/// 销售订单 xlsx 打印（doc_type sales_order，路由 /orders/{id}/print-xlsx）。
/// 行级归属门与 docx 打印同一判定器（取数入口生效），版式铺排集中在
/// `SalesXlsxPrintDoc::to_xlsx_table`（缸号块合并版式待 xlsx 引擎增强车道升级）。
pub async fn sales_order_print_xlsx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let service = PrintService::new(state.db.clone());
    let scope_ctx = auth.to_data_scope_context();
    let doc = service
        .get_sales_order_xlsx_print_data(&scope_ctx, doc_id)
        .await?;
    let resp = crate::utils::xlsx_export::build_xlsx_response(&doc.to_xlsx_table(), &doc.filename)?;
    record_print_xlsx_audit(&state, &auth, "sales_order", doc_id);
    Ok(resp)
}

/// 销售发货单 xlsx 打印（doc_type sales_delivery，路由 /orders/{id}/deliveries/{delivery_id}/print-xlsx）。
/// 与 docx 版同形的两段路径 tuple 提取；行级归属门与 docx 打印同一判定器。
pub async fn sales_delivery_print_xlsx(
    Path((_order_id, delivery_id)): Path<(i32, i32)>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let service = PrintService::new(state.db.clone());
    let scope_ctx = auth.to_data_scope_context();
    let doc = service
        .get_sales_delivery_xlsx_print_data(&scope_ctx, delivery_id)
        .await?;
    let resp = crate::utils::xlsx_export::build_xlsx_response(&doc.to_xlsx_table(), &doc.filename)?;
    record_print_xlsx_audit(&state, &auth, "sales_delivery", delivery_id);
    Ok(resp)
}

/// 销售合同 xlsx 打印（doc_type sales_contract，路由 /sales-contracts/{id}/print-xlsx）。
/// 行级归属门与 docx 打印同一判定器（取数入口生效）；合同明细整表清空是合法状态，
/// 取数腿允许零明细输出，主表 KV 与汇总照实呈现。
pub async fn sales_contract_print_xlsx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let service = PrintService::new(state.db.clone());
    let scope_ctx = auth.to_data_scope_context();
    let doc = service
        .get_sales_contract_xlsx_print_data(&scope_ctx, doc_id)
        .await?;
    let resp = crate::utils::xlsx_export::build_xlsx_response(&doc.to_xlsx_table(), &doc.filename)?;
    record_print_xlsx_audit(&state, &auth, "sales_contract", doc_id);
    Ok(resp)
}

/// 销售退货单 xlsx 打印（doc_type sales_return，路由 /sales-returns/{id}/print-xlsx）。
/// 行级归属门与 docx 打印同一判定器（取数入口生效）。
pub async fn sales_return_print_xlsx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let service = PrintService::new(state.db.clone());
    let scope_ctx = auth.to_data_scope_context();
    let doc = service
        .get_sales_return_xlsx_print_data(&scope_ctx, doc_id)
        .await?;
    let resp = crate::utils::xlsx_export::build_xlsx_response(&doc.to_xlsx_table(), &doc.filename)?;
    record_print_xlsx_audit(&state, &auth, "sales_return", doc_id);
    Ok(resp)
}

/// 定制订单 xlsx 打印（doc_type custom_order，路由 /custom-orders/{id}/print-xlsx）。
/// custom_orders 主键 i64，与 docx 版同形按 i64 提取后送 i32 取数腿；
/// 行级归属门与 docx 打印同一判定器（取数入口生效）。
pub async fn custom_order_print_xlsx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let service = PrintService::new(state.db.clone());
    let scope_ctx = auth.to_data_scope_context();
    let doc = service
        .get_custom_order_xlsx_print_data(&scope_ctx, doc_id as i32)
        .await?;
    let resp = crate::utils::xlsx_export::build_xlsx_response(&doc.to_xlsx_table(), &doc.filename)?;
    record_print_xlsx_audit(&state, &auth, "custom_order", doc_id as i32);
    Ok(resp)
}
pub async fn sales_quotation_print_docx(
    Path(doc_id): Path<i64>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "sales_quotation", doc_id as i32).await?;
    record_print_audit(&state, &auth, "sales_quotation", doc_id as i32);
    Ok(resp)
}
pub async fn sales_return_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "sales_return", doc_id).await?;
    record_print_audit(&state, &auth, "sales_return", doc_id);
    Ok(resp)
}
pub async fn scheduling_result_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "scheduling_result", doc_id).await?;
    record_print_audit(&state, &auth, "scheduling_result", doc_id);
    Ok(resp)
}
pub async fn social_insurance_record_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "social_insurance_record", doc_id).await?;
    record_print_audit(&state, &auth, "social_insurance_record", doc_id);
    Ok(resp)
}
pub async fn solid_waste_disposal_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "solid_waste_disposal", doc_id).await?;
    record_print_audit(&state, &auth, "solid_waste_disposal", doc_id);
    Ok(resp)
}
pub async fn supplier_evaluation_record_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "supplier_evaluation_record", doc_id).await?;
    record_print_audit(&state, &auth, "supplier_evaluation_record", doc_id);
    Ok(resp)
}
pub async fn unqualified_product_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "unqualified_product", doc_id).await?;
    record_print_audit(&state, &auth, "unqualified_product", doc_id);
    Ok(resp)
}
pub async fn wage_record_print_docx(
    Path(doc_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let resp = render_print_docx(&state, &auth, "wage_record", doc_id).await?;
    record_print_audit(&state, &auth, "wage_record", doc_id);
    Ok(resp)
}

/// 打印模板列表响应
#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Clone, serde::Serialize)]
pub struct PrintTemplateDto {
    pub id: i32,
    pub name: String,
    pub doc_type: String,
    pub template_content: String,
    pub is_default: bool,
    pub created_at: String,
}

/// 系统内置打印模板种子集合：对应 PrintService 支持的单据类型，是 `print_templates` 表的种子数据源，
/// 在应用启动时 upsert 落库。正文描述字段仅供展示，渲染逻辑在 PrintService.generate_docx；
/// 纸张/方向/边距/条码以 print_templates 表列持久化。
pub fn builtin_print_templates() -> Vec<PrintTemplateDto> {
    vec![
        PrintTemplateDto {
            id: 1,
            name: "销售订单打印模板".to_string(),
            doc_type: "sales_order".to_string(),
            template_content: "标准销售订单打印模板（含客户信息、订单明细、金额合计）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 2,
            name: "销售合同打印模板".to_string(),
            doc_type: "sales_contract".to_string(),
            template_content: "标准销售合同打印模板（含合同条款、双方信息、签章位置）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 3,
            name: "采购订单打印模板".to_string(),
            doc_type: "purchase_order".to_string(),
            template_content: "标准采购订单打印模板（含供应商信息、采购明细、金额合计）"
                .to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 4,
            name: "采购收货单打印模板".to_string(),
            doc_type: "purchase_receipt".to_string(),
            template_content: "标准采购收货单打印模板（含收货明细、质检结果、入库确认）"
                .to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 5,
            name: "库存调拨单打印模板".to_string(),
            doc_type: "inventory_transfer".to_string(),
            template_content: "标准库存调拨单打印模板（含调出/调入仓库、调拨明细）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 6,
            name: "会计凭证打印模板".to_string(),
            doc_type: "voucher".to_string(),
            template_content: "标准会计凭证打印模板（含科目分录、借贷金额、凭证摘要）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 7,
            name: "售后处理单打印模板".to_string(),
            doc_type: "after_sales".to_string(),
            template_content: "售后处理单打印模板（含处理方案、客户反馈）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 8,
            name: "应付发票打印模板".to_string(),
            doc_type: "ap_invoice".to_string(),
            template_content: "应付发票打印模板（含发票信息、供应商信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 9,
            name: "应付账款付款单打印模板".to_string(),
            doc_type: "ap_payment".to_string(),
            template_content: "应付账款付款单打印模板（含付款明细、供应商信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 10,
            name: "付款申请单打印模板".to_string(),
            doc_type: "ap_payment_request".to_string(),
            template_content: "付款申请单打印模板（含申请金额、审批流程）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 11,
            name: "应付对账单打印模板".to_string(),
            doc_type: "ap_reconciliation".to_string(),
            template_content: "应付对账单打印模板（含对账明细、余额确认）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 12,
            name: "应收账款收款单打印模板".to_string(),
            doc_type: "ar_collection".to_string(),
            template_content: "应收账款收款单打印模板（含收款明细、核销记录）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 13,
            name: "应收对账单打印模板".to_string(),
            doc_type: "ar_reconciliation".to_string(),
            template_content: "应收对账单打印模板（含对账明细、余额确认）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 14,
            name: "坏账核销打印模板".to_string(),
            doc_type: "bad_debt_writeoff".to_string(),
            template_content: "坏账核销打印模板（含核销原因、审批流程）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 15,
            name: "大货色审批单打印模板".to_string(),
            doc_type: "bulk_color_approval".to_string(),
            template_content: "大货色审批单打印模板（含审批流程、色差数据）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 16,
            name: "原产地证书打印模板".to_string(),
            doc_type: "certificate_of_origin".to_string(),
            template_content: "原产地证书打印模板（含原产地信息、签发机构）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 17,
            name: "化工领料单打印模板".to_string(),
            doc_type: "chemical_requisition".to_string(),
            template_content: "化工领料单打印模板（含领用物料、用途说明）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 18,
            name: "色卡发放单打印模板".to_string(),
            doc_type: "color_card_issue".to_string(),
            template_content: "色卡发放单打印模板（含客户信息、色号、发放记录）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 19,
            name: "来样定制单打印模板".to_string(),
            doc_type: "custom_order".to_string(),
            template_content: "来样定制单打印模板（含客户需求、工艺要求）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 20,
            name: "客户信用额度打印模板".to_string(),
            doc_type: "customer_credit".to_string(),
            template_content: "客户信用额度打印模板（含信用额度、账期）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 21,
            name: "染色批次卡打印模板".to_string(),
            doc_type: "dye_batch_card".to_string(),
            template_content: "染色批次卡打印模板（含配方、工艺参数、色号）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 22,
            name: "染色批次返工打印模板".to_string(),
            doc_type: "dye_batch_rework".to_string(),
            template_content: "染色批次返工打印模板（含返工原因、处理方案）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 23,
            name: "能源消耗记录打印模板".to_string(),
            doc_type: "energy_consumption_record".to_string(),
            template_content: "能源消耗记录打印模板（含能耗数据、分析结果）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 24,
            name: "出口报关单打印模板".to_string(),
            doc_type: "export_customs_declaration".to_string(),
            template_content: "出口报关单打印模板（含报关信息、HS编码）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 25,
            name: "出口报检单打印模板".to_string(),
            doc_type: "export_inspection".to_string(),
            template_content: "出口报检单打印模板（含报检信息、检验检疫要求）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 26,
            name: "出口退税申报打印模板".to_string(),
            doc_type: "export_refund_declaration".to_string(),
            template_content: "出口退税申报打印模板（含退税明细、申报信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 27,
            name: "验布记录打印模板".to_string(),
            doc_type: "fabric_inspection".to_string(),
            template_content: "验布记录打印模板（含疵点记录、检验结果）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 28,
            name: "固定资产打印模板".to_string(),
            doc_type: "fixed_asset".to_string(),
            template_content: "固定资产打印模板（含资产信息、折旧方法）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 29,
            name: "固定资产盘点打印模板".to_string(),
            doc_type: "fixed_asset_count".to_string(),
            template_content: "固定资产盘点打印模板（含盘点明细、差异记录）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 30,
            name: "外汇核销打印模板".to_string(),
            doc_type: "foreign_exchange_verification".to_string(),
            template_content: "外汇核销打印模板（含核销明细、收汇信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 31,
            name: "库存调整单打印模板".to_string(),
            doc_type: "inventory_adjustment".to_string(),
            template_content: "库存调整单打印模板（含调整原因、调整明细）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 32,
            name: "库存减值打印模板".to_string(),
            doc_type: "inventory_write_down".to_string(),
            template_content: "库存减值打印模板（含减值原因、减值金额）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 33,
            name: "打样申请单打印模板".to_string(),
            doc_type: "lab_dip_request".to_string(),
            template_content: "打样申请单打印模板（含客户色号、打样要求）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 34,
            name: "劳动合同打印模板".to_string(),
            doc_type: "labor_contract".to_string(),
            template_content: "劳动合同打印模板（含合同条款、双方信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 35,
            name: "物流运单打印模板".to_string(),
            doc_type: "logistics_waybill".to_string(),
            template_content: "物流运单打印模板（含收发货人、货物信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 36,
            name: "物料短缺报告打印模板".to_string(),
            doc_type: "material_shortage".to_string(),
            template_content: "物料短缺报告打印模板（含短缺物料、影响分析）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 37,
            name: "职业危害监测打印模板".to_string(),
            doc_type: "occupational_hazard_monitoring".to_string(),
            template_content: "职业危害监测打印模板（含监测数据、结论）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 38,
            name: "职业健康检查打印模板".to_string(),
            doc_type: "occupational_health_exam".to_string(),
            template_content: "职业健康检查打印模板（含体检项目、结果）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 39,
            name: "委外订单打印模板".to_string(),
            doc_type: "outsourcing_order".to_string(),
            template_content: "委外订单打印模板（含委外工序、供应商信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 40,
            name: "委外收货单打印模板".to_string(),
            doc_type: "outsourcing_receipt".to_string(),
            template_content: "委外收货单打印模板（含收货明细、质检结果）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 41,
            name: "排污许可证打印模板".to_string(),
            doc_type: "pollution_permit".to_string(),
            template_content: "排污许可证打印模板（含许可排放量、有效期）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 42,
            name: "劳保用品发放打印模板".to_string(),
            doc_type: "ppe_distribution".to_string(),
            template_content: "劳保用品发放打印模板（含发放明细、签收记录）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 43,
            name: "工艺路线打印模板".to_string(),
            doc_type: "process_route".to_string(),
            template_content: "工艺路线打印模板（含工序步骤、工艺参数）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 44,
            name: "生产流转卡打印模板".to_string(),
            doc_type: "production_flow_card".to_string(),
            template_content: "生产流转卡打印模板（含工序流转、质量记录）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 45,
            name: "生产工单打印模板".to_string(),
            doc_type: "production_order".to_string(),
            template_content: "生产工单打印模板（含产品信息、数量、交期）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 46,
            name: "生产配方打印模板".to_string(),
            doc_type: "production_recipe".to_string(),
            template_content: "生产配方打印模板（含染料配方、工艺参数）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 47,
            name: "采购合同打印模板".to_string(),
            doc_type: "purchase_contract".to_string(),
            template_content: "采购合同打印模板（含合同条款、供应商信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 48,
            name: "采购质检单打印模板".to_string(),
            doc_type: "purchase_inspection".to_string(),
            template_content: "采购质检单打印模板（含检验项目、合格率）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 49,
            name: "采购退货单打印模板".to_string(),
            doc_type: "purchase_return".to_string(),
            template_content: "采购退货单打印模板（含退货原因、退货明细）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 50,
            name: "8D质量报告打印模板".to_string(),
            doc_type: "quality_8d_report".to_string(),
            template_content: "8D质量报告打印模板（含问题分析、纠正措施）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 51,
            name: "质检记录打印模板".to_string(),
            doc_type: "quality_inspection_record".to_string(),
            template_content: "质检记录打印模板（含检验项目、评分结果）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 52,
            name: "质量问题单打印模板".to_string(),
            doc_type: "quality_issue".to_string(),
            template_content: "质量问题单打印模板（含问题描述、处理方案）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 53,
            name: "安全事故报告打印模板".to_string(),
            doc_type: "safety_accident_report".to_string(),
            template_content: "安全事故报告打印模板（含事故经过、处理措施）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 54,
            name: "销售发货单打印模板".to_string(),
            doc_type: "sales_delivery".to_string(),
            template_content: "销售发货单打印模板（含发货明细、物流信息）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 55,
            name: "销售报价单打印模板".to_string(),
            doc_type: "sales_quotation".to_string(),
            template_content: "销售报价单打印模板（含报价明细、有效期）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 56,
            name: "销售退货单打印模板".to_string(),
            doc_type: "sales_return".to_string(),
            template_content: "销售退货单打印模板（含退货原因、退货明细）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 57,
            name: "排程结果打印模板".to_string(),
            doc_type: "scheduling_result".to_string(),
            template_content: "排程结果打印模板（含排产计划、资源分配）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 58,
            name: "社保缴纳记录打印模板".to_string(),
            doc_type: "social_insurance_record".to_string(),
            template_content: "社保缴纳记录打印模板（含缴费基数、险种明细）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 59,
            name: "固废处置打印模板".to_string(),
            doc_type: "solid_waste_disposal".to_string(),
            template_content: "固废处置打印模板（含处置方式、合规记录）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 60,
            name: "供应商评级打印模板".to_string(),
            doc_type: "supplier_evaluation_record".to_string(),
            template_content: "供应商评级打印模板（含评分指标、评级结果）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 61,
            name: "不合格品处理打印模板".to_string(),
            doc_type: "unqualified_product".to_string(),
            template_content: "不合格品处理打印模板（含处置方式、原因分析）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 62,
            name: "工资记录打印模板".to_string(),
            doc_type: "wage_record".to_string(),
            template_content: "工资记录打印模板（含计件工资、工序明细）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
        PrintTemplateDto {
            id: 63,
            name: "成品布入库标签打印模板".to_string(),
            doc_type: "inventory_piece_label".to_string(),
            template_content: "成品布入库标签打印模板（含款号、品名、缸号、色号、批次、匹号、米数、重量、幅宽、克重、等级、条码）".to_string(),
            is_default: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        },
    ]
}

/// 获取打印模板列表：读取 `print_templates` 表全部模板行（按 id 升序）
/// 打印模板列表的筛选参数：四个维度均为可选，空串按未传处理。
#[derive(Debug, Default, Deserialize)]
pub struct PrintTemplateListQuery {
    pub keyword: Option<String>,
    pub module: Option<String>,
    #[serde(rename = "type")]
    pub r#type: Option<String>,
    pub status: Option<String>,
}

/// 把用户输入里的 LIKE 通配符与转义符转义掉，保证子串匹配语义不越界。
fn escape_like_pattern(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub async fn list_print_templates(
    State(state): State<AppState>,
    _auth: AuthContext,
    Query(filter): Query<PrintTemplateListQuery>,
) -> Result<axum::Json<ApiResponse<Vec<PrintTemplateRecord>>>, AppError> {
    let mut query = print_template::Entity::find();
    if let Some(module) = filter.module.as_deref().filter(|s| !s.is_empty()) {
        query = query.filter(print_template::Column::Module.eq(module));
    }
    if let Some(kind) = filter.r#type.as_deref().filter(|s| !s.is_empty()) {
        query = query.filter(print_template::Column::TemplateType.eq(kind));
    }
    if let Some(status) = filter.status.as_deref().filter(|s| !s.is_empty()) {
        query = query.filter(print_template::Column::Status.eq(status));
    }
    // 关键字跨模板码/名称/描述做不区分大小写的子串匹配，SQL LIKE 通配符需转义，
    // 否则用户输入 % 或 _ 会放大命中面。
    if let Some(keyword) = filter
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pattern = format!("%{}%", escape_like_pattern(keyword));
        query = query.filter(
            Condition::any()
                .add(print_template::Column::TemplateCode.like(&pattern))
                .add(print_template::Column::TemplateName.like(&pattern))
                .add(print_template::Column::Description.like(&pattern)),
        );
    }
    let models = query
        .order_by(print_template::Column::Id, Order::Asc)
        .all(&*state.db)
        .await?;
    let records: Vec<PrintTemplateRecord> = models.into_iter().map(to_record).collect();
    Ok(axum::Json(ApiResponse::success(records)))
}

/// 获取单个打印模板详情，找不到时返回 404 not_found
pub async fn get_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<axum::Json<ApiResponse<PrintTemplateRecord>>, AppError> {
    let model = print_template::Entity::find_by_id(id)
        .one(&*state.db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("打印模板 {} 不存在", id)))?;
    Ok(axum::Json(ApiResponse::success(to_record(model))))
}

/// 将 print_templates 行映射为出参结构：字段名/序列化键与前端契约保持一致，
/// 时间列以 RFC3339 字符串输出（created_at/updated_at 仍为 String）。
fn to_record(m: print_template::Model) -> PrintTemplateRecord {
    PrintTemplateRecord {
        id: m.id,
        template_code: m.template_code,
        template_name: m.template_name,
        description: m.description,
        module: m.module,
        template_type: m.template_type,
        doc_type: m.doc_type,
        paper_size: m.paper_size,
        orientation: m.orientation,
        copies_default: m.copies_default,
        default_target_name: m.default_target_name,
        content: m.content,
        css_styles: m.css_styles,
        variables: m.variables,
        status: m.status,
        is_default: m.is_default,
        created_by: m.created_by,
        created_by_name: m.created_by_name,
        created_at: m.created_at.to_rfc3339(),
        updated_at: m.updated_at.to_rfc3339(),
    }
}

/// 按 id 取模板行，缺失时返回 404（供 set-default / copy / preview / print 复用）。
///
/// 管理面读取：停用（inactive）行同样必须读得到，运营要靠列表/详情/预览核对哪些
/// 模板处于停用待启用状态。启用位不作过滤；「实际出件」的启用位门在打印解析侧
/// （print_task_handler::load_active_default_template 与 load_printable_template），
/// 管理面与打印面口径不同是有意的。
async fn load_template(
    db: &sea_orm::DatabaseConnection,
    id: i32,
) -> Result<print_template::Model, AppError> {
    print_template::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("打印模板 {} 不存在", id)))
}

#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Clone, serde::Serialize)]
pub struct PrintTemplateRecord {
    pub id: i32,
    pub template_code: String,
    pub template_name: String,
    pub description: String,
    pub module: String,
    #[serde(rename = "type")]
    pub template_type: String,
    /// 渲染链路查找键（列 NOT NULL）：打印任务按本列取「启用且默认」模板，必须在出参里可见，
    /// 否则前端既看不到模板对应哪种单据，也无法在编辑时保留它。
    pub doc_type: String,
    pub paper_size: String,
    pub orientation: String,
    /// 缺省打印份数（受理请求未覆盖份数时取本列）
    pub copies_default: i16,
    /// 缺省打印目标符号名（可空列）：为空时发起打印必须显式指定 target_name
    pub default_target_name: Option<String>,
    pub content: String,
    pub css_styles: String,
    pub variables: serde_json::Value,
    pub status: String,
    pub is_default: bool,
    pub created_by: i32,
    pub created_by_name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, serde::Serialize)]
pub struct PrintTemplatePreviewResponse {
    pub html: String,
    pub variables: serde_json::Value,
}

#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize, Validate)]
pub struct CreatePrintTemplateRequest {
    #[validate(length(min = 1, max = 100, message = "模板名称长度须为 1-100 字符"))]
    pub template_name: String,
    /// 渲染链路查找键，必填且须属 [`SUPPORTED_DOC_TYPES`]：缺它或写错它的模板永远不会被
    /// `load_active_default_template(doc_type)` 命中，等于建出一张打不出字的模板。
    pub doc_type: String,
    #[validate(length(max = 100, message = "模板编码长度不得超过 100 字符"))]
    pub template_code: Option<String>,
    #[validate(length(max = 500, message = "描述长度不得超过 500 字符"))]
    pub description: Option<String>,
    pub module: Option<String>,
    #[serde(rename = "type")]
    pub template_type: Option<String>,
    pub paper_size: Option<String>,
    pub orientation: Option<String>,
    pub copies_default: Option<i16>,
    #[validate(length(max = 100, message = "默认打印目标编码长度不得超过 100 字符"))]
    pub default_target_name: Option<String>,
    pub content: Option<String>,
    pub css_styles: Option<String>,
    pub variables: Option<serde_json::Value>,
    pub is_default: Option<bool>,
    pub status: Option<String>,
}

#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize, Validate)]
pub struct UpdatePrintTemplateRequest {
    #[validate(length(min = 1, max = 100, message = "模板名称长度须为 1-100 字符"))]
    pub template_name: Option<String>,
    pub doc_type: Option<String>,
    #[validate(length(max = 100, message = "模板编码长度不得超过 100 字符"))]
    pub template_code: Option<String>,
    #[validate(length(max = 500, message = "描述长度不得超过 500 字符"))]
    pub description: Option<String>,
    pub module: Option<String>,
    #[serde(rename = "type")]
    pub template_type: Option<String>,
    pub paper_size: Option<String>,
    pub orientation: Option<String>,
    pub copies_default: Option<i16>,
    /// 可空列三态：键缺席=保持原值、显式 `null`=清空、有值=覆盖。显式 `null` 会被 serde_json
    /// 折叠成外层 `None`，必须挂 `deserialize_with = "double_option"` 才能区分（范式同
    /// `aging_alert_rule_handler`）。
    #[serde(default, deserialize_with = "double_option")]
    pub default_target_name: Option<Option<String>>,
    pub content: Option<String>,
    pub css_styles: Option<String>,
    pub variables: Option<serde_json::Value>,
    pub is_default: Option<bool>,
    pub status: Option<String>,
}

fn double_option<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Deserialize::deserialize(de).map(Some)
}

/// 校验模板的单据类型查找键：非空且逐字符属于 [`SUPPORTED_DOC_TYPES`]，否则 fail-visible 400
/// 点名非法值。词表外取值会让模板成为"存得进、打不出"的影子配置，绝不静默放行。
fn validate_template_doc_type(doc_type: &str) -> Result<(), AppError> {
    if doc_type.trim().is_empty() {
        return Err(AppError::validation_displayable(
            "打印模板必须指定单据类型（doc_type），否则渲染链路无法命中该模板",
        ));
    }
    if !SUPPORTED_DOC_TYPES.contains(&doc_type) {
        return Err(AppError::validation_displayable(format!(
            "打印模板单据类型非法（须为打印链路支持的单据类型）：{doc_type}"
        )));
    }
    Ok(())
}

/// 校验模板缺省份数：列 `SMALLINT NOT NULL DEFAULT 1` 带 `BETWEEN 1 AND 99` CHECK，
/// 越界必须先转 400 点名，否则落库时撞 CHECK 变 500。
fn validate_copies_default(copies: Option<i16>) -> Result<Option<i16>, AppError> {
    match copies {
        Some(v) if (1..=99).contains(&v) => Ok(Some(v)),
        Some(v) => Err(AppError::validation_displayable(format!(
            "打印模板缺省份数须在 1-99 之间：{v}"
        ))),
        None => Ok(None),
    }
}

/// 归一模板缺省打印目标：去空白后空串视为"未配置"（存 NULL），避免以空串冒充目标符号名
/// 让受理侧 `find_enabled_target("")` 报"目标未配置"这种误导性失败。
fn normalize_target_override(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn now_active_value() -> sea_orm::ActiveValue<sea_orm::entity::prelude::DateTimeWithTimeZone> {
    Set(chrono::Utc::now().into())
}

pub async fn create_print_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePrintTemplateRequest>,
) -> Result<axum::Json<ApiResponse<PrintTemplateRecord>>, AppError> {
    info!("用户 {} 创建打印模板：{}", auth.username, req.template_name);
    req.validate()?;
    validate_template_doc_type(&req.doc_type)?;
    let copies_default = validate_copies_default(req.copies_default)?;

    let template_code = req.template_code.clone().unwrap_or_else(|| {
        format!(
            "TPL_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        )
    });
    let module = req
        .module
        .clone()
        .unwrap_or_else(|| "logistics".to_string());
    let is_default = req.is_default.unwrap_or(false);
    // doc_type 由请求显式提供并已通过 SUPPORTED_DOC_TYPES 校验：它才是"单据→模板"的查找键，
    // 早先以 template_code 冒充会让新建模板永远命中不到渲染链路（存得进、打不出）。
    let doc_type = req.doc_type.clone();
    // 新建行的生效状态：请求未给 status 时落库为列默认 'active'（与词表启用 token 同值），
    // 只有生效为启用的新默认行才有资格把同 doc_type 的旧启用默认行降位。
    let claimed_status = req
        .status
        .clone()
        .unwrap_or_else(|| print_template_status::ACTIVE.to_string());
    let default_target_name = normalize_target_override(req.default_target_name);

    let active = print_template::ActiveModel {
        id: Default::default(),
        template_code: Set(template_code),
        template_name: Set(req.template_name),
        description: req.description.map(Set).unwrap_or_default(),
        module: Set(module),
        template_type: req.template_type.map(Set).unwrap_or_default(),
        doc_type: Set(doc_type.clone()),
        paper_size: req.paper_size.map(Set).unwrap_or_default(),
        orientation: req.orientation.map(Set).unwrap_or_default(),
        copies_default: copies_default.map(Set).unwrap_or_default(),
        // 可空列：未配置即落 NULL（列 DEFAULT NULL），不用 unwrap_or_default 造出空串目标
        default_target_name: Set(default_target_name),
        content: req.content.map(Set).unwrap_or_default(),
        css_styles: req.css_styles.map(Set).unwrap_or_default(),
        variables: req.variables.map(Set).unwrap_or_default(),
        status: req.status.map(Set).unwrap_or_default(),
        is_default: Set(is_default),
        created_by: Set(auth.user_id),
        created_by_name: Set(auth.username.clone()),
        ..Default::default()
    };

    if is_default && claimed_status == print_template_status::ACTIVE {
        // 同单据类型（doc_type）至多一个「启用且默认」行：先降位
        // 其余「同键且未停用」的默认行、再落新行，置于同一事务内。互斥按 doc_type（渲染
        // 链路查找键）而非 module，否则同 doc_type 下别的 module 的旧默认行（如内置种子行）
        // 恒遮蔽新默认行，停用/启用形同虚设；种子行被用户新默认行降位是预期语义（租户
        // 自定义默认即取代内置默认，种子行仍可在模板管理页经显式 id 打印，前提是其启用位
        // 为 active）；停用行不降位（其默认位留存给运营，重新启用只恢复出件资格、不发起
        // 竞位）；本行生效为停用时不发起竞位——停用行不能把在任启用默认行打下来。
        let txn = state.db.begin().await?;
        print_template::Entity::update_many()
            .col_expr(
                print_template::Column::IsDefault,
                sea_orm::sea_query::Expr::value(false),
            )
            .filter(print_template::Column::DocType.eq(doc_type.as_str()))
            .filter(print_template::Column::IsDefault.eq(true))
            .filter(print_template::Column::Status.eq(print_template_status::ACTIVE))
            .exec(&txn)
            .await?;
        let model = active.insert(&txn).await?;
        txn.commit().await?;
        return Ok(axum::Json(ApiResponse::success_with_message(
            to_record(model),
            "打印模板创建成功",
        )));
    }

    let model = active.insert(&*state.db).await?;
    Ok(axum::Json(ApiResponse::success_with_message(
        to_record(model),
        "打印模板创建成功",
    )))
}

pub async fn update_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpdatePrintTemplateRequest>,
) -> Result<axum::Json<ApiResponse<PrintTemplateRecord>>, AppError> {
    info!("用户 {} 更新打印模板 ID: {}", auth.username, id);
    req.validate()?;
    if let Some(v) = req.doc_type.as_deref() {
        validate_template_doc_type(v)?;
    }
    let copies_default = validate_copies_default(req.copies_default)?;

    let existing = load_template(&*state.db, id).await?;
    // into_active_model 会移动存量行，之后再读不到，先算生效值。
    let doc_type_for_default = req
        .doc_type
        .clone()
        .unwrap_or_else(|| existing.doc_type.clone());
    let effective_status = req
        .status
        .clone()
        .unwrap_or_else(|| existing.status.clone());
    // 生效默认位，撞位点名守卫判据用。请求未带 is_default 时沿用存量值，存量默认位
    // 会随启用一起生效。existing 随后被移入 ActiveModel 就读不到了，在这里先算好。
    let effective_is_default = req.is_default.unwrap_or(existing.is_default);

    let mut active: print_template::ActiveModel = existing.into_active_model();
    if let Some(v) = req.template_name {
        active.template_name = Set(v);
    }
    if let Some(v) = req.template_code {
        active.template_code = Set(v);
    }
    if let Some(v) = req.description {
        active.description = Set(v);
    }
    if let Some(v) = req.module {
        active.module = Set(v);
    }
    if let Some(v) = req.template_type {
        active.template_type = Set(v);
    }
    if let Some(v) = req.paper_size {
        active.paper_size = Set(v);
    }
    if let Some(v) = req.orientation {
        active.orientation = Set(v);
    }
    if let Some(v) = req.doc_type {
        active.doc_type = Set(v);
    }
    if let Some(v) = copies_default {
        active.copies_default = Set(v);
    }
    // 可空列三态：键缺席不动、显式 null 清空、有值覆盖
    if let Some(v) = req.default_target_name {
        active.default_target_name = Set(normalize_target_override(v));
    }
    if let Some(v) = req.content {
        active.content = Set(v);
    }
    if let Some(v) = req.css_styles {
        active.css_styles = Set(v);
    }
    if let Some(v) = req.variables {
        active.variables = Set(v);
    }
    if let Some(v) = req.status {
        active.status = Set(v);
    }

    if req.is_default == Some(true) && effective_status == print_template_status::ACTIVE {
        // 默认位竞位（update 口）：
        // 1. 互斥按 doc_type（渲染链路的查找键）而非 module，否则同 doc_type 下别的
        //    module 的旧默认行（如内置种子行）恒遮蔽新默认行，用户的停用/启用影响不到
        //    实际出件。
        // 2. 只降「未停用」的默认行：停用行不出件，其默认位留存，管理面照常可见可编辑。
        // 3. 单纯切换状态位（未显式请求置默认位）一律不清任何行，重新启用也不竞位；
        //    存量库「重新启用的停用默认行与在任默认行并存」由解析侧按 id 升序取首行保
        //    确定性，运营要换默认行必须走显式设默认（本口或 set-default 口）。
        let txn = state.db.begin().await?;
        print_template::Entity::update_many()
            .col_expr(
                print_template::Column::IsDefault,
                sea_orm::sea_query::Expr::value(false),
            )
            .filter(print_template::Column::DocType.eq(doc_type_for_default.as_str()))
            .filter(print_template::Column::IsDefault.eq(true))
            .filter(print_template::Column::Status.eq(print_template_status::ACTIVE))
            .filter(print_template::Column::Id.ne(id))
            .exec(&txn)
            .await?;
        active.is_default = Set(true);
        active.updated_at = now_active_value();
        let model = active.update(&txn).await?;
        txn.commit().await?;
        return Ok(axum::Json(ApiResponse::success_with_message(
            to_record(model),
            "打印模板更新成功",
        )));
    }

    // 默认位撞位的本行自降位处理，只读探测，置于非竞位腿一切写入之前。判据是"写完之后的
    // 生效形态恰好是 启用且默认"，且生效默认位来自存量留存（竞位腿已在上方处理显式请求置
    // 默认位并返回，走到这里说明本次没有显式请求上任）。同一判据涉及两类形态：把带默认位的
    // 停用行只改状态重新启用，以及把启用默认行只改单据类型移进别的单据类型——二者都会让本行
    // 落到"启用且默认"，撞上库侧部分唯一索引 uq_print_template_active_default（同 doc_type
    // 至多一行启用且默认）。本次未显式请求置默认，本行不该夺在任默认行的位，故只把本行自身
    // is_default 降为 false 再写状态，在任默认行与其余行一律不动：重新启用只恢复出件资格不竞位，
    // 更新在唯一索引下照常成功。停用行留存自身默认位本就合法（生效状态非启用即不撞位），
    // 建模板与设默认口各自竞位不经此处。
    if effective_is_default && effective_status == print_template_status::ACTIVE {
        let occupying = print_template::Entity::find()
            .filter(print_template::Column::DocType.eq(doc_type_for_default.as_str()))
            .filter(print_template::Column::Status.eq(print_template_status::ACTIVE))
            .filter(print_template::Column::IsDefault.eq(true))
            .filter(print_template::Column::Id.ne(id))
            .one(&*state.db)
            .await?;
        if occupying.is_some() {
            active.is_default = Set(false);
        }
    }

    if let Some(v) = req.is_default {
        active.is_default = Set(v);
    }
    active.updated_at = now_active_value();
    let model = active.update(&*state.db).await?;
    Ok(axum::Json(ApiResponse::success_with_message(
        to_record(model),
        "打印模板更新成功",
    )))
}

/// 删除打印模板。`print_tasks` 以 template_id 外键指向本行，直接删会被数据库拒绝，
/// 故先数引用：有台账即拒绝删除并点名条数，下线模板改用停用（status=inactive）。
pub async fn delete_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<axum::Json<ApiResponse<()>>, AppError> {
    info!("用户 {} 删除打印模板 ID: {}", auth.username, id);

    load_template(&*state.db, id).await?;

    let referenced_by_tasks = print_task::Entity::find()
        .filter(print_task::Column::TemplateId.eq(id))
        .count(&*state.db)
        .await?;
    if referenced_by_tasks > 0 {
        return Err(AppError::business_displayable(format!(
            "该打印模板已有 {} 条打印任务台账，删除会抹掉打印历史，请改为停用",
            referenced_by_tasks
        )));
    }

    print_template::Entity::delete_by_id(id)
        .exec(&*state.db)
        .await?;

    Ok(axum::Json(ApiResponse::success_with_message(
        (),
        "打印模板删除成功",
    )))
}

/// 预览打印模板：渲染 HTML 回显给模板管理页，属于管理面可视化，不出 docx、不派发
/// 任务。停用（inactive）模板同样允许预览，运营要靠它核对模板内容与待启用效果；
/// 出件口的启用位门不作用于本入口（与打印面口径不同是有意的，见 [`load_template`]）。
pub async fn preview_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    body: OptionalJson<serde_json::Value>,
) -> Result<axum::Json<ApiResponse<PrintTemplatePreviewResponse>>, AppError> {
    info!("用户 {} 预览打印模板 ID: {}", auth.username, id);

    let record = to_record(load_template(&*state.db, id).await?);

    let variables = body
        .0
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    // 层 1：文本上下文一律转义，防 template_name 与请求体变量值成注入载体
    let safe_name = escape_html(&record.template_name);
    let safe_css = sanitize_css_block(&record.css_styles);
    // 层 3：CSP 禁脚本执行，仅放样式与内联图片，纵深兜住 content 与净化残留
    let mut html = format!(
        "<html><head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:\"><title>{}</title><style>{}</style></head><body><h3>{}</h3><div>{}</div></body></html>",
        safe_name, safe_css, safe_name, record.content
    );
    for (key, value) in &variables {
        let placeholder = format!("{{{{{}}}}}", key);
        // JSON 字符串按标量取原文再转义，避免 to_string() 把引号当业务文本塞进页面
        let value_text = match value {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        html = html.replace(&placeholder, &escape_html(&value_text));
    }

    Ok(axum::Json(ApiResponse::success(
        PrintTemplatePreviewResponse {
            html,
            variables: serde_json::Value::Object(variables),
        },
    )))
}

/// 从可选请求体中读取打印所需的单据实例主键（`doc_id`）。缺失即 `None`，由调用方转 fail-visible 400。
/// `doc_id` 为多态单据引用（BIGINT），按 i64 读取；非数字/越界一律视为缺失，不臆造样例打印。
fn extract_doc_id(body: &OptionalJson<serde_json::Value>) -> Option<i64> {
    body.0
        .as_ref()
        .and_then(|v| v.get("doc_id"))
        .and_then(|v| v.as_i64())
}

/// 从可选请求体中读取打印目标符号名覆盖（`target_name`），供模板打印时指定设备/池。
fn extract_target_override(body: &OptionalJson<serde_json::Value>) -> Option<String> {
    body.0
        .as_ref()
        .and_then(|v| v.get("target_name"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `POST /print-templates/{id}/print`：以某打印模板发起一次真实打印任务（受理 + 后台派发）。
///
/// 模板管理页的“打印”按钮无单据实例上下文：本端点必须经请求体显式提供 `doc_id`（打印哪一张单据），
/// 缺失即 fail-visible 400「打印需指定单据实例」，绝不伪造样例打印或空跑。据模板 id 载入模板取其
/// doc_type 与缺省参数，复用 [`print_task_handler::submit_print_task`] 走与 `POST /print-tasks`
/// 完全相同的受理链路（校验→落 pending→后台生成 docx→派发），成功返回 `{ id, job_code }` 供前端轮询。
///
/// 本入口按显式模板 id 出件，停用模板会被受理侧的启用位门（load_printable_template）
/// 404 拒绝：管理面读取先行只为拿到模板行做参数装配，不代表停用模板可打印。
pub async fn print_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    body: OptionalJson<serde_json::Value>,
) -> Result<axum::Json<ApiResponse<PrintTaskJobRef>>, AppError> {
    info!("用户 {} 使用打印模板打印 ID: {}", auth.username, id);

    let template = load_template(&*state.db, id).await?;
    let doc_id = extract_doc_id(&body).ok_or_else(|| {
        AppError::validation_displayable(
            "打印需指定单据实例（请求体缺少 doc_id，禁止伪造样例打印）",
        )
    })?;

    let req = CreatePrintTaskRequest {
        doc_type: template.doc_type.clone(),
        doc_id,
        target_name: extract_target_override(&body),
        template_id: Some(id),
        copies: None,
        paper_size: None,
        orientation: None,
        margin_top_mm: None,
        margin_bottom_mm: None,
        margin_left_mm: None,
        margin_right_mm: None,
        barcode_enabled: None,
    };
    let job_ref = submit_print_task(&state, &auth, req).await?;

    record_print_audit(&state, &auth, "print_template", id);

    Ok(axum::Json(ApiResponse::success_with_message(
        job_ref,
        "打印任务已受理",
    )))
}

pub async fn set_default_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<axum::Json<ApiResponse<()>>, AppError> {
    info!("用户 {} 设置打印模板默认 ID: {}", auth.username, id);

    let existing = load_template(&*state.db, id).await?;
    let doc_type = existing.doc_type.clone();
    // 竞位资格以本行当前启用位为准：停用行不得把在任的「启用且默认」行打下来，
    // 只留存自身默认位（重新启用只恢复出件资格，不发起竞位；要换默认行须再次显式设默认）。
    let claimant_active = existing.status == print_template_status::ACTIVE;

    if claimant_active {
        // 互斥按 doc_type（渲染链路查找键）而非 module；只降同 doc_type 下未停用的
        // 在任默认行；种子行被用户自建默认行降位是预期语义（自定义默认取代内置默认，
        // 种子行仍可在模板管理页经显式 id 出件，前提是其启用位为 active）。
        let txn = state.db.begin().await?;
        print_template::Entity::update_many()
            .col_expr(
                print_template::Column::IsDefault,
                sea_orm::sea_query::Expr::value(false),
            )
            .filter(print_template::Column::DocType.eq(doc_type.as_str()))
            .filter(print_template::Column::IsDefault.eq(true))
            .filter(print_template::Column::Status.eq(print_template_status::ACTIVE))
            .filter(print_template::Column::Id.ne(id))
            .exec(&txn)
            .await?;
        let mut active: print_template::ActiveModel = existing.into_active_model();
        active.is_default = Set(true);
        active.updated_at = now_active_value();
        active.update(&txn).await?;
        txn.commit().await?;
    } else {
        // 停用行设默认：只置自身默认位，不清任何在任行。
        let mut active: print_template::ActiveModel = existing.into_active_model();
        active.is_default = Set(true);
        active.updated_at = now_active_value();
        active.update(&*state.db).await?;
    }

    Ok(axum::Json(ApiResponse::success_with_message(
        (),
        "默认打印模板设置成功",
    )))
}

pub async fn copy_print_template(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<axum::Json<ApiResponse<PrintTemplateRecord>>, AppError> {
    info!("用户 {} 复制打印模板 ID: {}", auth.username, id);

    let source = load_template(&*state.db, id).await?;
    let new_code = format!(
        "{}_COPY_{}",
        source.template_code,
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    );

    // 复制为新行：逐列沿用来源模板（含纸张/方向/边距/条码布局），仅重置编码/名称/默认/状态/创建人。
    let active = print_template::ActiveModel {
        id: Default::default(),
        template_code: Set(new_code),
        template_name: Set(format!("{}_副本", source.template_name)),
        description: Set(source.description.clone()),
        module: Set(source.module.clone()),
        template_type: Set(source.template_type.clone()),
        doc_type: Set(source.doc_type.clone()),
        paper_size: Set(source.paper_size.clone()),
        orientation: Set(source.orientation.clone()),
        copies_default: Set(source.copies_default),
        margin_top_mm: Set(source.margin_top_mm),
        margin_bottom_mm: Set(source.margin_bottom_mm),
        margin_left_mm: Set(source.margin_left_mm),
        margin_right_mm: Set(source.margin_right_mm),
        barcode_default: Set(source.barcode_default),
        default_target_name: Set(source.default_target_name.clone()),
        content: Set(source.content.clone()),
        css_styles: Set(source.css_styles.clone()),
        variables: Set(source.variables.clone()),
        is_default: Set(false),
        status: Set(print_template_status::ACTIVE.to_string()),
        created_by: Set(auth.user_id),
        created_by_name: Set(auth.username.clone()),
        ..Default::default()
    };
    let model = active.insert(&*state.db).await?;

    Ok(axum::Json(ApiResponse::success_with_message(
        to_record(model),
        "打印模板复制成功",
    )))
}

/// 销售发货单面料细码单 xlsx 导出（路由 /orders/{id}/deliveries/{delivery_id}/codex-sheet）。
///
/// 鉴权与既有 docx 打印端点同一形态（AuthContext 提取器 + 同一路由前缀，权限键同为
/// /api/v1/erp/sales/orders）；明细取数按 id 升序逐匹成行，产品名称走 LoaderTrait
/// `load_one` 单次查询范式（禁止逐行再查），缸号聚合与版式全部收敛在
/// [`crate::services::print_service::codex_sheet`]，本 handler 只装配入参。
/// 货款总计大写金额由本 handler 计算注入，结余类金额取该客户最近一期应收对账单。
pub async fn sales_delivery_codex_sheet_xlsx(
    // 路由为 /orders/{id}/deliveries/{delivery_id}/codex-sheet（两段参数），
    // axum Path 单值提取多段路径会 500，必须用 tuple 提取并取第二段
    Path((_order_id, delivery_id)): Path<(i32, i32)>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    use crate::models::{
        ar_reconciliation, company_profile, customer, product, sales_delivery, sales_delivery_item,
        user,
    };
    use crate::services::print_service::codex_sheet::{
        self, CodexSheetCompanyInfo, CodexSheetInput, DEFAULT_BRANCH_OFFICE_ADDRESS,
        DEFAULT_BRANCH_OFFICE_NAME, DEFAULT_COMPANY_NAME, DEFAULT_DEPARTMENT, DEFAULT_DOC_NAME,
        DEFAULT_HQ_ADDRESS, DEFAULT_PHONE,
    };
    use rust_decimal::Decimal;
    use sea_orm::{LoaderTrait, ModelTrait};

    let db = &*state.db;
    let delivery = sales_delivery::Entity::find_by_id(delivery_id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("销售发货单 {} 未找到", delivery_id)))?;
    let customer = delivery
        .find_related(customer::Entity)
        .one(db)
        .await?
        .ok_or_else(|| {
            AppError::not_found(format!(
                "销售发货单 {} 的客户档案(ID={})缺失",
                delivery_id, delivery.customer_id
            ))
        })?;
    let creator = delivery
        .find_related(user::Entity)
        .one(db)
        .await?
        .ok_or_else(|| {
            AppError::not_found(format!(
                "销售发货单 {} 的制单人账号(ID={})缺失",
                delivery_id, delivery.created_by
            ))
        })?;
    let items = sales_delivery_item::Entity::find()
        .filter(sales_delivery_item::Column::DeliveryId.eq(delivery_id))
        .order_by(sales_delivery_item::Column::Id, sea_orm::Order::Asc)
        .all(db)
        .await?;
    let loaded = items.load_one(product::Entity, db).await?;
    let product_names: Vec<String> = items
        .iter()
        .zip(loaded)
        .map(|(item, found)| {
            found.map(|p| p.name).ok_or_else(|| {
                AppError::not_found(format!(
                    "销售发货单 {} 的明细产品档案(ID={})缺失",
                    delivery_id, item.product_id
                ))
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;

    // T-12 总重量：按明细 stock_id 批量取库存匹重量求和（一次 IN 查询，禁逐行再查）。
    // stock_id 为空或对应匹无 weight 数据的明细行不参与聚合，不造兜底重量。
    let stock_ids: Vec<i32> = items
        .iter()
        .filter_map(|item| item.stock_id)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let total_weight = if stock_ids.is_empty() {
        Decimal::ZERO
    } else {
        inventory_piece::Entity::find()
            .filter(inventory_piece::Column::Id.is_in(stock_ids))
            .all(db)
            .await?
            .iter()
            .filter_map(|piece| piece.weight.as_ref())
            .fold(Decimal::ZERO, |acc, w| acc + *w)
    };

    let rows = codex_sheet::group_items_by_dye_lot(&items, &product_names)?;
    // 结余类金额取该客户最近一期应收对账单四字段（上单结余=opening_balance、应收=total_invoices、
    // 实收=total_collections、上期欠款=closing_balance）；客户尚无对账历史时为零往来，属真实业务态
    let latest_reconciliation = ar_reconciliation::Entity::find()
        .filter(ar_reconciliation::Column::CustomerId.eq(delivery.customer_id))
        .order_by_desc(ar_reconciliation::Column::ReconciliationDate)
        .one(db)
        .await?;
    let (previous_balance, receivable_amount, received_amount, previous_debt) =
        latest_reconciliation
            .map(|recon| {
                (
                    recon.opening_balance,
                    recon.total_invoices,
                    recon.total_collections,
                    recon.closing_balance,
                )
            })
            .unwrap_or((Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, Decimal::ZERO));
    // 抬头电话取公司档案单例行（与 services/print_service/docx.rs 的 load_letterhead 同源）。
    // 档案行缺失或该列为空时留空而不阻断打印：细码单是成品单据，电话只缺版式一格，
    // 整单打不出来才是事故；但两种缺失都点名记日志，不静默。
    let company_phone = match company_profile::Entity::find_by_id(
        crate::services::company_profile_service::COMPANY_PROFILE_ID,
    )
    .one(db)
    .await?
    {
        Some(profile) => match profile.phone.filter(|phone| !phone.trim().is_empty()) {
            Some(phone) => phone,
            None => {
                warn!(
                    delivery_id,
                    "细码单抬头电话留空：公司档案已存在但 phone 列为空或未填"
                );
                DEFAULT_PHONE.to_string()
            }
        },
        None => {
            warn!(
                delivery_id,
                "细码单抬头电话留空：company_profile 单例行(ID=1)缺失，属迁移播种异常或被误删"
            );
            DEFAULT_PHONE.to_string()
        }
    };
    let input = CodexSheetInput {
        // 单号占位参数：本切片直接用发货单号，不接单据号生成器
        sheet_no: delivery.delivery_no.clone(),
        customer_name: customer.customer_name.clone(),
        delivery_address: customer.address.clone().unwrap_or_default(),
        department: DEFAULT_DEPARTMENT.to_string(),
        sheet_date: delivery.delivery_date.to_string(),
        rows,
        previous_balance,
        received_amount,
        receivable_amount,
        previous_debt,
        prepared_by: creator.username.clone(),
        remark: delivery.remarks.clone().unwrap_or_default(),
        total_weight,
        company: CodexSheetCompanyInfo {
            company_name: DEFAULT_COMPANY_NAME.to_string(),
            doc_name: DEFAULT_DOC_NAME.to_string(),
            hq_address: DEFAULT_HQ_ADDRESS.to_string(),
            branch_office_name: DEFAULT_BRANCH_OFFICE_NAME.to_string(),
            branch_office_address: DEFAULT_BRANCH_OFFICE_ADDRESS.to_string(),
            phone: company_phone,
        },
    };
    let mut total_amount = rust_decimal::Decimal::ZERO;
    for row in &input.rows {
        let amount = row.unit_price.checked_mul(row.quantity).ok_or_else(|| {
            AppError::validation(format!(
                "细码单构建失败: 缸号 {} 金额计算溢出（单价 {} × 数量 {}）",
                row.dye_lot_no, row.unit_price, row.quantity
            ))
        })?;
        total_amount += amount;
    }
    let amount_words = crate::utils::amount_in_words::amount_in_words(total_amount);
    let bytes = codex_sheet::build_codex_sheet_xlsx(&input, Some(&amount_words))?;
    record_codex_sheet_audit(&state, &auth, delivery_id);
    Ok(crate::utils::xlsx_export::xlsx_response(
        bytes,
        &format!("sales_delivery_codex_sheet_{}", delivery_id),
    ))
}

/// 细码单 xlsx 导出审计（best-effort，不阻塞响应；口径同 record_print_audit，
/// 资源名与快照格式如实记 xlsx，不冒充 docx）
fn record_codex_sheet_audit(state: &AppState, auth: &AuthContext, delivery_id: i32) {
    let event = AuditEvent {
        user_id: Some(auth.user_id),
        username: Some(auth.username.clone()),
        operation_type: OperationType::Print,
        severity: Severity::Info,
        resource_type: Some("sales_delivery".to_string()),
        resource_id: Some(delivery_id.to_string()),
        resource_name: Some(format!("sales_delivery_codex_sheet_{}.xlsx", delivery_id)),
        description: Some(format!(
            "用户 {} 导出销售发货单 #{} 的面料细码单 xlsx",
            auth.username, delivery_id
        )),
        request_method: Some("GET".to_string()),
        request_path: Some(format!(
            "/api/v1/erp/sales/orders/0/deliveries/{}/codex-sheet",
            delivery_id
        )),
        before_snapshot: None,
        after_snapshot: Some(serde_json::json!({
            "doc_type": "sales_delivery",
            "doc_id": delivery_id,
            "format": "xlsx",
            "template": "codex_sheet",
        })),
    };
    let svc = Arc::new(AuditLogService::new(state.db.clone()));
    svc.record_async(event, None);
}
