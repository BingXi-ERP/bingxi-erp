//! 任务审批流子模块（bpm_ops/task）
//!
//! 从原 `bpm_service.rs` 迁移 11 个方法 + `ApproveContext` 辅助结构：
//! - `approve_task`：审批任务（approve/reject 主入口，事务内收集事件，commit 后发布）
//! - `load_approve_context`：加载审批上下文（行锁 + 校验 pending + 加载 instance/definition）
//! - `update_task_status`：更新任务状态 + 审计
//! - `handle_task_reject`：拒绝任务（终止 instance + 收集事件）
//! - `handle_task_approve`：批准任务（推进下一节点或完成 instance）
//! - try_advance_to_next_node：尝试推进下一节点（条件评估 + 创建下一 user_task + 定义配置错误时拒绝审批）
//! - `create_next_user_task`：创建下一 user_task 节点
//! - `complete_process_instance`：完成 instance + 收集事件
//! - `query_user_tasks`：分页查询用户任务
//! - `transfer_task`：转办任务
//! - `urge_task`：催办任务（发送通知）
//!
//! 跨 facade 依赖：
//! - `try_advance_to_next_node` 调用 facade 的 `evaluate_bpm_condition`（`pub(crate)`）

use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QuerySelect, Set,
    TransactionTrait,
};

use crate::models::dto::bpm_dto::{AddSignRequest, ApproveTaskRequest, TaskQuery};
use crate::models::status::bpm_instance as instance_status;
use crate::models::status::bpm_task as task_status;
use crate::models::{bpm_process_definition, bpm_process_instance, bpm_task, user};
use crate::services::bpm_ops::sign_mode::{self, node_assignee_ids, node_sign_mode};
use crate::services::bpm_service::{BpmService, evaluate_bpm_condition};
use crate::utils::data_scope::{DataScopeContext, apply_data_scope};
use crate::utils::error::AppError;
use crate::utils::response::PaginatedResponse;

/// approve_task 上下文：封装 task/instance/definition
struct ApproveContext {
    task: bpm_task::Model,
    instance: bpm_process_instance::Model,
    definition: bpm_process_definition::Model,
}

/// 审批动作取值域（任务流转只有同意/拒绝两种动作）
///
/// 取值域必须显式校验：`approve_task` 以 `action == "reject"` 判拒绝、
/// `update_task_status` 以 `action == "approve"` 判完成，两处独立比较会让任何
/// 其它取值（如 transfer / delegate / 拼写错误）一边被当作同意推进流程、
/// 一边被当作拒绝写任务状态，同一次调用内自相矛盾地把数据写坏。
pub const APPROVE_ACTION: &str = "approve";
pub const REJECT_ACTION: &str = "reject";

/// 全部合法审批动作，入参校验的唯一取值来源
pub const ALL_APPROVE_ACTIONS: &[&str] = &[APPROVE_ACTION, REJECT_ACTION];

/// 校验审批动作取值（大小写敏感，词表外取值一律拒绝，禁止归一大小写来掩盖越界）
pub fn validate_approve_action(action: &str) -> Result<(), AppError> {
    if ALL_APPROVE_ACTIONS.contains(&action) {
        Ok(())
    } else {
        Err(AppError::validation_displayable(format!(
            "审批动作非法：{action}，允许取值为 {}",
            ALL_APPROVE_ACTIONS.join(" / ")
        )))
    }
}

impl BpmService {
    pub async fn approve_task(
        &self,
        req: ApproveTaskRequest,
        user_id: Option<i32>,
    ) -> Result<(), AppError> {
        validate_approve_action(&req.action)?;

        let txn = self.db.begin().await?;
        // 审批处理人必须取「已认证操作人」，禁止信任前端传入的 req.handler_id / req.handler_name
        // （否则代审/伪造会污染 actual_handler_* 与审计追溯）。`user_id` 由 handler 层从
        // AuthContext 透传真实登录用户；无身份即报未授权，绝不兜底成 0/系统。
        // 处理人姓名按该 user_id 从 users 表解析真实值，缺失同样报错不静默。
        let actor_id = user_id.ok_or_else(|| {
            AppError::unauthorized("审批动作缺少已认证操作人身份，无法记录处理人")
        })?;
        let actor_name = self.resolve_actor_name(&txn, actor_id).await?;

        let ctx = self.load_approve_context(&req, &txn).await?;
        let mode = sign_mode::node_sign_mode(ctx.definition.config.as_ref(), &ctx.task.node_id)?;
        let (pending_event, advanced_task_ids) = if mode == sign_mode::SINGLE {
            self.approve_single(&req, &ctx, actor_id, &actor_name, &txn)
                .await?
        } else {
            self.approve_multi(&req, &ctx, &mode, actor_id, &actor_name, &txn)
                .await?
        };
        txn.commit().await?;
        if let Some(ev) = pending_event {
            crate::services::event_bus::EVENT_BUS.publish(ev);
        }
        for task_id in advanced_task_ids {
            self.notify_created_task(task_id, &ctx.instance).await;
        }
        Ok(())
    }

