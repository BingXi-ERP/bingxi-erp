use crate::container::AppState;
use crate::middleware::auth_context::AuthContext;
use crate::services::omni_audit_query_service::{
    AuditQueryFilter, AuditStats, query_dashboard_stats,
};
use crate::services::omni_audit_service::OmniAuditMessage;
use crate::utils::admin_checker::is_admin_role;
use crate::utils::error::{AppError, current_trace_id};
use crate::utils::response::ApiResponse;
use crate::utils::sql_escape::safe_like_pattern;
use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;
use validator::Validate;

/// P0 8-5 修复：omni_audit 查询接口要求 admin 角色
async fn require_admin_role(state: &AppState, auth: &AuthContext) -> Result<(), AppError> {
    let role_id = auth
        .role_id
        .ok_or_else(|| AppError::permission_denied("用户未分配角色，无法查询审计日志"))?;
    if !is_admin_role(&state.db, role_id).await {
        tracing::warn!(
            target: "security_audit",
            event = "AUTHORIZATION_DENIED",
            user_id = auth.user_id,
            username = %auth.username,
            "[SECURITY] 非 admin 用户尝试查询 omni_audit 日志被拒绝"
        );
        return Err(AppError::permission_denied(
            "查询审计日志仅限管理员（code=admin）执行",
        ));
    }
    Ok(())
}

// P3 8-19 修复：添加 validator 长度校验，防止超长字段污染审计日志或触发 DB 错误
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize, validator::Validate)]
pub struct TrackEventRequest {
    #[validate(length(max = 64))]
    pub event_type: String,
    #[validate(length(max = 128))]
    pub event_name: String,
    #[validate(length(max = 64))]
    pub resource: String,
    #[validate(length(max = 64))]
    pub action: String,
    /// payload 上限 10KB（在 handler 中校验序列化后字节数）
    pub payload: Option<serde_json::Value>,
    pub duration_ms: Option<i32>,
    #[validate(length(max = 32))]
    pub status: Option<String>,
}

/// 接收前端发来的 UI 埋点事件
pub async fn track_event(
    auth: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<TrackEventRequest>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    // P3 8-19 修复：字段长度校验
    req.validate().map_err(AppError::from)?;
    // P3 8-19 修复：payload 上限 10KB
    if let Some(ref payload) = req.payload {
        let payload_size = serde_json::to_string(payload)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if payload_size > 10_240 {
            return Err(AppError::validation_displayable("payload 超过 10KB 上限"));
        }
    }

    // 埋点事件也归到本次请求的 trace 上：TRACE_ID task-local 由最外层 trace_context 绑定，
    // 取到的值与 `X-Trace-Id` 响应头、失败响应体 trace_id 同源（32 位小写 hex）。
    let trace_id = current_trace_id().0;

    state.omni_audit.log(OmniAuditMessage {
        trace_id,
        user_id: Some(auth.user_id),
        username: Some(auth.username.clone()),
        event_type: req.event_type,
        event_name: req.event_name,
        resource: req.resource,
        action: req.action,
        resource_type: None,
        resource_id: None,
        resource_name: None,
        description: None,
        payload: req.payload,
        ip_address: None,
        user_agent: None,
        request_method: None,
        request_path: None,
        request_body: None,
        // 持续时间字段（毫秒）；无值时记 0
        duration_ms: req.duration_ms.unwrap_or_default(),
        status: req.status.unwrap_or_else(|| "SUCCESS".to_string()),
        error_msg: None,
        old_value: None,
        new_value: None,
        // V15  补齐：track_event 手动上报事件无 query string，condition 为 None
        condition: None,
    });

    Ok(Json(ApiResponse::success(())))
}

