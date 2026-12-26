//! 生产订单-完成与库存联动子模块（production_order_ops/completion）
//!
//!  D10-2 拆分：从原 `production_order_service.rs` L626-1243 迁移。
//! 包含 20 个完成生产订单相关方法：
//! - check_capacity_for_scheduling（`pub(crate)` &self，被 crud 子模块 update_status 跨 impl 块调用）
//! - apply_status_update_with_audit（`pub(crate)` associated fn，被 crud 子模块 update_status 跨 impl 块调用）
//! - lock_and_validate_order_for_completion_txn / build_completed_active_model / publish_pending_events（私有 associated fn）
//! - record_production_cost（私有 &self）
//! - complete_production_order（`pub(crate)` &self，被 crud 子模块 update_status 跨 impl 块调用）
//! - handle_production_completion_inventory_txn / fetch_default_warehouse_txn / deduct_raw_materials_txn（私有 associated fn）
//! - collect_for_order 聚合、load_yarn_codes / load_yarn_stock_rows / take_stock_row（私有 associated fn）
//! - calculate_deduct_qty / record_production_consumption（私有 associated fn）
//! - increase_finished_goods_txn / update_existing_finished_stock_txn / create_new_finished_stock_txn（私有 associated fn）
//! - record_production_output_txn（私有 associated fn）
//!
//! 业务规则：
//! - COMPLETED 状态变更在事务内执行（状态变更 + 库存联动），任一失败回滚全部
//! - 纱线扣减逐行取自流转卡投纱明细（绝对投入量），加 FOR UPDATE 行锁防止并发丢失更新
//! - 投纱为空显式拒绝完工，不做无来源的静默放行
//! - 成品入库按克重/幅宽换算 kg，加 FOR UPDATE 行锁防止并发丢失更新
//! - 库存流水事件收集后由 commit 成功后统一 publish，避免事务回滚时幻事件
//! - 排产状态变更走产能负荷校验（load_rate > 100 阻塞，> 80 warn）
//! - 成本归集失败仅 warn 不传播，保持原逻辑

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QuerySelect, Set, TransactionTrait};

use crate::models::flow_card_material::{Model as FlowCardMaterialModel, UNIT_KG, UNIT_METER};
use crate::models::inventory_stock::Entity as InventoryStockEntity;
use crate::models::product::Entity as ProductEntity;
use crate::models::production_flow_card::Model as FlowCardModel;
use crate::models::production_order::{
    ActiveModel, Entity as ProductionOrderEntity, Model as ProductionOrderModel,
};
use crate::models::status::purchase_inventory::inventory_stock_grade;
use crate::models::warehouse::Entity as WarehouseEntity;
use crate::services::event_bus::{BusinessEvent, EVENT_BUS};
use crate::services::flow_card_material_service::FlowCardMaterialService;
use crate::utils::error::AppError;

use super::types::ProductionOutputRecord;
use crate::services::production_order_service::ProductionOrderService;

/// 纱线库存行的定位键：仓库 × 纱线 × 批次 × 色号 × 等级。
/// 缸号不进键里，因为投纱行允许未采集缸号；未采集时靠"该键下只剩一行"保证唯一命中，
/// 剩下多行则显式拒绝，批次与缸维度不能在命中后被折平。
type YarnStockLocator = (i32, i32, String, String, String);

