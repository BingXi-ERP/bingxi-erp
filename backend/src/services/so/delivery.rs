//! 销售发货服务（facade， D10-3 拆分）
//!
//! 本文件为 facade 入口，仅保留 DTO + `validate_dye_lot_consistency` + 小 impl 块
//! （订单号生成、发货记录查询、手动创建发货单）+ 单元测试。
//! 业务实现已按职责拆分到 `delivery_ops/` 子模块（与 `delivery` 同为 `crate::services::so` 下兄弟模块）：
//! - `delivery_ops::ship`：发货管理（ship_order 及 15 个辅助方法，原 L126-694）
//! - `delivery_ops::inventory`：库存辅助（check_inventory/reduce_inventory_four_dim/release_reservations，原 L747-1082）
//! - `delivery_ops::cancel`：取消发货（cancel_delivery 及 3 个辅助方法，原 L1084-1320）
//! - `delivery_ops::export`：CSV 导出（export_orders_to_csv 及 2 个辅助方法，原 L1322-1443）
//! - `delivery_ops::types`：内部聚合辅助 struct（ShipOrderContext/ShipmentItemsResult/ShipPostCommitContext）
//!
//! 设计要点（与拆分前一致）：
//! - 包含销售订单的发货、库存扣减/释放等
//! - `check_inventory`、`reduce_inventory_four_dim`、`release_reservations`
//!   这些方法与发货/库存操作紧密相关，统一在 delivery_ops::inventory 中实现
//!
//! 拆分兼容性：
//! - 外部 handler 通过 `crate::services::so::delivery::ShipOrderRequest` 引用，路径不变
//! - `SalesService` struct 定义在 `crate::services::so::order`，impl 块分散到 delivery_ops 子模块
//! - impl 块分散在 delivery_ops 子模块，Rust 允许同一 crate 多文件多 impl 块

use crate::middleware::audit_context::set_audit_doc_no;
use crate::models::status::sales_delivery as delivery_status;
use crate::models::status::sales_order as so_status;
use crate::models::{sales_delivery, sales_delivery_item, sales_order};
use crate::utils::error::AppError;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QuerySelect, Set, TransactionTrait,
};
use serde::Deserialize;
use validator::Validate;

use super::order::SalesService;

// =====================================================
// 发货请求 DTO
// =====================================================

#[derive(Debug, Validate, Deserialize)]
pub struct ShipOrderRequest {
    #[validate(range(min = 1, message = "订单ID必须大于0"))]
    pub order_id: i32,
    #[validate(length(max = 50, message = "仓库编号长度不能超过50个字符"))]
    pub warehouse_code: String,
    pub items: Vec<ShipOrderItemRequest>,
    #[validate(length(max = 500, message = "备注长度不能超过500个字符"))]
    pub remarks: Option<String>,
    /// 发货日期（可选；缺省时按发货当日 `Utc::now().date_naive()` 落库，
    /// 与 sales_deliveries.delivery_date 列同口径）
    pub delivery_date: Option<chrono::NaiveDate>,
}

#[derive(Debug, Validate, Deserialize)]
pub struct ShipOrderItemRequest {
    /// 产品 ID（款号维度：products.id，款号编码为 products.code）
    pub product_id: i32,
    pub quantity: Decimal,
    /// 批次号 —— 出库四维扣减必填（缺失报业务错误，不做兜底）
    #[validate(length(max = 50, message = "批次号长度不能超过50个字符"))]
    pub batch_no: Option<String>,
    //   T-P1-5：缸号同订单校验支持字段
    // 依据：.monkeycode/docs/research/fabric-industry-research.md §2.3 约束 5 - 同一订单同面料必须使用相同缸号
    /// 色号 —— 出库四维扣减必填（缺失报业务错误，不做兜底）
    #[validate(length(max = 50, message = "色号长度不能超过50个字符"))]
    pub color_no: Option<String>,
    /// 缸号 —— 出库四维扣减必填；仅当该缸数量不足时才允许显式跨缸回退
    #[validate(length(max = 50, message = "缸号长度不能超过50个字符"))]
    pub dye_lot_no: Option<String>,
    /// 染色匹号 —— 出库对染色布强制四维（缸/色/批/匹，用户 2026-10-02 纠正口径）必填；
    /// 白坯布（色号为空）免填；serde 层保持 Option（白坯合法），必填判定在
    /// fabric_class::normalize_outbound_piece_no（经 require_outbound_dimensions）
    pub piece_no: Option<String>,
    /// 锁定的库存行 ID（inventory_stocks.id，可选）：携带时四维扣减候选限定为该行，
    /// 并校验该行产品/仓库/色号/批次与发货一致，避免跨行乱扣；缺省保持原候选逻辑
    pub stock_id: Option<i32>,
}

