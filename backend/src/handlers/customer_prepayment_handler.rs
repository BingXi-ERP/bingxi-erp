use crate::container::AppState;
use crate::middleware::auth_context::AuthContext;
use crate::models::{customer, customer_prepayment};
use crate::utils::error::AppError;
use crate::utils::ApiResponse;
use axum::{
    extract::{Path, Query, State},
    Json,
};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use serde::Deserialize;
use tracing::info;

#[derive(Debug, Deserialize)]
pub struct PrepaymentQuery {
    pub customer_id: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePrepaymentDto {
    pub customer_id: i32,
    pub amount: Decimal,
    pub payment_method: String,
    pub bank_reference: Option<String>,
    pub remark: Option<String>,
}

/** 按客户回查预收款入账（含作废历史），新增入账按 received_at 倒序 */
pub async fn list_prepayments(
    Query(params): Query<PrepaymentQuery>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<customer_prepayment::Model>>>, AppError> {
    let mut query = customer_prepayment::Entity::find();
    if let Some(customer_id) = params.customer_id {
        query = query.filter(customer_prepayment::Column::CustomerId.eq(customer_id));
    }
    let rows = query
        .order_by_desc(customer_prepayment::Column::ReceivedAt)
        .all(state.db.as_ref())
        .await?;
    Ok(Json(ApiResponse::success(rows)))
}

/** 现金或银行卡转账入账：入账金额即客户可用预收款额度 */
pub async fn create_prepayment(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(dto): Json<CreatePrepaymentDto>,
) -> Result<Json<ApiResponse<customer_prepayment::Model>>, AppError> {
    if dto.amount <= Decimal::ZERO {
        return Err(AppError::validation_displayable("入账金额必须大于 0"));
    }
    if dto.payment_method != "cash" && dto.payment_method != "bank_transfer" {
        return Err(AppError::validation_displayable(
            "入账方式仅支持现金或银行卡转账",
        ));
    }
    let db = state.db.as_ref();
    customer::Entity::find_by_id(dto.customer_id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("客户不存在"))?;
    let active = customer_prepayment::ActiveModel {
        customer_id: Set(dto.customer_id),
        amount: Set(dto.amount),
        payment_method: Set(dto.payment_method),
        bank_reference: Set(dto
            .bank_reference
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())),
        status: Set("active".to_string()),
        remark: Set(dto
            .remark
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())),
        created_by: Set(Some(auth.user_id)),
        ..Default::default()
    };
    let model = active.insert(db).await?;
    info!(
        "客户预收款入账 id={} customer={}",
        model.id, dto.customer_id
    );
    Ok(Json(ApiResponse::success(model)))
}

/** 作废入账：保留历史，不计入可用额度 */
pub async fn void_prepayment(
    Path(id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<customer_prepayment::Model>>, AppError> {
    let db = state.db.as_ref();
    let row = customer_prepayment::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("预收款入账记录不存在"))?;
    if row.status != "active" {
        return Err(AppError::business_displayable("只有有效入账可作废"));
    }
    let mut active: customer_prepayment::ActiveModel = row.into();
    active.status = Set("void".to_string());
    active.created_by = Set(Some(auth.user_id));
    let updated = active.update(db).await?;
    info!(
        "客户预收款入账作废 id={} customer={}",
        id, updated.customer_id
    );
    Ok(Json(ApiResponse::success(updated)))
}
