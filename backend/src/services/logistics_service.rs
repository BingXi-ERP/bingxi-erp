//! 物流运单服务
//!
//! V15 P1 batch-19 缺陷 23.4.1/23.4.2/23.4.3：
//! - 缺陷 23.4.1：运单关联采购订单（order_type 区分销售/采购）
//! - 缺陷 23.4.2：物流跟踪事件历史
//! - 缺陷 23.4.3：运费核算（按重量/体积/距离取最大值）

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::container::AppState;
use crate::models::logistics_tracking_event;
use crate::models::logistics_waybill::{self, Entity as WaybillEntity};
use crate::models::status::logistics_event_type;
use crate::utils::data_scope::{DataScopeContext, check_resource_owner_by_member_scope};
use crate::utils::error::AppError;

/// 物流跟踪事件 DTO
#[derive(Debug, Deserialize, Serialize)]
pub struct TrackingEvent {
    pub event_time: chrono::DateTime<Utc>,
    pub location: Option<String>,
    pub description: String,
    pub event_type: String,
    pub data_source: Option<String>,
}

/// 物流服务
pub struct LogisticsService {
    db: Arc<DatabaseConnection>,
}

impl LogisticsService {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    pub fn from_state(state: &AppState) -> Self {
        Self {
            db: state.db.clone(),
        }
    }

    /// V15 P1 batch-19 缺陷 23.4.1：关联采购订单到运单
    ///
    /// 归属门：运单本身与目标采购单两侧都要过数据范围（运单表无归属列，归属由父单
    /// `created_by` 推导）。只校验运单一侧时，可把自有运单改指他人采购单，跨账号挂账。
    pub async fn link_purchase_order(
        &self,
        waybill_id: i32,
        po_id: i32,
        ctx: &DataScopeContext,
    ) -> Result<logistics_waybill::Model, AppError> {
        let txn = self.db.begin().await?;
        let waybill = WaybillEntity::find_by_id(waybill_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("运单不存在"))?;
        self.ensure_waybill_visible(&waybill, ctx).await?;

        // 验证采购订单存在，并同样校验其归属
        let purchase_order = crate::models::purchase_order::Entity::find_by_id(po_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("采购订单 {} 不存在", po_id)))?;
        if !check_resource_owner_by_member_scope(ctx, Some(purchase_order.created_by)) {
            tracing::warn!(
                actor_id = ctx.user_id,
                waybill_id,
                po_id,
                owner_id = purchase_order.created_by,
                scope = ?ctx.scope,
                "物流运单关联采购单数据范围校验拒绝"
            );
            return Err(AppError::permission_denied(
                "无权关联该采购订单（数据范围限制）",
            ));
        }

