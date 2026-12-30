//! 报价单 CRUD impl 子模块（quotation_ops/crud）
//!
//! D11 拆分：从原 `quotation_service.rs` 迁移 CRUD 相关方法。
//! 包含 create_draft / list / get_by_id + create_draft 私有 helpers。

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    Set, TransactionTrait,
};

use crate::models::currency;
use crate::models::customer;
use crate::models::product;
use crate::models::product_color;
use crate::models::quotation_create_dto::{
    CreateQuotationDto, CreateQuotationItemDto, CreateQuotationTermDto,
};
use crate::models::quotation_response_dto::QuotationResponseDto;
use crate::models::sales_quotation::{
    self, ActiveModel as QuotationActive, Entity as QuotationEntity,
};
use crate::models::sales_quotation_item::{ActiveModel as ItemActive, Entity as ItemEntity};
use crate::models::sales_quotation_term::{ActiveModel as TermActive, Entity as TermEntity};
use crate::models::status::quotation as quotation_status;
use crate::models::user;
use crate::services::quotation_ops::weight;
use crate::services::quotation_service::{QuotationService, ServiceError};
use crate::utils::data_scope::{DataScope, DataScopeContext, apply_data_scope};
use crate::utils::error::AppError;
use crate::utils::pagination::paginate_with_total;
use std::collections::HashMap;

impl QuotationService {
    /// 创建报价单草稿
    pub async fn create_draft(
        &self,
        dto: CreateQuotationDto,
        user_id: i64,
    ) -> Result<sales_quotation::Model, ServiceError> {
        self.validate_create(&dto)?;
        let txn = self.db.begin().await?;
        // 报价单号在插入事务内生成：通用生成器的 pg_advisory_xact_lock 持续到本事务提交，
        // 串行化并发的「计数→插入」，避免并发建单拼出相同 QT 号再撞唯一约束（500）。
        let quotation_no = Self::generate_quotation_no_txn(&txn).await?;
        // 产品行一次查出：单位校验与重量计价换算共用同一份产品快照（克重/幅宽/每匹米数）。
        // 报价行单位跟随产品主数据交易单位（单一真源）：前端传入与产品不一致即拒创建，
        // 不静默覆盖，杜绝「报价/订单/库存单位各写一套」的自由文本漂移
        let product_map = Self::load_products_for_items(&txn, &dto.items).await?;
        Self::validate_item_units_against_products(&product_map, &dto.items)?;
        // 重量计价口径（#1777 G2）：计价重量 = 实际称重优先，否则 米数×克重×幅宽(m)÷1000
        let pricing_kgs = Self::resolve_pricing_kgs(&dto.items, &product_map)?;
        let (subtotal, tax_amount, total_amount) = self.calculate_totals(&dto, &pricing_kgs)?;
        let now = Utc::now();
        let active = Self::build_new_quotation_active(
            &dto,
            quotation_no,
            subtotal,
            tax_amount,
            total_amount,
            user_id,
            now,
        );
        let result = active.insert(&txn).await?;
        // 结算币种须为币种管理在册且启用的币种（口径：报价环节定死结算币种，后续单据沿用）
        Self::validate_settlement_currency(&txn, &dto.currency).await?;
        Self::insert_new_quotation_items(&txn, &dto.items, result.id, &pricing_kgs).await?;
        Self::insert_new_quotation_terms(&txn, dto.terms, result.id).await?;
        txn.commit().await?;
        Ok(result)
    }

