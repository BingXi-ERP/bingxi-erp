use crate::container::AppState;
use crate::middleware::auth_context::AuthContext;
use crate::models::{customer, customer_credit, customer_credit_approval_request};
use crate::utils::ApiResponse;
use crate::utils::error::AppError;
use crate::utils::optional_json::OptionalJson;
use axum::{
    Json,
    extract::{Path, Query, State},
};
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder,
    QuerySelect, Set, TransactionTrait,
};
use serde::Deserialize;
use tracing::info;

#[derive(Debug, Deserialize)]
pub struct ApprovalQuery {
    pub customer_id: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateApprovalRequestDto {
    pub customer_id: i32,
    pub requested_limit: Decimal,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DecisionDto {
    pub reason: Option<String>,
}

/** 按客户/状态回查额度审批历史（含生效时间与审批理由） */
pub async fn list_approval_requests(
    Query(params): Query<ApprovalQuery>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<customer_credit_approval_request::Model>>>, AppError> {
    let mut query = customer_credit_approval_request::Entity::find();
    if let Some(customer_id) = params.customer_id {
        query = query.filter(customer_credit_approval_request::Column::CustomerId.eq(customer_id));
    }
    if let Some(status) = params.status {
        query = query.filter(customer_credit_approval_request::Column::Status.eq(status));
    }
    let rows = query
        .order_by_desc(customer_credit_approval_request::Column::CreatedAt)
        .all(state.db.as_ref())
        .await?;
    Ok(Json(ApiResponse::success(rows)))
}

/** 提交额度新建/修改申请：只落 pending 审批请求，不直接改客户档案额度 */
pub async fn create_approval_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(dto): Json<CreateApprovalRequestDto>,
) -> Result<Json<ApiResponse<customer_credit_approval_request::Model>>, AppError> {
    if dto.requested_limit < Decimal::ZERO {
        return Err(AppError::validation_displayable("申请额度不能为负数"));
    }
    let db = state.db.as_ref();
    let cust = customer::Entity::find_by_id(dto.customer_id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("客户不存在"))?;
    let rating = customer_credit::Entity::find()
        .filter(customer_credit::Column::CustomerId.eq(dto.customer_id))
        .one(db)
        .await?;
    let previous_limit = rating
        .as_ref()
        .map(|r| r.credit_limit)
        .unwrap_or(cust.credit_limit);
    let active = customer_credit_approval_request::ActiveModel {
        customer_id: Set(dto.customer_id),
        requested_limit: Set(dto.requested_limit),
        previous_limit: Set(previous_limit),
        status: Set("pending".to_string()),
        applicant_id: Set(auth.user_id),
        approval_reason: Set(dto
            .reason
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())),
        ..Default::default()
    };
    let model = active.insert(db).await?;
    info!(
        "客户 {} 信用额度审批申请已提交：{}",
        dto.customer_id, model.id
    );
    Ok(Json(ApiResponse::success(model)))
}

/** 财务审批同意：事务内锁行，审批通过瞬间同步客户档案与既有评级额度并落生效时间 */
pub async fn approve_approval_request(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    OptionalJson(payload): OptionalJson<DecisionDto>,
) -> Result<Json<ApiResponse<customer_credit_approval_request::Model>>, AppError> {
    let txn = state.db.begin().await?;
    let req = customer_credit_approval_request::Entity::find_by_id(id)
        .lock_exclusive()
        .one(&txn)
        .await?
        .ok_or_else(|| AppError::not_found("审批申请不存在"))?;
    if req.status != "pending" {
        return Err(AppError::business_displayable("只有待审批的额度申请可审核"));
    }
    let mut active: customer_credit_approval_request::ActiveModel = req.clone().into();
    active.status = Set("approved".to_string());
    active.approver_id = Set(Some(auth.user_id));
    let reason = match payload {
        Some(d) => d
            .reason
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        None => None,
    };
    active.approval_reason = Set(reason);
    active.effective_at = Set(Some(chrono::Utc::now()));
    let updated = active.update(&txn).await?;

    if let Some(cust) = customer::Entity::find_by_id(req.customer_id)
        .one(&txn)
        .await?
    {
        let mut ca: customer::ActiveModel = cust.into();
        ca.credit_limit = Set(req.requested_limit);
        ca.update(&txn).await?;
    }
    if let Some(rating) = customer_credit::Entity::find()
        .filter(customer_credit::Column::CustomerId.eq(req.customer_id))
        .one(&txn)
        .await?
    {
        let used = rating.used_credit;
        let mut ra: customer_credit::ActiveModel = rating.into();
        ra.credit_limit = Set(req.requested_limit);
        ra.available_credit = Set(req.requested_limit - used);
        ra.update(&txn).await?;
    }
    txn.commit().await?;
    info!("客户 {} 信用额度审批通过：{}", req.customer_id, id);
    Ok(Json(ApiResponse::success(updated)))
}

/** 财务审批不同意：拒绝原因必填，不改动客户档案额度 */
pub async fn reject_approval_request(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    Json(dto): Json<DecisionDto>,
) -> Result<Json<ApiResponse<customer_credit_approval_request::Model>>, AppError> {
    let reason = dto.reason.unwrap_or_default().trim().to_string();
    if reason.is_empty() {
        return Err(AppError::validation_displayable(
            "不同意额度申请必须填写原因",
        ));
    }
    let db = state.db.as_ref();
    let req = customer_credit_approval_request::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("审批申请不存在"))?;
    if req.status != "pending" {
        return Err(AppError::business_displayable("只有待审批的额度申请可驳回"));
    }
    let mut active: customer_credit_approval_request::ActiveModel = req.into();
    active.status = Set("rejected".to_string());
    active.approver_id = Set(Some(auth.user_id));
    active.reject_reason = Set(Some(reason));
    let updated = active.update(db).await?;
    info!("客户 {} 信用额度审批驳回：{}", updated.customer_id, id);
    Ok(Json(ApiResponse::success(updated)))
}