        let mut active: logistics_waybill::ActiveModel = waybill.into();
        active.order_id = Set(po_id);
        active.order_type = Set(Some("purchase_order".to_string()));
        active.updated_at = Set(Utc::now());
        let updated = active.update(&txn).await?;
        txn.commit().await?;
        Ok(updated)
    }

    /// 运单归属解析：运单表无 `created_by`/`department_id` 列，归属由其多态父单
    /// （`order_type` 指向的 sales_order / purchase_order）的 `created_by` 推导。
    ///
    /// 返回 `None` 表示父单已不存在或类型未知——调用方一律按「归属未知」拒绝，
    /// 不放宽成无主可读写。父单 `created_by` 为空（历史行）同样视为不可见。
    async fn resolve_waybill_owner(
        &self,
        waybill: &logistics_waybill::Model,
    ) -> Result<Option<i32>, AppError> {
        match waybill.order_type.as_deref() {
            Some("purchase_order") => Ok(
                crate::models::purchase_order::Entity::find_by_id(waybill.order_id)
                    .one(&*self.db)
                    .await?
                    .map(|po| po.created_by),
            ),
            // 建单默认写 sales_order 语义（未显式设 order_type 的历史行也按销售订单解析）
            None | Some("sales_order") => Ok(
                crate::models::sales_order::Entity::find_by_id(waybill.order_id)
                    .one(&*self.db)
                    .await?
                    .and_then(|so| so.created_by),
            ),
            Some(other) => {
                tracing::warn!(
                    waybill_id = waybill.id,
                    order_type = other,
                    "物流运单 order_type 不在已知取值内，归属无法解析"
                );
                Ok(None)
            }
        }
    }

    /// 运单级归属门：四个轨迹/运费动作共用。
    ///
    /// 判据复用 `check_resource_owner_by_member_scope`（All 放行；Dept 为本人或归属人
    /// ∈ 可见部门成员集合；Self 仅本人），与其它无 department_id 列的表同源。
    pub(crate) async fn ensure_waybill_visible(
        &self,
        waybill: &logistics_waybill::Model,
        ctx: &DataScopeContext,
    ) -> Result<(), AppError> {
        let owner = self.resolve_waybill_owner(waybill).await?;
        if !check_resource_owner_by_member_scope(ctx, owner) {
            tracing::warn!(
                actor_id = ctx.user_id,
                waybill_id = waybill.id,
                owner_id = ?owner,
                scope = ?ctx.scope,
                "物流运单数据范围校验拒绝"
            );
            return Err(AppError::permission_denied("无权访问该运单（数据范围限制）"));
        }
        Ok(())
    }

    /// V15 P1 batch-19 缺陷 23.4.2：记录物流跟踪事件历史
    pub async fn record_tracking_event(
        &self,
        waybill_id: i32,
        event: TrackingEvent,
        ctx: &DataScopeContext,
    ) -> Result<logistics_tracking_event::Model, AppError> {
        // 校验运单存在（归属门必须先于写入）
        let waybill = WaybillEntity::find_by_id(waybill_id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found("运单不存在"))?;
        self.ensure_waybill_visible(&waybill, ctx).await?;

        let data_source = event.data_source.unwrap_or_else(|| "manual".to_string());
        // 事件类型必须先过取值域：该列历史上无校验，任意写法进轨迹后界面只能显示码原文，
        // 按事件判断运单进展的逻辑也会静默失配
        if !logistics_event_type::ALL.contains(&event.event_type.as_str()) {
            return Err(AppError::validation_displayable(format!(
                "无效的轨迹事件类型：{}（允许值：{}）",
                event.event_type,
                logistics_event_type::ALL.join("/")
            )));
        }
        let now = Utc::now();
        let active = logistics_tracking_event::ActiveModel {
            id: Default::default(),
            waybill_id: Set(waybill_id),
            event_time: Set(event.event_time),
            location: Set(event.location),
            description: Set(event.description),
            event_type: Set(event.event_type),
            data_source: Set(data_source),
            created_at: Set(now),
            updated_at: Set(now),
        };
        let result = active.insert(&*self.db).await?;
        Ok(result)
    }

    /// V15 P1 batch-19 缺陷 23.4.2：查询运单跟踪事件历史
    pub async fn list_tracking_events(
        &self,
        waybill_id: i32,
        ctx: &DataScopeContext,
    ) -> Result<Vec<logistics_tracking_event::Model>, AppError> {
        // 运单不存在 → 404；存在但归属不可见 → 403（不降级为空数组，避免把越权
        // 探测伪装成"这单没有轨迹"）
        let waybill = WaybillEntity::find_by_id(waybill_id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found("运单不存在"))?;
        self.ensure_waybill_visible(&waybill, ctx).await?;

        let events = logistics_tracking_event::Entity::find()
            .filter(logistics_tracking_event::Column::WaybillId.eq(waybill_id))
            .order_by_asc(logistics_tracking_event::Column::EventTime)
            .all(&*self.db)
            .await?;
        Ok(events)
    }

    /// V15 P1 batch-19 缺陷 23.4.3：计算运费（取重量/体积/距离计算的最大值）
    ///
    /// 本方法会回写 `freight_fee`，属写操作，归属门必须先于任何写入。
    pub async fn calculate_freight(
        &self,
        waybill_id: i32,
        ctx: &DataScopeContext,
    ) -> Result<Decimal, AppError> {
        let waybill = WaybillEntity::find_by_id(waybill_id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found("运单不存在"))?;
        self.ensure_waybill_visible(&waybill, ctx).await?;

        let rate = waybill.freight_rate.unwrap_or(Decimal::ZERO);
        let weight_cost = waybill.total_weight.unwrap_or(Decimal::ZERO) * rate;
        let volume_cost = waybill.total_volume.unwrap_or(Decimal::ZERO) * rate;
        let distance_rate = rate / Decimal::from(1000);
        let distance_cost = waybill.distance_km.unwrap_or(Decimal::ZERO) * distance_rate;

        let freight = [weight_cost, volume_cost, distance_cost]
            .into_iter()
            .max()
            .unwrap_or(Decimal::ZERO);

        let mut active: logistics_waybill::ActiveModel = waybill.into();
        active.freight_fee = Set(Some(freight));
        active.updated_at = Set(Utc::now());
        active.update(&*self.db).await?;

        Ok(freight)
    }
}
