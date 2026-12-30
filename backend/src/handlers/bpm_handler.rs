use crate::container::AppState;
use crate::middleware::auth_context::AuthContext;
use crate::models::dto::bpm_dto::{
    AddSignRequest, ApproveTaskRequest, CancelInstanceRequest, StartProcessRequest, TaskQuery,
    TaskWithApplicant,
};
use crate::models::status::bpm_task as task_status;
use crate::services::bpm_service::BpmService;
use crate::utils::admin_checker::is_admin_role;
use crate::utils::data_scope::DataScope;
use crate::utils::error::AppError;
use crate::utils::optional_json::OptionalJson;
use crate::utils::response::{ApiResponse, PaginatedResponse};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;

pub async fn start_process(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<StartProcessRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    // 发起人身份一律取已认证登录用户：历史实现直接采信请求体 initiator_id，
    // 任何持键者可把工单挂到他人名下，导致待办与审计追溯双向失真。
    if req.initiator_id != auth.user_id {
        tracing::warn!(
            claimed_initiator = req.initiator_id,
            authenticated_user = auth.user_id,
            "发起流程请求体申报的发起人与登录用户不一致，按登录用户受理"
        );
    }
    let req = StartProcessRequest {
        initiator_id: auth.user_id,
        initiator_name: auth.username.clone(),
        ..req
    };
    let service = BpmService::new(state.db.clone());
    let res = service.start_process(req).await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(res)?)))
}

pub async fn approve_task(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ApproveTaskRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BpmService::new(state.db.clone());
    // P0 8-4 修复：传入真实认证用户 user_id 用于审计追溯（防止代审追溯丢失）
    service.approve_task(req, Some(auth.user_id)).await?;
    Ok(Json(ApiResponse::success(
        "Task processed successfully".to_string(),
    )))
}

/// 加签：对 pending 审批工单追加处理人并留痕；动作词表不变。
#[allow(dead_code, reason = "反序列化输入字段")]
pub async fn add_sign(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AddSignRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BpmService::new(state.db.clone());
    service.add_sign_task(req, Some(auth.user_id)).await?;
    Ok(Json(ApiResponse::success("Add sign completed".to_string())))
}

/// 撤回流程实例（d-3 新增）
pub async fn cancel_instance(
    Path(instance_id): Path<i32>,
    State(state): State<AppState>,
    auth: AuthContext,
    // 撤回理由选填：缺体经 OptionalJson 归一为 None，交由服务层状态门判定
    OptionalJson(req): OptionalJson<CancelInstanceRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BpmService::new(state.db.clone());
    service
        .cancel_instance(
            instance_id,
            Some(auth.user_id),
            req.and_then(|r| r.cancel_reason),
        )
        .await?;
    Ok(Json(ApiResponse::success("撤回成功".to_string())))
}

async fn scope_task_query_for(
    query: TaskQuery,
    auth: &AuthContext,
    state: &AppState,
    endpoint: &str,
) -> TaskQuery {
    let is_admin = match auth.role_id {
        Some(role_id) => is_admin_role(&*state.db, role_id).await,
        None => false,
    };
    scope_task_query(query, auth, endpoint, is_admin)
}

/// 待办读取范围：可见范围交由数据范围口径决定（全部/可见部门成员/仅本人，见
/// `utils::data_scope::apply_data_scope`），此处只负责剔除调用方传入的他人
/// `user_id`（登录身份才是唯一事实来源，不得借参数放宽可见范围）。
fn scope_task_query(
    query: TaskQuery,
    auth: &AuthContext,
    endpoint: &str,
    is_admin: bool,
) -> TaskQuery {
    // admin（全权限角色）与「全部数据范围」不受岗位限制，可见全部待办；
    // 普通账号可见范围由数据范围（dept/self）在服务层统一收窄。
    // data_scope 为无 CHECK 约束原始串，用 DataScope::parse_scope 解析避免 All/ALL 误判。
    if is_admin
        || DataScope::parse_scope(auth.data_scope.as_deref().unwrap_or_default()) == DataScope::All
    {
        return query;
    }
    if let Some(claimed) = query.user_id
        && claimed != auth.user_id
    {
        tracing::warn!(
            endpoint = endpoint,
            claimed_user_id = claimed,
            authenticated_user = auth.user_id,
            "任务查询请求指定了他人 user_id，已忽略该过滤（可见范围仍按数据范围口径收窄）"
        );
        return TaskQuery {
            user_id: None,
            ..query
        };
    }
    query
}

