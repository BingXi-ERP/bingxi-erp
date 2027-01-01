//! 应付单 CRUD + 状态流转 impl 子模块（ap_invoice_ops/crud）
//!
//!  D10-4b 拆分：从原 `ap_invoice_service.rs` L428-791 迁移。
//! 包含 ApInvoiceService 的 8 个方法（手工 CRUD + 状态机流转 + 查询）：
//! - create_manual（手工创建应付单，六要素入参必填 + 金额精度校验）
//! - update / delete（仅 DRAFT 状态可改/删，lock_exclusive 串行化）
//! - approve（DRAFT → AUDITED）
//! - mark_as_paid（AUDITED/PARTIAL_PAID → PAID，白名单状态门 P0 3-3 修复）
//! - cancel（AUDITED/PARTIAL_PAID → CANCELLED，需 paid_amount 为 0）
//! - get_by_id / get_list（查询 + 分页筛选）
//!
//! 业务规则：
//! - 手工建单入参缺键即点名拒绝，不代填日期/类型/金额/税额（显式 0 才是合法声明值）
//! - 仅 DRAFT 状态可修改/删除
//! - 状态机：DRAFT → AUDITED → PAID；AUDITED/PARTIAL_PAID → CANCELLED
//! - 并发状态变更通过 lock_exclusive 串行化（ v6 P1 修复）

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect, Set, TransactionTrait,
};

use crate::middleware::audit_context::{
    RISK_VOID, mark_audit_high_risk, set_audit_change_reason, set_audit_doc_no,
};
use crate::models::ap_invoice;
use crate::models::{voucher, voucher_item};
use crate::services::ap_invoice_service::{
    ApInvoiceListQuery, ApInvoiceService, CreateApInvoiceRequest,
    DEFAULT_BASE_CURRENCY_EXCHANGE_RATE, UpdateApInvoiceRequest,
};
use crate::services::event_retry_service::EventRetryService;
use crate::services::voucher_service::{CreateVoucherRequest, VoucherItemRequest, VoucherService};
use crate::utils::data_scope::{
    DataScopeContext, apply_data_scope, check_resource_owner_by_member_scope,
};
use crate::utils::error::AppError;
use crate::utils::pagination::paginate_with_total;