    /// 默认单人：完全保持历史路径（状态写入 → 拒绝终止 / 同意推进）。
    async fn approve_single(
        &self,
        req: &ApproveTaskRequest,
        ctx: &ApproveContext,
        actor_id: i32,
        actor_name: &str,
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<(Option<crate::services::event_bus::BusinessEvent>, Vec<i32>), AppError> {
        // 单人审批也必须校验处理人归属：任务已绑定处理人时，非本任务处理人不得抢批并覆盖
        // actual_handler_id（多人或签已有同型校验，单人分支此前缺失，会允许任意登录者代批）。
        if let Some(handler_id) = ctx.task.actual_handler_id {
            if handler_id != actor_id {
                return Err(AppError::business_displayable(
                    "该工单不是分配给当前操作人的审批任务，不能代为审批",
                ));
            }
        }
        self.update_task_status(req, &ctx.task, actor_id, actor_name, txn)
            .await?;
        let mut pending_event = None;
        let mut advanced_task_ids = Vec::new();
        if req.action == REJECT_ACTION {
            self.handle_task_reject(&ctx.instance, Some(actor_id), txn, &mut pending_event)
                .await?;
        } else {
            self.handle_task_approve(
                ctx,
                Some(actor_id),
                txn,
                &mut pending_event,
                &mut advanced_task_ids,
            )
            .await?;
        }
        Ok((pending_event, advanced_task_ids))
    }

    /// 多人签署（会签/或签）：处理人只能签自己那枚工单；签名写 task_variables 并审计。
    async fn approve_multi(
        &self,
        req: &ApproveTaskRequest,
        ctx: &ApproveContext,
        mode: &str,
        actor_id: i32,
        actor_name: &str,
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<(Option<crate::services::event_bus::BusinessEvent>, Vec<i32>), AppError> {
        if ctx.task.actual_handler_id != Some(actor_id) {
            return Err(AppError::business_displayable(
                "该工单不是分配给当前操作人的签署任务，不能代为签署",
            ));
        }
        let (variables, fresh) = sign_mode::append_signature(
            ctx.task.task_variables.as_ref(),
            actor_id,
            actor_name,
            &req.action,
            req.approval_opinion.as_deref(),
        );
        if !fresh {
            return Err(AppError::business_displayable(
                "当前操作人已对该工单做过同样签署，不能重复审批",
            ));
        }
        let status = if req.action == REJECT_ACTION {
            task_status::REJECTED
        } else {
            task_status::COMPLETED
        };
        self.update_multi_task(&ctx.task, actor_id, actor_name, status, variables, txn)
            .await?;

        let siblings = self
            .node_tasks(txn, ctx.instance.id, &ctx.task.node_id)
            .await?;
        let assignees = match &ctx.task.assignee_ids {
            None => Vec::new(),
            Some(value) => serde_json::from_value::<Vec<i32>>(value.clone())
                .map_err(|error| sea_orm::DbErr::Json(error.to_string()))?,
        };
        let mut pending_event = None;
        let mut advanced_task_ids = Vec::new();

        let mut terminated = false;
        if req.action == REJECT_ACTION {
            if mode == sign_mode::COUNTERSIGN {
                // 会签口径：任一驳回立即终止整单。
                self.handle_task_reject(&ctx.instance, Some(actor_id), txn, &mut pending_event)
                    .await?;
                terminated = true;
            } else {
                // 或签口径：单人驳回只留痕，全部驳回才终止整单。
                let rejected = sign_mode::signed_user_ids(
                    siblings.iter().map(|t| t.task_variables.clone()),
                    REJECT_ACTION,
                );
                if !assignees.is_empty() && assignees.iter().all(|id| rejected.contains(id)) {
                    self.handle_task_reject(&ctx.instance, Some(actor_id), txn, &mut pending_event)
                        .await?;
                    terminated = true;
                }
            }
            if terminated {
                // 终止收尾：同节点仍 pending 的兄弟任务一并置 cancelled 并留痕，
                // 终止实例上不得残留可操作的待办。
                for sibling in &siblings {
                    if sibling.id == ctx.task.id
                        || sibling.status.as_deref() != Some(task_status::PENDING)
                    {
                        continue;
                    }
                    let vars = sign_mode::append_signature(
                        sibling.task_variables.as_ref(),
                        actor_id,
                        actor_name,
                        "reject_terminated",
                        Some("同节点处理人驳回，实例已终止"),
                    )
                    .0;
                    self.update_multi_task(
                        sibling,
                        actor_id,
                        actor_name,
                        task_status::CANCELLED,
                        vars,
                        txn,
                    )
                    .await?;
                }
            }
        } else if mode == sign_mode::COUNTERSIGN {
            let approved = sign_mode::signed_user_ids(
                siblings.iter().map(|t| t.task_variables.clone()),
                APPROVE_ACTION,
            );
            if !assignees.is_empty() && assignees.iter().all(|id| approved.contains(id)) {
                self.handle_task_approve(
                    ctx,
                    Some(actor_id),
                    txn,
                    &mut pending_event,
                    &mut advanced_task_ids,
                )
                .await?;
            }
        } else {
            // 或签：第一位通过即推进，其余同节点待办置 completed 并留痕。
            for sibling in &siblings {
                if sibling.id == ctx.task.id
                    || sibling.status.as_deref() != Some(task_status::PENDING)
                {
                    continue;
                }
                let vars = sign_mode::append_signature(
                    sibling.task_variables.as_ref(),
                    actor_id,
                    actor_name,
                    "orsign_skipped",
                    Some("或签：同节点已有处理人通过"),
                )
                .0;
                self.update_multi_task(
                    sibling,
                    actor_id,
                    actor_name,
                    task_status::COMPLETED,
                    vars,
                    txn,
                )
                .await?;
            }
            self.handle_task_approve(
                ctx,
                Some(actor_id),
                txn,
                &mut pending_event,
                &mut advanced_task_ids,
            )
            .await?;
        }

        Ok((pending_event, advanced_task_ids))
    }

    /// 新推进工单的登录后通知（commit 后），按真实工单行发送。
    async fn notify_created_task(&self, task_id: i32, instance: &bpm_process_instance::Model) {
        if let Ok(Some(task)) = bpm_task::Entity::find_by_id(task_id).one(&*self.db).await {
            super::notify_task_pending(&self.db, &task, instance, "新工单已生成").await;
        }
    }

    /// 统一写签名任务状态＋task_variables，并同步写真实操作人审计。
    async fn update_multi_task(
        &self,
        task: &bpm_task::Model,
        actor_id: i32,
        actor_name: &str,
        status: &str,
        variables: serde_json::Value,
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<(), AppError> {
        let mut active: bpm_task::ActiveModel = task.clone().into();
        active.status = Set(Some(status.to_string()));
        active.actual_handler_id = Set(Some(actor_id));
        active.actual_handler_name = Set(Some(actor_name.to_string()));
        active.task_variables = Set(Some(variables));
        active.handled_at = Set(Some(chrono::Utc::now()));
        active.updated_at = Set(Some(chrono::Utc::now()));
        crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            "bpm_task",
            active,
            Some(actor_id),
        )
        .await?;
        Ok(())
    }

    /// 同实例同节点全部工单（会签统计签名集合、或签收敛其余待办）。
    async fn node_tasks(
        &self,
        txn: &sea_orm::DatabaseTransaction,
        instance_id: i32,
        node_id: &str,
    ) -> Result<Vec<bpm_task::Model>, AppError> {
        bpm_task::Entity::find()
            .filter(bpm_task::Column::InstanceId.eq(instance_id))
            .filter(bpm_task::Column::NodeId.eq(node_id))
            .all(txn)
            .await
            .map_err(AppError::from)
    }

    /// 加载审批上下文：锁定 task + 校验 pending + 加载 instance/definition
    async fn load_approve_context(
        &self,
        req: &ApproveTaskRequest,
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<ApproveContext, AppError> {
        // P1 3-5 修复（）：task 查询加 lock_exclusive，串行化并发审批同一任务
        // 原实现仅 txn 无行锁，两并发 approve_task 同时读到 pending 状态，竞态后双写。
        let task = bpm_task::Entity::find_by_id(req.task_id)
            .lock_exclusive()
            .one(txn)
            .await?
            .ok_or_else(|| AppError::not_found("Task not found"))?;

        if task.status.as_deref() != Some(task_status::PENDING) {
            // 状态门：前置状态未满足（仅待处理可审批），归业务族
            return Err(AppError::business_displayable(
                "任务当前不处于待处理状态，无法执行该操作",
            ));
        }

        let process_instance_id = task.instance_id;
        let instance = bpm_process_instance::Entity::find_by_id(process_instance_id)
            .one(txn)
            .await?
            .ok_or_else(|| AppError::not_found("Process instance not found"))?;

        let definition = bpm_process_definition::Entity::find_by_id(instance.process_definition_id)
            .one(txn)
            .await?
            .ok_or_else(|| AppError::not_found("Definition not found"))?;

        Ok(ApproveContext {
            task,
            instance,
            definition,
        })
    }

    /// 更新当前任务状态（COMPLETED/REJECTED）+ 审计
    /// 缺陷4：处理人 handler_id/handler_name 取已认证操作人（actor_id/actor_name），
    /// 不再写入前端可伪造的 req.handler_id；handler_name 此前从未落库，现按真实用户补全。
    async fn update_task_status(
        &self,
        req: &ApproveTaskRequest,
        task: &bpm_task::Model,
        actor_id: i32,
        actor_name: &str,
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<(), AppError> {
        let mut task_active: bpm_task::ActiveModel = task.clone().into();
        task_active.status = Set(Some(if req.action == APPROVE_ACTION {
            task_status::COMPLETED.to_string()
        } else {
            task_status::REJECTED.to_string()
        }));
        task_active.actual_handler_id = Set(Some(actor_id));
        task_active.actual_handler_name = Set(Some(actor_name.to_string()));
        task_active.approval_opinion = Set(req.approval_opinion.clone());
        task_active.handled_at = Set(Some(chrono::Utc::now()));
        task_active.updated_at = Set(Some(chrono::Utc::now()));
        // P0 8-4 修复：task 状态变更纳入审计（update_with_audit 在事务内同步写审计日志，
        // 记录真实操作者 user_id，而非前端传入的 handler_id，防止代审追溯丢失）
        // P2-3 修复（ v1 复审）：有意忽略返回的 ActiveModel（字段已通过 Set 表达更新意图），仅传播错误
        //  P2-11：审计日志为关键路径，错误已通过 ? 传播；去掉 let _ = 直接丢弃 ActiveModel 返回值
        crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            "bpm_task",
            task_active,
            Some(actor_id),
        )
        .await?;
        Ok(())
    }

    /// 业务页审批后的 BPM 闭环：直接把该实例下全部 pending 任务置为终态并收口实例，
    /// 不推进审批链、不发布 BpmProcessFinished 事件，避免业务页又反向触发 BPM 回写循环。
    ///
    /// 用于业务页审批人不是 BPM 任务处理人（如存量任务仍挂在旧 admin 名下、或岗位或签中
    /// 只批准了其中一枚任务）的场景；带行锁串行化，任务与实例状态同事务更新并写审计。
    pub async fn finalize_pending_tasks_for_business(
        &self,
        instance_id: i32,
        approved: bool,
        actor_id: i32,
        opinion: Option<String>,
    ) -> Result<(), AppError> {
        let txn = self.db.begin().await?;
        let instance = bpm_process_instance::Entity::find_by_id(instance_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("流程实例不存在"))?;
        let actor_name = self.resolve_actor_name(&txn, actor_id).await?;
        let action = if approved {
            APPROVE_ACTION.to_string()
        } else {
            REJECT_ACTION.to_string()
        };
        let pending_tasks = bpm_task::Entity::find()
            .filter(bpm_task::Column::InstanceId.eq(instance_id))
            .filter(bpm_task::Column::Status.eq(task_status::PENDING))
            .all(&txn)
            .await?;
        for task in pending_tasks {
            let req = crate::models::dto::bpm_dto::ApproveTaskRequest {
                task_id: task.id,
                handler_id: actor_id,
                handler_name: actor_name.clone(),
                action: action.clone(),
                approval_opinion: opinion.clone(),
                attachment_urls: None,
            };
            self.update_task_status(&req, &task, actor_id, &actor_name, &txn)
                .await?;
        }
        let mut instance_active: bpm_process_instance::ActiveModel = instance.into();
        let final_status = if approved {
            instance_status::COMPLETED
        } else {
            instance_status::TERMINATED
        };
        instance_active.status = Set(Some(final_status.to_string()));
        instance_active.completed_at = Set(Some(chrono::Utc::now()));
        instance_active.updated_at = Set(Some(chrono::Utc::now()));
        crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "bpm_process_instance",
            instance_active,
            Some(actor_id),
        )
        .await?;
        txn.commit().await?;
        Ok(())
    }

    /// 缺陷4：按已认证 user_id 解析处理人真实姓名（real_name 优先，空则 username）。
    /// 用户不存在即报未授权（身份无效），绝不以 "user_{id}" 之类占位符或空串兜底。
    async fn resolve_actor_name(
        &self,
        txn: &sea_orm::DatabaseTransaction,
        actor_id: i32,
    ) -> Result<String, AppError> {
        use crate::models::user;
        let actor = user::Entity::find_by_id(actor_id)
            .one(txn)
            .await?
            .ok_or_else(|| {
                AppError::unauthorized(format!(
                    "审批操作人身份无效：用户 {} 不存在，无法记录处理人",
                    actor_id
                ))
            })?;
        let name = actor
            .real_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or(actor.username.clone());
        if name.is_empty() {
            return Err(AppError::unauthorized(format!(
                "审批操作人身份无效：用户 {} 无有效姓名字段，无法记录处理人",
                actor_id
            )));
        }
        Ok(name)
    }

    /// 拒绝任务：终止 instance + 收集 BpmProcessFinished 事件
    async fn handle_task_reject(
        &self,
        instance: &bpm_process_instance::Model,
        user_id: Option<i32>,
        txn: &sea_orm::DatabaseTransaction,
        pending_event: &mut Option<crate::services::event_bus::BusinessEvent>,
    ) -> Result<(), AppError> {
        // End instance if rejected
        let mut instance_active: bpm_process_instance::ActiveModel = instance.clone().into();
        instance_active.status = Set(Some(instance_status::TERMINATED.to_string()));
        instance_active.completed_at = Set(Some(chrono::Utc::now()));
        instance_active.updated_at = Set(Some(chrono::Utc::now()));
        // P0 8-4 修复：instance 终止状态变更纳入审计
        // P2-3 修复（ v1 复审）：有意忽略返回的 ActiveModel（字段已通过 Set 表达更新意图），仅传播错误
        //  P2-11：审计日志为关键路径，错误已通过 ? 传播；去掉 let _ = 直接丢弃 ActiveModel 返回值
        crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            "bpm_process_instance",
            instance_active,
            user_id,
        )
        .await?;

        if let (Some(b_type), Some(b_id)) =
            (Some(instance.business_type.clone()), instance.business_id)
        {
            // P0 5-3 修复：事务内仅收集事件，commit 后再 publish
            // P2 5-18 修复：携带 approver_id（拒绝操作的实际审批人）
            *pending_event = Some(
                crate::services::event_bus::BusinessEvent::BpmProcessFinished {
                    instance_id: Some(instance.id),
                    business_type: b_type,
                    business_id: b_id,
                    approved: false,
                    approver_id: user_id.unwrap_or(0),
                },
            );
        }
        Ok(())
    }

    /// 批准任务：尝试推进下一节点，否则完成 instance
    async fn handle_task_approve(
        &self,
        ctx: &ApproveContext,
        user_id: Option<i32>,
        txn: &sea_orm::DatabaseTransaction,
        pending_event: &mut Option<crate::services::event_bus::BusinessEvent>,
        advanced_task_ids: &mut Vec<i32>,
    ) -> Result<(), AppError> {
        let advanced = self
            .try_advance_to_next_node(ctx, txn, advanced_task_ids)
            .await?;
        if !advanced {
            self.complete_process_instance(&ctx.instance, user_id, txn, pending_event)
                .await?;
        }
        Ok(())
    }

    /// 尝试推进下一节点：查找匹配边 + 创建下一 user_task；
    /// 当前节点有出边但条件分支全部不匹配时拒绝本次审批（fail-closed，
    /// 裁定口径：不得按"流程正常结束且已批准"收尾）；匹配边的目标节点类型
    /// 不受支持或指向不存在的节点时同样拒绝审批；仅当节点完全没有出边时
    /// 返回 false 交由调用方按正常完成收尾（该形状已被发起期链干跑
    /// validate_forward_path 拦截，只服务于此规则生效前的历史在途实例，
    /// 不是保留的自动批准口子）。
    async fn try_advance_to_next_node(
        &self,
        ctx: &ApproveContext,
        txn: &sea_orm::DatabaseTransaction,
        advanced_task_ids: &mut Vec<i32>,
    ) -> Result<bool, AppError> {
        // Approve -> Find next node
        if let Some(flow_def) = &ctx.definition.config {
            if let (Some(nodes), Some(edges)) = (
                flow_def.get("nodes").and_then(|n| n.as_array()),
                flow_def.get("edges").and_then(|e| e.as_array()),
            ) {
                // 当前任务节点的全部出边；条件求值与发起期干跑同源（evaluate_bpm_condition），
                // 无 condition 键或键值非字符串按无边界处理，与历史匹配语义逐字符一致。
                let outgoing: Vec<&serde_json::Value> = edges
                    .iter()
                    .filter(|e| e.get("source").and_then(|s| s.as_str()) == Some(&ctx.task.node_id))
                    .collect();
                if outgoing.is_empty() {
                    // 完全没有出边：保留现行完成收尾（见函数头注释的历史在途实例口径）。
                    return Ok(false);
                }
                let matching_edge = outgoing.iter().find(|e| {
                    if let Some(condition) = e.get("condition").and_then(|c| c.as_str()) {
                        evaluate_bpm_condition(condition, &ctx.instance.variables)
                    } else {
                        true // 无条件默认匹配
                    }
                });

                // 走到这里出边必非空；匹配不到即条件分支与发起数据全部不匹配，
                // 显式拒绝本次审批（事务由调用方回滚），绝不落到完成收尾等于自动批准。
                let edge = matching_edge.ok_or_else(|| {
                    tracing::warn!(
                        instance_id = ctx.instance.id,
                        node_id = %ctx.task.node_id,
                        outgoing_count = outgoing.len(),
                        "审批节点出边的条件分支全部不匹配，已拒绝本次审批（内部标识仅随本条日志落盘）"
                    );
                    AppError::validation_displayable(format!(
                        "流程定义 {} 的审批节点 {} 出发的条件分支与发起数据全部不匹配，没有可执行的分支，已拒绝本次审批。请在流程定义中补全条件覆盖，或为该节点增加一条不带条件的默认分支连线后重新审批",
                        ctx.definition.code, ctx.task.node_name
                    ))
                })?;
                let target_id = edge.get("target").and_then(|t| t.as_str()).unwrap_or("");
                let target_node = nodes
                    .iter()
                    .find(|n| n.get("id").and_then(|i| i.as_str()) == Some(target_id));

                if let Some(next_node) = target_node {
                    let node_type = next_node.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    if node_type == "user_task" {
                        self.create_next_user_task(ctx, next_node, txn, advanced_task_ids)
                            .await?;
                        return Ok(true);
                    } else if node_type == "end_event" {
                        // 结束事件，在下面处理
                    } else {
                        // 目标节点类型不在引擎词表内属流程定义配置错误：拒绝本次审批
                        // （事务由调用方回滚），不得把无法识别的节点当作"流程正常结束
                        // 且已批准"放行。
                        let node_id = next_node
                            .get("id")
                            .and_then(|i| i.as_str())
                            .unwrap_or("unknown");
                        let node_name =
                            next_node.get("name").and_then(|n| n.as_str()).unwrap_or("");
                        return Err(AppError::validation_displayable(format!(
                            "流程定义 {} 的审批节点 {node_name}({node_id}) 类型「{node_type}」不受支持，推进流程只识别 user_task 与 end_event，已拒绝本次审批，请修正流程定义后重新审批",
                            ctx.definition.code
                        )));
                    }
                } else {
                    // 连线指向 nodes 中不存在的节点 id 同属流程定义配置错误，
                    // 同样拒绝本次审批，不得按"流程正常结束"批准。
                    return Err(AppError::validation_displayable(format!(
                        "流程定义 {} 中从节点 {} 出发的连线指向不存在的节点 {target_id}，无法推进，已拒绝本次审批，请修正流程定义的节点连线",
                        ctx.definition.code, ctx.task.node_id
                    )));
                }
            }
        }
        Ok(false)
    }

    /// 创建下一 user_task 节点（生成 TSK 单号 + 初始化为 PENDING）
    async fn create_next_user_task(
        &self,
        ctx: &ApproveContext,
        next_node: &serde_json::Value,
        txn: &sea_orm::DatabaseTransaction,
        advanced_task_ids: &mut Vec<i32>,
    ) -> Result<(), AppError> {
        let node_id = next_node
            .get("id")
            .and_then(|i| i.as_str())
            .unwrap_or("unknown")
            .to_string();
        let mode = node_sign_mode(ctx.definition.config.as_ref(), &node_id)?;
        let multi_ids = if mode == sign_mode::SINGLE {
            Vec::new()
        } else {
            node_assignee_ids(next_node)?
        };
        if mode != sign_mode::SINGLE && multi_ids.is_empty() {
            return Err(AppError::validation_displayable(format!(
                "流程定义 {} 的多人签署节点未配置处理人，无法推进流程",
                ctx.definition.code
            )));
        }
        let single_assignee = if mode == sign_mode::SINGLE {
            super::resolve_node_assignee(next_node, &ctx.instance, txn).await?
        } else {
            None
        };
        let multi_assignees = if multi_ids.is_empty() {
            Vec::new()
        } else {
            sign_mode::resolve_assignees(txn, &multi_ids).await?
        };
        let timeout_policy = super::timeout::node_timeout_policy(next_node)?;
        if let Some(policy) = timeout_policy.as_ref() {
            super::timeout::validate_timeout_target(txn, policy).await?;
        }
        let now = chrono::Utc::now();

        // 会签/或签节点每位处理人各建一枚工单；单人节点保持原有行为
        let assignees: Vec<(Option<i32>, Option<String>, serde_json::Value)> =
            if multi_assignees.is_empty() {
                vec![(single_assignee, None, serde_json::Value::Null)]
            } else {
                multi_assignees
                    .iter()
                    .map(|(id, name)| {
                        (
                            Some(*id),
                            Some(name.clone()),
                            sign_mode::init_variables(&mode),
                        )
                    })
                    .collect()
            };
        for (handler_id, _handler_name, variables) in assignees {
            let (variables, due_date) =
                super::timeout::apply_timeout_snapshot(variables, timeout_policy.as_ref(), now)?;
            let new_task = bpm_task::ActiveModel {
                instance_id: Set(ctx.instance.id),
                process_definition_id: Set(ctx.definition.id),
                // 任务号在同一事务内向取号器申请，保证并发下唯一
                task_no: Set(
                    crate::utils::number_generator::DocumentNumberGenerator::generate_no_with_txn(
                        txn,
                        "TSK",
                        bpm_task::Entity,
                        bpm_task::Column::TaskNo,
                    )
                    .await?,
                ),
                node_id: Set(node_id.clone()),
                node_name: Set(next_node
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("Task")
                    .to_string()),
                node_type: Set("user_task".to_string()),
                task_type: Set(Some("user_task".to_string())),
                actual_handler_id: Set(handler_id),
                assignee_ids: Set(if multi_ids.is_empty() {
                    None
                } else {
                    Some(serde_json::Value::Array(
                        multi_ids
                            .iter()
                            .map(|id| serde_json::Value::from(*id))
                            .collect(),
                    ))
                }),
                assignee_names: Set(if multi_ids.is_empty() {
                    None
                } else {
                    Some(serde_json::Value::Array(
                        multi_assignees
                            .iter()
                            .map(|(_, name)| serde_json::Value::String(name.clone()))
                            .collect(),
                    ))
                }),
                task_variables: Set(if variables.is_null() {
                    None
                } else {
                    Some(variables)
                }),
                status: Set(Some(task_status::PENDING.to_string())),
                due_date: Set(due_date),
                created_at: Set(Some(now)),
                updated_at: Set(Some(now)),
                ..Default::default()
            };
            let created = new_task.insert(txn).await?;
            advanced_task_ids.push(created.id);
        }
        Ok(())
    }

    /// 完成 instance + 收集 BpmProcessFinished 事件
    async fn complete_process_instance(
        &self,
        instance: &bpm_process_instance::Model,
        user_id: Option<i32>,
        txn: &sea_orm::DatabaseTransaction,
        pending_event: &mut Option<crate::services::event_bus::BusinessEvent>,
    ) -> Result<(), AppError> {
        // No more user tasks, instance is completed
        let mut instance_active: bpm_process_instance::ActiveModel = instance.clone().into();
        instance_active.status = Set(Some(instance_status::COMPLETED.to_string()));
        instance_active.completed_at = Set(Some(chrono::Utc::now()));
        // P0 8-4 修复：instance 完成状态变更纳入审计
        // P2-3 修复（ v1 复审）：有意忽略返回的 ActiveModel（字段已通过 Set 表达更新意图），仅传播错误
        //  P2-11：审计日志为关键路径，错误已通过 ? 传播；去掉 let _ = 直接丢弃 ActiveModel 返回值
        crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            "bpm_process_instance",
            instance_active,
            user_id,
        )
        .await?;

        if let (Some(b_type), Some(b_id)) =
            (Some(instance.business_type.clone()), instance.business_id)
        {
            // P0 5-3 修复：事务内仅收集事件，commit 后再 publish
            // P2 5-18 修复：携带 approver_id（最后节点审批通过的实际审批人）
            *pending_event = Some(
                crate::services::event_bus::BusinessEvent::BpmProcessFinished {
                    instance_id: Some(instance.id),
                    business_type: b_type,
                    business_id: b_id,
                    approved: true,
                    approver_id: user_id.unwrap_or(0),
                },
            );
        }
        Ok(())
    }

