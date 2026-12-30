//! 报价单更新 impl 子模块（quotation_ops/update）
//!
//! D11 拆分：从原 `quotation_service.rs` 迁移 update 相关方法。
//! 包含 update + load_for_update / apply_field_updates / apply_price_terms_update
//! / replace_items / replace_terms / recalculate_totals_and_update。

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QuerySelect, Set, TransactionTrait,
};

use crate::models::product_color;
use crate::models::quotation_create_dto::{CreateQuotationItemDto, CreateQuotationTermDto};
use crate::models::quotation_update_dto::UpdateQuotationDto;
use crate::models::sales_quotation::{
    self, ActiveModel as QuotationActive, Entity as QuotationEntity,
};
use crate::models::sales_quotation_item::{self, ActiveModel as ItemActive, Entity as ItemEntity};
use crate::models::sales_quotation_term::{self, ActiveModel as TermActive, Entity as TermEntity};
use crate::models::status::quotation as quotation_status;
use crate::services::quotation_service::QuotationService;
use crate::utils::error::AppError;
use std::collections::HashMap;

impl QuotationService {
    /// 更新报价单（仅 draft / rejected 状态可更新）
    ///  v2：状态门+重算移入 txn+lock_exclusive 防 TOCTOU； 用 update_with_audit 记审计
    pub async fn update(
        &self,
        id: i64,
        dto: UpdateQuotationDto,
        user_id: i64,
    ) -> Result<sales_quotation::Model, AppError> {
        let txn = self.db.begin().await?;
        let existing = Self::load_for_update(&txn, id).await?;
        let mut active: QuotationActive = existing.clone().into();
        Self::apply_field_updates(&mut active, &dto, id)?;
        let updated = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            "quotation",
            active,
            Some(user_id as i32),
        )
        .await?;
        if let Some(items) = dto.items {
            Self::replace_items(&txn, id, items).await?;
        }
        if let Some(terms) = dto.terms {
            Self::replace_terms(&txn, id, terms).await?;
        }
        let final_model = Self::recalculate_totals_and_update(&txn, &updated).await?;
        txn.commit().await?;
        Ok(final_model)
    }

    /// 加载报价单并校验状态（draft / rejected 可更新），加 lock_exclusive 串行化并发状态变更
    pub(crate) async fn load_for_update(
        txn: &sea_orm::DatabaseTransaction,
        id: i64,
    ) -> Result<sales_quotation::Model, AppError> {
        let existing = QuotationEntity::find_by_id(id)
            .lock_exclusive()
            .one(txn)
            .await?
            .ok_or_else(|| AppError::not_found("报价单不存在"))?;
        if ![quotation_status::DRAFT, quotation_status::REJECTED]
            .contains(&existing.status.as_str())
        {
            // 状态门：仅草稿/驳回可改，前置状态未满足，归业务族
            return Err(AppError::business_displayable(
                "当前状态不允许此操作".to_string(),
            ));
        }
        Ok(existing)
    }

    /// 应用 DTO 标量字段更新到 ActiveModel（不含 items / terms）
    pub(crate) fn apply_field_updates(
        active: &mut QuotationActive,
        dto: &UpdateQuotationDto,
        id: i64,
    ) -> Result<(), AppError> {
        Self::apply_core_updates(active, dto);
        Self::apply_price_terms_update(active, &dto.price_terms, id)?;
        Self::apply_extended_updates(active, dto);
        active.updated_at = Set(Utc::now());
        Ok(())
    }

    fn apply_core_updates(active: &mut QuotationActive, dto: &UpdateQuotationDto) {
        if let Some(v) = dto.customer_id {
            active.customer_id = Set(v);
        }
        if let Some(v) = dto.sales_user_id {
            active.sales_user_id = Set(v);
        }
        if let Some(v) = dto.quotation_date {
            active.quotation_date = Set(v);
        }
        if let Some(v) = dto.valid_until {
            active.valid_until = Set(v);
        }
        if let Some(v) = &dto.currency {
            active.currency = Set(v.clone());
        }
        if let Some(v) = dto.exchange_rate {
            active.exchange_rate = Set(v);
        }
        if let Some(v) = &dto.base_currency {
            active.base_currency = Set(v.clone());
        }
    }

    fn apply_extended_updates(active: &mut QuotationActive, dto: &UpdateQuotationDto) {
        if let Some(v) = &dto.incoterms_version {
            active.incoterms_version = Set(Some(v.clone()));
        }
        if let Some(v) = &dto.incoterm_location {
            active.incoterm_location = Set(Some(v.clone()));
        }
        if let Some(v) = dto.tax_inclusive {
            active.tax_inclusive = Set(v);
        }
        if let Some(v) = dto.tax_rate {
            active.tax_rate = Set(v);
        }
        if let Some(v) = dto.moq {
            active.moq = Set(Some(v));
        }
        if let Some(v) = dto.lead_time_days {
            active.lead_time_days = Set(Some(v));
        }
        if let Some(v) = &dto.customer_level {
            active.customer_level = Set(Some(v.clone()));
        }
        if let Some(v) = &dto.notes {
            active.notes = Set(Some(v.clone()));
        }
    }

    /// 校验并应用 price_terms 更新（ P1-2：更新时同样校验贸易术语合法性）
    pub(crate) fn apply_price_terms_update(
        active: &mut QuotationActive,
        price_terms: &Option<String>,
        id: i64,
    ) -> Result<(), AppError> {
        if let Some(v) = price_terms {
            let incoterm = Self::validate_price_terms(v)?;
            tracing::info!(
                quotation_id = id,
                incoterm_code = %v,
                incoterm_description = %incoterm.description(),
                "报价单贸易术语已更新"
            );
            active.price_terms = Set(v.clone());
        }
        Ok(())
    }

    /// 全量替换报价单明细（删除旧明细 + 批量插入新明细）
    pub(crate) async fn replace_items(
        txn: &sea_orm::DatabaseTransaction,
        id: i64,
        items: Vec<CreateQuotationItemDto>,
    ) -> Result<(), AppError> {
        if items.is_empty() {
            return Err(AppError::validation_displayable(
                "明细至少 1 条".to_string(),
            ));
        }
        // 同一报价单内相同产品必须同一报价，不同产品可同价可不同价（与创建同源）
        Self::validate_item_price_consistency(&items).map_err(AppError::validation_displayable)?;
        // 与创建同源：产品行一次查出（单位校验与重量计价换算共用同一份产品快照）
        let product_map = Self::load_products_for_items(txn, &items).await?;
        // 与创建同源的报价行单位一致性校验：更新明细同样必须跟随产品主数据交易单位
        Self::validate_item_units_against_products(&product_map, &items)?;
        // 重量计价口径（#1777 G2）：计价重量 = 实际称重优先，否则 米数×克重×幅宽(m)÷1000
        let pricing_kgs = Self::resolve_pricing_kgs(&items, &product_map)?;
        // 色号快照落库：与创建同源，按 color_id 反查固化 color_no/pantone_code
        let color_ids: Vec<i32> = items
            .iter()
            .filter_map(|i| i.color_id.map(|c| c as i32))
            .collect();
        let color_map: HashMap<i32, product_color::Model> = if color_ids.is_empty() {
            HashMap::new()
        } else {
            product_color::Entity::find()
                .filter(product_color::Column::Id.is_in(color_ids))
                .all(txn)
                .await?
                .into_iter()
                .map(|c| (c.id, c))
                .collect()
        };
        ItemEntity::delete_many()
            .filter(sales_quotation_item::Column::QuotationId.eq(id))
            .exec(txn)
            .await?;
        let item_active_models = Self::items_to_active_models(items, id, &color_map, &pricing_kgs);
        if !item_active_models.is_empty() {
            ItemEntity::insert_many(item_active_models)
                .exec(txn)
                .await?;
        }
        Ok(())
    }

    fn items_to_active_models(
        items: Vec<CreateQuotationItemDto>,
        id: i64,
        color_map: &HashMap<i32, product_color::Model>,
        pricing_kgs: &[Option<Decimal>],
    ) -> Vec<ItemActive> {
        items
            .into_iter()
            .zip(pricing_kgs.iter())
            .enumerate()
            .map(|(idx, (item_dto, pricing_kg))| {
                let pricing_kg = *pricing_kg;
                let pricing_basis = Self::pricing_basis(item_dto.quantity, pricing_kg);
                let color_snapshot = item_dto
                    .color_id
                    .and_then(|cid| color_map.get(&(cid as i32)));
                ItemActive {
                    id: Default::default(),
                    quotation_id: Set(id),
                    product_id: Set(item_dto.product_id),
                    color_id: Set(item_dto.color_id),
                    color_code: Set(color_snapshot.map(|c| c.color_no.clone())),
                    pantone_code: Set(color_snapshot.and_then(|c| c.pantone_code.clone())),
                    cncs_code: Set(None),
                    specification: Set(item_dto.specification.clone()),
                    unit: Set(item_dto.unit.clone()),
                    quantity: Set(item_dto.quantity),
                    quantity_kg: Set(item_dto.quantity_kg),
                    pricing_kg: Set(pricing_kg),
                    unit_price: Set(item_dto.unit_price),
                    unit_price_with_tax: Set(item_dto.unit_price_with_tax),
                    // 重量计价（#1777 G2）：金额 = 计价基数 × 单价（面料=kg，辅料=数量）
                    amount: Set((pricing_basis * item_dto.unit_price).round_dp(2)),
                    amount_with_tax: Set((pricing_basis * item_dto.unit_price_with_tax).round_dp(2)),
                    tier_pricing: Set(item_dto
                        .tier_pricing
                        .as_ref()
                        .and_then(|v| serde_json::from_value(v.clone()).ok())),
                    discount_rate: Set(item_dto.discount_rate),
                    discount_amount: Set(item_dto.discount_rate.map(|r| {
                        (pricing_basis * item_dto.unit_price * r / Decimal::from(100)).round_dp(2)
                    })),
                    notes: Set(item_dto.notes.clone()),
                    sequence: Set(idx as i32),
                }
            })
            .collect()
    }

    /// 全量替换报价单条款（删除旧条款 + 批量插入新条款）
    pub(crate) async fn replace_terms(
        txn: &sea_orm::DatabaseTransaction,
        id: i64,
        terms: Vec<CreateQuotationTermDto>,
    ) -> Result<(), AppError> {
        TermEntity::delete_many()
            .filter(sales_quotation_term::Column::QuotationId.eq(id))
            .exec(txn)
            .await?;
        if !terms.is_empty() {
            let term_active_models: Vec<TermActive> = terms
                .into_iter()
                .map(|term| TermActive {
                    id: Default::default(),
                    quotation_id: Set(id),
                    term_type: Set(term.term_type),
                    term_key: Set(term.term_key),
                    term_value: Set(term.term_value),
                    sequence: Set(term.sequence),
                })
                .collect();
            TermEntity::insert_many(term_active_models)
                .exec(txn)
                .await?;
        }
        Ok(())
    }

    /// 重算 subtotal/tax/total 并更新主表（在 txn 内查询和 update，保证原子性）
    ///
    /// 调用方：本文件 update（更新报价单主流程，在 replace_items 之后执行）。
    /// 入参：已锁定的单头模型 updated；金额来源是同事务内已落库的 sales_quotation_item
    /// 行腿列 amount（净额）与 amount_with_tax（含税），直接聚合不重新乘。
    /// 含税态：总额取含税行腿聚合，税额取含税总额减净额小计的差额，与行腿钩稽无分差；
    /// 不含税态：维持小计乘税率加计的既有口径。
    /// 结果写入 sales_quotations 的 subtotal / tax_amount / total_amount / updated_at。
    pub(crate) async fn recalculate_totals_and_update(
        txn: &sea_orm::DatabaseTransaction,
        updated: &sales_quotation::Model,
    ) -> Result<sales_quotation::Model, AppError> {
        let recalc_items: Vec<sales_quotation_item::Model> = ItemEntity::find()
            .filter(sales_quotation_item::Column::QuotationId.eq(updated.id))
            .all(txn)
            .await?;
        let subtotal: Decimal = recalc_items.iter().map(|i| i.amount).sum();
        let (tax_amount, total_amount) = if updated.tax_inclusive {
            let total_with_tax: Decimal = recalc_items.iter().map(|i| i.amount_with_tax).sum();
            (total_with_tax - subtotal, total_with_tax)
        } else {
            let tax = subtotal * updated.tax_rate / Decimal::from(100);
            (tax, subtotal + tax)
        };

        let mut re_active: QuotationActive = updated.clone().into();
        re_active.subtotal = Set(subtotal);
        re_active.tax_amount = Set(tax_amount);
        re_active.total_amount = Set(total_amount);
        re_active.updated_at = Set(Utc::now());
        let final_model = re_active.update(txn).await?;
        Ok(final_model)
    }
}