impl ProductionOrderService {
    /// 排产状态变更时进行产能负荷校验（  复审 B-P2-5 修复：原 update_status 直接更新状态，；未校验工作中心产能负荷，导致超载工作中心仍可排产。）
    pub(crate) async fn check_capacity_for_scheduling(
        &self,
        model: &ProductionOrderModel,
        order_id: i32,
        status: &str,
    ) -> Result<(), AppError> {
        if status != crate::models::status::production::PRODUCTION_SCHEDULED {
            return Ok(());
        }
        let Some(work_center_id) = model.work_center_id else {
            return Ok(());
        };
        let capacity_service =
            crate::services::capacity_service::CapacityService::new(self.db.clone());
        let analysis = capacity_service
            .load_analysis(crate::models::dto::capacity_dto::LoadAnalysisQuery {
                date_from: model.planned_start_date,
                date_to: model.planned_end_date,
                work_center_id: Some(work_center_id),
            })
            .await?;
        // 检查目标工作中心的负荷率（load_rate > 100 视为超载）
        if let Some(item) = analysis.iter().find(|i| i.work_center_id == work_center_id) {
            if item.load_rate > Decimal::from(100) {
                return Err(AppError::business(format!(
                    "工作中心 {}（{}）当前负荷率 {:.2}% 已超载，无法排产，请调整计划或分配至其他工作中心",
                    item.work_center_name, item.work_center_code, item.load_rate
                )));
            }
            if item.load_rate > Decimal::from(80) {
                tracing::warn!(
                    order_id,
                    work_center_id,
                    load_rate = %item.load_rate,
                    "工作中心负荷率较高（>80%），排产成功但建议关注产能瓶颈"
                );
            }
        }
        Ok(())
    }

    /// 应用状态变更并写入审计日志（生产中状态同时设置实际开始日期）
    pub(crate) async fn apply_status_update_with_audit(
        txn: &sea_orm::DatabaseTransaction,
        model: ProductionOrderModel,
        status: String,
        audit_user_id: i32,
    ) -> Result<ProductionOrderModel, AppError> {
        let mut active_model: ActiveModel = model.into();
        active_model.status = Set(status.clone());
        active_model.updated_at = Set(Utc::now());
        // 如果状态变为生产中，设置实际开始日期
        if status == crate::models::status::production::PRODUCTION_IN_PROGRESS {
            active_model.actual_start_date = Set(Some(chrono::Utc::now().date_naive()));
        }
        // 走 update_with_audit 保留审计追溯
        let updated = crate::services::audit_log_service::AuditLogService::update_with_audit(
            txn,
            super::types::AUDIT_RESOURCE_TYPE,
            active_model,
            Some(audit_user_id),
        )
        .await?;
        Ok(updated)
    }

    /// FOR UPDATE 行锁查询订单并校验状态转换合法性
    async fn lock_and_validate_order_for_completion_txn(
        txn: &sea_orm::DatabaseTransaction,
        id: i32,
    ) -> Result<ProductionOrderModel, AppError> {
        let model = ProductionOrderEntity::find_by_id(id)
            .lock_exclusive()
            .one(txn)
            .await?
            .ok_or_else(|| AppError::not_found("生产订单不存在"))?;
        Self::validate_status_transition(
            &model.status,
            crate::models::status::common::STATUS_COMPLETED,
        )?;
        Ok(model)
    }

    /// 构造完成状态 ActiveModel（状态 + 完工日期 + 实际数量）
    fn build_completed_active_model(
        model: ProductionOrderModel,
        actual_quantity: Option<Decimal>,
    ) -> ActiveModel {
        let mut active_model: ActiveModel = model.into();
        active_model.status = Set(crate::models::status::common::STATUS_COMPLETED.to_string());
        active_model.actual_end_date = Set(Some(chrono::Utc::now().date_naive()));
        active_model.updated_at = Set(Utc::now());
        if let Some(qty) = actual_quantity {
            active_model.actual_quantity = Set(Some(qty));
        }
        active_model
    }

    /// commit 成功后统一发布库存流水事件，避免事务回滚时幻事件
    fn publish_pending_events(pending_events: Vec<BusinessEvent>) {
        for ev in pending_events {
            EVENT_BUS.publish(ev);
        }
    }