    /// 分页查询任务：可见范围按数据范围口径收窄（全部/可见部门成员/仅本人），
    /// `scope` 为 None 时不额外收窄（仅内部管理面调用）。
    ///
    /// 任务表无 `department_id` 列，故按「归属人（实际处理人）∈ 可见部门成员集合」
    /// 判定，与 inventory_piece 等非 RLS 表同款语义；`query.user_id` 作为调用方
    /// 显式过滤叠加在范围条件之上（AND 关系，只会进一步收窄）。
    pub async fn query_user_tasks(
        &self,
        query: TaskQuery,
        scope: Option<&DataScopeContext>,
    ) -> Result<PaginatedResponse<bpm_task::Model>, AppError> {
        let page = query.page.unwrap_or(1);
        let page_size = query.page_size.unwrap_or(10).clamp(1, 100); //  P1-1 修复：page_size clamp(1,100) 防 DoS

        let mut stmt = bpm_task::Entity::find();

        if let Some(scope) = scope {
            stmt = apply_data_scope(
                stmt,
                scope,
                bpm_task::Column::ActualHandlerId,
                bpm_task::Column::ActualHandlerId,
            );
        }

        if let Some(user_id) = query.user_id {
            stmt = stmt.filter(bpm_task::Column::ActualHandlerId.eq(user_id));
        }

        if let Some(status) = query.status {
            stmt = stmt.filter(bpm_task::Column::Status.eq(status));
        }

        let paginator = stmt.paginate(&*self.db, page_size);
        let total = paginator.num_items().await?;
        let items = paginator.fetch_page(page.saturating_sub(1)).await?;

        Ok(PaginatedResponse::new(items, total, page, page_size))
    }