// =====================================================
// 销售订单服务 impl 块
// =====================================================

///   T-P1-5：缸号同订单校验
/// 缸号一致性提示：校验发货明细的缸号使用情况
/// 业务规则：同缸面料优先、同缸出完后允许使用其他缸面料继续供货；
/// 同一产品出现多个缸号时记录警告日志（提示裁床分缸裁剪避免色差），不阻断发货；
/// 缸号均为空视为未指定，跳过校验
pub fn validate_dye_lot_consistency(items: &[ShipOrderItemRequest]) -> Result<(), AppError> {
    use std::collections::HashMap;

    // 按 product_id 分组收集缸号集合
    let mut product_dye_lots: HashMap<i32, std::collections::HashSet<String>> = HashMap::new();
    for item in items {
        if let Some(dye_lot_no) = &item.dye_lot_no {
            if !dye_lot_no.is_empty() {
                product_dye_lots
                    .entry(item.product_id)
                    .or_default()
                    .insert(dye_lot_no.clone());
            }
        }
    }

    // 同产品多缸号：记录警告日志（不阻断发货）
    for (product_id, dye_lots) in &product_dye_lots {
        if dye_lots.len() > 1 {
            let dye_lot_list: Vec<String> = dye_lots.iter().cloned().collect();
            tracing::warn!(
                product_id = %product_id,
                dye_lots = %dye_lot_list.join("/"),
                "同一订单同产品使用多个缸号，裁床请分缸裁剪避免色差"
            );
        }
    }

    Ok(())
}

impl SalesService {
    /// 获取订单发货记录
    pub async fn get_order_deliveries(
        &self,
        order_id: i32,
    ) -> Result<Vec<sales_delivery::Model>, AppError> {
        let deliveries = sales_delivery::Entity::find()
            .filter(sales_delivery::Column::OrderId.eq(order_id))
            .all(&*self.db)
            .await?;
        Ok(deliveries)
    }

    /// 订单下全部发货明细：按 delivery_id 分组，供发货记录接口一次性附带到各发货单上。
    /// 单条查询按 delivery_id 集合下推，不做逐行回查（避免 N+1）。
    pub async fn get_order_delivery_items(
        &self,
        order_id: i32,
    ) -> Result<std::collections::HashMap<i32, Vec<sales_delivery_item::Model>>, AppError> {
        use sea_orm::QueryOrder;
        let delivery_ids: Vec<i32> = sales_delivery::Entity::find()
            .filter(sales_delivery::Column::OrderId.eq(order_id))
            .select_only()
            .column(sales_delivery::Column::Id)
            .into_tuple::<i32>()
            .all(&*self.db)
            .await?;
        if delivery_ids.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        let items = sales_delivery_item::Entity::find()
            .filter(sales_delivery_item::Column::DeliveryId.is_in(delivery_ids))
            .order_by(sales_delivery_item::Column::Id, sea_orm::Order::Asc)
            .all(&*self.db)
            .await?;
        let mut grouped: std::collections::HashMap<i32, Vec<sales_delivery_item::Model>> =
            std::collections::HashMap::new();
        for item in items {
            grouped.entry(item.delivery_id).or_default().push(item);
        }
        Ok(grouped)
    }

