//! 销售报价单 → 销售订单 转换服务
//!
//! 业务功能：
//! - 校验报价单状态（仅 approved 可转）
//! - 事务化复制明细到 sales_order_items
//! - 创建 sales_orders 草稿
//! - 更新报价单状态为 converted，记录 converted_sales_order_id，并沿审计写入单点留下这次跃迁
//!
//! Week 2  - 销售报价单模块
//! 创建时间: 2026-06-16
//! 关联计划: 2026-06-16-sales-quotation-plan.md Task 8

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};
use std::collections::HashMap;
use std::sync::Arc;

use crate::container::AppState;
use crate::models::custom_order;
use crate::models::lab_dip_request;
use crate::models::product;
use crate::models::sales_order::{self, ActiveModel as OrderActive, Entity as OrderEntity};
use crate::models::sales_order_item::ActiveModel as OrderItemActive;
use crate::models::sales_quotation::{
    self, ActiveModel as QuotationActive, Entity as QuotationEntity,
};
use crate::models::sales_quotation_item::{self, Entity as QuotationItemEntity};
use crate::utils::dual_unit_converter::DualUnitConverter;
use crate::utils::error::AppError;

/// 报价行交易单位的换算策略：仅作为「单位 token → dual_unit_converter 函数」的
/// 内部分派标签，不承载任何换算系数（系数与防御校验单一真源在 utils::dual_unit_converter）。
enum UnitStrategy {
    /// 米制：quantity 即米数
    Meters,
    /// 码制：yards_to_meters
    Yards,
    /// 匹制：pieces_to_meters(× meters_per_piece)
    Pieces,
    /// 卷制：rolls_to_meters(× meters_per_piece，一卷即一匹)
    Rolls,
    /// 公斤制：quantity 即公斤数，米数走 kg_to_meters
    Kilograms,
}

/// 转订单服务
pub struct QuotationConvertService {
    db: Arc<DatabaseConnection>,
}

impl QuotationConvertService {
    /// 从数据库连接直接构造
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    /// 从 AppState 构造便捷方法
    pub fn from_state(state: &AppState) -> Self {
        Self {
            db: state.db.clone(),
        }
    }

    /// 将已审批的报价单转换为销售订单草稿
    pub async fn convert(
        &self,
        quotation_id: i64,
        user_id: i32,
    ) -> Result<sales_order::Model, AppError> {
        let txn = self.db.begin().await?;

        // 1. 校验报价单存在且状态为 approved
        let quotation = QuotationEntity::find_by_id(quotation_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("报价单不存在"))?;

        Self::validate_quotation_for_convert(&quotation, &txn).await?;

        // 3. 加载报价单明细
        let items = QuotationItemEntity::find()
            .filter(sales_quotation_item::Column::QuotationId.eq(quotation_id))
            .all(&txn)
            .await?;

        // 4./5. 取号 + 创建销售订单草稿：统一走生成器（SO + YYYYMMDD + 3 位流水），
        // 在转单事务内取号（advisory 锁 + 占用探测），INSERT 撞 order_no 唯一约束时
        // 保存点回滚重新取号重试，其余 SQL 错误显式上抛（utils/number_generator.rs）。
        // 原私有 generate_order_no_static 自拼 `SO+YYYYMMDD+4位计数` 与销售订单域
        // 标准格式不一致，且计数口径不含旁路写入的号段，已删除。
        let now = Utc::now();
        let order = crate::utils::number_generator::DocumentNumberGenerator::insert_with_no_retry(
            &txn,
            "SO",
            OrderEntity,
            sales_order::Column::OrderNo,
            |order_no| Self::build_order_from_quotation(&quotation, user_id, order_no, now),
        )
        .await?;

        // 6. 复制明细
        Self::copy_quotation_items_to_order(&items, &quotation, order.id, now, &txn).await?;

        // 7. 更新报价单状态为 converted，并沿审计写入单点留下这次跃迁（同事务）
        Self::update_quotation_to_converted(&quotation, order.id, now, user_id, &txn).await?;

        txn.commit().await?;

        Ok(order)
    }