    /// 生产订单成本归集（失败接入 event_retry 重试机制）
    /// batch-04/05 P3: 接入 EventRetryService，失败时自动重试而非仅 warn
    async fn record_production_cost(&self, updated: &ProductionOrderModel) {
        let cost_service =
            crate::services::cost_collection_service::CostCollectionService::new(self.db.clone());
        let product = ProductEntity::find_by_id(updated.product_id)
            .one(&*self.db)
            .await
            .ok()
            .flatten();
        let cost_price = product
            .as_ref()
            .and_then(|p| p.cost_price)
            .unwrap_or(Decimal::ZERO);
        let actual_qty = updated.actual_quantity.unwrap_or(updated.planned_quantity);
        let total_material_cost = cost_price * actual_qty;
        let cost_req = crate::services::cost_collection_service::CreateCostCollectionRequest {
            collection_date: chrono::Utc::now().date_naive(),
            cost_object_type: Some("production_order".to_string()),
            cost_object_id: Some(updated.id),
            cost_object_no: Some(updated.order_no.clone()),
            batch_no: Some(updated.batch_no.clone()),
            color_no: Some(updated.color_no.clone()),
            dye_lot_no: Some(updated.dye_lot_no.clone()),
            workshop: None,
            direct_material: total_material_cost,
            direct_labor: Decimal::ZERO,
            manufacturing_overhead: Decimal::ZERO,
            processing_fee: Decimal::ZERO,
            dyeing_fee: Decimal::ZERO,
            output_quantity_meters: Some(actual_qty),
            output_quantity_kg: None,
        };
        if let Err(e) = cost_service.create(cost_req, updated.created_by).await {
            tracing::warn!(
                order_id = updated.id,
                error = %e,
                "生产订单成本归集失败，尝试重试"
            );

            // batch-04/05 P3: 接入 event_retry 重试机制
            let retry_service =
                crate::services::event_retry_service::EventRetryService::new(self.db.clone());
            let payload = serde_json::json!({
                "order_id": updated.id,
                "order_no": updated.order_no,
                "product_id": updated.product_id,
                "cost_price": cost_price,
                "actual_qty": actual_qty,
            });
            if let Err(retry_err) = retry_service
                .handle_failure(
                    "production_cost_collection",
                    payload,
                    &e.to_string(),
                    &e.to_string(),
                    0,
                )
                .await
            {
                tracing::error!(
                    order_id = updated.id,
                    error = %retry_err,
                    "event_retry 记录失败"
                );
            }
        }
    }

    /// 完成生产订单（事务包裹状态变更 + 库存联动）
    /// （2026-06-28）：原 `update_status` 在 COMPLETED 时先提交状态变更，；然后调用库存联动；如果库存联动失败，状态已变更但库存未扣减导致账实不符。；改为：在事务内更新状态 + 调用库存联动，任一失败回滚全部。；同时给订单查询加 FOR UPDATE 行锁，防止并发完成同一订单。
    pub(crate) async fn complete_production_order(
        &self,
        id: i32,
        actual_quantity: Option<Decimal>,
        user_id: i32,
    ) -> Result<ProductionOrderModel, AppError> {
        let txn = self.db.begin().await?;

        let model = Self::lock_and_validate_order_for_completion_txn(&txn, id).await?;
        let active_model = Self::build_completed_active_model(model, actual_quantity);
        let updated = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &txn,
            super::types::AUDIT_RESOURCE_TYPE,
            active_model,
            Some(user_id),
        )
        .await?;

        // 在同一事务内执行库存联动（含原材料扣减 + 成品入库）
        // P0 5-2 修复：handle_production_completion_inventory_txn 不再在内部 publish 事件，
        // 改为返回收集到的库存流水事件，由本处在 commit 成功后统一 publish，避免事务回滚时幻事件
        let pending_events =
            Self::handle_production_completion_inventory_txn(&txn, &updated).await?;

        txn.commit().await?;

        Self::publish_pending_events(pending_events);
        self.record_production_cost(&updated).await;
        // 生产完成写入业务追溯链（best-effort，失败仅告警不阻塞生产业务）
        crate::services::business_trace_service::BusinessTraceService::new(self.db.clone())
            .record_production_stage(&updated, user_id)
            .await;

