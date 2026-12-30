//! 供应商对账 CRUD + 查询 impl 子模块（ap_reconciliation_ops/crud）
//!
//! D10-5 拆分：从原 `ap_reconciliation_service.rs` 迁移。
//! 包含 ApReconciliationService 的 4 个方法：
//! - generate_reconciliation（生成对账单，计算期初/本期/期末余额）
//! - get_by_id / get_list（对账单查询 + 分页筛选）
//! - get_invoice_relations（发票关联入库单/付款记录）

use chrono::NaiveDate;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, JoinType, Order, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect, RelationTrait, Set, TransactionTrait,
};

use crate::models::status::ap_reconciliation as reconciliation_status;
use crate::models::status::common;
use crate::models::status::payment;
use crate::models::{ap_invoice, ap_payment, ap_reconciliation, supplier};
use crate::services::ap_reconciliation_ops::types::{
    ApReconciliationDto, GenerateReconciliationRequest, InvoiceRelationInfo,
};
use crate::services::ap_reconciliation_service::ApReconciliationService;
use crate::utils::data_scope::{
    DataScopeContext, apply_data_scope, check_resource_owner_by_member_scope,
};
use crate::utils::error::AppError;
use crate::utils::pagination::paginate_with_total;

impl ApReconciliationService {
    /// 单行可见性判定：复用 `check_resource_owner_by_member_scope` 唯一实现（All 放行；
    /// Dept 为本人行或归属人 ∈ 可见部门成员集合；Self_ 仅本人行）。ap_reconciliation 无
    /// department_id 列，成员集合语义与列表侧 apply_data_scope 的 Dept 分支同宽，
    /// 避免「列表能看、点详情即 403」。归属人 NULL 一律拒绝，不放宽成无主可读。
    pub(crate) fn ensure_visible_by_scope(
        ctx: &DataScopeContext,
        created_by: i32,
    ) -> Result<(), AppError> {
        if !check_resource_owner_by_member_scope(ctx, Some(created_by)) {
            tracing::warn!(
                actor_id = ctx.user_id,
                owner_id = created_by,
                scope = ?ctx.scope,
                "供应商对账数据范围校验拒绝"
            );
            return Err(AppError::permission_denied(
                "无权访问供应商对账单（数据范围限制）",
            ));
        }
        Ok(())
    }

    /// 生成供应商对账单
    pub async fn generate_reconciliation(
        &self,
        req: GenerateReconciliationRequest,
        user_id: i32,
        ctx: &DataScopeContext,
    ) -> Result<ap_reconciliation::Model, AppError> {
        let txn = (*self.db).begin().await?;

        // 1. 生成对账单号
        let reconciliation_no = self.generate_reconciliation_no(&txn).await?;

        // 2. 查询该供应商在对账期间内的应付单（草稿与已取消不计入对账口径）
        //    行级数据范围下推：Self/Dept 用户只汇总本人（或可见部门成员）创建的应付单，
        //    否则他人单据的金额会经对账单汇总外泄。口径与 ap_invoice 列表端点同源。
        let invoices = apply_data_scope(
            ap_invoice::Entity::find()
                .filter(ap_invoice::Column::SupplierId.eq(req.supplier_id))
                .filter(
                    ap_invoice::Column::InvoiceStatus
                        .is_not_in([common::STATUS_CANCELLED, common::STATUS_DRAFT]),
                )
                .filter(ap_invoice::Column::InvoiceDate.gte(req.start_date))
                .filter(ap_invoice::Column::InvoiceDate.lte(req.end_date)),
            ctx,
            ap_invoice::Column::CreatedBy,
            ap_invoice::Column::CreatedBy,
        )
        .all(&txn)
        .await?;

        // 3. 查询该供应商在对账期间内的付款单（同样下推行级数据范围）
        let payments = apply_data_scope(
            ap_payment::Entity::find()
                .filter(ap_payment::Column::SupplierId.eq(req.supplier_id))
                .filter(ap_payment::Column::PaymentStatus.eq(payment::PAYMENT_CONFIRMED))
                .filter(ap_payment::Column::PaymentDate.gte(req.start_date))
                .filter(ap_payment::Column::PaymentDate.lte(req.end_date)),
            ctx,
            ap_payment::Column::CreatedBy,
            ap_payment::Column::CreatedBy,
        )
        .all(&txn)
        .await?;

        // 4. 计算期初余额（对账开始日期前的未付金额，草稿与已取消不计入；同样按范围收窄）
        let opening_balance = apply_data_scope(
            ap_invoice::Entity::find()
                .filter(ap_invoice::Column::SupplierId.eq(req.supplier_id))
                .filter(
                    ap_invoice::Column::InvoiceStatus
                        .is_not_in([common::STATUS_CANCELLED, common::STATUS_DRAFT]),
                )
                .filter(ap_invoice::Column::InvoiceDate.lt(req.start_date)),
            ctx,
            ap_invoice::Column::CreatedBy,
            ap_invoice::Column::CreatedBy,
        )
        .all(&txn)
        .await?
        .iter()
        .map(|inv| inv.unpaid_amount)
        .sum::<Decimal>();

        // 5. 计算本期应付合计
        let total_invoice: Decimal = invoices.iter().map(|inv| inv.amount).sum();

        // 6. 计算本期付款合计
        let total_payment: Decimal = payments.iter().map(|pay| pay.payment_amount).sum();

        // 7. 计算期末余额
        let closing_balance = opening_balance + total_invoice - total_payment;

        // 8. 创建对账单
        let reconciliation = ap_reconciliation::ActiveModel {
            reconciliation_no: Set(reconciliation_no),
            supplier_id: Set(req.supplier_id),
            start_date: Set(req.start_date),
            end_date: Set(req.end_date),
            opening_balance: Set(opening_balance),
            total_invoice: Set(total_invoice),
            total_payment: Set(total_payment),
            closing_balance: Set(closing_balance),
            reconciliation_status: Set(reconciliation_status::PENDING.to_string()),
            notes: Set(req.notes),
            created_by: Set(user_id),
            ..Default::default()
        }
        .insert(&txn)
        .await?;

        txn.commit().await?;

        Ok(reconciliation)
    }