    async fn validate_quotation_for_convert<C>(
        quotation: &sales_quotation::Model,
        txn: &C,
    ) -> Result<(), AppError>
    where
        C: sea_orm::ConnectionTrait,
    {
        if quotation.status != "approved" {
            // 转单腿状态门：唯一合法前置是 approved，拒绝文案点名该前置与行自身当前态；
            // 公开状态词表、不含标识，走可外显通道，机器码仍是 BUSINESS_ERROR
            return Err(AppError::business_displayable(format!(
                "报价单状态不允许转订单：{}（仅 approved 状态可转换）",
                quotation.status
            )));
        }
        if quotation.valid_until < Utc::now().date_naive() {
            let mut active: QuotationActive = quotation.clone().into();
            active.status = Set("expired".to_string());
            active.updated_at = Set(Utc::now());
            active.update(txn).await?;
            return Err(AppError::business("报价单已过期，无法转订单"));
        }
        Self::validate_sample_confirmed_for_convert(quotation, txn).await
    }

    /// 报价转单的客户确认样门（R 节第 6 条时序约束的转单腿）
    ///
    /// 功能：报价关联了定制订单（custom_orders.quotation_id 反查命中）且该定制订单
    /// 关联了打样通知单（lab_dip_request_id）时，打样通知单必须已确认 OK 样
    /// （approved_sample_id 非空）才允许转大货订单；常规大货报价（无定制订单关联）
    /// 不受此门约束，避免误伤正常路径。
    /// 调用方：validate_quotation_for_convert（转单事务内的状态校验一步）。
    /// 入参：quotation 待转的报价行（用其 id 反查定制订单）、txn 转单事务连接。
    /// 传给谁：SeaORM find（custom_order 实体 → lab_dip_request 实体），同事务不新开连接。
    /// 存什么：不落库，只读判定；拒绝时经 AppError::business_displayable 外显中文文案。
    /// 存哪里：无写入，错误沿调用链上抛给转单 handler。
    async fn validate_sample_confirmed_for_convert<C>(
        quotation: &sales_quotation::Model,
        txn: &C,
    ) -> Result<(), AppError>
    where
        C: sea_orm::ConnectionTrait,
    {
        // 同一报价可能被多笔定制订单引用（历史重复转单），find one 命中任一行即视为关联
        let custom_order = custom_order::Entity::find()
            .filter(custom_order::Column::QuotationId.eq(quotation.id))
            .one(txn)
            .await?;
        let Some(custom_order) = custom_order else {
            return Ok(());
        };
        let Some(lab_dip_id) = custom_order.lab_dip_request_id else {
            return Ok(());
        };
        let lab_dip = lab_dip_request::Entity::find_by_id(lab_dip_id)
            .one(txn)
            .await?
            .ok_or_else(|| {
                AppError::business(format!(
                    "该报价关联的打样通知单 {} 不存在，不能转大货订单",
                    lab_dip_id
                ))
            })?;
        if lab_dip.approved_sample_id.is_none() {
            return Err(AppError::business_displayable(
                "该报价关联的打样单尚未确认 OK 样，不能转大货订单",
            ));
        }
        Ok(())
    }