impl ApInvoiceService {
    /// 手工创建应付单
    ///
    /// 入参口径：`supplier_id`、`invoice_type`、`invoice_date`、`due_date`、`amount`、
    /// `tax_amount` 六项全部必填，缺任一项即点名拒绝并零落库，不做任何代填兜底。
    /// `tax_amount` 与 `amount` 的 0 只接受人工显式提交：0 是一条业务声明（例如无进项税），
    /// 缺键是"没录"，两者语义互斥，代填会让库里彻底无法区分。
    /// `unpaid_amount` 不是入参，由已校验的 `amount` 减去本入口恒为 0 的 `paid_amount` 派生。
    pub async fn create_manual(
        &self,
        req: CreateApInvoiceRequest,
        user_id: i32,
    ) -> Result<ap_invoice::Model, AppError> {
        let txn = (*self.db).begin().await?;

        // P2-4 修复（ v1 复审）：金额精度校验，最多 2 位小数（货币精度）
        // 位置保持在必填检查之前：金额已提交但精度违规时，拒绝原因应当是精度而不是缺键。
        if let Some(amount) = req.amount {
            if amount.round_dp(2) != amount {
                return Err(AppError::validation_displayable(
                    "应付单金额精度不能超过 2 位小数",
                ));
            }
        }

        // 手工建单入参一律"缺键即点名拒绝"，不代填：代填替用户做了他没做的声明，
        // 落库后无法与人工声明区分（显式 0 才是合法声明值，缺键代表"未录"）。
        // 供应商 ID 缺失时拒绝创建，避免脏 supplier_id=0 记录
        let supplier_id = req
            .supplier_id
            .ok_or_else(|| AppError::validation_displayable("应付单缺少供应商ID"))?;
        // 应付类型 invoice_type 为 NOT NULL 无默认列：代填 "PURCHASE" 会把费用类/其他类
        // 手工票冒充成采购应付，按类型聚合的应付报表与后续成本归属随之错位
        let invoice_type = req
            .invoice_type
            .ok_or_else(|| AppError::validation_displayable("应付单缺少应付类型"))?;
        // 日期代填"今天"会造出"建单即到期"的应付行，账龄分析与到期提醒从建单那一刻就失真
        let invoice_date = req
            .invoice_date
            .ok_or_else(|| AppError::validation_displayable("应付单缺少发票日期"))?;
        let due_date = req
            .due_date
            .ok_or_else(|| AppError::validation_displayable("应付单缺少到期日期"))?;
        // 应付金额 amount 为 NOT NULL 无默认列：缺键洗 0 等于凭空造一张零元应付票
        let amount = req
            .amount
            .ok_or_else(|| AppError::validation_displayable("应付单缺少发票金额"))?;
        // 税额列虽带 DEFAULT 0，但 ap_invoice 既无 tax_percent 也无免税标志，
        // 缺键洗 0 之后"没录"与"免税 / 法定 0% 税率 / 取得普票不得抵扣 / 无票暂估"
        // 四种互斥来源在库里彻底不可分，因此缺失即拒，0 必须由人工显式提交
        let tax_amount = req.tax_amount.ok_or_else(|| {
            AppError::validation_displayable("应付单缺少税额，无进项税请显式提交 0")
        })?;
        // 本入口不接收付款（付款走付款申请与付款单），手工建单时 paid_amount 恒为 0；
        // unpaid_amount 不是入参，由已校验的 amount 减去 paid_amount 派生
        let paid_amount = Decimal::ZERO;

        // 1. 生成应付单号（在本事务内取号）
        // 前缀级 advisory 锁随本事务存活，号段占用到本事务提交才释放；
        // 若改用自开事务形态取号，锁在内层事务提交时就消失，与下面的 INSERT 之间
        // 存在并发窗口，两次并发建单会取到同一单号并撞 invoice_no 唯一约束。
        // 位置保持在必填检查之后：入参缺键的拒绝路径不必取号，不占号段。
        let invoice_no = self.generate_invoice_no(&txn).await?;

        // 2. 创建应付单
        let invoice = ap_invoice::ActiveModel {
            invoice_no: Set(invoice_no),
            supplier_id: Set(supplier_id),
            invoice_type: Set(invoice_type),
            source_type: Set(Some("MANUAL".to_string())),
            source_id: Set(None),
            invoice_date: Set(invoice_date),
            due_date: Set(due_date),
            payment_terms: Set(req
                .payment_terms
                .unwrap_or(crate::constants::DEFAULT_PAYMENT_TERMS_DAYS)),
            amount: Set(amount),
            paid_amount: Set(paid_amount),
            unpaid_amount: Set(amount - paid_amount),
            invoice_status: Set(crate::models::status::common::STATUS_DRAFT.to_string()),
            currency: Set(req
                .currency
                .unwrap_or_else(|| crate::constants::DEFAULT_CURRENCY.to_string())),
            exchange_rate: Set(req
                .exchange_rate
                .unwrap_or(DEFAULT_BASE_CURRENCY_EXCHANGE_RATE)),
            tax_amount: Set(tax_amount),
            notes: Set(req.notes),
            attachment_urls: Set(req.attachment_urls),
            created_by: Set(user_id),
            ..Default::default()
        }
        .insert(&txn)
        .await?;

        txn.commit().await?;

        Ok(invoice)
    }

    /// 更新应付单（仅草稿状态）（ v2 复审 P2-4 修复：find_by_id 后追加 lock_exclusive 串行化并发状态变更）
    pub async fn update(
        &self,
        id: i32,
        req: UpdateApInvoiceRequest,
        user_id: i32,
    ) -> Result<ap_invoice::Model, AppError> {
        let txn = (*self.db).begin().await?;

        // 1. 查询应付单（加 lock_exclusive 串行化）
        let invoice = ap_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", id)))?;

        // 2. 检查状态（仅草稿可修改）
        if invoice.invoice_status != crate::models::status::common::STATUS_DRAFT {
            return Err(AppError::business(format!(
                "应付单状态为{}，不可修改",
                invoice.invoice_status
            )));
        }

        // 3. 更新应付单
        let original_paid_amount = invoice.paid_amount;
        let mut invoice_active: ap_invoice::ActiveModel = invoice.into();

        if let Some(invoice_type) = req.invoice_type {
            invoice_active.invoice_type = Set(invoice_type);
        }
        if let Some(invoice_date) = req.invoice_date {
            invoice_active.invoice_date = Set(invoice_date);
        }
        if let Some(due_date) = req.due_date {
            invoice_active.due_date = Set(due_date);
        }
        if let Some(payment_terms) = req.payment_terms {
            invoice_active.payment_terms = Set(payment_terms);
        }
        if let Some(amount) = req.amount {
            // P2-4 修复（ v1 复审）：金额精度校验，最多 2 位小数（货币精度）
            if amount.round_dp(2) != amount {
                return Err(AppError::validation_displayable(
                    "应付单金额精度不能超过 2 位小数",
                ));
            }
            invoice_active.amount = Set(amount);
            invoice_active.unpaid_amount = Set(amount - original_paid_amount);
        }
        if let Some(notes) = req.notes {
            invoice_active.notes = Set(Some(notes));
        }
        if let Some(attachment_urls) = req.attachment_urls {
            invoice_active.attachment_urls = Set(Some(attachment_urls));
        }

        invoice_active.updated_by = Set(Some(user_id));

        // P1-11 修复（2026-06-25 综合审计）：传入真实操作人 ID，
        // 原 Some(0) 硬编码导致审计日志无法追溯修改人。
        let invoice = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            invoice_active,
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        Ok(invoice)
    }