/// 获取审计可视化大屏统计数据
pub async fn get_dashboard_stats(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<AuditStats>>, AppError> {
    // P0 8-5 修复：审计大屏数据含全系统操作统计，仅限 admin
    require_admin_role(&state, &auth).await?;

    let stats = query_dashboard_stats(&*state.db).await?;

    Ok(Json(ApiResponse::success(stats)))
}

// 复杂条件检索审计日志（P2 8-10/8-12 修复：动态 WHERE + 显式字段列表，敏感字段按需返回）
pub async fn search_logs(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<AuditQueryFilter>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    require_admin_role(&state, &auth).await?;
    use sea_orm::ConnectionTrait;

    let (page, page_size, offset) = compute_pagination(&filter);
    let (where_sql, where_params, param_idx) = build_where_clause(&filter);
    let select_fields = build_select_fields(filter.include_sensitive);

    let list_sql = format!(
        "SELECT {} FROM omni_audit_logs{} ORDER BY id DESC LIMIT ${} OFFSET ${}",
        select_fields,
        where_sql,
        param_idx,
        param_idx + 1
    );
    let mut list_params = where_params.clone();
    list_params.push(page_size.into());
    list_params.push(offset.into());

    let rows = (*state.db)
        .query_all_raw(sea_orm::Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            list_sql,
            list_params,
        ))
        .await?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row_to_json(&row, filter.include_sensitive)?);
    }

    let total = query_total_count(&state, &where_sql, where_params).await?;
    let res = serde_json::json!({
        "items": items,
        "total": total,
        "page": page,
        "page_size": page_size,
    });
    Ok(Json(ApiResponse::success(res)))
}

// 计算分页参数：page 上限 1000，page_size 上限 100，防止深度分页全表扫描
fn compute_pagination(filter: &AuditQueryFilter) -> (u64, u64, u64) {
    let page: u64 = filter.page.unwrap_or(1).clamp(1, 1000);
    let page_size: u64 = filter.page_size.unwrap_or(20).clamp(1, 100);
    let offset: u64 = page.saturating_sub(1) * page_size;
    (page, page_size, offset)
}

// 构建 PostgreSQL 参数化占位符 $N（N 为内部计数器，非用户输入）
// B03-P2-4 修复：用字符串拼接替代 format! 拼接 SQL 占位符，避免 format! 构建不规范
fn param_placeholder(idx: u32) -> String {
    let mut s = String::with_capacity(4);
    s.push('$');
    s.push_str(&idx.to_string());
    s
}

// 根据 filter 动态构造 WHERE 子句和绑定参数，返回 (where_sql, where_params, next_param_idx)
// B03-P2-4 修复：占位符编号由内部计数器生成，值通过 Vec<Value> 绑定（参数化），
// 用字符串拼接构建 SQL 片段替代 format! 拼接占位符
fn build_where_clause(filter: &AuditQueryFilter) -> (String, Vec<sea_orm::Value>, u32) {
    let mut where_clauses: Vec<String> = Vec::new();
    let mut where_params: Vec<sea_orm::Value> = Vec::new();
    let mut param_idx = 1u32;
    if let Some(user_id) = filter.user_id {
        let mut clause = String::from("user_id = ");
        clause.push_str(&param_placeholder(param_idx));
        where_clauses.push(clause);
        where_params.push(user_id.into());
        param_idx += 1;
    }
    if let Some(ref event_type) = filter.event_type {
        let mut clause = String::from("module = ");
        clause.push_str(&param_placeholder(param_idx));
        where_clauses.push(clause);
        where_params.push(event_type.clone().into());
        param_idx += 1;
    }
    if let Some(ref request_path) = filter.request_path {
        let mut clause = String::from("request_path = ");
        clause.push_str(&param_placeholder(param_idx));
        where_clauses.push(clause);
        where_params.push(request_path.clone().into());
        param_idx += 1;
    }
    if let Some(ref trace_id) = filter.trace_id {
        let mut clause = String::from("trace_id = ");
        clause.push_str(&param_placeholder(param_idx));
        where_clauses.push(clause);
        where_params.push(trace_id.clone().into());
        param_idx += 1;
    }
    if let Some(start_date) = filter.start_date {
        let mut clause = String::from("created_at >= ");
        clause.push_str(&param_placeholder(param_idx));
        clause.push_str("::date");
        where_clauses.push(clause);
        where_params.push(start_date.into());
        param_idx += 1;
    }
    if let Some(end_date) = filter.end_date {
        let mut clause = String::from("created_at < (");
        clause.push_str(&param_placeholder(param_idx));
        clause.push_str("::date + INTERVAL '1 day')");
        where_clauses.push(clause);
        where_params.push(end_date.into());
        param_idx += 1;
    }

    if let Some(ref keyword) = filter.keyword {
        // 三个 ILIKE 共用同一占位符，只需绑定一次
        let p = param_placeholder(param_idx);
        let mut clause = String::from("(description ILIKE ");
        clause.push_str(&p);
        clause.push_str(" OR resource_name ILIKE ");
        clause.push_str(&p);
        clause.push_str(" OR username ILIKE ");
        clause.push_str(&p);
        clause.push(')');
        where_clauses.push(clause);
        let kw = safe_like_pattern(keyword);
        where_params.push(kw.into());
        param_idx += 1;
    }
    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        let mut s = String::from(" WHERE ");
        s.push_str(&where_clauses.join(" AND "));
        s
    };
    (where_sql, where_params, param_idx)
}