    /// 构建报价单转销售订单的主表 ActiveModel（单号由生成器在事务内提供）
    fn build_order_from_quotation(
        quotation: &sales_quotation::Model,
        user_id: i32,
        order_no: String,
        now: chrono::DateTime<Utc>,
    ) -> OrderActive {
        OrderActive {
            currency: Set(quotation.currency.clone()),
            id: Default::default(),
            approval_reason: Set(None),
            rejected_reason: Set(None),
            order_no: Set(order_no),
            customer_id: Set(quotation.customer_id),
            opportunity_id: Set(None),
            order_date: Set(now),
            // 报价单的 valid_until 是报价有效期、不是交期，不可挪用；转单不带交期（如实 NULL），
            // 由销售在订单表单补录（前端必填），禁止编造"当前+30 天"。
            required_date: Set(None),
            ship_date: Set(None),
            status: Set("draft".to_string()),
            subtotal: Set(quotation.subtotal),
            tax_amount: Set(quotation.tax_amount),
            discount_amount: Set(Decimal::ZERO),
            shipping_cost: Set(Decimal::ZERO),
            total_amount: Set(quotation.total_amount),
            paid_amount: Set(Decimal::ZERO),
            balance_amount: Set(quotation.total_amount),
            shipping_address: Set(None),
            billing_address: Set(None),
            contact_person: Set(None),
            contact_phone: Set(None),
            notes: Set(Some(format!(
                "[源自报价单 {}]\n{}",
                quotation.quotation_no,
                quotation.notes.clone().unwrap_or_default()
            ))),
            // 面料行业追溯字段：报价单不含这些信息，用 NotSet 让 DB DEFAULT '' 生效
            batch_no: sea_orm::ActiveValue::NotSet,
            color_no: sea_orm::ActiveValue::NotSet,
            dye_lot_no: sea_orm::ActiveValue::NotSet,
            grade: sea_orm::ActiveValue::NotSet,
            packaging_requirement: sea_orm::ActiveValue::NotSet,
            quality_standard: sea_orm::ActiveValue::NotSet,
            created_by: Set(Some(user_id)),
            // m_rls_dept_domain：department_id 由 trg_sales_orders_dept 触发器自动维护
            department_id: sea_orm::ActiveValue::NotSet,
            approved_by: Set(None),
            approved_at: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        }
    }

    async fn copy_quotation_items_to_order<C>(
        items: &[sales_quotation_item::Model],
        quotation: &sales_quotation::Model,
        order_id: i32,
        now: chrono::DateTime<Utc>,
        txn: &C,
    ) -> Result<(), AppError>
    where
        C: sea_orm::ConnectionTrait,
    {
        // 批量取回涉及产品（换算元数据真源），杜绝逐行查询 N+1；
        // products.id 为 SERIAL(i32)，报价行 product_id 为 BIGINT(i64)：与既有边界转换约定一致。
        let product_ids: Vec<i32> = items.iter().map(|i| i.product_id as i32).collect();
        let product_map: HashMap<i32, product::Model> = if product_ids.is_empty() {
            HashMap::new()
        } else {
            product::Entity::find()
                .filter(product::Column::Id.is_in(product_ids))
                .all(txn)
                .await?
                .into_iter()
                .map(|p| (p.id, p))
                .collect()
        };

        for item in items {
            let product = product_map.get(&(item.product_id as i32)).ok_or_else(|| {
                AppError::validation(format!(
                    "报价单转订单失败：报价明细引用的产品 {} 不存在（悬挂引用不允许转为订单行）",
                    item.product_id
                ))
            })?;
            // 真实单位换算：报价行 unit + 产品换算元数据 → 米/公斤双计量（converter 单一真源）
            let (quantity_meters, quantity_kg) =
                Self::convert_item_quantity_to_dual_units(item, product)?;

            let subtotal = item.amount;
            let tax_amount = item.amount_with_tax - item.amount;
            let new_item = OrderItemActive {
                id: Default::default(),
                order_id: Set(order_id),
                product_id: Set(item.product_id as i32),
                quantity: Set(item.quantity),
                unit_price: Set(item.unit_price),
                discount_percent: Set(item.discount_rate.unwrap_or(Decimal::ZERO)),
                tax_percent: Set(quotation.tax_rate),
                subtotal: Set(subtotal),
                tax_amount: Set(tax_amount),
                discount_amount: Set(item.discount_amount.unwrap_or(Decimal::ZERO)),
                total_amount: Set(item.amount_with_tax),
                shipped_quantity: Set(Decimal::ZERO),
                notes: Set(item.notes.clone()),
                created_at: Set(now),
                updated_at: Set(now),
                color_no: Set(Self::compose_color_no(item)),
                piece_no: Set(None),
                color_name: Set(None),
                pantone_code: Set(item.pantone_code.clone()),
                grade_required: Set(None),
                quantity_meters: Set(quantity_meters),
                quantity_kg: Set(quantity_kg),
                // 产品换算/计量元数据带入订单行（此前 Set(None) 丢失真实字段）
                gram_weight: Set(product.gram_weight),
                width: Set(product.width),
                batch_requirement: Set(None),
                dye_lot_requirement: Set(None),
                base_price: Set(Some(item.unit_price)),
                color_extra_cost: Set(Decimal::ZERO),
                grade_price_diff: Set(Decimal::ZERO),
                final_price: Set(Some(item.unit_price_with_tax)),
                shipped_quantity_meters: Set(Decimal::ZERO),
                shipped_quantity_kg: Set(Decimal::ZERO),
                paper_tube_weight: Set(None),
                is_net_weight: Set(None),
                // 报价实体无行级容差字段（已核 sales_quotation_item 全字段），无从带入；
                // 订单行 NULL = 交付时按 delivery_tolerance 既有链路解析（品类 > 全局），
                // 此处保持 NULL 不是吞值，而是「未显式指定」的既定语义。
                quantity_tolerance_pct: Set(None),
                // 报价行不承载流转链来源（已核 sales_quotation_item 全字段无该语义列），
                // 转出的订单行如实落 NULL =「未定档」，不得替客户在报价阶段编一个来源。
                fulfillment_source: Set(None),
            };
            new_item.insert(txn).await?;
        }
        Ok(())
    }

