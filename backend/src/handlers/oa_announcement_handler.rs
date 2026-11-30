//! OA 公告 Handler（P0-D17 / Batch 488 + 缺陷 7.2 可见性过滤）
//!
//! 通过 `define_tuple_crud_handlers!` 宏生成基础 CRUD，其中 `list`（缺陷 7.2 需按
//! visibility_scope 过滤）与 `get`（需按 can_manage 收口状态面）由本文件手写覆盖，
//! 仅重新导出 create/update/delete。
//!
//! 额外手写 2 个状态转换端点：
//! - POST /:id/publish  发布（DRAFT → PUBLISHED）
//! - POST /:id/archive  归档（PUBLISHED → ARCHIVED）
//!
//! 路由前缀：/api/v1/erp/oa-announcements
//! 权限码：oa-announcements（init_service.rs 已注册 + admin_assistant 角色映射）

use axum::{
    Json,
    extract::{Path, Query, State},
};

use crate::container::AppState;
use crate::define_tuple_crud_handlers;
use crate::middleware::auth_context::AuthContext;
use crate::services::oa_announcement_service::{
    CreateOaAnnouncementRequest, OaAnnouncementQuery, OaAnnouncementService,
    UpdateOaAnnouncementRequest,
};
use crate::utils::error::AppError;
use crate::utils::response::ApiResponse;

// 手写 get（可见性过滤版）覆盖宏生成的无条件详情后，generated::get 不再重新导出；
// 整模块 allow(dead_code) 兜住这一个未导出的生成项，其余 CRUD 仍经 pub use 出口生效。
#[allow(
    dead_code,
    reason = "宏生成的 get 被本文件手写可见性过滤版本取代，不再导出"
)]
mod generated {
    use super::*;

    // define_tuple_crud_handlers! 出参实参 = service 的真实返回类型：
    // list -> PaginatedResponse<oa_announcement::Model>（services/oa_announcement_service.rs list），
    // get/create/update -> oa_announcement::Model
    define_tuple_crud_handlers!(
        OaAnnouncementService,
        CreateOaAnnouncementRequest,
        UpdateOaAnnouncementRequest,
        OaAnnouncementQuery,
        i32,
        crate::utils::response::PaginatedResponse<crate::models::oa_announcement::Model>,
        crate::models::oa_announcement::Model,
        "公告不存在"
    );
}

// 重新导出 create/update/delete；list 与 get 由本文件手写覆盖（缺陷 7.2 可见性过滤 +
// can_manage 状态收口），宏生成的 get/list 不再导出。
pub use generated::{create, delete, update};

/// "可管理"判定的唯一事实源：与鉴权中间件共用 `check_permission`（含 admin 短路、
/// 角色权限缓存与黑名单链），键为 `oa-announcements:create`（能建公告即可管理草稿/
/// 归档态）。无角色用户一律 false（fail-closed）。
async fn compute_can_manage(state: &AppState, auth: &AuthContext) -> bool {
    match auth.role_id {
        Some(role_id) => {
            crate::middleware::permission::check_permission(
                &state.db,
                role_id,
                "oa-announcements",
                None,
                "create",
            )
            .await
        }
        None => false,
    }
}