    /// 删除应付单（仅草稿状态）（ v2 复审 P2-5 修复：find_by_id 后追加 lock_exclusive 串行化并发状态变更）
    //  P2-10：注入真实操作人 user_id 用于审计日志
    pub async fn delete(&self, id: i32, user_id: i32) -> Result<(), AppError> {
        let txn = (*self.db).begin().await?;

        // 1. 查询应付单（加 lock_exclusive 串行化）
        let invoice = ap_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", id)))?;

        // 2. 检查状态（仅草稿可删除）
        if invoice.invoice_status != crate::models::status::common::STATUS_DRAFT {
            // 删除腿状态门：仅草稿可删除，前置状态未满足，归业务族；
            // 文案点名公开规则，不回显词表原值与任何标识，可外显
            return Err(AppError::business_displayable("仅草稿状态的应付单可以删除"));
        }

        // 3. 删除草稿应付单前同步清理其自动生成的凭证（含分录与审计）：
        // 收货确认链路会为 DRAFT 应付单先生成凭证；若只删应付单，凭证仍以
        // source_bill_no 指向该单号，而取号器按 ap_invoice 表复用此号，
        // 造成同一来源单据号命中多张凭证、跨环锚点不唯一。
        let linked_vouchers = voucher::Entity::find()
            .filter(voucher::Column::SourceBillId.eq(i64::from(invoice.id)))
            .filter(
                sea_orm::Condition::any()
                    .add(voucher::Column::SourceType.eq("PURCHASE_RECEIPT"))
                    .add(voucher::Column::SourceType.eq("AP_INVOICE"))
                    .add(voucher::Column::SourceType.eq("PURCHASE_RETURN")),
            )
            .all(&txn)
            .await?;
        for linked in linked_vouchers {
            if linked.status != crate::models::status::finance::voucher::VOUCHER_DRAFT {
                tracing::warn!(
                    voucher_no = %linked.voucher_no,
                    invoice_no = %invoice.invoice_no,
                    "删除草稿应付单时同步清理其已过账的自动生成凭证，避免来源单据号残留"
                );
            }
            voucher_item::Entity::delete_many()
                .filter(voucher_item::Column::VoucherId.eq(linked.id))
                .exec(&txn)
                .await?;
            crate::services::audit_log_service::AuditLogService::delete_with_audit::<
                voucher::Entity,
                _,
            >(&txn, "voucher", linked.id, Some(user_id))
            .await?;
        }

        // 4. 删除应付单（P0 8-3 修复：补审计日志，事务内 find→delete→audit 三步原子）
        //  P2-10：原 Some(0) 占位改为真实操作人 user_id，便于审计追踪
        crate::services::audit_log_service::AuditLogService::delete_with_audit::<
            ap_invoice::Entity,
            _,
        >(&txn, "ap_invoice", invoice.id, Some(user_id))
        .await?;

        txn.commit().await?;

        Ok(())
    }

    /// 审核应付单
    pub async fn approve(&self, id: i32, user_id: i32) -> Result<ap_invoice::Model, AppError> {
        let txn = (*self.db).begin().await?;

        // 1. 查询应付单（ v6 P1 修复：状态机 lock_exclusive 补全，串行化并发状态变更）
        let invoice = ap_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", id)))?;

        // 2. 检查状态
        if invoice.invoice_status != crate::models::status::common::STATUS_DRAFT {
            return Err(AppError::business(format!(
                "应付单状态为{}，不可审核",
                invoice.invoice_status
            )));
        }

        // 3. 审核应付单
        let now = Utc::now();
        let mut invoice_active: ap_invoice::ActiveModel = invoice.into();
        invoice_active.invoice_status =
            Set(crate::models::status::ap_invoice::INVOICE_AUDITED.to_string());
        invoice_active.approved_by = Set(Some(user_id));
        invoice_active.approved_at = Set(Some(now));
        invoice_active.updated_at = Set(now);

        // P1-11 修复（2026-06-25 综合审计）：传入真实操作人 ID
        let invoice = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            invoice_active,
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        // 手工应付单批准后补记贷 2202 确认凭证（借 1405/借 222102/贷 2202），
        // 与收货转应付同科目口径——否则付款凭证借 2202 独挂，负债出现负数。
        // 仅手工来源（MANUAL）在此生成：收货转应付已在 auto_generate_from_receipt 生成，避免重复。
        if invoice.source_type.as_deref() == Some("MANUAL") {
            Self::generate_manual_approve_voucher(&self.db, &invoice, user_id).await;
        }

        Ok(invoice)
    }