    /// 报价行交易单位 → 换算策略（对应 dual_unit_converter 的换算函数选择）。
    ///
    /// 词表依据：全仓无「单位→换算类别」权威枚举（models/status/** 仅状态词表；
    /// quotation_ops::crud 明确约定报价单位逐字符等于产品主数据中文单位 token、
    /// 不引入第二套字典/枚举），故此处只做「token → converter 函数选择」的分派匹配；
    /// 换算系数与防御校验（负数/元数据 ≤0 拒绝）全部留在 utils::dual_unit_converter，
    /// 本文件零自造系数、零静默兜底。token 集与 dual_unit_converter 各函数文档口径一致。
    fn resolve_unit_conversion(unit: &str) -> Option<UnitStrategy> {
        match unit.trim().to_lowercase().as_str() {
            "米" | "公尺" | "m" | "meter" | "meters" => Some(UnitStrategy::Meters),
            "码" | "yd" | "yard" | "yards" => Some(UnitStrategy::Yards),
            "匹" | "piece" | "pieces" => Some(UnitStrategy::Pieces),
            "卷" | "roll" | "rolls" => Some(UnitStrategy::Rolls),
            "公斤" | "千克" | "kg" => Some(UnitStrategy::Kilograms),
            _ => None,
        }
    }

    /// 将 converter 的防御式 Err(String) 包装为带报价行上下文的 AppError（不吞错、不猜值）。
    fn converter_err(item: &sales_quotation_item::Model, source: String) -> AppError {
        AppError::validation(format!(
            "报价单转订单失败（产品 {}，单位「{}」）：{}",
            item.product_id, item.unit, source
        ))
    }