/// GET /api/v1/erp/oa-announcements/{id} - 详情（缺陷 7.2 修复：宏生成的裸 get 对
/// 任何登录用户按 ID 直读任意状态公告，可经 ID 探测草稿/归档内容；改为按
/// can_manage 分流——读者仅可见"PUBLISHED 且 visibility_scope 命中"，其余统一 404）
pub async fn get(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<crate::models::oa_announcement::Model>>, AppError> {
    let can_manage = compute_can_manage(&state, &auth).await;
    let service = OaAnnouncementService::new(state.db.clone());
    let announcement = service
        .get_for_user(
            id,
            auth.user_id,
            auth.department_id,
            auth.role_id,
            can_manage,
        )
        .await?
        .ok_or_else(|| AppError::not_found("公告不存在"))?;
    Ok(Json(ApiResponse::success(announcement)))
}

/// GET /api/v1/erp/oa-announcements - 列表（缺陷 7.2 修复：按 visibility_scope
/// 过滤）；调用 service.list_for_user 按 ALL/DEPT/ROLE/CUSTOM 范围过滤可见公告，
/// 并以 can_manage 收口状态面（非管理者强制只看 PUBLISHED）；
/// 出参载荷为统一分页信封 PaginatedResponse（顶层键 items/total/page/page_size）。
pub async fn list(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(params): Query<OaAnnouncementQuery>,
) -> Result<
    Json<
        ApiResponse<
            crate::utils::response::PaginatedResponse<crate::models::oa_announcement::Model>,
        >,
    >,
    AppError,
> {
    let can_manage = compute_can_manage(&state, &auth).await;
    let service = OaAnnouncementService::new(state.db.clone());
    let result = service
        .list_for_user(
            params,
            auth.user_id,
            auth.department_id,
            auth.role_id,
            can_manage,
        )
        .await?;
    Ok(Json(ApiResponse::success(result)))
}

/// POST /api/v1/erp/oa-announcements/:id/publish - 发布公告
///
/// 发布时联动站内通知：根据 visibility_scope 解析目标用户，
/// 调用 EventNotificationService::send_system_announcement 批量推送。
/// 事件通知服务未装配时发布直接失败（站内通知是发布的核心副作用，不允许静默跳过）。
pub async fn publish(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = OaAnnouncementService::new(state.db.clone());
    let announcement = service.publish(id).await?;

    tracing::info!(
        "用户 {} 发布 OA 公告: id={}, title={}",
        auth.username,
        announcement.id,
        announcement.title
    );

    // 联动站内通知：解析目标用户并推送
    let notified_count = match &state.event_notification_service {
        Some(event_svc) => match resolve_audience(state.db.as_ref(), &announcement).await {
            Ok(user_ids) if !user_ids.is_empty() => {
                let target_count = user_ids.len();
                match event_svc
                    .send_system_announcement(user_ids, &announcement.title, &announcement.content)
                    .await
                {
                    Ok(delivered) => {
                        tracing::info!(
                            "OA 公告 {} 通知推送实际送达 {} 位用户（目标 {} 位）",
                            announcement.id,
                            delivered,
                            target_count
                        );
                        delivered
                    }
                    Err(e) => {
                        tracing::warn!(
                            "OA 公告 {} 通知推送失败（不阻断发布）: {}",
                            announcement.id,
                            e
                        );
                        0
                    }
                }
            }
            Ok(_) => {
                tracing::warn!("OA 公告 {} 目标用户为空，跳过通知推送", announcement.id);
                0
            }
            Err(e) => {
                tracing::warn!(
                    "OA 公告 {} 目标用户解析失败（不阻断发布）: {}",
                    announcement.id,
                    e
                );
                0
            }
        },
        None => {
            // 站内公告通知是发布动作的核心副作用，服务缺失属装配错误，
            // 不能 warn 后跳过（原行为会让 notified_count=0 看起来像"正常无接收人"）
            return Err(AppError::internal(format!(
                "事件通知服务未装配，OA 公告 {} 无法推送站内通知",
                announcement.id
            )));
        }
    };

    let mut result = serde_json::to_value(&announcement)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert(
            "notified_count".to_string(),
            serde_json::json!(notified_count),
        );
    }

    Ok(Json(ApiResponse::success_with_message(
        result,
        "公告已发布",
    )))
}

/// 根据 OA 公告的 visibility_scope 解析目标用户 id 列表
async fn resolve_audience(
    db: &sea_orm::DatabaseConnection,
    announcement: &crate::models::oa_announcement::Model,
) -> Result<Vec<i32>, AppError> {
    use crate::models::user;
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    match announcement.visibility_scope.as_str() {
        "ALL" => {
            let users = user::Entity::find().all(db).await?;
            Ok(users.into_iter().map(|u| u.id).collect())
        }
        "CUSTOM" => {
            let cfg = announcement
                .visible_scope_config
                .as_ref()
                .ok_or_else(|| AppError::business("CUSTOM 范围公告缺少可见对象配置，无法发布"))?;
            let ids: Vec<i32> = cfg
                .get("user_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_i64().map(|n| n as i32))
                        .collect()
                })
                .unwrap_or_default();
            Ok(ids)
        }
        "DEPT" => {
            let cfg = announcement
                .visible_scope_config
                .as_ref()
                .ok_or_else(|| AppError::business("DEPT 范围公告缺少可见对象配置，无法发布"))?;
            let dept_ids: Vec<i32> = cfg
                .get("department_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_i64().map(|n| n as i32))
                        .collect()
                })
                .unwrap_or_default();
            if dept_ids.is_empty() {
                return Ok(vec![]);
            }
            // 查这些部门下的用户（user.department_id IN dept_ids）
            let users = user::Entity::find()
                .filter(user::Column::DepartmentId.is_in(dept_ids))
                .all(db)
                .await?;
            Ok(users.into_iter().map(|u| u.id).collect())
        }
        "ROLE" => {
            let cfg = announcement
                .visible_scope_config
                .as_ref()
                .ok_or_else(|| AppError::business("ROLE 范围公告缺少可见对象配置，无法发布"))?;
            let role_ids: Vec<i32> = cfg
                .get("role_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_i64().map(|n| n as i32))
                        .collect()
                })
                .unwrap_or_default();
            if role_ids.is_empty() {
                return Ok(vec![]);
            }
            let users = user::Entity::find()
                .filter(user::Column::RoleId.is_in(role_ids))
                .all(db)
                .await?;
            Ok(users.into_iter().map(|u| u.id).collect())
        }
        _ => Ok(vec![]),
    }
}

/// POST /api/v1/erp/oa-announcements/:id/archive - 归档公告
pub async fn archive(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = OaAnnouncementService::new(state.db.clone());
    let announcement = service.archive(id).await?;

    tracing::info!(
        "用户 {} 归档 OA 公告: id={}, title={}",
        auth.username,
        announcement.id,
        announcement.title
    );

    Ok(Json(ApiResponse::success_with_message(
        serde_json::to_value(announcement)?,
        "公告已归档",
    )))
}
