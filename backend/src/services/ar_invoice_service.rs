//  P3-A 修复（v5 复审）：状态字符串常量化，引用 crate::models::status

use chrono::{NaiveDate, Utc};
// 应收单 Service
//
// 应收账款业务逻辑层

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait, ExprTrait,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait, sea_query::Expr,
};
use std::sync::Arc;
use tracing::info;

use crate::middleware::audit_context::{
    RISK_VOID, mark_audit_high_risk, set_audit_change_reason, set_audit_doc_no,
};
use crate::models::ar_invoice;
use crate::models::voucher;
use crate::services::event_retry_service::EventRetryService;
use crate::services::voucher_service::{CreateVoucherRequest, VoucherItemRequest, VoucherService};
// 行级数据权限工具
use crate::utils::data_scope::{
    DataScopeContext, apply_data_scope, check_resource_owner_by_member_scope,
};
use crate::utils::error::AppError;
use rust_decimal::Decimal;
use sea_orm::ActiveValue::Set;

use serde::Deserialize;

/// 更新应收发票请求
#[derive(Debug, Deserialize)]
pub struct UpdateArInvoiceRequest {
    pub invoice_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub invoice_amount: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct CreateArInvoiceRequest {
    pub invoice_date: Option<chrono::NaiveDate>,
    pub due_date: Option<chrono::NaiveDate>,
    pub customer_id: Option<i32>,
    pub customer_name: Option<String>,
    pub source_type: Option<String>,
    pub source_bill_id: Option<i64>,
    pub source_bill_no: Option<String>,
    pub invoice_amount: Option<Decimal>,
    /// 手工新建应收时的税额（invoice_amount 为含税总额，税额为其一部分）
    pub tax_amount: Option<Decimal>,
    /// 手工新建应收时的税率（百分比），仅用于与 tax_amount 联动校验
    pub tax_rate: Option<Decimal>,
    pub batch_no: Option<String>,
    pub color_no: Option<String>,
    pub sales_order_no: Option<String>,
}

/// 应收单 Service
pub struct ArInvoiceService {
    db: Arc<DatabaseConnection>,
}

impl ArInvoiceService {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    /// 根据已收金额和发票金额推导付款状态
    ///  提取：原 mark_as_paid 方法内联逻辑，提取为独立纯函数便于单元测试。；received >= invoice → PAID（已收齐）；received < invoice → PARTIAL_PAID（部分收款）
    pub fn derive_paid_status(received: Decimal, invoice: Decimal) -> &'static str {
        if received >= invoice {
            crate::models::status::payment::PAYMENT_PAID
        } else {
            crate::models::status::payment::PAYMENT_PARTIAL_PAID
        }
    }
    /// 解析来源单据的结算币种：SALES_ORDER / SALES_DELIVERY / 退货红字原订单 / sales_order_no，
    /// 均取不到来源时回落本位币 CNY 并打 warn（不静默丢币种来源问题）。
    async fn resolve_source_currency(
        db: &DatabaseTransaction,
        req: &CreateArInvoiceRequest,
    ) -> String {
        if let Some(sid) = req.source_bill_id {
            match req.source_type.as_deref() {
                Some("SALES_ORDER") => {
                    if let Ok(Some(m)) = crate::models::sales_order::Entity::find_by_id(sid as i32)
                        .one(db)
                        .await
                    {
                        return m.currency;
                    }
                }
                Some("SALES_DELIVERY") => {
                    if let Ok(Some(m)) =
                        crate::models::sales_delivery::Entity::find_by_id(sid as i32)
                            .one(db)
                            .await
                    {
                        return m.currency;
                    }
                }
                Some("SALES_RETURN") => {
                    if let Ok(Some(sr)) =
                        crate::models::sales_return::Entity::find_by_id(sid as i32)
                            .one(db)
                            .await
                    {
                        if let Some(oid) = sr.sales_order_id {
                            if let Ok(Some(m)) = crate::models::sales_order::Entity::find_by_id(oid)
                                .one(db)
                                .await
                            {
                                return m.currency;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(ono) = req
            .sales_order_no
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Ok(Some(m)) = crate::models::sales_order::Entity::find()
                .filter(crate::models::sales_order::Column::OrderNo.eq(ono.to_string()))
                .one(db)
                .await
            {
                return m.currency;
            }
        }
        tracing::warn!(
            source_type = ?req.source_type,
            source_bill_id = ?req.source_bill_id,
            "AR currency fallback to CNY: source order/delivery currency not resolved"
        );
        "CNY".to_string()
    }

    /// 从源单销售订单承接税额（应收单税额列真实来源，缺源单则如实 None，不以 0 冒充）。
    async fn resolve_source_tax_amount(
        db: &DatabaseTransaction,
        req: &CreateArInvoiceRequest,
    ) -> Option<Decimal> {
        if req.source_type.as_deref() != Some("SALES_ORDER") {
            return None;
        }
        let sid = i32::try_from(req.source_bill_id?).ok()?;
        crate::models::sales_order::Entity::find_by_id(sid)
            .one(db)
            .await
            .ok()
            .flatten()
            .map(|m| m.tax_amount)
    }

    /// 手工建单税额解析：有源单税额则用源单值；无源单用手填 tax_amount，
    /// 并校验 0 <= tax_amount < invoice_amount；若同时给 tax_rate，校验与税额一致。
    fn resolve_manual_tax_amount(
        req: &CreateArInvoiceRequest,
        source_tax_amount: Option<Decimal>,
        invoice_amount: Decimal,
    ) -> Result<Option<Decimal>, AppError> {
        if source_tax_amount.is_some() {
            // 有源单：税额以源单为准（口径：有源单时从源单承接税额可核对）
            return Ok(source_tax_amount);
        }
        let Some(manual_tax) = req.tax_amount else {
            return Ok(None);
        };
        if manual_tax < Decimal::ZERO {
            return Err(AppError::validation_displayable("税额不能为负数"));
        }
        if manual_tax >= invoice_amount {
            return Err(AppError::validation_displayable("税额必须小于含税总额"));
        }
        if let Some(rate) = req.tax_rate {
            if rate < Decimal::ZERO {
                return Err(AppError::validation_displayable("税率不能为负数"));
            }
            // 含税总额 = 不含税金额 * (1 + 税率/100)；反推不含税金额校验税额联动
            let divisor = Decimal::from(100) + rate;
            let net_amount = (invoice_amount * Decimal::from(100) / divisor).round_dp(2);
            let expected_tax = invoice_amount - net_amount;
            // 允许 0.01 的舍入差
            let diff = (expected_tax - manual_tax).abs();
            if diff > Decimal::new(1, 2) {
                return Err(AppError::validation_displayable(format!(
                    "税额与税率不一致：税率 {rate}% 对应税额约 {expected_tax}，实填 {manual_tax}"
                )));
            }
        }
        Ok(Some(manual_tax))
    }

    /// 创建应收单
    pub async fn create(
        &self,
        req: CreateArInvoiceRequest,
        user_id: i32,
    ) -> Result<ar_invoice::Model, AppError> {
        let (customer_id, invoice_amount) = Self::validate_create_request(&req)?;

        info!(
            "创建应收单：customer_id={}, amount={}",
            customer_id, invoice_amount
        );

        // （2026-06-28 v5 P0-4）：校验客户存在性，防止凭空创建 AR 发票
        let txn = (*self.db).begin().await?;
        let customer = crate::models::customer::Entity::find_by_id(customer_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("客户 {} 不存在", customer_id)))?;
        // 前端新建只传 customer_id 时以客户主数据真源回填（禁止空名）；
        // 调用方显式传入快照名（如全键建单契约）则保留其原值，不覆盖既成立约。
        let customer_name = req
            .customer_name
            .clone()
            .or(Some(customer.customer_name.clone()));
        // 税额口径（用户 2026-12-31 拍板）：
        // - 有源单：从源单销售订单承接税额（凭证确认按 invoice.tax_amount 拆销项税）；
        // - 无源单手工建单：用手填 tax_amount（含税总额中税额部分），并校验 0 <= tax_amount < invoice_amount；
        // - 同时传 tax_rate 时校验与 tax_amount 一致（税额 = 含税总额 - 含税总额/(1+税率/100)），
        //   不一致显式报错而不是静默取一个值。
        let source_tax_amount = Self::resolve_source_tax_amount(&txn, &req).await;
        let tax_amount = Self::resolve_manual_tax_amount(&req, source_tax_amount, invoice_amount)?;

        // 开票前置门：开票日期先按落库口径算出来，再用同一个日期过门，避免"门按今天判、
        // 单按请求日期落"的漂移；该客户存在覆盖本次开票日期且尚未取得客户确认的对账单时
        // 直接拒绝（取号与插入都不执行，事务随 ? 回滚）。
        let invoice_date = req
            .invoice_date
            .unwrap_or_else(|| chrono::Utc::now().date_naive());
        crate::services::ar::ArReconciliationService::ensure_customer_statement_confirmed(
            &txn,
            customer_id,
            invoice_date,
        )
        .await?;

        // 在应收事务内取号，锁随本事务提交才释放，与下方 active_model.insert(&txn) 同临界区
        let invoice_no = self.generate_invoice_no(&txn).await?;
        let currency = Self::resolve_source_currency(&txn, &req).await;
        let active_model = Self::build_ar_invoice_active_model(
            req,
            invoice_no,
            customer_id,
            customer_name,
            tax_amount,
            invoice_amount,
            invoice_date,
            user_id,
            currency,
        );
        let result = active_model.insert(&txn).await?;
        txn.commit().await?;
        info!("应收单创建成功：no={}", result.invoice_no);

        Ok(result)
    }

    /// 校验创建应收单请求（客户ID + 金额 + 精度）
    fn validate_create_request(req: &CreateArInvoiceRequest) -> Result<(i32, Decimal), AppError> {
        let customer_id = req
            .customer_id
            .ok_or_else(|| AppError::validation_displayable("客户ID不能为空"))?;
        if customer_id <= 0 {
            return Err(AppError::validation_displayable("客户ID无效"));
        }
        let invoice_amount = req
            .invoice_amount
            .ok_or_else(|| AppError::validation_displayable("发票金额不能为空"))?;
        if invoice_amount <= Decimal::ZERO {
            return Err(AppError::validation_displayable("发票金额必须大于零"));
        }
        // 金额精度按货币口径校验：最多 2 位小数
        if invoice_amount.round_dp(2) != invoice_amount {
            return Err(AppError::validation_displayable(
                "发票金额精度不能超过 2 位小数",
            ));
        }
        Ok((customer_id, invoice_amount))
    }

    /// 构建应收单 ActiveModel
    ///
    /// invoice_date 由 `create` 按落库口径算出（请求缺省则取当日）并同源用于开票前置门判定，
    /// 本方法不再自行取当日，避免门判的日期与落库的日期不是同一天。
    fn build_ar_invoice_active_model(
        req: CreateArInvoiceRequest,
        invoice_no: String,
        customer_id: i32,
        customer_name: Option<String>,
        tax_amount: Option<Decimal>,
        invoice_amount: Decimal,
        invoice_date: chrono::NaiveDate,
        user_id: i32,
        currency: String,
    ) -> ar_invoice::ActiveModel {
        ar_invoice::ActiveModel {
            currency: sea_orm::Set(currency),
            invoice_no: sea_orm::Set(invoice_no),
            invoice_date: sea_orm::Set(invoice_date),
            due_date: sea_orm::Set(
                req.due_date
                    .unwrap_or_else(|| chrono::Utc::now().date_naive()),
            ),
            customer_id: sea_orm::Set(customer_id),
            customer_name: sea_orm::Set(customer_name),
            tax_amount: sea_orm::Set(tax_amount),
            source_type: sea_orm::Set(req.source_type),
            source_bill_id: sea_orm::Set(req.source_bill_id),
            source_bill_no: sea_orm::Set(req.source_bill_no),
            invoice_amount: sea_orm::Set(invoice_amount),
            received_amount: sea_orm::Set(Decimal::ZERO),
            unpaid_amount: sea_orm::Set(invoice_amount),
            batch_no: sea_orm::Set(req.batch_no),
            color_no: sea_orm::Set(req.color_no),
            sales_order_no: sea_orm::Set(req.sales_order_no),
            status: sea_orm::Set(crate::models::status::common::STATUS_DRAFT.to_string()),
            approval_status: sea_orm::Set(
                crate::models::status::common::STATUS_PENDING.to_string(),
            ),
            created_by: sea_orm::Set(user_id),
            ..Default::default()
        }
    }

    /// 创建红字应收单（销售退货专用，支持负金额 + 外部事务）
    /// P1 5-5/1-3 修复（）：原 `approve_return` 在 commit 后调用 `create`，；但 `create` 强制 `invoice_amount > 0`，红字金额（负数）注定失败。；本方法专为销售退货红字冲减设计：接受 `txn: &DatabaseTransaction`，与调用方共用事务（失败则整体回滚）；允许 `invoice_amount < 0`（红字冲减）；幂等检查：同 `source_type=SALES_RETURN` + `source_bill_id` 不重复创建
    pub async fn create_credit_memo(
        &self,
        req: CreateArInvoiceRequest,
        user_id: i32,
        txn: &DatabaseTransaction,
    ) -> Result<ar_invoice::Model, AppError> {
        let customer_id = req
            .customer_id
            .ok_or_else(|| AppError::validation_displayable("客户ID不能为空"))?;
        let source_bill_id = req
            .source_bill_id
            .ok_or_else(|| AppError::validation_displayable("来源单据ID不能为空"))?;

        let invoice_amount = req
            .invoice_amount
            .ok_or_else(|| AppError::validation_displayable("发票金额不能为空"))?;
        // 红字允许负数，但不允许 0
        if invoice_amount == Decimal::ZERO {
            return Err(AppError::validation_displayable("红字应收单金额不能为零"));
        }

        // 幂等检查：同退货单不重复创建红字应收单
        let exists = ar_invoice::Entity::find()
            .filter(ar_invoice::Column::SourceType.eq("SALES_RETURN"))
            .filter(ar_invoice::Column::SourceBillId.eq(source_bill_id))
            .one(txn)
            .await?;
        if exists.is_some() {
            return Err(AppError::business("该退货单已生成红字应收单，请勿重复创建"));
        }

        // 在外部事务内生成单号（避免 savepoint 锁提前释放）
        let invoice_no =
            crate::utils::number_generator::DocumentNumberGenerator::generate_no_with_txn(
                txn,
                "AR",
                ar_invoice::Entity,
                ar_invoice::Column::InvoiceNo,
            )
            .await?;

        info!(
            "创建红字应收单：customer_id={}, amount={}, source_bill_id={}",
            customer_id, invoice_amount, source_bill_id
        );

        let currency = Self::resolve_source_currency(txn, &req).await;
        let active_model = ar_invoice::ActiveModel {
            currency: sea_orm::Set(currency),
            invoice_no: sea_orm::Set(invoice_no),
            invoice_date: sea_orm::Set(
                req.invoice_date
                    .unwrap_or_else(|| chrono::Utc::now().date_naive()),
            ),
            due_date: sea_orm::Set(
                req.due_date
                    .unwrap_or_else(|| chrono::Utc::now().date_naive()),
            ),
            customer_id: sea_orm::Set(customer_id),
            customer_name: sea_orm::Set(req.customer_name),
            source_type: sea_orm::Set(req.source_type),
            source_bill_id: sea_orm::Set(req.source_bill_id),
            source_bill_no: sea_orm::Set(req.source_bill_no),
            invoice_amount: sea_orm::Set(invoice_amount),
            received_amount: sea_orm::Set(Decimal::ZERO),
            unpaid_amount: sea_orm::Set(invoice_amount),
            batch_no: sea_orm::Set(req.batch_no),
            color_no: sea_orm::Set(req.color_no),
            sales_order_no: sea_orm::Set(req.sales_order_no),
            status: sea_orm::Set(crate::models::status::common::STATUS_DRAFT.to_string()),
            approval_status: sea_orm::Set(
                crate::models::status::common::STATUS_PENDING.to_string(),
            ),
            created_by: sea_orm::Set(user_id),
            ..Default::default()
        };

        let result = active_model.insert(txn).await?;
        info!("红字应收单创建成功：no={}", result.invoice_no);

        Ok(result)
    }

    /// 查询应收单列表
    ///
    /// data_scope 为 None 表示不做行级过滤，仅用于无会话上下文的内部/调度通路（这类通路
    /// 不绑定具体操作人，无法构造归属判定）；HTTP 列表与导出必须传 Some。
    pub async fn get_list(
        &self,
        customer_id: Option<i32>,
        status: Option<String>,
        page: u64,
        page_size: u64,
        data_scope: Option<&DataScopeContext>,
    ) -> Result<(Vec<ar_invoice::Model>, u64), AppError> {
        info!("查询应收单列表");

        let mut query = ar_invoice::Entity::find();

        if let Some(cid) = customer_id {
            query = query.filter(ar_invoice::Column::CustomerId.eq(cid));
        }

        if let Some(s) = status {
            query = query.filter(ar_invoice::Column::Status.eq(s));
        }

        // 行级数据范围下推：ar_invoice 无 department_id 列，dept/self 分支均按归属人 created_by 过滤
        if let Some(ctx) = data_scope {
            query = apply_data_scope(
                query,
                ctx,
                ar_invoice::Column::CreatedBy,
                ar_invoice::Column::CreatedBy,
            );
        }

        let total = query.clone().count(&*self.db).await?;
        let invoices = query
            .order_by(ar_invoice::Column::InvoiceDate, Order::Desc)
            .offset(page.saturating_sub(1) * page_size)
            .limit(page_size)
            .all(&*self.db)
            .await?;

        info!("应收单列表查询成功，共 {} 条", total);
        Ok((invoices, total))
    }

    pub async fn customer_outstanding(
        &self,
        customer_id: i32,
        data_scope: Option<&DataScopeContext>,
    ) -> Result<Decimal, AppError> {
        if customer_id <= 0 {
            return Err(AppError::validation_displayable("客户 ID 必须大于 0"));
        }
        let mut query = ar_invoice::Entity::find()
            .filter(ar_invoice::Column::CustomerId.eq(customer_id))
            .filter(
                ar_invoice::Column::ApprovalStatus.eq(crate::models::status::approval::APPROVED),
            )
            .filter(ar_invoice::Column::Status.ne(crate::models::status::common::STATUS_CANCELLED))
            .filter(ar_invoice::Column::UnpaidAmount.gt(Decimal::ZERO));
        if let Some(ctx) = data_scope {
            query = apply_data_scope(
                query,
                ctx,
                ar_invoice::Column::CreatedBy,
                ar_invoice::Column::CreatedBy,
            );
        }
        let total = query
            .select_only()
            .column_as(
                Expr::col(ar_invoice::Column::UnpaidAmount).sum(),
                "outstanding_amount",
            )
            .into_tuple::<Option<Decimal>>()
            .one(&*self.db)
            .await?;
        Ok(total.flatten().unwrap_or(Decimal::ZERO))
    }

    /// 查询应收单详情
    ///
    /// 本表无 department_id 列，Dept 范围按「归属人 ∈ 可见部门成员集合」判定
    /// （与列表侧 apply_data_scope 同源）；`created_by` 非空，历史 NULL 行一律拒绝。
    pub async fn get_by_id(
        &self,
        id: i32,
        data_scope: Option<&DataScopeContext>,
    ) -> Result<ar_invoice::Model, AppError> {
        info!("查询应收单详情 ID: {}", id);

        let invoice = ar_invoice::Entity::find_by_id(id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found(format!("应收单不存在：{}", id)))?;

        // 行级归属门：越权在读取之后、任何写入之前返回 403
        if let Some(ctx) = data_scope {
            if !check_resource_owner_by_member_scope(ctx, Some(invoice.created_by)) {
                return Err(AppError::permission_denied(
                    "无权访问应收单（数据范围限制）",
                ));
            }
        }

        Ok(invoice)
    }

    // 生成应收单编号（在调用方事务内取号，令 advisory_xact_lock 持有到建单事务提交，
    // 消除自开事务取号提交后到本事务 INSERT 之间的并发撞号窗口。前缀 "AR" 与红字路径
    // create_red_letter 的 generate_no_with_txn 字面量保持同源，不引入第二套前缀）
    crate::impl_generate_no!(
        generate_invoice_no,
        "AR",
        ar_invoice::Entity,
        ar_invoice::Column::InvoiceNo,
        txn
    );

    pub async fn update(
        &self,
        id: i32,
        req: UpdateArInvoiceRequest,
        user_id: i32,
    ) -> Result<ar_invoice::Model, AppError> {
        // （2026-06-28）：事务包裹"实体更新 + 审计日志"，保证原子性
        // 原 update_with_audit(&*self.db, ...) 内部 2 次独立写入（实体 update + 审计 insert），
        // 无事务包裹时若审计插入失败会导致"实体已变更但审计缺失"
        //  v2 复审 P2-3 修复：find_by_id 后追加 lock_exclusive 串行化并发状态变更
        // 金额精度按货币口径校验：最多 2 位小数
        let txn = (*self.db).begin().await?;

        let invoice = ar_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("应收单不存在"))?;

        if invoice.status != crate::models::status::common::STATUS_DRAFT {
            // 状态门：应收单当前非草稿，前置状态未满足，归业务族；文案不含状态 token/ID，可外显
            return Err(AppError::business_displayable(
                "非草稿状态的应收单无法修改".to_string(),
            ));
        }

        let mut active_invoice: ar_invoice::ActiveModel = invoice.clone().into();

        if let Some(date) = req.invoice_date {
            active_invoice.invoice_date = sea_orm::ActiveValue::Set(date);
        }
        if let Some(date) = req.due_date {
            active_invoice.due_date = sea_orm::ActiveValue::Set(date);
        }
        if let Some(amt) = req.invoice_amount {
            // P2-10 修复（ v2 复审）：金额精度校验，最多 2 位小数（货币精度）
            if amt.round_dp(2) != amt {
                return Err(AppError::validation_displayable(
                    "应收单金额精度不能超过 2 位小数",
                ));
            }
            let new_unpaid = (amt - invoice.received_amount).max(Decimal::ZERO);
            active_invoice.invoice_amount = sea_orm::ActiveValue::Set(amt);
            active_invoice.unpaid_amount = sea_orm::ActiveValue::Set(new_unpaid);
        }

        active_invoice.updated_at = sea_orm::ActiveValue::Set(Utc::now());

        let result = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            active_invoice,
            // P1 1-1 修复（b）：原 Some(0) 占位符改为真实操作人 user_id
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        Ok(result)
    }

    pub async fn delete(&self, id: i32, user_id: i32) -> Result<(), AppError> {
        // P1 1-14 修复（ v1 复审）：状态门 + delete 用事务包裹，消除 TOCTOU
        // 原实现状态门查询在 self.db 上、delete_with_audit 也在 self.db 上，
        // 两者之间无事务边界，并发场景下可能在状态检查通过后、delete 之前
        // 发生 approve/cancel 等状态变更，导致已审批/已取消的发票被误删。
        // 改为在单一事务内 lock_exclusive + 状态检查 + delete_with_audit 串行化。
        let txn = (*self.db).begin().await?;

        let invoice = ar_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("应收单不存在"))?;

        if invoice.status != crate::models::status::common::STATUS_DRAFT {
            // 状态门：应收单当前非草稿，前置状态未满足，归业务族；文案不含状态 token/ID，可外显
            return Err(AppError::business_displayable(
                "非草稿状态的应收单无法删除".to_string(),
            ));
        }

        // P0 8-3 修复：delete 操作补审计日志（在事务内执行，保证原子性）
        crate::services::audit_log_service::AuditLogService::delete_with_audit::<
            ar_invoice::Entity,
            _,
        >(&txn, "ar_invoice", id, Some(user_id))
        .await?;

        txn.commit().await?;
        Ok(())
    }

    pub async fn approve(&self, id: i32, user_id: i32) -> Result<ar_invoice::Model, AppError> {
        //  v6 P0 修复：状态机 lock_exclusive 补全，串行化并发状态变更
        // 原实现状态门无 txn 无 lock，两并发 approve 均通过 DRAFT 检查后基于过期状态写入，
        // 导致状态机被绕过、审计日志缺失。
        let txn = (*self.db).begin().await?;

        let invoice = ar_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("应收单不存在"))?;

        if invoice.status != crate::models::status::common::STATUS_DRAFT {
            // 状态门：应收单当前非草稿，前置状态未满足，归业务族；文案不含状态 token/ID，可外显
            return Err(AppError::business_displayable("只能审批草稿状态的应收单"));
        }

        let mut active_invoice: ar_invoice::ActiveModel = invoice.into();
        active_invoice.status =
            sea_orm::ActiveValue::Set(crate::models::status::common::STATUS_APPROVED.to_string());
        active_invoice.approval_status =
            sea_orm::ActiveValue::Set(crate::models::status::common::STATUS_APPROVED.to_string());
        active_invoice.reviewed_by = sea_orm::ActiveValue::Set(Some(user_id));
        active_invoice.reviewed_at = sea_orm::ActiveValue::Set(Some(Utc::now()));
        active_invoice.updated_at = sea_orm::ActiveValue::Set(Utc::now());

        let result = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            active_invoice,
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        // 应收单审核后生成收入确认凭证（借 1122 应收账款 / 贷 6001 主营业务收入 / 贷 222101 销项税），
        // 否则手工应收单不入账，资产负债表应收恒 0。
        // 【口径】收入确认时点=应收单审核；销售发货链（ship.rs）同样会按发货金额确认收入，
        // 同一笔销售请勿既发货确认又手工开票确认，重复确认由业务操作侧避免。
        // 红字应收单（SALES_RETURN，负数）由退货链自身的红字凭证承载，此处不生成。
        if result.invoice_amount > Decimal::ZERO {
            Self::generate_ar_invoice_voucher(&self.db, &result, user_id).await;
        }

        Ok(result)
    }

    /// 应收单收入确认凭证：借 1122（含税额，挂客户辅助核算）/ 贷 6001（不含税）/
    /// 贷 222101 销项税额（税额>0 才插行）。幂等按 source_type=AR_INVOICE + source_bill_id
    /// 查重；生成失败不回滚已完成的审核业务，落 event_dead_letters 等待补生成。
    async fn generate_ar_invoice_voucher(
        db: &std::sync::Arc<sea_orm::DatabaseConnection>,
        invoice: &ar_invoice::Model,
        user_id: i32,
    ) {
        const AR_INVOICE_SOURCE_TYPE: &str = "AR_INVOICE";
        let existing = voucher::Entity::find()
            .filter(voucher::Column::SourceType.eq(AR_INVOICE_SOURCE_TYPE))
            .filter(voucher::Column::SourceBillId.eq(i64::from(invoice.id)))
            .limit(1)
            .all(&**db)
            .await;
        match existing {
            Ok(rows) if !rows.is_empty() => {
                tracing::info!(
                    "应收单 {} 的收入确认凭证已存在，幂等跳过重复生成",
                    invoice.invoice_no
                );
                return;
            }
            Err(e) => {
                tracing::error!(
                    invoice_no = %invoice.invoice_no,
                    "收入确认凭证幂等查重失败，按未存在继续（失败会落死信补偿）: {}",
                    e
                );
            }
            Ok(_) => {}
        }

        let tax_amount = invoice.tax_amount.unwrap_or(Decimal::ZERO);
        let net_amount = invoice.invoice_amount - tax_amount;
        let summary = format!("应收确认-{}", invoice.invoice_no);
        let mut items = vec![VoucherItemRequest {
            line_no: Some(1),
            subject_id: None,
            subject_code: Some("1122".to_string()),
            subject_name: Some("应收账款".to_string()),
            debit: invoice.invoice_amount,
            credit: Decimal::ZERO,
            summary: Some(summary.clone()),
            assist_customer_id: Some(invoice.customer_id),
            assist_supplier_id: None,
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
        }];
        items.push(VoucherItemRequest {
            line_no: Some(2),
            subject_id: None,
            subject_code: Some("6001".to_string()),
            subject_name: Some("主营业务收入".to_string()),
            debit: Decimal::ZERO,
            credit: net_amount,
            summary: Some(summary.clone()),
            assist_customer_id: None,
            assist_supplier_id: None,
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
        });
        if tax_amount > Decimal::ZERO {
            items.push(VoucherItemRequest {
                line_no: Some(3),
                subject_id: None,
                subject_code: Some("222101".to_string()),
                subject_name: Some("应交税费-应交增值税-销项税额".to_string()),
                debit: Decimal::ZERO,
                credit: tax_amount,
                summary: Some(summary.clone()),
                assist_customer_id: None,
                assist_supplier_id: None,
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
            });
        }

        let voucher_req = CreateVoucherRequest {
            voucher_type: "转".to_string(),
            voucher_date: invoice.invoice_date,
            source_type: Some(AR_INVOICE_SOURCE_TYPE.to_string()),
            source_module: Some("ar".to_string()),
            source_bill_id: Some(i64::from(invoice.id)),
            source_bill_no: Some(invoice.invoice_no.clone()),
            batch_no: None,
            color_no: None,
            items,
        };
        let voucher_service = VoucherService::new(db.clone());
        if let Err(e) = voucher_service.create_and_post(voucher_req, user_id).await {
            tracing::error!(
                "应收单 {} 收入确认凭证生成失败，已落死信补偿记录等待补生成：{}",
                invoice.invoice_no,
                e
            );
            EventRetryService::record_voucher_generation_failure(
                db.clone(),
                "ar",
                AR_INVOICE_SOURCE_TYPE,
                i64::from(invoice.id),
                &invoice.invoice_no,
                &e,
            )
            .await;
        }
    }

    /// 标记应收单为已收讫（`user_id` 为触发本次状态变更的操作人 ID，用于审计日志透传。；通常由事件总线监听 `CollectionCompleted` 事件后调用，；事件 payload 携带收款操作人 ID。）
    pub async fn mark_as_paid(&self, id: i32, user_id: i32) -> Result<ar_invoice::Model, AppError> {
        // （2026-06-28）：事务包裹"状态变更 + 审计日志"，保证原子性
        // （2026-06-28 v5 P0-2）：状态门查询加 lock_exclusive 串行化并发 mark_as_paid
        // 原实现状态门无锁，两并发 mark_as_paid 均通过状态检查后基于过期状态写入，
        // 导致 received_amount 重复累加（资金双重收款风险）。
        let txn = (*self.db).begin().await?;

        let invoice = ar_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("应收单不存在"))?;

        // P0 3-3 修复（2026-07-01 八维度审计）：状态门改为白名单，仅 APPROVED/PARTIAL_PAID 可标记 PAID，
        // 堵住 DRAFT 直接跳过审核标记已收讫的漏洞。
        // AR 审核后状态为 APPROVED（见 approve 方法），与 AP 的 AUDITED 命名不同。
        if ![
            crate::models::status::common::STATUS_APPROVED,
            crate::models::status::payment::PAYMENT_PARTIAL_PAID,
        ]
        .contains(&invoice.status.as_str())
        {
            return Err(AppError::bad_request(format!(
                "应收单状态为{}，不可标记为已收讫（仅 APPROVED/PARTIAL_PAID 可标记）",
                invoice.status
            )));
        }

        let mut active_invoice: ar_invoice::ActiveModel = invoice.clone().into();
        // P0 3-2 修复（2026-07-01 八维度审计）：mark_as_paid 仅负责状态变更，
        // 不再覆盖 received_amount/unpaid_amount。金额累加由 ar_service.confirm_payment 完成。
        // 原实现直接 Set received_amount = invoice_amount 覆盖部分收款记录，
        // 丢失本次收款金额审计信息，且误调用会掩盖资金缺口。
        // 根据 received_amount vs invoice_amount 判断最终状态：
        // - received_amount >= invoice_amount → PAID（已收齐）
        // - received_amount > 0 但 < invoice_amount → PARTIAL_PAID（部分收款）
        let new_status =
            Self::derive_paid_status(invoice.received_amount, invoice.invoice_amount).to_string();
        active_invoice.status = sea_orm::ActiveValue::Set(new_status);
        active_invoice.updated_at = sea_orm::ActiveValue::Set(Utc::now());

        let result = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            active_invoice,
            // P1 1-1 修复（ v1 复审）：原 Some(0) 占位符改为真实操作人 user_id
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        Ok(result)
    }