    /// 加签：仅 pending 工单可加；新增处理人逐个建同节点可见工单，
    /// 全部同节点工单的 assignee_ids 同步并追记 add_signs；同事务 + 审计。
    pub async fn add_sign_task(
        &self,
        req: AddSignRequest,
        user_id: Option<i32>,
    ) -> Result<(), AppError> {
        let actor_id = user_id
            .ok_or_else(|| AppError::unauthorized("加签缺少已认证操作人身份，无法记录加签人"))?;
        let txn = self.db.begin().await?;
        let task = bpm_task::Entity::find_by_id(req.task_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("待加签工单不存在"))?;
        if task.status.as_deref() != Some(task_status::PENDING) {
            return Err(AppError::business_displayable(
                "只有待处理工单可以加签，已完成或已拒绝的工单不可加签",
            ));
        }
        let mode = sign_mode::node_sign_mode(
            self.definition_config(task.process_definition_id, &txn)
                .await?
                .as_ref(),
            &task.node_id,
        )?;
        if mode == sign_mode::SINGLE {
            return Err(AppError::business_displayable(
                "单人审批工单不支持加签，请先将节点配置为会签或或签",
            ));
        }
        let actor_name = self.resolve_actor_name(&txn, actor_id).await?;
        let existing = match &task.assignee_ids {
            None => Vec::new(),
            Some(value) => serde_json::from_value::<Vec<i32>>(value.clone())
                .map_err(|error| sea_orm::DbErr::Json(error.to_string()))?,
        };
        if !existing.contains(&actor_id) {
            return Err(AppError::business_displayable(
                "只有当前工单的处理人可以加签",
            ));
        }
        let merged = sign_mode::merge_assignees(&existing, &req.add_assignee_ids);
        let fresh: Vec<i32> = merged
            .iter()
            .copied()
            .filter(|id| !existing.contains(id))
            .collect();
        if fresh.is_empty() {
            return Err(AppError::business_displayable(
                "加签用户已在当前处理人清单中，没有新增处理人",
            ));
        }
        let resolved = sign_mode::resolve_assignees(&txn, &merged).await?;
        let merged_names: Vec<String> = resolved.iter().map(|(_, name)| name.clone()).collect();
        let merged_ids_json = serde_json::Value::Array(
            merged
                .iter()
                .map(|id| serde_json::Value::from(*id))
                .collect(),
        );
        let merged_names_json = serde_json::Value::Array(
            merged_names
                .iter()
                .map(|name| serde_json::Value::String(name.clone()))
                .collect(),
        );
        let trace = sign_mode::append_add_sign(
            task.task_variables.as_ref(),
            actor_id,
            &actor_name,
            &fresh,
            req.reason.as_deref(),
        );

        // 所有同节点工单同步处理人全集与加签轨迹；新处理人各建一枚 pending 可见工单。
        let siblings = self
            .node_tasks(&txn, task.instance_id, &task.node_id)
            .await?;
        for sibling in &siblings {
            let mut active: bpm_task::ActiveModel = sibling.clone().into();
            active.assignee_ids = Set(Some(merged_ids_json.clone()));
            active.assignee_names = Set(Some(merged_names_json.clone()));
            active.task_variables = Set(Some(trace.clone()));
            active.updated_at = Set(Some(chrono::Utc::now()));
            crate::services::audit_log_service::AuditLogService::update_with_audit(
                &txn,
                "bpm_task",
                active,
                Some(actor_id),
            )
            .await?;
        }
        for (new_id, _name) in resolved.into_iter().filter(|(id, _)| fresh.contains(id)) {
            let active = bpm_task::ActiveModel {
                instance_id: Set(task.instance_id),
                process_definition_id: Set(task.process_definition_id),
                task_no: Set(
                    crate::utils::number_generator::DocumentNumberGenerator::generate_no_with_txn(
                        &txn,
                        "TSK",
                        bpm_task::Entity,
                        bpm_task::Column::TaskNo,
                    )
                    .await?,
                ),
                node_id: Set(task.node_id.clone()),
                node_name: Set(task.node_name.clone()),
                node_type: Set(task.node_type.clone()),
                task_type: Set(task.task_type.clone()),
                actual_handler_id: Set(Some(new_id)),
                assignee_ids: Set(Some(merged_ids_json.clone())),
                assignee_names: Set(Some(merged_names_json.clone())),
                task_variables: Set(Some(trace.clone())),
                status: Set(Some(task_status::PENDING.to_string())),
                due_date: Set(task.due_date),
                created_at: Set(Some(chrono::Utc::now())),
                updated_at: Set(Some(chrono::Utc::now())),
                ..Default::default()
            };
            let created = active.insert(&txn).await?;
            super::notify_task_pending(
                &self.db,
                &created,
                &bpm_process_instance::Entity::find_by_id(task.instance_id)
                    .one(&txn)
                    .await?
                    .ok_or_else(|| AppError::not_found("流程实例不存在"))?,
                "加签产生新待办",
            )
            .await;
        }
        txn.commit().await?;
        Ok(())
    }

