//! 销售合同/审批工作流服务（so/contract）
//!
//! 包含销售订单的拒绝等审批工作流方法。
//! submit_order / approve_order / complete_order 已在 so/order.rs 中实现，
//! 这里仅补充合同专属业务（驳回、释放库存预留等）。
//!
//! 拆分自原 `sales_service.rs`。

use crate::models::status::sales_order as so_status;
use crate::models::{customer, sales_order};
use crate::services::so::order::SalesService;
use crate::utils::error::AppError;
use sea_orm::{DatabaseTransaction, EntityTrait, QuerySelect, Set, TransactionTrait};

impl SalesService {
    /// 拒绝销售订单（PENDING→REJECTED），事务内释放已占用的信用额度。
    ///
    /// 功能：行锁读单→状态门（仅 PENDING）→释放锁缸台账→释放普通库存预留→释放信用→写 REJECTED→commit→发事件。
    /// 调用方：handlers/sales_order_handler.rs reject 端点。
    /// 入参：order_id——待拒绝订单；reason——拒绝理由；user_id——操作人。
    /// 传给谁：失败经 AppError 透传给出参；成功后发布 SalesOrderRejected 事件。
    /// 存什么·存哪里：sales_orders.status→rejected + rejected_reason；锁缸台账转 released 并回缸；
    /// 普通预留转 cancelled 并回加可用量；customer_credit_ratings 归还占用。
    pub async fn reject_order(
        &self,
        order_id: i32,
        reason: String,
        user_id: i32,
    ) -> Result<(), AppError> {
        let txn = (*self.db).begin().await?;

        let order = sales_order::Entity::find_by_id(order_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("订单不存在"))?;

        if order.status != so_status::PENDING {
            return Err(AppError::business(format!(
                "订单状态为{}，不允许拒绝",
                order.status
            )));
        }

        // 与 approve_order_with_reason 对称：提交人不得驳回自己提交的销售订单。
        if order.created_by == Some(user_id) {
            tracing::warn!(
                order_id,
                operator_user_id = user_id,
                "销售订单驳回被拒：操作人是提交人本人"
            );
            return Err(AppError::business_displayable(
                "审批人不得是销售订单提交人本人，须由他人审批",
            ));
        }

        let customer_id_for_event = self
            .reject_order_in_txn(order, reason.clone(), user_id, &txn)
            .await?
            .customer_id;

        txn.commit().await?;

        crate::services::event_bus::EVENT_BUS.publish(
            crate::services::event_bus::BusinessEvent::SalesOrderRejected {
                order_id,
                customer_id: customer_id_for_event,
                user_id,
            },
        );

        // 业务页驳回后关闭对应 BPM 任务，避免业务已拒但 BPM 待办仍 pending
        self.close_bpm_tasks_after_business_decision(order_id, user_id, false, Some(reason))
            .await;

        Ok(())
    }

    /// 在已加行锁的事务内释放锁缸/预留/信用并把订单写为已拒绝。
    ///
    /// 调用方负责状态门与事务边界；本函数不发布事件、不触碰 BPM，供业务页驳回与 BPM 回写共用。
    async fn reject_order_in_txn(
        &self,
        order: sales_order::Model,
        reason: String,
        user_id: i32,
        txn: &DatabaseTransaction,
    ) -> Result<sales_order::Model, AppError> {
        let _customer = customer::Entity::find_by_id(order.customer_id)
            .one(txn)
            .await?
            .ok_or_else(|| AppError::not_found("客户不存在"))?;

        // 锁缸台账也复用 inventory_reservations，但通用释放只回加 available，
        // 且会把行标成 cancelled，导致专用释放函数无法再回减 reserved。必须先释放锁缸。
        crate::services::so::order_stock_lock::release_on_cancel(txn, order.id).await?;
        self.release_reservations(order.id, txn).await?;

        let total_amount = order
            .total_amount
            .to_string()
            .parse::<rust_decimal::Decimal>()
            .unwrap_or_else(|_| rust_decimal::Decimal::from(0));
        let credit_service =
            crate::services::customer_credit_service::CustomerCreditService::new(self.db.clone());
        credit_service
            .release_credit_txn(txn, order.customer_id, total_amount, user_id)
            .await?;

        let mut order_update: sales_order::ActiveModel = order.into();
        order_update.status = Set(so_status::REJECTED.to_string());
        order_update.rejected_reason = Set(Some(reason));
        order_update.updated_at = Set(chrono::Utc::now());
        crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            "auto_audit",
            order_update,
            Some(user_id),
        )
        .await
    }

    /// BPM 终审回写专用审批拒绝：只释放并更新销售订单状态，不回调 BPM、不发布业务事件，
    /// 避免 BPM → BpmProcessFinished → 本方法 → BPM 的循环。已处于已拒绝态则直接返回（幂等）。
    pub async fn reject_order_via_bpm(
        &self,
        order_id: i32,
        reason: String,
        approver_id: i32,
    ) -> Result<(), AppError> {
        let txn = (*self.db).begin().await?;
        let order = sales_order::Entity::find_by_id(order_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("订单不存在"))?;
        if order.status == so_status::REJECTED {
            txn.commit().await?;
            return Ok(());
        }
        if order.status != so_status::PENDING {
            return Err(AppError::business(format!(
                "订单状态为{}，不允许拒绝",
                order.status
            )));
        }
        // 与 reject_order / approve_order_via_bpm 对称：提交人不得经 BPM 回写驳回自己提交的单。
        if order.created_by == Some(approver_id) {
            tracing::warn!(
                order_id,
                operator_user_id = approver_id,
                "销售订单 BPM 回写驳回被拒：操作人是提交人本人"
            );
            return Err(AppError::business_displayable(
                "审批人不得是销售订单提交人本人，须由他人审批",
            ));
        }
        self.reject_order_in_txn(order, reason.clone(), approver_id, &txn)
            .await?;
        txn.commit().await?;
        tracing::info!(
            order_id,
            approver_id = approver_id,
            reason = %reason,
            "销售订单 BPM 审批拒绝回写完成"
        );
        Ok(())
    }
}