    pub async fn cancel(
        &self,
        id: i32,
        reason: String,
        user_id: i32,
    ) -> Result<ar_invoice::Model, AppError> {
        // （2026-06-28）：事务包裹"取消状态变更 + 审计日志"，保证原子性
        let txn = (*self.db).begin().await?;

        //  v6 P1 修复：状态机 lock_exclusive 补全，串行化并发状态变更
        let invoice = ar_invoice::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("应收单不存在"))?;

        if invoice.status == crate::models::status::common::STATUS_CANCELLED {
            return Err(AppError::bad_request("单据已取消"));
        }
        // P1 3-4 修复（）：状态门拒绝已 PAID 发票被取消
        // 原实现仅检查 CANCELLED，已收讫发票可被取消，导致 received_amount 与状态不一致。
        // 参考 ap_invoice_service.cancel 的 PAID 拒绝逻辑。
        if invoice.status == crate::models::status::payment::PAYMENT_PAID {
            return Err(AppError::bad_request("已收讫的应收单不可取消"));
        }

        // 审计定位维度登记：单号取本次真正被作废那张应收单的 ar_invoices.invoice_no 列
        //（上一步行锁读出的这一行），不从路径 id 反推、不用 id 拼号；原因取请求体
        // CancelReason.reason 原样透传（本表无取消原因专列，该值此前在 service 入口即被丢弃，
        // 现在至少随审计行落进 audit_logs.change_reason，可追溯）。必须在 update_with_audit
        // 之前调用——写入单点从 task-local 活上下文取快照，本函数由
        // handlers/ar_invoice_handler.rs::cancel_ar_invoice 在同一请求 task 内 await；
        // task-local 不随 tokio::spawn 传播，挪进子任务即失效。
        set_audit_doc_no(Some(invoice.invoice_no.clone()));
        set_audit_change_reason(Some(reason));
        // 取消动作把应收单写进 CANCELLED 终态，语义是作废，标 VOID
        mark_audit_high_risk(RISK_VOID);

        let mut active_invoice: ar_invoice::ActiveModel = invoice.into();
        active_invoice.status = Set(crate::models::status::common::STATUS_CANCELLED.to_string());
        // 取消/红冲保留未收额：作废单仍参与红冲对账，金额字段不能被终态改写
        active_invoice.updated_at = Set(Utc::now());

        let result = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "auto_audit",
            active_invoice,
            // P1 1-1 修复（b）：原 Some(0) 占位符改为真实操作人 user_id
            Some(user_id),
        )
        .await?;

        txn.commit().await?;

        Ok(result)
    }
}