    /// 标记应付单为已付清（`user_id` 为触发本次状态变更的操作人 ID，用于审计日志透传。；通常由事件总线监听 `PaymentCompleted` 事件后调用，；事件 payload 携带付款操作人 ID。）
    pub async fn mark_as_paid(&self, id: i32, user_id: i32) -> Result<ap_invoice::Model, AppError> {
        // （2026-06-28）：事务包裹"状态变更 + 审计日志"，保证原子性
        // 原实现直接 &*self.db 调用 update_with_audit，内部 2 次独立写入非原子；
        // 异步事件驱动场景下若审计写入失败，发票已 PAID 但无审计，且难以发现。
        // （2026-06-28 v5 P0-1）：状态门查询加 lock_exclusive 串行化并发 mark_as_paid
        // 原实现状态门无锁，两并发 mark_as_paid 均通过状态检查后基于过期状态写入，
        // 导致 paid_amount 重复累加（资金双重支付风险）。
        let txn = (*self.db).begin().await?;

        // 1. 查询应付单（加 lock_exclusive 串行化并发 mark_as_paid）
        let invoice = ap_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", id)))?;

        // 2. 检查状态
        // P0 3-3 修复（2026-07-01 八维度审计）：状态门改为白名单，仅 AUDITED/PARTIAL_PAID 可标记 PAID，
        // 堵住 DRAFT/PENDING 直接跳过审核标记已付清的漏洞。
        if ![
            crate::models::status::ap_invoice::INVOICE_AUDITED,
            crate::models::status::payment::PAYMENT_PARTIAL_PAID,
        ]
        .contains(&invoice.invoice_status.as_str())
        {
            return Err(AppError::business(format!(
                "应付单状态为{}，不可标记为已付清（仅 AUDITED/PARTIAL_PAID 可标记）",
                invoice.invoice_status
            )));
        }

        // 3. 更新状态
        let now = Utc::now();
        let mut invoice_active: ap_invoice::ActiveModel = invoice.into();
        invoice_active.invoice_status =
            Set(crate::models::status::payment::PAYMENT_PAID.to_string());
        invoice_active.updated_at = Set(now);

        //  P1-2 修复：原 Some(0) 占位符改为真实操作人 user_id
        // 事件总线 PaymentCompleted 事件携带付款操作人 ID，透传给审计日志
        let invoice = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            invoice_active,
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        Ok(invoice)
    }

    /// 取消应付单
    pub async fn cancel(
        &self,
        id: i32,
        reason: String,
        user_id: i32,
    ) -> Result<ap_invoice::Model, AppError> {
        let txn = (*self.db).begin().await?;

        // 1. 查询应付单（ v6 P1 修复：状态机 lock_exclusive 补全，串行化并发状态变更）
        let invoice = ap_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", id)))?;

        // 2. 检查状态（已审核或部分付款可取消）
        if ![
            crate::models::status::ap_invoice::INVOICE_AUDITED,
            crate::models::status::payment::PAYMENT_PARTIAL_PAID,
        ]
        .contains(&invoice.invoice_status.as_str())
        {
            return Err(AppError::business(format!(
                "应付单状态为{}，不可取消",
                invoice.invoice_status
            )));
        }

        // 3. 检查是否已付款
        if invoice.paid_amount > Decimal::ZERO {
            return Err(AppError::business(
                "应付单已有付款记录，不可取消".to_string(),
            ));
        }

        // 4. 取消应付单
        let now = Utc::now();
        // 审计定位维度登记：单号取本次真正被作废那张应付单的 ap_invoice.invoice_no 列
        //（上一步行锁读出的这一行），不从路径 id 反推、不用 id 拼号；原因取请求体
        // CancelInvoiceRequest.reason 原样透传，与写进 cancelled_reason 专列的是同一枚值。
        // 必须在 update_with_audit 之前调用——写入单点从 task-local 活上下文取快照，本函数由
        // handlers/ap_invoice_handler.rs::cancel_ap_invoice 在同一请求 task 内 await；
        // task-local 不随 tokio::spawn 传播，挪进子任务即失效。
        set_audit_doc_no(Some(invoice.invoice_no.clone()));
        set_audit_change_reason(Some(reason.clone()));
        // 取消动作把应付单写进 CANCELLED 终态，语义是作废，标 VOID
        mark_audit_high_risk(RISK_VOID);
        let mut invoice_active: ap_invoice::ActiveModel = invoice.into();
        invoice_active.invoice_status =
            Set(crate::models::status::common::STATUS_CANCELLED.to_string());
        invoice_active.cancelled_by = Set(Some(user_id));
        invoice_active.cancelled_at = Set(Some(now));
        invoice_active.cancelled_reason = Set(Some(reason));
        // 取消即作废：未付额清零，作废单不再计入待付/未付
        invoice_active.unpaid_amount = Set(Decimal::ZERO);
        invoice_active.updated_at = Set(now);

        // P1-11 修复（2026-06-25 综合审计）：传入真实操作人 ID
        let invoice = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            invoice_active,
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        // 取消即冲销：已过账的应付确认凭证（收货路径 PURCHASE_RECEIPT / 手工路径 AP_INVOICE）
        // 生成镜像红字凭证，否则取消后报表仍按原凭证计入负债。
        Self::generate_cancel_reversal_voucher(&self.db, &invoice, user_id).await;

        Ok(invoice)
    }