    /// 审批节点模式解析所需的定义配置读回。
    async fn definition_config(
        &self,
        definition_id: i32,
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<Option<serde_json::Value>, AppError> {
        Ok(bpm_process_definition::Entity::find_by_id(definition_id)
            .one(txn)
            .await?
            .and_then(|d| d.config))
    }

    /// 转办任务
    pub async fn transfer_task(
        &self,
        task_id: i32,
        new_assignee_id: i32,
        transfer_reason: &str,
    ) -> Result<(), AppError> {
        let txn = self.db.begin().await?;

        let task = bpm_task::Entity::find_by_id(task_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("任务不存在"))?;

        if task.status.as_deref() != Some(task_status::PENDING) {
            // 状态门：前置状态未满足（仅待处理可转办），归业务族
            return Err(AppError::business_displayable("只能转办待处理任务"));
        }
        let target = user::Entity::find_by_id(new_assignee_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::validation_displayable("转办目标用户不存在"))?;
        if !target.is_active {
            return Err(AppError::validation_displayable("转办目标用户已停用"));
        }
        let target_name = target
            .real_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or(target.username.clone());
        if target_name.is_empty() {
            return Err(AppError::validation_displayable("转办目标用户没有有效姓名"));
        }
        let previous_handler_id = task.actual_handler_id.ok_or_else(|| {
            AppError::business_displayable("待转办工单缺少原处理人，无法保留签署席位")
        })?;
        let variables = match task.task_variables.as_ref() {
            Some(value) => {
                let mut root = value.as_object().cloned().ok_or_else(|| {
                    AppError::business_displayable("待转办工单变量不是对象，无法保留签署席位")
                })?;
                super::timeout::delegate_signature_seat(&mut root, previous_handler_id)?;
                Some(serde_json::Value::Object(root))
            }
            None => None,
        };

        let instance_id = task.instance_id;
        let mut task_active: bpm_task::ActiveModel = task.into();
        task_active.actual_handler_id = Set(Some(new_assignee_id));
        task_active.actual_handler_name = Set(Some(target_name));
        task_active.approval_opinion = Set(Some(format!("[转办] {}", transfer_reason)));
        task_active.due_date = Set(None);
        task_active.is_overdue = Set(Some(false));
        task_active.overdue_days = Set(Some(0));
        task_active.task_variables = Set(variables);
        task_active.updated_at = Set(Some(chrono::Utc::now()));
        task_active.update(&txn).await?;

        txn.commit().await?;

        // 转办成功后叫醒新处理人：否则被转办的人根本不知道自己多了一张工单，
        // 只能靠人工口头传达（通知失败不回滚转办本身，但必须留日志）
        match (
            bpm_task::Entity::find_by_id(task_id).one(&*self.db).await,
            bpm_process_instance::Entity::find_by_id(instance_id)
                .one(&*self.db)
                .await,
        ) {
            (Ok(Some(task)), Ok(Some(instance))) => {
                super::notify_task_pending(&self.db, &task, &instance, "工单已转办给您").await;
            }
            _ => {
                tracing::warn!(
                    task_id = task_id,
                    instance_id = instance_id,
                    "工单转办通知未能装载任务或实例，跳过通知（转办已生效）"
                );
            }
        }
        Ok(())
    }

    /// 催办任务
    pub async fn urge_task(&self, task_id: i32, urge_message: &str) -> Result<(), AppError> {
        let task = bpm_task::Entity::find_by_id(task_id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found("任务不存在"))?;

        if task.status.as_deref() != Some(task_status::PENDING) {
            // 状态门：前置状态未满足（仅待处理可催办），归业务族
            return Err(AppError::business_displayable("只能催办待处理任务"));
        }

        // 记录催办日志，可以通过事件总线发送通知
        tracing::info!(
            "催办任务 {}: {}, 处理人: {:?}, 消息: {}",
            task_id,
            task.task_no,
            task.actual_handler_id,
            urge_message
        );

        // 发送催办通知给处理人
        if let Some(assignee_id) = task.actual_handler_id {
            let notification_service =
                crate::services::notification_service::NotificationService::new(self.db.clone());
            // P1-4c 修复（ v1 复审）：原 let _ = 静默吞错，
            // 通知创建失败时无任何日志，催办通知丢失难以排查。
            // 改为 if let Err(e) = ... { tracing::warn!(...); }
            if let Err(e) = notification_service
                .create_notification(
                    crate::services::notification_service::CreateNotificationRequest {
                        user_id: assignee_id,
                        notification_type: crate::models::notification::NotificationType::Internal,
                        title: "任务催办".to_string(),
                        content: format!(
                            "任务 '{}' 需要您尽快处理。催办消息: {}",
                            task.task_no, urge_message
                        ),
                        priority: crate::models::notification::NotificationPriority::High,
                        business_type: Some("BPM".to_string()),
                        business_id: Some(i64::from(task.instance_id)),
                        action_url: Some(super::BPM_APPROVAL_PATH.to_string()),
                        sender_id: None,
                        sender_name: Some("系统".to_string()),
                        dedup_key: None,
                    },
                )
                .await
            {
                tracing::warn!(
                    task_id = task_id,
                    assignee_id = assignee_id,
                    error = %e,
                    "BPM 任务催办通知发送失败（best-effort，不影响主业务流）"
                );
            }
        }

        Ok(())
    }
}