pub async fn query_tasks(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<TaskQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let query = scope_task_query_for(query, &auth, &state, "/bpm/tasks").await;
    let data_scope_ctx = auth.to_data_scope_context();
    let res = service
        .query_user_tasks(query, Some(&data_scope_ctx))
        .await?;
    let contexts = load_task_contexts(&state.db, &res.items).await?;
    let items: Vec<TaskWithApplicant> = attach_task_contexts(res.items, &contexts);
    let page = PaginatedResponse::new(items, res.total, res.page, res.page_size);
    Ok(Json(ApiResponse::success(serde_json::to_value(page)?)))
}

/// Context is loaded for the already-scoped page in one query. Aggregate child rows
/// before joining so document lines and history cannot multiply task pagination.
#[derive(sea_orm::FromQueryResult)]
struct TaskContext {
    id: i32,
    applicant_name: Option<String>,
    instance_no: Option<String>,
    instance_title: Option<String>,
    business_type: String,
    business_id: Option<i64>,
    form_data: Option<serde_json::Value>,
    business_no: Option<String>,
    document_amount: Option<String>,
    document_currency: Option<String>,
    document_items: Option<serde_json::Value>,
    current_approvers: Option<serde_json::Value>,
    approval_history: Option<serde_json::Value>,
}

async fn load_task_contexts(
    db: &std::sync::Arc<sea_orm::DatabaseConnection>,
    tasks: &[crate::models::bpm_task::Model],
) -> Result<std::collections::HashMap<i32, TaskContext>, AppError> {
    use sea_orm::{DbBackend, FromQueryResult, Statement};

    let instance_ids: Vec<i32> = tasks.iter().map(|t| t.instance_id).collect();
    if instance_ids.is_empty() {
        return Ok(Default::default());
    }
    let contexts = TaskContext::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"
        SELECT i.id, COALESCE(NULLIF(BTRIM(applicant.real_name), ''), applicant.username) AS applicant_name,
               i.instance_no, i.title AS instance_title, i.business_type, i.business_id, i.form_data,
               COALESCE(q.quotation_no, production.order_no,
                        i.form_data->>'quotation_no', i.form_data->>'order_no') AS business_no,
               COALESCE(q.total_amount::text, i.form_data->>'total_amount') AS document_amount,
               COALESCE(q.currency, i.form_data->>'currency') AS document_currency,
               CASE WHEN q.id IS NOT NULL THEN lines.items
                    WHEN production.id IS NOT NULL THEN jsonb_build_array(jsonb_build_object(
                        'id', production.id, 'product_name', product.name,
                        'specification', NULL, 'quantity', production.planned_quantity::text,
                        'unit', NULL, 'unit_price', NULL, 'amount', NULL))
               END AS document_items,
               approvers.names AS current_approvers, history.tasks AS approval_history
        FROM bpm_process_instance i
        LEFT JOIN users applicant ON applicant.id = i.applicant_id
        LEFT JOIN sales_quotations q ON i.business_type = 'quotation' AND q.id = i.business_id
        LEFT JOIN production_orders production ON i.business_type = 'production_order' AND production.id = i.business_id
        LEFT JOIN products product ON product.id = production.product_id
        LEFT JOIN LATERAL (
            SELECT jsonb_agg(jsonb_build_object(
                'id', item.id, 'product_name', p.name, 'specification', item.specification,
                'quantity', item.quantity::text, 'unit', item.unit,
                'unit_price', item.unit_price::text, 'amount', item.amount::text
            ) ORDER BY item.sequence, item.id) AS items
            FROM sales_quotation_items item
            LEFT JOIN products p ON p.id = item.product_id
            WHERE item.quotation_id = q.id
        ) lines ON TRUE
        LEFT JOIN LATERAL (
            SELECT jsonb_agg(DISTINCT COALESCE(NULLIF(BTRIM(u.real_name), ''), u.username)) AS names
            FROM bpm_task pending
            JOIN users u ON u.id = pending.actual_handler_id
                OR pending.assignee_ids @> jsonb_build_array(u.id)
            WHERE pending.instance_id = i.id AND pending.status = $2
        ) approvers ON TRUE
        LEFT JOIN LATERAL (
            SELECT jsonb_agg(jsonb_build_object(
                'id', h.id, 'node_name', h.node_name, 'status', h.status, 'action', h.action,
                'handler_name', COALESCE(NULLIF(BTRIM(handler.real_name), ''), handler.username),
                'approval_opinion', h.approval_opinion, 'handled_at', h.handled_at,
                'created_at', h.created_at, 'remarks', h.remarks
            ) ORDER BY h.created_at, h.id) AS tasks
            FROM bpm_task h
            LEFT JOIN users handler ON handler.id = h.actual_handler_id
            WHERE h.instance_id = i.id
        ) history ON TRUE
        WHERE i.id = ANY($1)
        "#,
        vec![instance_ids.into(), task_status::PENDING.into()],
    ))
    .all(db.as_ref())
    .await?;
    tracing::info!(instances = contexts.len(), "Approval task contexts loaded");
    Ok(contexts
        .into_iter()
        .map(|context| (context.id, context))
        .collect())
}