    /// 应付取消的红字冲销：对应付单名下已过账的应付确认凭证生成镜像负数分录。
    ///
    /// 【口径】与采购退货红字（receipt.rs try_generate_return_voucher）同范式：原分录同科目
    /// 同方向、金额取负，借贷自平。付款凭证不在冲销范围——cancel 状态门要求 paid_amount=0，
    /// 能取消的应付单不存在付款凭证。幂等按 source_type=AP_CANCEL + source_bill_id
    /// 查重；生成失败不回滚已完成的取消业务，落死信补偿。
    async fn generate_cancel_reversal_voucher(
        db: &std::sync::Arc<sea_orm::DatabaseConnection>,
        invoice: &ap_invoice::Model,
        user_id: i32,
    ) {
        const AP_CANCEL_SOURCE_TYPE: &str = "AP_CANCEL";
        // 幂等查重：已生成过本应付单的取消冲销凭证即跳过
        let existing = voucher::Entity::find()
            .filter(voucher::Column::SourceType.eq(AP_CANCEL_SOURCE_TYPE))
            .filter(voucher::Column::SourceBillId.eq(i64::from(invoice.id)))
            .limit(1)
            .all(&**db)
            .await;
        match existing {
            Ok(rows) if !rows.is_empty() => {
                tracing::info!(
                    "应付单 {} 的取消冲销凭证已存在，幂等跳过",
                    invoice.invoice_no
                );
                return;
            }
            Err(e) => {
                tracing::error!(
                    invoice_no = %invoice.invoice_no,
                    "取消冲销凭证幂等查重失败，按未存在继续（失败会落死信补偿）: {}",
                    e
                );
            }
            Ok(_) => {}
        }

        // 取应付单名下已过账的应付确认凭证（收货路径与手工路径两个来源类型）
        let confirmed = voucher::Entity::find()
            .filter(voucher::Column::Status.eq(crate::models::status::voucher::VOUCHER_POSTED))
            .filter(voucher::Column::SourceBillId.eq(i64::from(invoice.id)))
            .filter(
                sea_orm::Condition::any()
                    .add(voucher::Column::SourceType.eq("PURCHASE_RECEIPT"))
                    .add(voucher::Column::SourceType.eq("AP_INVOICE")),
            )
            .limit(1)
            .all(&**db)
            .await;
        let posted = match confirmed {
            Ok(rows) => rows,
            Err(e) => {
                tracing::error!(
                    invoice_no = %invoice.invoice_no,
                    "取消冲销凭证查询原凭证失败，已落死信补偿: {}",
                    e
                );
                EventRetryService::record_voucher_generation_failure(
                    db.clone(),
                    "ap",
                    AP_CANCEL_SOURCE_TYPE,
                    i64::from(invoice.id),
                    &invoice.invoice_no,
                    &e,
                )
                .await;
                return;
            }
        };
        let source_voucher = match posted.into_iter().next() {
            Some(v) => v,
            None => {
                tracing::info!(
                    "应付单 {} 无已过账应付确认凭证，取消无需冲销",
                    invoice.invoice_no
                );
                return;
            }
        };

        // 镜像红字分录：原凭证分录同科目同方向、金额取负（与退货红字同范式，借贷自平）
        let origin_items = voucher_item::Entity::find()
            .filter(voucher_item::Column::VoucherId.eq(source_voucher.id))
            .order_by_asc(voucher_item::Column::LineNo)
            .all(&**db)
            .await
            .unwrap_or_default();
        if origin_items.is_empty() {
            tracing::error!(
                "取消冲销凭证未能读取原凭证 {} 分录，已落死信补偿",
                source_voucher.voucher_no
            );
            EventRetryService::record_voucher_generation_failure(
                db.clone(),
                "ap",
                AP_CANCEL_SOURCE_TYPE,
                i64::from(invoice.id),
                &invoice.invoice_no,
                "原凭证分录读取失败",
            )
            .await;
            return;
        }
        let summary = format!("应付取消红字冲销-{}", invoice.invoice_no);
        let items: Vec<VoucherItemRequest> = origin_items
            .iter()
            .enumerate()
            .map(|(idx, item)| VoucherItemRequest {
                line_no: Some((idx + 1) as i32),
                subject_id: None,
                subject_code: Some(item.subject_code.clone()),
                subject_name: Some(item.subject_name.clone()),
                debit: -item.debit,
                credit: -item.credit,
                summary: Some(summary.clone()),
                assist_customer_id: item.assist_customer_id,
                assist_supplier_id: item.assist_supplier_id,
                assist_department_id: item.assist_department_id,
                assist_employee_id: item.assist_employee_id,
                assist_project_id: item.assist_project_id,
                assist_batch_id: item.assist_batch_id,
                assist_color_no_id: item.assist_color_no_id,
                assist_dye_lot_id: item.assist_dye_lot_id,
                assist_grade: item.assist_grade.clone(),
                assist_workshop_id: item.assist_workshop_id,
                quantity_meters: item.quantity_meters,
                quantity_kg: item.quantity_kg,
                unit_price: item.unit_price,
            })
            .collect();

        let voucher_req = CreateVoucherRequest {
            voucher_type: "转".to_string(),
            voucher_date: chrono::Utc::now().date_naive(),
            source_type: Some(AP_CANCEL_SOURCE_TYPE.to_string()),
            source_module: Some("ap".to_string()),
            source_bill_id: Some(i64::from(invoice.id)),
            source_bill_no: Some(invoice.invoice_no.clone()),
            batch_no: None,
            color_no: None,
            items,
        };
        let voucher_service = VoucherService::new(db.clone());
        if let Err(e) = voucher_service.create_and_post(voucher_req, user_id).await {
            tracing::error!(
                "应付单 {} 取消冲销凭证生成失败，已落死信补偿记录等待补生成：{}",
                invoice.invoice_no,
                e
            );
            EventRetryService::record_voucher_generation_failure(
                db.clone(),
                "ap",
                AP_CANCEL_SOURCE_TYPE,
                i64::from(invoice.id),
                &invoice.invoice_no,
                &e,
            )
            .await;
        }
    }