    /// 获取对账单详情（带行级数据范围归属门）
    ///
    /// 不存在→NotFound；存在但归属不可见→403 permission_denied，不降级为空、不改状态码。
    pub async fn get_by_id(
        &self,
        id: i32,
        ctx: &DataScopeContext,
    ) -> Result<ApReconciliationDto, AppError> {
        let reconciliation = ap_reconciliation::Entity::find_by_id(id)
            .column_as(supplier::Column::SupplierName, "supplier_name")
            .join(
                JoinType::LeftJoin,
                ap_reconciliation::Relation::Supplier.def(),
            )
            .into_model::<ApReconciliationDto>()
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found(format!("对账单 {}", id)))?;

        Self::ensure_visible_by_scope(ctx, reconciliation.created_by)?;
        Ok(reconciliation)
    }

    /// 获取对账单列表（含分页、筛选 + 行级数据范围下推）
    ///
    /// 归属列两参同传 created_by（ap_reconciliation 无 department_id 列，Dept 走
    /// 「归属人 ∈ 可见成员集合」）；下推保证分页 total 与可见集一致。
    #[allow(clippy::too_many_arguments, reason = "6 业务参 + ctx 数据范围随行")]
    pub async fn get_list(
        &self,
        supplier_id: Option<i32>,
        reconciliation_status: Option<String>,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
        page: u64,
        page_size: u64,
        ctx: &DataScopeContext,
    ) -> Result<(Vec<ApReconciliationDto>, u64), AppError> {
        let mut query = apply_data_scope(
            ap_reconciliation::Entity::find()
                .column_as(supplier::Column::SupplierName, "supplier_name")
                .join(
                    JoinType::LeftJoin,
                    ap_reconciliation::Relation::Supplier.def(),
                ),
            ctx,
            ap_reconciliation::Column::CreatedBy,
            ap_reconciliation::Column::CreatedBy,
        );

        // 筛选条件
        if let Some(sid) = supplier_id {
            query = query.filter(ap_reconciliation::Column::SupplierId.eq(sid));
        }
        if let Some(status) = reconciliation_status {
            query = query.filter(ap_reconciliation::Column::ReconciliationStatus.eq(status));
        }
        if let Some(sd) = start_date {
            query = query.filter(ap_reconciliation::Column::StartDate.gte(sd));
        }
        if let Some(ed) = end_date {
            query = query.filter(ap_reconciliation::Column::EndDate.lte(ed));
        }

        //  修复：接入 paginate_with_total 统一分页逻辑（内部已处理 saturating_sub(1) 偏移）
        let paginator = query
            .order_by(ap_reconciliation::Column::CreatedAt, Order::Desc)
            .into_model::<ApReconciliationDto>()
            .paginate(&*self.db, page_size);

        let (items, total) = paginate_with_total(paginator, page.clamp(1, 1000)).await?;
        Ok((items, total))
    }

    /// 获取发票关联信息（发票与付款两侧均按行级数据范围设门）
    ///
    /// 发票不存在→NotFound；存在但归属不可见→403，防止借本端点枚举他人应付/付款明细。
    /// 关联付款记录同样按 apply_data_scope 下推，Self/Dept 用户只看到可见付款行。
    pub async fn get_invoice_relations(
        &self,
        invoice_id: i32,
        ctx: &DataScopeContext,
    ) -> Result<Vec<InvoiceRelationInfo>, AppError> {
        let invoice = ap_invoice::Entity::find_by_id(invoice_id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", invoice_id)))?;

        Self::ensure_visible_by_scope(ctx, invoice.created_by)?;

        let mut relations = Vec::new();

        // 关联采购入库单
        if invoice.source_type.as_deref() == Some("PURCHASE_RECEIPT") {
            relations.push(InvoiceRelationInfo {
                invoice_id: invoice.id,
                invoice_no: invoice.invoice_no.clone(),
                source_type: invoice.source_type.clone().unwrap_or_default(),
                source_id: invoice.source_id.unwrap_or_default(),
                source_no: None,
                supplier_id: invoice.supplier_id,
                amount: invoice.amount,
                status: invoice.invoice_status.clone(),
            });
        }

        // 关联付款记录（行级数据范围下推）
        let payments = apply_data_scope(
            ap_payment::Entity::find()
                .filter(ap_payment::Column::SupplierId.eq(invoice.supplier_id)),
            ctx,
            ap_payment::Column::CreatedBy,
            ap_payment::Column::CreatedBy,
        )
        .all(&*self.db)
        .await?;

        for payment in payments {
            relations.push(InvoiceRelationInfo {
                invoice_id: invoice.id,
                invoice_no: invoice.invoice_no.clone(),
                source_type: "PAYMENT".to_string(),
                source_id: payment.id,
                source_no: Some(payment.payment_no.clone()),
                supplier_id: invoice.supplier_id,
                amount: payment.payment_amount,
                status: payment.payment_status.clone(),
            });
        }

        Ok(relations)
    }
}