// 构建查询字段列表：敏感字段仅在 include_sensitive=true 时返回
fn build_select_fields(include_sensitive: bool) -> String {
    let sensitive_fields = if include_sensitive {
        ", request_body, user_agent"
    } else {
        ""
    };
    format!(
        "id, trace_id, user_id, username, module, action, resource_type, resource_id, \
         resource_name, description, request_method, request_path, response_status, \
         duration_ms, created_at, ip_address{}",
        sensitive_fields
    )
}

// 读取可选字符串字段，失败时返回带字段名的错误
fn get_opt_string(row: &sea_orm::QueryResult, field: &str) -> Result<String, AppError> {
    row.try_get::<Option<String>>("", field)
        .map_err(|e| AppError::database(format!("审计日志读取 {field} 失败: {e}")))
        .map(|v| v.unwrap_or_default())
}

// 读取可选整数字段，失败时返回带字段名的错误
fn get_opt_int(row: &sea_orm::QueryResult, field: &str) -> Result<i32, AppError> {
    row.try_get::<Option<i32>>("", field)
        .map_err(|e| AppError::database(format!("审计日志读取 {field} 失败: {e}")))
        .map(|v| v.unwrap_or(0))
}

// 将查询行转为 JSON 对象，include_sensitive 控制是否包含敏感字段
fn row_to_json(
    row: &sea_orm::QueryResult,
    include_sensitive: bool,
) -> Result<serde_json::Value, AppError> {
    let id = row
        .try_get_by_index::<i64>(0)
        .map_err(|e| AppError::database(format!("审计日志读取 id 失败: {e}")))?;
    let module = row
        .try_get::<String>("", "module")
        .map_err(|e| AppError::database(format!("审计日志读取 module 失败: {e}")))?;
    let action = row
        .try_get::<String>("", "action")
        .map_err(|e| AppError::database(format!("审计日志读取 action 失败: {e}")))?;
    // created_at 列为 TIMESTAMP（m0005 建表，后续 ADD COLUMN IF NOT EXISTS 为无操作），
    // 原样 try_get::<String> 与数据库原生类型不匹配会报错 → 接口 500；
    // 先按 NaiveDateTime 读取再序列化，失败时回退 TIMESTAMPTZ 读取（防御迁移变更）
    let created_at = match row.try_get::<chrono::NaiveDateTime>("", "created_at") {
        Ok(dt) => dt.format("%Y-%m-%d %H:%M:%S").to_string(),
        Err(_) => row
            .try_get::<chrono::DateTime<chrono::FixedOffset>>("", "created_at")
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
            .map_err(|e| AppError::database(format!("审计日志读取 created_at 失败: {e}")))?,
    };
    let mut item = serde_json::json!({
        "id": id,
        "trace_id": get_opt_string(row, "trace_id")?,
        "user_id": get_opt_int(row, "user_id")?,
        "username": get_opt_string(row, "username")?,
        "module": module,
        "action": action,
        "resource_type": get_opt_string(row, "resource_type")?,
        "resource_id": get_opt_string(row, "resource_id")?,
        "resource_name": get_opt_string(row, "resource_name")?,
        "description": get_opt_string(row, "description")?,
        "ip_address": get_opt_string(row, "ip_address")?,
        "request_method": get_opt_string(row, "request_method")?,
        "request_path": get_opt_string(row, "request_path")?,
        "response_status": get_opt_int(row, "response_status")?,
        "duration_ms": get_opt_int(row, "duration_ms")?,
        "created_at": created_at,
    });
    if include_sensitive {
        item["request_body"] = serde_json::Value::String(get_opt_string(row, "request_body")?);
        item["user_agent"] = serde_json::Value::String(get_opt_string(row, "user_agent")?);
    }
    Ok(item)
}