    /// 获取应付单详情（无归属门，仅供内部无调用方语义的路径复用）。
    /// 调用方：本模块 get_by_id_scoped 先经此取回整实体再做可见性判定；
    /// 对外读口不得直连本函数，须走 get_by_id_scoped 或 get_list 的数据范围下推。
    pub async fn get_by_id(&self, id: i32) -> Result<ap_invoice::Model, AppError> {
        let invoice = ap_invoice::Entity::find_by_id(id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应付单 {}", id)))?;

        Ok(invoice)
    }

    /// 获取应付单详情（带行级数据范围归属门）。
    ///
    /// 功能：按 ID 取回应付单后做单行可见性判定——不存在返回 NotFound；
    /// 存在但不可见返回 permission_denied（403+FORBIDDEN 权限码），不降级为空结果、不改状态码。
    /// 入参：id 为主键；ctx 为调用方 handler 由 auth.to_data_scope_context() 构造的行级上下文。
    /// 归属列取 created_by（ap_invoice 无 department_id 列，判定口径与列表侧
    /// apply_data_scope 同源，不另造第二套规则）。
    pub async fn get_by_id_scoped(
        &self,
        id: i32,
        ctx: &DataScopeContext,
    ) -> Result<ap_invoice::Model, AppError> {
        let invoice = self.get_by_id(id).await?;
        Self::ensure_visible_by_scope(ctx, invoice.created_by)?;
        Ok(invoice)
    }

    /// 单行可见性判定：复用 `check_resource_owner_by_member_scope` 这一唯一实现，
    /// 不在本域另造第二套成员集合判定（All 放行；Dept 为本人行或归属人 ∈ 可见部门
    /// 成员集合；Self_ 仅本人行）。ap_invoice 无 department_id 列，成员集合语义与
    /// 列表侧 apply_data_scope 的 Dept 分支同宽，避免「列表能看、点详情即 403」。
    /// 不可见返回 403 权限码，绝不放宽为无主可读。
    fn ensure_visible_by_scope(ctx: &DataScopeContext, created_by: i32) -> Result<(), AppError> {
        if !check_resource_owner_by_member_scope(ctx, Some(created_by)) {
            return Err(AppError::permission_denied(
                "无权访问应付单（数据范围限制）",
            ));
        }
        Ok(())
    }

    /// 获取应付单列表（含分页、筛选 + 行级数据范围下推）
    ///
    /// 功能：在查询构造处经 apply_data_scope 下推 created_by 归属过滤（非取回后内存过滤），
    /// 保证分页 total 与可见集一致；ctx 为必传入参，读口无法绕过行级门（无裸路径）。
    /// 入参：params 为筛选与分页条件；ctx 为 handler 由 auth.to_data_scope_context() 构造并传入。
    /// 归属列两参同传 created_by（ap_invoice 无 department_id 列，Dept 走「归属人 ∈ 可见成员集合」）。
    pub async fn get_list(
        &self,
        params: ApInvoiceListQuery,
        ctx: &DataScopeContext,
    ) -> Result<(Vec<ap_invoice::Model>, u64), AppError> {
        let mut query = ap_invoice::Entity::find();

        // 行级数据范围下推：非授权角色不再能整表拉走全部应付单（含导出腿复用本调用点）
        query = apply_data_scope(
            query,
            ctx,
            ap_invoice::Column::CreatedBy,
            ap_invoice::Column::CreatedBy,
        );

        // 筛选条件
        if let Some(sid) = params.supplier_id {
            query = query.filter(ap_invoice::Column::SupplierId.eq(sid));
        }
        if let Some(status) = params.invoice_status {
            query = query.filter(ap_invoice::Column::InvoiceStatus.eq(status));
        } else {
            // 缺陷 1591 D13-2 修复：列表默认口径与「待付款金额」卡片同源。
            // 卡片（get_balance_summary，ap_invoice_ops/report.rs）只计 AUDITED/PARTIAL_PAID/PAID，
            // 草稿（未审批，非既成应付）与已取消（作废）不计入待付；此前列表默认不排任何状态，
            // 默认视图里出现草稿/已取消行而其未付额不进卡片，两处口径互相矛盾。
            // 显式按状态筛选时尊重用户选择，不叠加默认排除门。
            query = query.filter(ap_invoice::Column::InvoiceStatus.is_not_in([
                crate::models::status::common::STATUS_CANCELLED,
                crate::models::status::common::STATUS_DRAFT,
            ]));
        }
        if let Some(itype) = params.invoice_type {
            query = query.filter(ap_invoice::Column::InvoiceType.eq(itype));
        }
        if let Some(sd) = params.start_date {
            query = query.filter(ap_invoice::Column::InvoiceDate.gte(sd));
        }
        if let Some(ed) = params.end_date {
            query = query.filter(ap_invoice::Column::InvoiceDate.lte(ed));
        }

        // 分页
        let paginator = query
            .order_by(ap_invoice::Column::CreatedAt, Order::Desc)
            .paginate(&*self.db, params.page_size);

        //  修复：接入 paginate_with_total 统一分页逻辑（内部已处理 0-indexed 偏移）
        let (items, total) = paginate_with_total(paginator, params.page.clamp(1, 1000)).await?;

        Ok((items, total))
    }

    /// 手工应付单批准后的应付确认凭证（借方按发票类型分科目 / 贷 2202 应付账款）。
    ///
    /// 【为什么在 approve 补记】付款凭证固定「借 2202」；手工路径 approve 原本只改状态不生成
    /// 凭证，贷 2202 缺位使付款后 2202 净借方，资产负债表负债出现负数。
    /// 收货转应付路径已在 auto_generate_from_receipt 生成「借 1405/贷 2202」，故本方法仅对
    /// source_type=MANUAL 生效，两条路径经来源类型互斥，不重复确认负债。
    ///
    /// 【科目口径】PURCHASE 借 1405 库存商品（不含税）+ 借 222102 进项税额（税额>0 才插行）；
    /// EXPENSE 借 6602 管理费用；OTHER 借 1901 待处理财产损溢。贷 2202 一律挂供应商辅助核算，
    /// 金额取账面含税额（与收货路径 gross 口径同源）。
    ///
    /// 【幂等】按 source_type=AP_INVOICE + source_bill_id 查重，已存在即跳过；查重失败按未存在
    /// 继续（与 receipt.rs 同范式，失败由死信补偿兜底）。生成失败不回滚已完成的审批业务，
    /// 落 event_dead_letters 等待补生成。
    async fn generate_manual_approve_voucher(
        db: &std::sync::Arc<sea_orm::DatabaseConnection>,
        invoice: &ap_invoice::Model,
        user_id: i32,
    ) {
        const AP_CONFIRM_SOURCE_TYPE: &str = "AP_INVOICE";
        if invoice.amount <= Decimal::ZERO {
            tracing::warn!(
                invoice_id = invoice.id,
                invoice_no = %invoice.invoice_no,
                "手工应付单账面含税额为 0，跳过应付确认凭证生成"
            );
            return;
        }

        // 幂等查重：同一应付单任何已生成的确认/收货凭证都视为已入账
        let existing = voucher::Entity::find()
            .filter(voucher::Column::SourceBillId.eq(i64::from(invoice.id)))
            .filter(
                sea_orm::Condition::any()
                    .add(voucher::Column::SourceType.eq("AP_INVOICE"))
                    .add(voucher::Column::SourceType.eq("PURCHASE_RECEIPT")),
            )
            .limit(1)
            .all(&**db)
            .await;
        match existing {
            Ok(rows) if !rows.is_empty() => {
                tracing::info!(
                    "应付单 {} 已存在应付确认凭证，幂等跳过重复生成",
                    invoice.invoice_no
                );
                return;
            }
            Err(e) => {
                tracing::error!(
                    invoice_no = %invoice.invoice_no,
                    "应付确认凭证幂等查重失败，按未存在继续（失败会落死信补偿）: {}",
                    e
                );
            }
            Ok(_) => {}
        }

        let summary = format!("应付确认-{}", invoice.invoice_no);
        let debit_item = match invoice.invoice_type.as_str() {
            "PURCHASE" => {
                let tax_amount = invoice.tax_amount;
                let net_amount = invoice.amount - tax_amount;
                let mut items = vec![Self::build_manual_confirm_item(
                    &summary,
                    "1405",
                    "库存商品",
                    invoice.supplier_id,
                    net_amount,
                    1,
                )];
                if tax_amount > Decimal::ZERO {
                    items.push(Self::build_manual_confirm_item(
                        &summary,
                        "222102",
                        "应交税费-应交增值税-进项税额",
                        invoice.supplier_id,
                        tax_amount,
                        2,
                    ));
                    items[0].line_no = Some(1);
                }
                items
            }
            "EXPENSE" => vec![Self::build_manual_confirm_item(
                &summary,
                "6602",
                "管理费用",
                invoice.supplier_id,
                invoice.amount,
                1,
            )],
            _ => vec![Self::build_manual_confirm_item(
                &summary,
                "1901",
                "待处理财产损溢",
                invoice.supplier_id,
                invoice.amount,
                1,
            )],
        };
        let credit_item = VoucherItemRequest {
            line_no: Some((debit_item.len() + 1) as i32),
            subject_id: None,
            subject_code: Some("2202".to_string()),
            subject_name: Some("应付账款".to_string()),
            debit: Decimal::ZERO,
            credit: invoice.amount,
            summary: Some(summary.clone()),
            assist_customer_id: None,
            assist_supplier_id: Some(invoice.supplier_id),
            assist_department_id: None,
            assist_employee_id: None,
            assist_project_id: None,
            assist_batch_id: None,
            assist_color_no_id: None,
            assist_dye_lot_id: None,
            assist_grade: None,
            assist_workshop_id: None,
            quantity_meters: None,
            quantity_kg: None,
            unit_price: None,
        };

        let voucher_req = CreateVoucherRequest {
            voucher_type: "转".to_string(),
            voucher_date: invoice.invoice_date,
            source_type: Some(AP_CONFIRM_SOURCE_TYPE.to_string()),
            source_module: Some("ap".to_string()),
            source_bill_id: Some(i64::from(invoice.id)),
            source_bill_no: Some(invoice.invoice_no.clone()),
            batch_no: None,
            color_no: None,
            items: {
                let mut items = debit_item;
                items.push(credit_item);
                items
            },
        };
        let voucher_service = VoucherService::new(db.clone());
        if let Err(e) = voucher_service.create_and_post(voucher_req, user_id).await {
            tracing::error!(
                "手工应付单 {} 应付确认凭证生成失败，已落死信补偿记录等待补生成：{}",
                invoice.invoice_no,
                e
            );
            EventRetryService::record_voucher_generation_failure(
                db.clone(),
                "ap",
                AP_CONFIRM_SOURCE_TYPE,
                i64::from(invoice.id),
                &invoice.invoice_no,
                &e,
            )
            .await;
        }
    }

    /// 应付确认凭证借方分录（科目码按发票类型由调用方给定；贷方 2202 行单独构造）。
    fn build_manual_confirm_item(
        summary: &str,
        subject_code: &str,
        subject_name: &str,
        supplier_id: i32,
        amount: Decimal,
        line_no: i32,
    ) -> VoucherItemRequest {
        VoucherItemRequest {
            line_no: Some(line_no),
            subject_id: None,
            subject_code: Some(subject_code.to_string()),
            subject_name: Some(subject_name.to_string()),
            debit: amount,
            credit: Decimal::ZERO,
            summary: Some(summary.to_string()),
            assist_customer_id: None,
            assist_supplier_id: Some(supplier_id),
            assist_department_id: None,
            assist_employee_id: None,
            assist_project_id: None,
            assist_batch_id: None,
            assist_color_no_id: None,
            assist_dye_lot_id: None,
            assist_grade: None,
            assist_workshop_id: None,
            quantity_meters: None,
            quantity_kg: None,
            unit_price: None,
        }
    }
}
