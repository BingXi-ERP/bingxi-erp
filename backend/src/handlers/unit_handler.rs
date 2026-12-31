//! 计量单位全局字典 handler（后台维护：列表/下拉选项/详情/新增/更新/删除/停用切换）。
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
    models::unit,
    utils::{error::AppError, response::ApiResponse},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateUnitRequest {
    pub unit_code: String,
    pub unit_name: String,
    pub enabled: Option<bool>,
    pub sort_order: Option<i32>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateUnitRequest {
    pub unit_name: Option<String>,
    pub enabled: Option<bool>,
    pub sort_order: Option<i32>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToggleUnitRequest {
    pub enabled: bool,
}

fn normalize_code(raw: &str) -> String {
    raw.trim().to_lowercase()
}

pub async fn list_units(
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<unit::Model>>>, AppError> {
    let rows = unit::Entity::find()
        .order_by(unit::Column::SortOrder, sea_orm::Order::Asc)
        .order_by(unit::Column::Id, sea_orm::Order::Asc)
        .all(&*state.db)
        .await?;
    Ok(Json(ApiResponse::success(rows)))
}

/// 业务单位下拉同步：仅返回启用中的单位（含默认排序）。
/// 停用单位不出现在选项里（新单不可选），存量业务行保留原码原值。
pub async fn list_unit_options(
    State(state): State<AppState>,
    _auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<unit::Model>>>, AppError> {
    let rows = unit::Entity::find()
        .filter(unit::Column::Enabled.eq(true))
        .order_by(unit::Column::SortOrder, sea_orm::Order::Asc)
        .order_by(unit::Column::Id, sea_orm::Order::Asc)
        .all(&*state.db)
        .await?;
    Ok(Json(ApiResponse::success(rows)))
}

pub async fn create_unit(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateUnitRequest>,
) -> Result<Json<ApiResponse<unit::Model>>, AppError> {
    let txn = state.db.begin().await?;
    let code = normalize_code(&req.unit_code);
    if code.is_empty() {
        return Err(AppError::validation_displayable("单位编码不能为空"));
    }
    if unit::Entity::find()
        .filter(unit::Column::UnitCode.eq(&code))
        .one(&txn)
        .await?
        .is_some()
    {
        return Err(AppError::business_displayable("单位编码已存在"));
    }
    let name = req.unit_name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::validation_displayable("单位名称不能为空"));
    }
    if req.is_default == Some(true) {
        clear_default(&txn).await?;
    }
    let now = chrono::Utc::now();
    let model = unit::ActiveModel {
        unit_code: Set(code),
        unit_name: Set(name),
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
        "计量单位创建成功: {}", result.unit_code
    );
    Ok(Json(ApiResponse::success(result)))
}

pub async fn get_unit(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<unit::Model>>, AppError> {
    let row = unit::Entity::find_by_id(id)
        .one(&*state.db)
        .await?
        .ok_or_else(|| AppError::not_found("计量单位不存在"))?;
    Ok(Json(ApiResponse::success(row)))
}

pub async fn update_unit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
    Json(req): Json<UpdateUnitRequest>,
) -> Result<Json<ApiResponse<unit::Model>>, AppError> {
    let txn = state.db.begin().await?;
    let existing = unit::Entity::find_by_id(id)
        .one(&txn)
        .await?
        .ok_or_else(|| AppError::not_found("计量单位不存在"))?;
    if req.is_default == Some(true) {
        clear_default(&txn).await?;
    }
    let mut model: unit::ActiveModel = existing.into();
    if let Some(name) = req.unit_name {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::validation_displayable("单位名称不能为空"));
        }
        model.unit_name = Set(trimmed);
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
        "计量单位更新成功: {}", result.unit_code
    );
    Ok(Json(ApiResponse::success(result)))
}

/// 删除字典行：业务单据列存的是码位字符串（无外键），存量行保留原值展示，
/// 不因删字典而改动历史单据。
pub async fn delete_unit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let existing = unit::Entity::find_by_id(id)
        .one(&*state.db)
        .await?
        .ok_or_else(|| AppError::not_found("计量单位不存在"))?;
    let code = existing.unit_code.clone();
    let mut model: unit::ActiveModel = existing.into();
    model.delete(&*state.db).await?;
    info!(actor_id = auth.user_id, "计量单位删除: {}", code);
    Ok(Json(ApiResponse::success(())))
}

pub async fn toggle_unit(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
    Json(req): Json<ToggleUnitRequest>,
) -> Result<Json<ApiResponse<unit::Model>>, AppError> {
    let mut model: unit::ActiveModel = unit::Entity::find_by_id(id)
        .one(&*state.db)
        .await?
        .ok_or_else(|| AppError::not_found("计量单位不存在"))?
        .into();
    model.enabled = Set(req.enabled);
    model.updated_at = Set(chrono::Utc::now());
    let result = model.update(&*state.db).await?;
    info!(
        actor_id = auth.user_id,
        "计量单位状态切换: {} -> {}", result.unit_code, result.enabled
    );
    Ok(Json(ApiResponse::success(result)))
}

/// 取消当前默认（is_default=true 的行）——确保默认互斥。
async fn clear_default(txn: &sea_orm::DatabaseTransaction) -> Result<(), AppError> {
    use sea_orm::QueryFilter;
    unit::Entity::update_many()
        .col_expr(
            unit::Column::IsDefault,
            sea_orm::sea_query::Expr::value(false),
        )
        .filter(unit::Column::IsDefault.eq(true))
        .exec(txn)
        .await?;
    Ok(())
}