        Ok(updated)
    }

    /// 处理生产完成时的库存联动（事务版本）：按流转卡投纱扣减纱线库存、成品按生产数量入库、
    /// 两侧各落一条库存流水（PRODUCTION_CONSUMPTION 与 PRODUCTION_OUTPUT）。
    ///
    /// 接受外部事务参数，所有查询与更新都在同一 `txn` 上执行，本函数不 commit；库存行加
    /// FOR UPDATE 行锁，防止并发完成多张订单时扣减丢失更新。流水事件先收集，由调用方在
    /// commit 成功后统一 publish，避免回滚时产生幻事件。
    /// 拆为 fetch_default_warehouse_txn / deduct_raw_materials_txn / increase_finished_goods_txn。
    async fn handle_production_completion_inventory_txn(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
    ) -> Result<Vec<BusinessEvent>, AppError> {
        // P0 5-2 修复：本函数不 commit 事务（由调用方 complete_production_order commit），
        // 收集 record_transaction_txn 返回的库存流水事件交给调用方，
        // 在 commit 成功后统一 publish，避免事务回滚时幻事件
        let mut pending_events: Vec<BusinessEvent> = Vec::new();

        // 1. 查询默认成品仓库
        let default_warehouse = Self::fetch_default_warehouse_txn(txn).await?;

        // 2. 校验生产数量
        let production_qty = order.actual_quantity.unwrap_or(order.planned_quantity);
        if production_qty.is_zero() {
            return Err(AppError::business_displayable(
                "生产数量为零，无法完成生产；请填写实际生产数量".to_string(),
            ));
        }

        // 3. 按流转卡投纱明细扣减纱线库存（无投纱即拒绝完工，不静默放行）
        pending_events.extend(Self::deduct_raw_materials_txn(txn, order).await?);

        // 4. 增加成品库存
        pending_events.extend(
            Self::increase_finished_goods_txn(txn, order, &default_warehouse, production_qty)
                .await?,
        );

        tracing::info!(
            "生产订单 {} 完成库存联动：成品入库 {}，已扣减原材料库存",
            order.order_no,
            production_qty
        );

        Ok(pending_events)
    }

    /// P2 1-4 修复：查询默认成品仓库（取第一个激活的仓库，从 handle_production_completion_inventory_txn 抽取）
    async fn fetch_default_warehouse_txn(
        txn: &sea_orm::DatabaseTransaction,
    ) -> Result<crate::models::warehouse::Model, AppError> {
        WarehouseEntity::find()
            .filter(crate::models::warehouse::Column::IsActive.eq(true))
            .one(txn)
            .await?
            .ok_or_else(|| {
                AppError::business_displayable(
                    "系统中没有可用仓库，无法完成生产；请先在基础设置中启用仓库",
                )
            })
    }

    /// 扣减纱线库存：扣料来源是该生产订单名下全部流转卡的投纱明细行，
    /// 一投纱行一次扣减并落一条 PRODUCTION_CONSUMPTION 流水。
    ///
    /// 口径：
    /// - 投纱数量是绝对投入量，不乘生产数量——布厂投的是采购来的成品纱线，
    ///   不存在"单耗 × 产量"的展开关系。
    /// - 库存行按 `仓库 × 纱线 × 批次 × 色号 × 等级` 定位；投纱行带缸号时再按缸号收敛到唯一行，
    ///   未带缸号时要求该组维度下只剩一行，多行则显式拒绝，批次与缸维度不能在命中后被折平。
    /// - 加行锁的库存查询在循环外批量完成，避免逐行查询与逐行锁。
    /// - 投纱为空直接拒绝完工，不给无来源的静默放行。
    async fn deduct_raw_materials_txn(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
    ) -> Result<Vec<BusinessEvent>, AppError> {
        use crate::services::inventory_stock_service::InventoryStockService;

        let inputs = FlowCardMaterialService::collect_for_order(txn, order.id).await?;

        if inputs.is_empty() {
            return Err(AppError::business_displayable(format!(
                "生产订单 {} 没有流转卡投纱明细，无法完成生产；请先为该订单的流转卡登记投纱",
                order.order_no
            )));
        }

        let yarn_codes = Self::load_yarn_codes(txn, &inputs).await?;
        let mut stock_index = Self::load_yarn_stock_rows(txn, &inputs).await?;

        let mut pending_events: Vec<BusinessEvent> = Vec::new();

        for (card, material) in &inputs {
            let code = yarn_codes.get(&material.material_id).ok_or_else(|| {
                AppError::business(format!(
                    "投纱明细引用的纱线产品 ID {} 不存在，无法定位库存行",
                    material.material_id
                ))
            })?;

            let locator = (
                material.warehouse_id,
                material.material_id,
                material.batch_no.clone(),
                material.color_no.clone(),
                material.grade.clone(),
            );

            let candidates = stock_index.get_mut(&locator).ok_or_else(|| {
                AppError::business(format!(
                    "纱线 {} 批次 {} 色号 {} 等级 {} 在仓库 ID {} 中没有库存行，无法扣减",
                    code,
                    material.batch_no,
                    material.color_no,
                    material.grade,
                    material.warehouse_id
                ))
            })?;

            let stock = Self::take_stock_row(candidates, material, code)?;
            let before_meters = stock.quantity_meters;
            let before_kg = stock.quantity_kg;

            let (deducted_meters, deducted_kg, after_meters, after_kg) =
                Self::calculate_deduct_qty(code, material, before_meters, before_kg)?;

            let updated = InventoryStockService::update_stock_quantity_with_optimistic_lock_txn(
                txn,
                stock.id,
                after_meters,
                after_kg,
                stock.version,
            )
            .await?;

            tracing::info!(
                order_no = %order.order_no,
                flow_card_no = %card.card_no,
                material_code = %code,
                batch_no = %material.batch_no,
                unit = %material.unit,
                deducted_meters = %deducted_meters,
                deducted_kg = %deducted_kg,
                "流转卡投纱扣减纱线库存（deduct_raw_materials_txn）"
            );

            if let Some(event) = Self::record_production_consumption(
                txn,
                order,
                card,
                &stock,
                deducted_meters,
                deducted_kg,
                after_meters,
                after_kg,
            )
            .await?
            {
                pending_events.push(event);
            }

            stock_index.entry(locator).or_default().push(updated);
        }

        Ok(pending_events)
    }

    /// 批量取投纱行引用的纱线编号：拒绝文案与流水都要落到纱的编号，不能只报产品 ID。
    async fn load_yarn_codes(
        txn: &sea_orm::DatabaseTransaction,
        inputs: &[(FlowCardModel, FlowCardMaterialModel)],
    ) -> Result<std::collections::HashMap<i32, String>, AppError> {
        let mut material_ids: Vec<i32> = inputs.iter().map(|(_, m)| m.material_id).collect();
        material_ids.sort_unstable();
        material_ids.dedup();

        let products = ProductEntity::find()
            .filter(crate::models::product::Column::Id.is_in(material_ids))
            .all(txn)
            .await?;

        Ok(products.into_iter().map(|p| (p.id, p.code)).collect())
    }

    /// 循环外批量加锁装载纱线库存行，并按定位键聚成候选组：同键多行即同批多缸。
    async fn load_yarn_stock_rows(
        txn: &sea_orm::DatabaseTransaction,
        inputs: &[(FlowCardModel, FlowCardMaterialModel)],
    ) -> Result<
        std::collections::HashMap<YarnStockLocator, Vec<crate::models::inventory_stock::Model>>,
        AppError,
    > {
        let mut warehouse_ids: Vec<i32> = inputs.iter().map(|(_, m)| m.warehouse_id).collect();
        warehouse_ids.sort_unstable();
        warehouse_ids.dedup();

        let mut material_ids: Vec<i32> = inputs.iter().map(|(_, m)| m.material_id).collect();
        material_ids.sort_unstable();
        material_ids.dedup();

        let rows = InventoryStockEntity::find()
            .filter(crate::models::inventory_stock::Column::WarehouseId.is_in(warehouse_ids))
            .filter(crate::models::inventory_stock::Column::ProductId.is_in(material_ids))
            .lock_exclusive()
            .all(txn)
            .await?;

        let mut index: std::collections::HashMap<YarnStockLocator, Vec<_>> =
            std::collections::HashMap::new();
        for row in rows {
            index
                .entry((
                    row.warehouse_id,
                    row.product_id,
                    row.batch_no.clone(),
                    row.color_no.clone(),
                    row.grade.clone(),
                ))
                .or_default()
                .push(row);
        }

        Ok(index)
    }

    /// 从同一组定位键的候选行里取走唯一命中的一行：带缸号按缸号收敛，不带缸号要求只剩一行。
    fn take_stock_row(
        candidates: &mut Vec<crate::models::inventory_stock::Model>,
        material: &FlowCardMaterialModel,
        code: &str,
    ) -> Result<crate::models::inventory_stock::Model, AppError> {
        if let Some(dye_lot_no) = material.dye_lot_no.as_deref() {
            let position = candidates
                .iter()
                .position(|s| s.dye_lot_no.as_deref() == Some(dye_lot_no));
            return match position {
                Some(index) => Ok(candidates.remove(index)),
                None => Err(AppError::business(format!(
                    "纱线 {} 批次 {} 色号 {} 等级 {} 的库存中没有缸号 {}，无法扣减",
                    code, material.batch_no, material.color_no, material.grade, dye_lot_no
                ))),
            };
        }

        if candidates.len() == 1 {
            Ok(candidates.remove(0))
        } else {
            Err(AppError::business(format!(
                "纱线 {} 批次 {} 色号 {} 等级 {} 在同一仓库有 {} 个缸，投纱行必须登记缸号才能扣减",
                code,
                material.batch_no,
                material.color_no,
                material.grade,
                candidates.len()
            )))
        }
    }

    /// 按投纱单位落在对应计量列扣减：kg 扣公斤列，m 扣米数列；另一列按被命中库存行自身的
    /// 米公斤比值等比随行，不借用其它批次的比值，也不做跨单位折算。
    /// 返回（本次扣掉的米数，本次扣掉的公斤数，扣后米数，扣后公斤数）。
    fn calculate_deduct_qty(
        code: &str,
        material: &FlowCardMaterialModel,
        before_meters: Decimal,
        before_kg: Decimal,
    ) -> Result<(Decimal, Decimal, Decimal, Decimal), AppError> {
        let qty = material.quantity;

        if material.unit == UNIT_KG {
            if before_kg < qty {
                return Err(AppError::business(format!(
                    "纱线 {} 批次 {} 的公斤库存不足，本次投入 {}，当前库存 {}",
                    code, material.batch_no, qty, before_kg
                )));
            }

            let after_kg = before_kg - qty;
            let after_meters = if before_kg > Decimal::ZERO {
                (before_meters * after_kg / before_kg).round_dp(4)
            } else {
                before_meters
            };

            Ok((Decimal::ZERO, qty, after_meters, after_kg))
        } else if material.unit == UNIT_METER {
            if before_meters < qty {
                return Err(AppError::business(format!(
                    "纱线 {} 批次 {} 的米数库存不足，本次投入 {}，当前库存 {}",
                    code, material.batch_no, qty, before_meters
                )));
            }

            let after_meters = before_meters - qty;
            let after_kg = if before_meters > Decimal::ZERO {
                (before_kg * after_meters / before_meters).round_dp(4)
            } else {
                before_kg
            };

            Ok((qty, Decimal::ZERO, after_meters, after_kg))
        } else {
            Err(AppError::business(format!(
                "纱线 {} 批次 {} 的投纱单位 {} 不在允许取值内，无法扣减",
                code, material.batch_no, material.unit
            )))
        }
    }

    /// 落一条 PRODUCTION_CONSUMPTION 流水：批次、色号、缸号、等级四项定位维度取自本次实际
    /// 命中的库存行，扣减量按米与公斤两列分别记账。
    async fn record_production_consumption(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
        card: &FlowCardModel,
        stock: &crate::models::inventory_stock::Model,
        deducted_meters: Decimal,
        deducted_kg: Decimal,
        after_meters: Decimal,
        after_kg: Decimal,
    ) -> Result<Option<BusinessEvent>, AppError> {
        use crate::services::inventory_stock_query::RecordTransactionArgs;
        use crate::services::inventory_stock_service::InventoryStockService;

        let (_, txn_event) = InventoryStockService::record_transaction_txn(
            txn,
            RecordTransactionArgs {
                transaction_type: "PRODUCTION_CONSUMPTION".to_string(),
                product_id: stock.product_id,
                warehouse_id: stock.warehouse_id,
                batch_no: stock.batch_no.clone(),
                color_no: stock.color_no.clone(),
                dye_lot_no: stock.dye_lot_no.clone(),
                grade: stock.grade.clone(),
                quantity_meters: deducted_meters,
                quantity_kg: deducted_kg,
                source_bill_type: Some("production_order".to_string()),
                source_bill_no: Some(order.order_no.clone()),
                source_bill_id: Some(i64::from(order.id)),
                quantity_before_meters: Some(stock.quantity_meters),
                quantity_before_kg: Some(stock.quantity_kg),
                quantity_after_meters: Some(after_meters),
                quantity_after_kg: Some(after_kg),
                notes: Some(format!(
                    "生产消耗 - 订单 {} 流转卡 {} 纱批次 {}",
                    order.order_no, card.card_no, stock.batch_no
                )),
                created_by: Some(order.created_by),
            },
        )
        .await?;

        Ok(txn_event)
    }

    /// P2 1-4 修复：增加成品库存（从 handle_production_completion_inventory_txn 抽取）
    /// 查询成品产品信息（克重/幅宽），在默认仓库更新或创建库存记录，记录 PRODUCTION_OUTPUT 流水；（2026-06-28）：加 FOR UPDATE 行锁，防止并发入库丢失更新
    async fn increase_finished_goods_txn(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
        default_warehouse: &crate::models::warehouse::Model,
        production_qty: Decimal,
    ) -> Result<Vec<BusinessEvent>, AppError> {
        let mut pending_events: Vec<BusinessEvent> = Vec::new();

        let product = ProductEntity::find_by_id(order.product_id)
            .one(txn)
            .await?
            .ok_or_else(|| AppError::business(format!("产品ID {} 不存在", order.product_id)))?;

        // （2026-06-28）：加 FOR UPDATE 行锁，防止并发入库丢失更新
        let existing_stock = InventoryStockEntity::find()
            .filter(crate::models::inventory_stock::Column::ProductId.eq(order.product_id))
            .filter(crate::models::inventory_stock::Column::WarehouseId.eq(default_warehouse.id))
            .lock_exclusive()
            .one(txn)
            .await?;

        let txn_event = match existing_stock {
            Some(stock_record) => {
                Self::update_existing_finished_stock_txn(
                    txn,
                    order,
                    default_warehouse,
                    &product,
                    stock_record,
                    production_qty,
                )
                .await?
            }
            None => {
                Self::create_new_finished_stock_txn(
                    txn,
                    order,
                    default_warehouse,
                    &product,
                    production_qty,
                )
                .await?
            }
        };

        if let Some(ev) = txn_event {
            pending_events.push(ev);
        }

        Ok(pending_events)
    }

    /// P0-D08 拆分：更新已有成品库存并记录 PRODUCTION_OUTPUT 流水
    async fn update_existing_finished_stock_txn(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
        default_warehouse: &crate::models::warehouse::Model,
        product: &crate::models::product::Model,
        stock_record: crate::models::inventory_stock::Model,
        production_qty: Decimal,
    ) -> Result<Option<BusinessEvent>, AppError> {
        use crate::services::inventory_stock_service::InventoryStockService;

        let qty_before_meters = stock_record.quantity_meters;
        let qty_before_kg = stock_record.quantity_kg;
        let qty_after_meters = qty_before_meters + production_qty;

        let added_kg = if let (Some(gw), Some(w)) = (product.gram_weight, product.width) {
            production_qty * gw * w / Decimal::new(100000, 0)
        } else {
            Decimal::ZERO
        };
        let qty_after_kg = qty_before_kg + added_kg;

        InventoryStockService::update_stock_quantity_with_optimistic_lock_txn(
            txn,
            stock_record.id,
            qty_after_meters,
            qty_after_kg,
            stock_record.version,
        )
        .await?;

        let record = ProductionOutputRecord {
            batch_no: stock_record.batch_no.clone(),
            color_no: stock_record.color_no.clone(),
            dye_lot_no: stock_record.dye_lot_no.clone(),
            grade: stock_record.grade.clone(),
            added_kg,
            qty_before_meters,
            qty_before_kg,
            qty_after_meters,
            qty_after_kg,
        };

        Self::record_production_output_txn(txn, order, default_warehouse, production_qty, record)
            .await
    }

    /// P0-D08 拆分：创建新成品库存记录并记录 PRODUCTION_OUTPUT 流水
    async fn create_new_finished_stock_txn(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
        default_warehouse: &crate::models::warehouse::Model,
        product: &crate::models::product::Model,
        production_qty: Decimal,
    ) -> Result<Option<BusinessEvent>, AppError> {
        use crate::services::inventory_stock_service::{
            CreateStockFabricArgs, InventoryStockService,
        };
        let kg = if let (Some(gw), Some(w)) = (product.gram_weight, product.width) {
            production_qty * gw * w / Decimal::new(100000, 0)
        } else {
            Decimal::ZERO
        };

        //   修复 F-P0-1：从订单获取缸号/色号/批号，替代原 "DEFAULT" 硬编码
        let new_stock = InventoryStockService::create_stock_fabric_txn(
            txn,
            CreateStockFabricArgs {
                warehouse_id: default_warehouse.id,
                product_id: order.product_id,
                batch_no: order.batch_no.clone(),
                color_no: order.color_no.clone(),
                dye_lot_no: Some(order.dye_lot_no.clone()),
                grade: inventory_stock_grade::FIRST.to_string(),
                quantity_meters: production_qty,
                quantity_kg: kg,
                gram_weight: product.gram_weight,
                width: product.width,
                location_id: None,
                shelf_no: None,
                layer_no: None,
                created_by: None,
                bin_location: None,
                piece_no: None,
            },
        )
        .await?;

        let record = ProductionOutputRecord {
            batch_no: new_stock.batch_no.clone(),
            color_no: new_stock.color_no.clone(),
            dye_lot_no: new_stock.dye_lot_no.clone(),
            grade: new_stock.grade.clone(),
            added_kg: kg,
            qty_before_meters: Decimal::ZERO,
            qty_before_kg: Decimal::ZERO,
            qty_after_meters: production_qty,
            qty_after_kg: kg,
        };

        Self::record_production_output_txn(txn, order, default_warehouse, production_qty, record)
            .await
    }

    /// P0-D08 拆分：记录 PRODUCTION_OUTPUT 库存流水（P0 5-2：返回事件由调用方收集后 commit 后统一 publish）
    async fn record_production_output_txn(
        txn: &sea_orm::DatabaseTransaction,
        order: &ProductionOrderModel,
        default_warehouse: &crate::models::warehouse::Model,
        production_qty: Decimal,
        record: ProductionOutputRecord,
    ) -> Result<Option<BusinessEvent>, AppError> {
        use crate::services::inventory_stock_query::RecordTransactionArgs;
        use crate::services::inventory_stock_service::InventoryStockService;

        let (_, txn_event) = InventoryStockService::record_transaction_txn(
            txn,
            RecordTransactionArgs {
                transaction_type: "PRODUCTION_OUTPUT".to_string(),
                product_id: order.product_id,
                warehouse_id: default_warehouse.id,
                batch_no: record.batch_no,
                color_no: record.color_no,
                dye_lot_no: record.dye_lot_no,
                grade: record.grade,
                quantity_meters: production_qty,
                quantity_kg: record.added_kg,
                source_bill_type: Some("production_order".to_string()),
                source_bill_no: Some(order.order_no.clone()),
                source_bill_id: Some(i64::from(order.id)),
                quantity_before_meters: Some(record.qty_before_meters),
                quantity_before_kg: Some(record.qty_before_kg),
                quantity_after_meters: Some(record.qty_after_meters),
                quantity_after_kg: Some(record.qty_after_kg),
                notes: Some(format!("生产入库 - 订单 {}", order.order_no)),
                created_by: Some(order.created_by),
            },
        )
        .await?;

        Ok(txn_event)
    }
}