    /// 按报价行单位与产品换算元数据，把交易量换算为订单行米/公斤双计量。
    ///
    /// - 米：quantity 即米数；码：`yards_to_meters`（米↔码率真源在 converter，1 米 = 1.0936 码）；
    /// - 匹：`pieces_to_meters(× product.meters_per_piece)`；卷：`rolls_to_meters(× product.meters_per_piece)`（一卷即一匹）；
    /// - 公斤：quantity 即公斤数，米数走 `kg_to_meters(克重×幅宽)`；
    /// - 米→公斤统一走 `meters_to_kg(gram_weight × width_cm ÷ 1000)`；
    /// - 元数据缺失（克重、幅宽、每匹米数）或不支持单位（件、条、吨等）：
    ///   明确 AppError 拒绝，绝不静默写 0 或猜测——与 converter 对 ≤0 入参直接 Err 的既有语义同源。
    fn convert_item_quantity_to_dual_units(
        item: &sales_quotation_item::Model,
        product: &product::Model,
    ) -> Result<(Decimal, Decimal), AppError> {
        let qty = item.quantity;
        let strategy = Self::resolve_unit_conversion(&item.unit).ok_or_else(|| {
            AppError::business(format!(
                "报价单转订单失败：产品 {} 的交易单位「{}」不在米/公斤可换算词表内（dual_unit_converter 无对应换算函数），不能猜测米/公斤数；请修正产品主数据交易单位后重试",
                item.product_id, item.unit
            ))
        })?;

        // 米↔公斤与米数→公斤数均强依赖克重×幅宽；缺失即明确报错（converter 对 ≤0 同样拒绝）
        let kg_meta = || -> Result<(Decimal, Decimal), AppError> {
            let gram_weight = product.gram_weight.ok_or_else(|| {
                AppError::validation(format!(
                    "报价单转订单失败：产品 {} 缺少克重(gram_weight)元数据，无法完成米↔公斤换算（拒绝以 0 兜底）",
                    item.product_id
                ))
            })?;
            let width = product.width.ok_or_else(|| {
                AppError::validation(format!(
                    "报价单转订单失败：产品 {} 缺少幅宽(width, cm)元数据，无法完成米↔公斤换算（拒绝以 0 兜底）",
                    item.product_id
                ))
            })?;
            Ok((gram_weight, width))
        };
        let meters_to_kg = |meters: Decimal| -> Result<Decimal, AppError> {
            let (gram_weight, width) = kg_meta()?;
            DualUnitConverter::meters_to_kg(meters, gram_weight, width)
                .map_err(|e| Self::converter_err(item, e))
        };

        let (quantity_meters, quantity_kg) = match strategy {
            UnitStrategy::Meters => (qty, meters_to_kg(qty)?),
            UnitStrategy::Yards => {
                let meters = DualUnitConverter::yards_to_meters(qty)
                    .map_err(|e| Self::converter_err(item, e))?;
                (meters, meters_to_kg(meters)?)
            }
            UnitStrategy::Pieces => {
                let meters_per_piece = product.meters_per_piece.ok_or_else(|| {
                    AppError::validation(format!(
                        "报价单转订单失败：产品 {} 按「匹」计价但缺少每匹米数(meters_per_piece)换算元数据，无法换算米数（拒绝以 0 或猜测值兜底）",
                        item.product_id
                    ))
                })?;
                let meters = DualUnitConverter::pieces_to_meters(qty, meters_per_piece)
                    .map_err(|e| Self::converter_err(item, e))?;
                (meters, meters_to_kg(meters)?)
            }
            UnitStrategy::Rolls => {
                // 一卷即一匹的现网口径：按卷换算共用每匹米数列（products 每卷米数列已废弃）
                let meters_per_piece = product.meters_per_piece.ok_or_else(|| {
                    AppError::validation(format!(
                        "报价单转订单失败：产品 {} 按「卷」计价但缺少每匹米数(meters_per_piece)换算元数据，无法换算米数（拒绝以 0 或猜测值兜底）",
                        item.product_id
                    ))
                })?;
                let meters = DualUnitConverter::rolls_to_meters(qty, meters_per_piece)
                    .map_err(|e| Self::converter_err(item, e))?;
                (meters, meters_to_kg(meters)?)
            }
            UnitStrategy::Kilograms => {
                let (gram_weight, width) = kg_meta()?;
                let meters = DualUnitConverter::kg_to_meters(qty, gram_weight, width)
                    .map_err(|e| Self::converter_err(item, e))?;
                (meters, qty)
            }
        };
        Ok((quantity_meters, quantity_kg))
    }