/// Instance fields enrich the task without serializing duplicate flattened keys.
fn attach_task_contexts(
    tasks: Vec<crate::models::bpm_task::Model>,
    contexts: &std::collections::HashMap<i32, TaskContext>,
) -> Vec<TaskWithApplicant> {
    tasks
        .into_iter()
        .map(|mut task| {
            let ctx = contexts.get(&task.instance_id);
            if let Some(context) = ctx {
                task.business_type = Some(context.business_type.clone());
                task.business_id = context.business_id;
                if context.form_data.is_some() {
                    task.form_data = context.form_data.clone();
                }
            }
            TaskWithApplicant {
                applicant_name: ctx.and_then(|c| c.applicant_name.clone()),
                instance_no: ctx.and_then(|c| c.instance_no.clone()),
                instance_title: ctx.and_then(|c| c.instance_title.clone()),
                business_no: ctx.and_then(|c| c.business_no.clone()),
                document_amount: ctx.and_then(|c| c.document_amount.clone()),
                document_currency: ctx.and_then(|c| c.document_currency.clone()),
                document_items: ctx.and_then(|c| c.document_items.clone()),
                current_approvers: ctx.and_then(|c| c.current_approvers.clone()),
                approval_history: ctx.and_then(|c| c.approval_history.clone()),
                task,
            }
        })
        .collect()
}

/// BPM business relation query params
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct BusinessRelationQuery {
    pub business_type: String,
    pub business_id: i64,
}

/// Get BPM business relation
pub async fn get_business_relation(
    State(state): State<AppState>,
    Query(params): Query<BusinessRelationQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let relation = service
        .get_business_relation(&params.business_type, params.business_id)
        .await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(relation)?)))
}

/// Get BPM process visualization data
pub async fn get_process_visualization(
    Path(instance_id): Path<i32>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    use crate::models::{bpm_process_definition, bpm_process_instance, bpm_task};
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};

    let instance = bpm_process_instance::Entity::find_by_id(instance_id)
        .one(state.db.as_ref())
        .await?
        .ok_or_else(|| AppError::not_found("流程实例不存在"))?;

    let definition = bpm_process_definition::Entity::find_by_id(instance.process_definition_id)
        .one(state.db.as_ref())
        .await?;

    let tasks = bpm_task::Entity::find()
        .filter(bpm_task::Column::InstanceId.eq(instance_id))
        .order_by_asc(bpm_task::Column::CreatedAt)
        .all(state.db.as_ref())
        .await?;

    let task_nodes: Vec<serde_json::Value> = tasks
        .into_iter()
        .map(|t| {
            serde_json::json!({
                "id": t.id,
                "task_no": t.task_no,
                "node_id": t.node_id,
                "node_name": t.node_name,
                "status": t.status,
                "assignee_id": t.actual_handler_id,
                "created_at": t.created_at,
                "completed_at": t.handled_at,
                "comment": t.approval_opinion,
            })
        })
        .collect();

    let visualization = serde_json::json!({
        "instance": {
            "id": instance.id,
            "instance_no": instance.instance_no,
            "business_type": instance.business_type,
            "business_id": instance.business_id,
            "status": instance.status,
            "start_time": instance.started_at,
            "end_time": instance.completed_at,
        },
        "definition": definition.map(|d| serde_json::json!({
            "id": d.id,
            "code": d.code,
            "name": d.name,
            "config": d.config,
        })),
        "tasks": task_nodes,
        "timeline": task_nodes,
    });

    Ok(Json(ApiResponse::success(visualization)))
}