    /// 构建新报价单主表 ActiveModel（纯函数，无 IO）
    pub(crate) fn build_new_quotation_active(
        dto: &CreateQuotationDto,
        quotation_no: String,
        subtotal: Decimal,
        tax_amount: Decimal,
        total_amount: Decimal,
        user_id: i64,
        now: chrono::DateTime<chrono::Utc>,
    ) -> QuotationActive {
        QuotationActive {
            id: Default::default(),
            approval_reason: Set(None),
            quotation_no: Set(quotation_no),
            customer_id: Set(dto.customer_id),
            sales_user_id: Set(dto.sales_user_id),
            quotation_date: Set(dto.quotation_date),
            valid_until: Set(dto.valid_until),
            currency: Set(dto.currency.clone()),
            exchange_rate: Set(dto.exchange_rate),
            base_currency: Set(dto.base_currency.clone()),
            price_terms: Set(dto.price_terms.clone()),
            incoterms_version: Set(dto.incoterms_version.clone()),
            incoterm_location: Set(dto.incoterm_location.clone()),
            tax_inclusive: Set(dto.tax_inclusive),
            tax_rate: Set(dto.tax_rate),
            moq: Set(dto.moq),
            lead_time_days: Set(dto.lead_time_days),
            customer_level: Set(dto.customer_level.clone()),
            subtotal: Set(subtotal),
            tax_amount: Set(tax_amount),
            total_amount: Set(total_amount),
            status: Set(quotation_status::DRAFT.to_string()),
            approval_instance_id: Set(None),
            submitted_by: Set(None),
            approved_by: Set(None),
            approved_at: Set(None),
            rejection_reason: Set(None),
            converted_sales_order_id: Set(None),
            converted_at: Set(None),
            freight_cost: Set(None),
            insurance_cost: Set(None),
            duty_cost: Set(None),
            notes: Set(dto.notes.clone()),
            created_by: Set(user_id),
            created_at: Set(now),
            updated_at: Set(now),
        }
    }

    /// 校验报价明细单位与其引用产品主数据交易单位一致（单一真源）。
    ///
    /// - 报价行 `unit` 必须逐字符等于 `product.unit`（中文单位 token，如 米/公斤/码/匹/卷/条…）；
    /// - 不一致：返回 `AppError::validation` 明确拒绝，**绝不静默覆盖**前端传入值；
    /// - 产品不存在：同样拒绝，报价行不允许悬挂引用；
    /// - 不引入第二套单位字典/枚举，沿用产品既有中文单位 token 比对，避免词表分叉。
    /// 单次批量查询取回全部涉及产品，杜绝逐行查询（N+1）。
    /// 查报价明细涉及的产品行（一次查询）：单位校验与重量计价换算共用同一份快照，
    /// 避免同一事务内对 products 表做两次等价 SELECT。
    pub(crate) async fn load_products_for_items(
        txn: &sea_orm::DatabaseTransaction,
        items: &[CreateQuotationItemDto],
    ) -> Result<HashMap<i32, product::Model>, AppError> {
        if items.is_empty() {
            return Ok(HashMap::new());
        }
        // products.id 为 SERIAL(i32)，报价行 product_id 为 BIGINT(i64)：与既有富化/转换按边界转换一致。
        let product_ids: Vec<i32> = items.iter().map(|i| i.product_id as i32).collect();
        let product_map: HashMap<i32, product::Model> = product::Entity::find()
            .filter(product::Column::Id.is_in(product_ids))
            .all(txn)
            .await?
            .into_iter()
            .map(|p| (p.id, p))
            .collect();
        Ok(product_map)
    }

    /// 报价行单位跟随产品主数据交易单位校验（纯函数；产品快照由 load_products_for_items 查出传入）
    pub(crate) fn validate_item_units_against_products(
        product_map: &HashMap<i32, product::Model>,
        items: &[CreateQuotationItemDto],
    ) -> Result<(), AppError> {
        for item in items {
            let product = product_map.get(&(item.product_id as i32)).ok_or_else(|| {
                AppError::validation(format!("报价明细引用的产品 {} 不存在", item.product_id))
            })?;
            if item.unit != product.unit {
                return Err(AppError::validation(format!(
                    "报价明细单位不一致：产品 {} 的交易单位为「{}」，报价传入「{}」；报价单位须跟随产品主数据交易单位",
                    item.product_id, product.unit, item.unit
                )));
            }
        }
        Ok(())
    }

    /// 行计价重量（kg）逐行解析：称重优先，否则按单位词表换算
    /// （单一真源 weight::resolve_pricing_kg，产品缺克重/幅宽等元数据时 fail-visible 拒绝落库）
    pub(crate) fn resolve_pricing_kgs(
        items: &[CreateQuotationItemDto],
        product_map: &HashMap<i32, product::Model>,
    ) -> Result<Vec<Option<Decimal>>, AppError> {
        items
            .iter()
            .map(|item| {
                let product = product_map.get(&(item.product_id as i32)).ok_or_else(|| {
                    AppError::validation(format!("报价明细引用的产品 {} 不存在", item.product_id))
                })?;
                weight::resolve_pricing_kg(item.quantity, &item.unit, item.quantity_kg, product)
            })
            .collect()
    }

