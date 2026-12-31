//! 付款方式业务字典 handler（后台维护：列表/详情/新增/更新/停用切换）。
use axum::{
    Json,
    extract::{Path, State},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set, TransactionTrait,
};
use serde::Deserialize;
use tracing::info;

use crate::{
    container::AppState,
    middleware::auth_context::AuthContext,
    models::payment_method,
    utils::{error::AppError, response::ApiResponse},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpsertPaymentMethodRequest {
    pub method_code: String,
    pub method_name: String,
    pub enabled: Option<bool>,
    pub sort_order: Option<i32>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdatePaymentMethodRequest {
    pub method_name: Option<String>,
    pub enabled: Option<bool>,
    pub sort_order: Option<i32>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TogglePaymentMethodRequest {
    pub enabled: bool,
}

fn normalize_code(raw: &str) -> String {
    raw.trim().to_lowercase()
}

pub async fn list_payment_methods(
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<payment_method::Model>>>, AppError> {
    let rows = payment_method::Entity::find()
        .order_by(payment_method::Column::SortOrder, sea_orm::Order::Asc)
        .order_by(payment_method::Column::Id, sea_orm::Order::Asc)
        .all(&*state.db)
        .await?;
    Ok(Json(ApiResponse::success(rows)))
}

/// 单据下拉同步：仅返回启用中的付款方式（含默认排序）。
pub async fn list_payment_method_options(
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<payment_method::Model>>>, AppError> {
    let rows = payment_method::Entity::find()
        .filter(payment_method::Column::Enabled.eq(true))
        .order_by(payment_method::Column::SortOrder, sea_orm::Order::Asc)
        .order_by(payment_method::Column::Id, sea_orm::Order::Asc)
        .all(&*state.db)
        .await?;
    Ok(Json(ApiResponse::success(rows)))
}

pub async fn create_payment_method(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UpsertPaymentMethodRequest>,
) -> Result<Json<ApiResponse<payment_method::Model>>, AppError> {
    let txn = state.db.begin().await?;
    let code = normalize_code(&req.method_code);
    if code.is_empty() {
        return Err(AppError::validation_displayable("付款方式编码不能为空"));
    }
    if payment_method::Entity::find()
        .filter(payment_method::Column::MethodCode.eq(&code))
        .one(&txn)
        .await?
        .is_some()
    {
        return Err(AppError::business_displayable("付款方式编码已存在"));
    }
    if req.is_default == Some(true) {
        clear_default(&txn).await?;
    }
    let now = chrono::Utc::now();
    let model = payment_method::ActiveModel {
        method_code: Set(code),
        method_name: Set(req.method_name.trim().to_string()),
        enabled: Set(req.enabled.unwrap_or(true)),
        sort_order: Set(req.sort_order.unwrap_or(0)),
        is_default: Set(req.is_default.unwrap_or(false)),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    };
    let result = model.insert(&txn).await?;
    txn.commit().await?;
    info!(
        actor_id = auth.user_id,
        "付款方式创建成功: {}", result.method_code
    );
    Ok(Json(ApiResponse::success(result)))
}

pub async fn get_payment_method(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<payment_method::Model>>, AppError> {
    let row = payment_method::Entity::find_by_id(id)
        .one(&*state.db)
        .await?
        .ok_or_else(|| AppError::not_found("付款方式不存在"))?;
    Ok(Json(ApiResponse::success(row)))
}

pub async fn update_payment_method(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
    Json(req): Json<UpdatePaymentMethodRequest>,
) -> Result<Json<ApiResponse<payment_method::Model>>, AppError> {
    let txn = state.db.begin().await?;
    let existing = payment_method::Entity::find_by_id(id)
        .one(&txn)
        .await?
        .ok_or_else(|| AppError::not_found("付款方式不存在"))?;
    if req.is_default == Some(true) {
        clear_default(&txn).await?;
    }
    let mut model: payment_method::ActiveModel = existing.into();
    if let Some(name) = req.method_name {
        model.method_name = Set(name.trim().to_string());
    }
    if let Some(enabled) = req.enabled {
        model.enabled = Set(enabled);
    }
    if let Some(sort_order) = req.sort_order {
        model.sort_order = Set(sort_order);
    }
    if let Some(is_default) = req.is_default {
        model.is_default = Set(is_default);
    }
    model.updated_at = Set(chrono::Utc::now());
    let result = model.update(&txn).await?;
    txn.commit().await?;
    info!(
        actor_id = auth.user_id,
        "付款方式更新成功: {}", result.method_code
    );
    Ok(Json(ApiResponse::success(result)))
}

pub async fn toggle_payment_method(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
    Json(req): Json<TogglePaymentMethodRequest>,
) -> Result<Json<ApiResponse<payment_method::Model>>, AppError> {
    let mut model: payment_method::ActiveModel = payment_method::Entity::find_by_id(id)
        .one(&*state.db)
        .await?
        .ok_or_else(|| AppError::not_found("付款方式不存在"))?
        .into();
    model.enabled = Set(req.enabled);
    model.updated_at = Set(chrono::Utc::now());
    let result = model.update(&*state.db).await?;
    info!(
        actor_id = auth.user_id,
        "付款方式状态切换: {} -> {}", result.method_code, result.enabled
    );
    Ok(Json(ApiResponse::success(result)))
}

/// 取消当前默认（is_default=true 的行）——确保默认互斥。
async fn clear_default(txn: &sea_orm::DatabaseTransaction) -> Result<(), AppError> {
    use sea_orm::QueryFilter;
    payment_method::Entity::update_many()
        .col_expr(
            payment_method::Column::IsDefault,
            sea_orm::sea_query::Expr::value(false),
        )
        .filter(payment_method::Column::IsDefault.eq(true))
        .exec(txn)
        .await?;
    Ok(())
}