// ========== 审批链和监控接口 ==========

/// 获取流程实例审批链
pub async fn get_approval_chain(
    Path(instance_id): Path<i32>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let chain = service.get_approval_chain(instance_id).await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(chain)?)))
}

/// 获取流程实例详情
pub async fn get_instance_detail(
    Path(instance_id): Path<i32>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let detail = service.get_instance_detail(instance_id).await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(detail)?)))
}

/// 流程监控统计查询参数
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct MonitorQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub status: Option<String>,
}

/// 获取流程监控统计
pub async fn get_monitor_stats(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let data_scope_ctx = auth.to_data_scope_context();
    let stats = service.get_monitor_stats(Some(&data_scope_ctx)).await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(stats)?)))
}

/// 获取待处理任务列表（监控）
pub async fn get_pending_tasks_for_monitor(
    State(state): State<AppState>,
    Query(query): Query<MonitorQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let page = query.page.unwrap_or(1).clamp(1, 1000); //  P3-3~8：分页 clamp 防 DoS
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let tasks = service
        .get_pending_tasks_for_monitor(page, page_size)
        .await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(tasks)?)))
}

/// 获取流程实例列表（监控）
pub async fn list_instances_for_monitor(
    State(state): State<AppState>,
    Query(query): Query<MonitorQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let page = query.page.unwrap_or(1).clamp(1, 1000); //  P3-3~8：分页 clamp 防 DoS
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let instances = service
        .list_instances_for_monitor(query.status, page, page_size)
        .await?;
    Ok(Json(ApiResponse::success(serde_json::to_value(instances)?)))
}

/// 转办任务请求
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct TransferTaskRequest {
    pub new_assignee_id: i32,
    pub transfer_reason: String,
}

/// 转办任务
pub async fn transfer_task(
    Path(task_id): Path<i32>,
    State(state): State<AppState>,
    Json(req): Json<TransferTaskRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BpmService::new(state.db.clone());
    service
        .transfer_task(task_id, req.new_assignee_id, &req.transfer_reason)
        .await?;
    Ok(Json(ApiResponse::success_with_message(
        "任务转办成功".to_string(),
        "任务转办成功",
    )))
}

/// 催办任务请求
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct UrgeTaskRequest {
    pub urge_message: String,
}

/// 催办任务
pub async fn urge_task(
    Path(task_id): Path<i32>,
    State(state): State<AppState>,
    Json(req): Json<UrgeTaskRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BpmService::new(state.db.clone());
    service.urge_task(task_id, &req.urge_message).await?;
    Ok(Json(ApiResponse::success_with_message(
        "催办成功".to_string(),
        "催办通知已发送",
    )))
}

/// 获取待办任务列表
///
/// 过滤值以任务状态写入点（`services/bpm_ops/instance.rs` 建单、`bpm_ops/task.rs` 推进）
/// 所用的 `status::bpm_task` 词表常量为唯一来源，两侧大小写不同源会让待办恒空。
pub async fn get_pending_tasks(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<TaskQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let query = scope_task_query_for(query, &auth, &state, "/bpm/tasks/pending").await;
    let query = TaskQuery {
        status: Some(task_status::PENDING.to_string()),
        ..query
    };
    let data_scope_ctx = auth.to_data_scope_context();
    let res = service
        .query_user_tasks(query, Some(&data_scope_ctx))
        .await?;
    let contexts = load_task_contexts(&state.db, &res.items).await?;
    let items = attach_task_contexts(res.items, &contexts);
    let page = PaginatedResponse::new(items, res.total, res.page, res.page_size);
    Ok(Json(ApiResponse::success(serde_json::to_value(page)?)))
}