    /// 创建发货单（手动创建）。
    /// 调用方 handlers/sales_order_handler.rs 的 create_delivery（POST /sales/orders/{id}/deliveries）。
    /// 入参 order_id 销售订单主键、warehouse_id 出库仓库主键、user_id 建单人。
    /// 出库状态门与 delivery_ops::ship 的 load_ship_order_context 同口径同词表：
    /// 仅 sales_order 的 approved 与 partial_shipped 可出库——未审批单在此落发货单等于
    /// 绕过审批链直接产生出库凭据，partial_shipped 必须放行否则补发被误拒。
    /// 被拒只回可外显业务错（文案是本应告知用户的业务规则，不含状态实值与内部 ID），
    /// 且不写 sales_deliveries 行、不动 inventory_stocks 三列。
    /// 存什么与存哪里 sales_deliveries 一行：delivery_no（DN 单号）、order_id、
    /// customer_id（取自订单本身）、warehouse_id、delivery_date、status=pending、
    /// total_quantity/total_amount 置 0、created_by 与建单时间戳。
    pub async fn create_delivery(
        &self,
        order_id: i32,
        warehouse_id: i32,
        user_id: i32,
    ) -> Result<sales_delivery::Model, AppError> {
        // P1 3-8 修复（）：包裹事务，确保单号生成的 advisory_xact_lock
        // 与 INSERT 在同一事务内，锁覆盖完整临界区
        let txn = (*self.db).begin().await?;
        // customer_id 必须来自订单本身：硬编码 0 会让发货单脱离客户归属，破坏按客户维度统计
        let order = sales_order::Entity::find_by_id(order_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("销售订单不存在"))?;
        if order.status != so_status::APPROVED && order.status != so_status::PARTIAL_SHIPPED {
            txn.rollback().await?;
            return Err(AppError::business_displayable(
                "仅已审批或部分发货的订单可出库，请确认订单状态后重试",
            ));
        }
        let delivery = sales_delivery::ActiveModel {
            currency: sea_orm::ActiveValue::Set(order.currency.clone()),
            id: Default::default(),
            // P1 3-8 修复（）：改用 DocumentNumberGenerator 保证并发唯一性
            delivery_no: Set(
                crate::utils::number_generator::DocumentNumberGenerator::generate_no_with_txn(
                    &txn,
                    "DN",
                    sales_delivery::Entity,
                    sales_delivery::Column::DeliveryNo,
                )
                .await?,
            ),
            order_id: Set(order_id),
            customer_id: Set(order.customer_id),
            warehouse_id: Set(warehouse_id),
            delivery_date: Set(chrono::Utc::now().date_naive()),
            status: Set(delivery_status::PENDING.to_string()),
            total_quantity: Set(Decimal::ZERO),
            total_amount: Set(Decimal::ZERO),
            remarks: Set(None),
            created_by: Set(user_id),
            created_at: Set(chrono::Utc::now()),
            updated_at: Set(chrono::Utc::now()),
            delivered_at: Set(None),
            signed_by: Set(None),
            signed_at: Set(None),
        };
        let delivery = delivery.insert(&txn).await?;
        txn.commit().await?;
        Ok(delivery)
    }

    /// 送货单签收（记录客户签收事实）。
    /// 调用方 handlers/sales_order_handler.rs 的 sign_delivery
    /// （POST /sales/orders/{id}/deliveries/{delivery_id}/sign）。
    /// 入参 order_id 路径订单主键、delivery_id 送货单主键、user_id 签收经办人。
    /// 前置：行级归属门（assert_order_ownership）与路径一致性校验在 handler 层完成，
    /// 本方法只管业务态门与事实落库。
    /// 业务门：仅 status=shipped 且未签收的送货单可签收——pending 单货未出库无从签收，
    /// cancelled 单已冲销不可再签；重复签收拒绝（signed_at 非空即已签）。
    /// 存什么与存哪里：sales_deliveries 同行的 delivered_at（首次签收时记送达时刻，
    /// 已有值不覆盖）、signed_by（签收经办人 users.id）、signed_at（签收时刻）三列，
    /// 状态列不动——签收是事实登记不是状态跃迁，状态机口径另案裁定。
    /// 审计定位维度：doc_no 取本行 delivery_no，与 cancel 同为单点审计快照。
    pub async fn sign_delivery(
        &self,
        order_id: i32,
        delivery_id: i32,
        user_id: i32,
    ) -> Result<sales_delivery::Model, AppError> {
        let txn = (*self.db).begin().await?;

        // 行锁读，串行化并发签收与取消签收竞态
        let delivery = sales_delivery::Entity::find_by_id(delivery_id)
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found("发货单不存在"))?;
        if delivery.order_id != order_id {
            // 路径与行不符按不存在回（与 handler 归属门同口径，防错配探测）
            return Err(AppError::not_found("发货单不存在"));
        }
        if delivery.status != delivery_status::SHIPPED {
            txn.rollback().await?;
            return Err(AppError::business_displayable(
                "仅已发货的送货单可签收，请确认送货单已出库发货",
            ));
        }
        if delivery.signed_at.is_some() {
            txn.rollback().await?;
            return Err(AppError::business_displayable(
                "该送货单已签收，不可重复签收",
            ));
        }

        let now = chrono::Utc::now();
        set_audit_doc_no(Some(delivery.delivery_no.clone()));

        let mut delivery_active: sales_delivery::ActiveModel = delivery.into();
        delivery_active.delivered_at = Set(Some(now));
        delivery_active.signed_by = Set(Some(user_id));
        delivery_active.signed_at = Set(Some(now));
        delivery_active.updated_at = Set(now);

        let updated_delivery =
            crate::services::audit_log_service::AuditLogService::update_with_audit(
                &txn,
                "auto_audit",
                delivery_active,
                Some(user_id),
            )
            .await?;
        txn.commit().await?;
        Ok(updated_delivery)
    }
}