    /// 行计价基数：面料行用计价重量(kg)，辅料行（None）回退数量。
    /// 单一映射点，create 与 update 两条写链共用，杜绝两处各算一套。
    pub(crate) fn pricing_basis(quantity: Decimal, pricing_kg: Option<Decimal>) -> Decimal {
        pricing_kg.unwrap_or(quantity)
    }

    /// 批量插入报价单明细（insert_many，N 条合并为 1 次 INSERT）
    pub(crate) async fn insert_new_quotation_items(
        txn: &sea_orm::DatabaseTransaction,
        items: &[CreateQuotationItemDto],
        quotation_id: i64,
        pricing_kgs: &[Option<Decimal>],
    ) -> Result<(), ServiceError> {
        // 色号快照落库：按 color_id 反查产品色号主档，把 color_no/pantone_code 固化进报价行，
        // 详情/打印/转单读快照而非裸 ID；未选色号的行保持 None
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
        let item_active_models: Vec<ItemActive> =
            items
                .iter()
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
                        quotation_id: Set(quotation_id),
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
                        // 重量计价（#1777 G2）：金额 = 计价基数 × 单价（面料=kg，辅料=数量）；round_dp(2)
                        amount: Set((pricing_basis * item_dto.unit_price).round_dp(2)),
                        amount_with_tax: Set(
                            (pricing_basis * item_dto.unit_price_with_tax).round_dp(2)
                        ),
                        tier_pricing: Set(item_dto
                            .tier_pricing
                            .as_ref()
                            .and_then(|v| serde_json::from_value(v.clone()).ok())),
                        discount_rate: Set(item_dto.discount_rate),
                        discount_amount: Set(item_dto.discount_rate.map(|r| {
                            (pricing_basis * item_dto.unit_price * r / Decimal::from(100))
                                .round_dp(2)
                        })),
                        notes: Set(item_dto.notes.clone()),
                        sequence: Set(idx as i32),
                    }
                })
                .collect();
        if !item_active_models.is_empty() {
            ItemEntity::insert_many(item_active_models)
                .exec(txn)
                .await?;
        }
        Ok(())
    }

    /// 批量插入报价单贸易条款（仅当 terms 非空时执行 insert_many）
    pub(crate) async fn insert_new_quotation_terms(
        txn: &sea_orm::DatabaseTransaction,
        terms: Option<Vec<CreateQuotationTermDto>>,
        quotation_id: i64,
    ) -> Result<(), ServiceError> {
        let terms = match terms {
            Some(t) if !t.is_empty() => t,
            _ => return Ok(()),
        };
        let term_active_models: Vec<TermActive> = terms
            .into_iter()
            .map(|term| TermActive {
                id: Default::default(),
                quotation_id: Set(quotation_id),
                term_type: Set(term.term_type),
                term_key: Set(term.term_key),
                term_value: Set(term.term_value),
                sequence: Set(term.sequence),
            })
            .collect();
        TermEntity::insert_many(term_active_models)
            .exec(txn)
            .await?;
        Ok(())
    }

    /// 列表查询（分页 + 过滤 + 行级数据权限）
    /// data_scope 为 Some 时在查询构造处下推 scope 过滤（非 post-filter），
    /// 保证分页 total 与可见集一致。客户端 sales_user_id 仅在可见集内再收窄。
    /// 结算币种校验：币种管理在册且启用方可作为报价结算币种。
    ///
    /// 币种管理表为空（尚未启用币种管理）时放行并留痕，不阻断既有报价流程；
    /// 有在册币种时，未命中或已停用/已删除的币种一律拒创建（可外显文案）。
    async fn validate_settlement_currency(
        txn: &sea_orm::DatabaseTransaction,
        currency_code: &str,
    ) -> Result<(), ServiceError> {
        let total = currency::Entity::find()
            .count(txn)
            .await
            .map_err(ServiceError::Database)?;
        if total == 0 {
            tracing::warn!(
                "币种管理无在册币种，跳过报价结算币种校验（币种: {}）",
                currency_code
            );
            return Ok(());
        }
        let hit = currency::Entity::find()
            .filter(currency::Column::Code.eq(currency_code))
            .filter(
                Condition::any()
                    .add(currency::Column::IsActive.eq(true))
                    .add(currency::Column::IsActive.is_null()),
            )
            .filter(
                Condition::any()
                    .add(currency::Column::IsDeleted.eq(false))
                    .add(currency::Column::IsDeleted.is_null()),
            )
            .one(txn)
            .await
            .map_err(ServiceError::Database)?;
        if hit.is_none() {
            tracing::warn!("报价结算币种不在币种管理在册启用集合内: {}", currency_code);
            return Err(ServiceError::Validation(format!(
                "结算币种 {currency_code} 须为币种管理中已启用的币种"
            )));
        }
        Ok(())
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        status: Option<String>,
        customer_id: Option<i32>,
        sales_user_id: Option<i32>,
        keyword: Option<String>,
        data_scope: Option<&DataScopeContext>,
    ) -> Result<(Vec<QuotationResponseDto>, u64), ServiceError> {
        let mut query = QuotationEntity::find();

        if let Some(ctx) = data_scope {
            query = apply_data_scope(
                query,
                ctx,
                sales_quotation::Column::SalesUserId,
                sales_quotation::Column::SalesUserId,
            );
        }

        if let Some(s) = status {
            query = query.filter(sales_quotation::Column::Status.eq(s));
        }
        if let Some(c) = customer_id {
            query = query.filter(sales_quotation::Column::CustomerId.eq(c));
        }
        if let Some(u) = sales_user_id {
            query = query.filter(sales_quotation::Column::SalesUserId.eq(u));
        }
        if let Some(k) = keyword {
            let pattern = format!("%{}%", k);
            query = query.filter(sales_quotation::Column::QuotationNo.like(pattern));
        }

        let paginator = query
            .order_by_desc(sales_quotation::Column::CreatedAt)
            .paginate(&*self.db, page_size);

        let (items, total): (Vec<sales_quotation::Model>, u64) =
            paginate_with_total(paginator, page.clamp(1, 1000)).await?;

        let mut dtos: Vec<QuotationResponseDto> =
            items.into_iter().map(QuotationResponseDto::from).collect();
        self.attach_names(&mut dtos).await?;
        Ok((dtos, total))
    }

    /// 批量富化报价单的客户名称 / 业务员姓名 / 审批人姓名。
    ///
    /// 单次查询取回本页涉及的全部 customers 与 users（业务员 + 审批人合并一次），
    /// 再在内存里回填，杜绝逐行查询（N+1）。所有富化列均为 `Option<String>`，
    /// 悬挂外键只让对应名称为空，不会丢弃报价单行。
    pub async fn attach_names(
        &self,
        dtos: &mut [QuotationResponseDto],
    ) -> Result<(), ServiceError> {
        if dtos.is_empty() {
            return Ok(());
        }

        // customers.id / users.id 均为 SERIAL(i32)；报价单 customer_id 同为 INTEGER(i32)，直接对齐。
        let customer_ids: Vec<i32> = dtos.iter().map(|d| d.customer_id).collect();
        let name_map: HashMap<i32, String> = customer::Entity::find()
            .filter(customer::Column::Id.is_in(customer_ids))
            .all(&*self.db)
            .await?
            .into_iter()
            .map(|c| (c.id, c.customer_name))
            .collect();

        // 业务员与审批人同属 users 表，合并去重后一次查询
        let mut user_ids: Vec<i32> = dtos.iter().map(|d| d.sales_user_id as i32).collect();
        user_ids.extend(
            dtos.iter()
                .filter_map(|d| d.approved_by.map(|id| id as i32)),
        );
        user_ids.sort_unstable();
        user_ids.dedup();
        let user_map: HashMap<i32, Option<String>> = user::Entity::find()
            .filter(user::Column::Id.is_in(user_ids))
            .all(&*self.db)
            .await?
            .into_iter()
            .map(|u| (u.id, u.real_name))
            .collect();

        for dto in dtos.iter_mut() {
            dto.customer_name = name_map.get(&dto.customer_id).cloned();
            dto.sales_user_name = user_map
                .get(&(dto.sales_user_id as i32))
                .and_then(|n| n.clone());
            dto.approved_by_name = dto
                .approved_by
                .and_then(|id| user_map.get(&(id as i32)).and_then(|n| n.clone()));
        }
        Ok(())
    }

    /// 按 ID 查询
    pub async fn get_by_id(&self, id: i64) -> Result<sales_quotation::Model, ServiceError> {
        QuotationEntity::find_by_id(id)
            .one(&*self.db)
            .await?
            .ok_or(ServiceError::NotFound)
    }

    /// 按 ID 查询（带行级数据权限归属门）。
    /// 不存在返回 NotFound；存在但不可见返回 permission_denied（403+FORBIDDEN），
    /// 不降级为空结果。归属列取 `sales_user_id`（与列表 `apply_data_scope` 同源，
    /// 不另造第二套判定规则）。
    pub async fn get_by_id_scoped(
        &self,
        id: i64,
        ctx: &DataScopeContext,
    ) -> Result<sales_quotation::Model, ServiceError> {
        let model = self.get_by_id(id).await?;
        Self::ensure_visible_by_scope(ctx, model.sales_user_id)?;
        Ok(model)
    }

    /// 即将到期查询（带行级数据权限）
    pub async fn list_expiring_scoped(
        &self,
        today: chrono::NaiveDate,
        until: chrono::NaiveDate,
        ctx: &DataScopeContext,
    ) -> Result<Vec<QuotationResponseDto>, ServiceError> {
        let query = QuotationEntity::find()
            .filter(sales_quotation::Column::Status.eq(quotation_status::APPROVED))
            .filter(sales_quotation::Column::ValidUntil.between(today, until));
        let query = apply_data_scope(
            query,
            ctx,
            sales_quotation::Column::SalesUserId,
            sales_quotation::Column::SalesUserId,
        );
        let items: Vec<QuotationResponseDto> = query
            .all(&*self.db)
            .await?
            .into_iter()
            .map(QuotationResponseDto::from)
            .collect();
        Ok(items)
    }

    /// 已过期查询（带行级数据权限）
    pub async fn list_expired_scoped(
        &self,
        today: chrono::NaiveDate,
        ctx: &DataScopeContext,
    ) -> Result<Vec<QuotationResponseDto>, ServiceError> {
        use crate::models::status::quotation_ext;
        use sea_orm::Condition;
        let query = QuotationEntity::find()
            .filter(sales_quotation::Column::ValidUntil.lt(today))
            .filter(
                Condition::all()
                    .add(sales_quotation::Column::Status.ne(quotation_status::CANCELLED))
                    .add(sales_quotation::Column::Status.ne(quotation_ext::EXPIRED))
                    .add(sales_quotation::Column::Status.ne(quotation_ext::CONVERTED)),
            );
        let query = apply_data_scope(
            query,
            ctx,
            sales_quotation::Column::SalesUserId,
            sales_quotation::Column::SalesUserId,
        );
        let items: Vec<QuotationResponseDto> = query
            .all(&*self.db)
            .await?
            .into_iter()
            .map(QuotationResponseDto::from)
            .collect();
        Ok(items)
    }

    /// 单行可见性判定：与 `build_data_scope_condition` 同语义——
    /// Dept 用 `dept_member_user_ids.contains`（sales_quotation 无 department_id 列，
    /// 统一按归属人∈可见成员集合判断）。
    fn ensure_visible_by_scope(
        ctx: &DataScopeContext,
        sales_user_id: i64,
    ) -> Result<(), ServiceError> {
        let owner = sales_user_id as i32;
        let visible = match ctx.scope {
            DataScope::All => true,
            DataScope::Dept => ctx.dept_member_user_ids.contains(&owner),
            DataScope::Self_ => owner == ctx.user_id,
        };
        if !visible {
            return Err(ServiceError::App(AppError::permission_denied(
                "无权访问报价单（数据范围限制）",
            )));
        }
        Ok(())
    }
}