/// 获取已完成任务列表
///
/// 同上：过滤值取 `status::bpm_task::COMPLETED`，与 `bpm_ops/task.rs` 的审批完成写入点同源。
pub async fn get_completed_tasks(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<TaskQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let query = scope_task_query_for(query, &auth, &state, "/bpm/tasks/completed").await;
    let query = TaskQuery {
        status: Some(task_status::COMPLETED.to_string()),
        ..query
    };
    let data_scope_ctx = auth.to_data_scope_context();
    let res = service
        .query_user_tasks(query, Some(&data_scope_ctx))
        .await?;
    let contexts = load_task_contexts(&state.db, &res.items).await?;
    let items = attach_task_contexts(res.items, &contexts);
    let page = PaginatedResponse::new(items, res.total, res.page, res.page_size);
    Ok(Json(ApiResponse::success(serde_json::to_value(page)?)))
}

/// 执行审批请求
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct ExecuteApprovalRequest {
    pub task_id: i32,
    pub handler_id: i32,
    pub handler_name: String,
    pub action: String,
    pub approval_opinion: Option<String>,
}

/// 执行审批
pub async fn execute_approval(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ExecuteApprovalRequest>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let service = BpmService::new(state.db.clone());
    let approve_req = crate::models::dto::bpm_dto::ApproveTaskRequest {
        task_id: req.task_id,
        handler_id: req.handler_id,
        handler_name: req.handler_name,
        action: req.action,
        approval_opinion: req.approval_opinion,
        attachment_urls: None,
    };
    // P0 8-4 修复：传入真实认证用户 user_id 用于审计追溯（防止代审追溯丢失）
    service
        .approve_task(approve_req, Some(auth.user_id))
        .await?;
    Ok(Json(ApiResponse::success("审批执行成功".to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_has_one_snapshot_and_retains_repeated_history_nodes() {
        let task = serde_json::from_value(serde_json::json!({
            "id": 1, "task_no": "TSK-1", "instance_id": 2,
            "process_definition_id": 3, "node_id": "review",
            "node_name": "Review", "node_type": "user_task",
            "form_data": { "source": "task" }
        }))
        .expect("valid task model");
        let snapshot = serde_json::json!({ "quotation_no": "QT-1", "total_amount": "125.50" });
        let history = serde_json::json!([
            { "id": 1, "node_name": "Review", "status": task_status::REJECTED },
            { "id": 2, "node_name": "Review", "status": task_status::PENDING }
        ]);
        let contexts = std::collections::HashMap::from([(
            2,
            TaskContext {
                id: 2,
                applicant_name: Some("Applicant".to_string()),
                instance_no: Some("BPM-1".to_string()),
                instance_title: Some("Quotation review".to_string()),
                business_type: "quotation".to_string(),
                business_id: Some(4),
                form_data: Some(snapshot.clone()),
                business_no: Some("QT-1".to_string()),
                document_amount: Some("125.50".to_string()),
                document_currency: Some("CNY".to_string()),
                document_items: Some(serde_json::json!([{ "id": 5 }])),
                current_approvers: Some(serde_json::json!(["Approver A", "Approver B"])),
                approval_history: Some(history.clone()),
            },
        )]);
        let rows = attach_task_contexts(vec![task], &contexts);
        let raw = serde_json::to_string(&rows[0]).expect("serialize enriched task");
        assert_eq!(raw.matches("\"form_data\":").count(), 1);
        let row: serde_json::Value = serde_json::from_str(&raw).expect("valid task JSON");
        assert_eq!(row["form_data"], snapshot);
        assert_eq!(row["business_type"], "quotation");
        assert_eq!(row["business_id"], 4);
        assert_eq!(row["business_no"], "QT-1");
        assert_eq!(row["document_amount"], "125.50");
        assert_eq!(row["current_approvers"].as_array().unwrap().len(), 2);
        assert_eq!(row["approval_history"], history);
    }
}