    /// 把报价单推进到 converted 终态，并沿仓库既有审计写入单点留下这次状态跃迁
    ///
    /// 调用方：`convert` 在转单事务内的收尾一步，与主表插入、明细复制共用同一枚事务连接。
    /// 入参：`quotation` 本次转单读到的报价行（供取更新前整行与主键）、`order_id` 新建销售
    /// 订单主键、`now` 跃迁时间戳、`user_id` 已认证操作人（由 handler 侧 AuthContext 传入，
    /// 本函数不自造操作人）、`txn` 转单事务连接。
    /// 传给谁：`AuditLogService::update_with_audit`——与报价提交/批准/拒绝各腿同一个写入单点，
    /// 不另开第二条审计通道；操作人姓名由该单点反查 users 补全。
    /// 存什么：sales_quotations 行的 status（approved 到 converted）、converted_sales_order_id、
    /// converted_at、updated_at；audit_logs 行的 resource_type（报价实体的存储表名）、resource_id
    /// （报价主键）、user_id 与 username、action 与 operation_type（UPDATE）、severity、
    /// before_snapshot 与 after_snapshot（跃迁前后整行序列化，内含 status 两值）、created_at。
    /// 存哪里：业务列落 sales_quotations，跃迁留痕落 audit_logs；两次写入同处转单事务，
    /// 与转单结果同提交、同回滚，不留「单转了但审计没落」的半态。
    async fn update_quotation_to_converted<C>(
        quotation: &sales_quotation::Model,
        order_id: i32,
        now: chrono::DateTime<Utc>,
        user_id: i32,
        txn: &C,
    ) -> Result<(), AppError>
    where
        C: sea_orm::ConnectionTrait,
    {
        let mut active: QuotationActive = quotation.clone().into();
        active.status = Set("converted".to_string());
        active.converted_sales_order_id = Set(Some(order_id as i64));
        active.converted_at = Set(Some(now));
        active.updated_at = Set(now);
        let audited = crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            "auto_audit",
            active,
            Some(user_id),
        )
        .await;
        match audited {
            Ok(updated) => tracing::info!(
                quotation_id = updated.id,
                quotation_no = %updated.quotation_no,
                sales_order_id = order_id,
                operator_user_id = user_id,
                from_status = %quotation.status,
                to_status = %updated.status,
                "报价转单收尾完成：状态已置 converted，跃迁前后快照与操作人已落审计"
            ),
            Err(e) => {
                tracing::error!(
                    error = %e,
                    quotation_id = quotation.id,
                    quotation_no = %quotation.quotation_no,
                    sales_order_id = order_id,
                    operator_user_id = user_id,
                    from_status = %quotation.status,
                    to_status = "converted",
                    "报价转单收尾失败：状态跃迁与审计留痕同事务写入未成，整笔转单随事务回滚"
                );
                return Err(e);
            }
        }
        Ok(())
    }

    /// 拼接色号（color_code / pantone_code / cncs_code）
    /// 公开为 `pub` 以便集成测试 `tests/quotation_convert_test.rs` 直接调用。；内部实现细节稳定，可安全作为测试入口暴露。
    pub fn compose_color_no(item: &sales_quotation_item::Model) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(c) = &item.color_code {
            if !c.is_empty() {
                parts.push(c.clone());
            }
        }
        if let Some(p) = &item.pantone_code {
            if !p.is_empty() {
                parts.push(format!("PANTONE:{}", p));
            }
        }
        if let Some(c) = &item.cncs_code {
            if !c.is_empty() {
                parts.push(format!("CNCS:{}", c));
            }
        }
        if parts.is_empty() {
            "-".to_string()
        } else {
            parts.join("/")
        }
    }
}