// 执行 COUNT 查询返回总数，复用 WHERE 子句和参数确保分页 total 与列表数据一致
async fn query_total_count(
    state: &AppState,
    where_sql: &str,
    where_params: Vec<sea_orm::Value>,
) -> Result<u64, AppError> {
    use sea_orm::ConnectionTrait;
    let count_sql = format!("SELECT COUNT(*) as total FROM omni_audit_logs{}", where_sql);
    let count_result = (*state.db)
        .query_one_raw(sea_orm::Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            count_sql,
            where_params,
        ))
        .await?;
    Ok(match count_result {
        Some(r) => r.try_get::<i64>("", "total").unwrap_or(0) as u64,
        None => 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_filter() -> AuditQueryFilter {
        serde_json::from_value(serde_json::json!({})).expect("valid empty audit filter")
    }

    #[test]
    fn unfiltered_search_does_not_hide_historical_logs() {
        let (sql, params, next) = build_where_clause(&empty_filter());
        assert!(sql.is_empty());
        assert!(params.is_empty());
        assert_eq!(next, 1);
    }

    #[test]
    fn explicit_dates_bind_independently_and_include_end_day() {
        let filter = serde_json::from_value(serde_json::json!({
            "user_id": 7,
            "start_date": "2026-01-01",
            "end_date": "2026-01-31",
            "keyword": "probe"
        }))
        .expect("valid date filter");
        let (sql, params, next) = build_where_clause(&filter);
        assert!(sql.contains("user_id = $1"));
        assert!(sql.contains("created_at >= $2::date"));
        assert!(sql.contains("created_at < ($3::date + INTERVAL '1 day')"));
        assert!(sql.contains("description ILIKE $4"));
        assert_eq!(params.len(), 4);
        assert_eq!(next, 5);

        let end_only = serde_json::from_value(serde_json::json!({
            "end_date": "2026-01-31"
        }))
        .expect("valid end date filter");
        let (sql, params, next) = build_where_clause(&end_only);
        assert!(!sql.contains("created_at >="));
        assert!(sql.contains("created_at < ($1::date + INTERVAL '1 day')"));
        assert_eq!(params.len(), 1);
        assert_eq!(next, 2);
    }

    #[test]
    fn list_includes_ip_without_exposing_sensitive_payload() {
        let fields = build_select_fields(false);
        assert!(fields.contains("ip_address"));
        assert!(!fields.contains("request_body"));
        assert!(!fields.contains("user_agent"));
        assert!(build_select_fields(true).contains("request_body"));
        assert_eq!(compute_pagination(&empty_filter()), (1, 20, 0));
    }
}
