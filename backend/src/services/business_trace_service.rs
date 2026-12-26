use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sea_orm::DatabaseConnection;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, FromQueryResult, JoinType, Order, QueryFilter,
    QueryOrder, QuerySelect, RelationDef, Set,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::models::{
    ar_invoice, business_trace_assist_link, business_trace_chain, business_trace_snapshot,
    customer, inventory_piece, logistics_waybill, product, production_order, purchase_order,
    purchase_receipt, quality_inspection_record, sales_delivery, sales_order, sales_return,
    supplier, voucher, warehouse,
};
use crate::utils::error::AppError;

/// 五维追溯支持的单据类型（单号检索的合法取值，单一事实来源）。
/// match 分派与 TRACE_BILL_KINDS 均引用这些常量，改值时两处同步。
pub const TRACE_BILL_KIND_DELIVERY: &str = "delivery_no";
pub const TRACE_BILL_KIND_PURCHASE: &str = "purchase_no";
pub const TRACE_BILL_KIND_SALES: &str = "sales_no";
pub const TRACE_BILL_KIND_WAYBILL: &str = "waybill_no";
pub const TRACE_BILL_KIND_CUSTOMER: &str = "customer_code";
pub const TRACE_BILL_KIND_PRODUCTION: &str = "production_no";
pub const TRACE_BILL_KIND_QUALITY: &str = "quality_no";
pub const TRACE_BILL_KIND_RETURN: &str = "return_no";
pub const TRACE_BILL_KIND_INVOICE: &str = "invoice_no";
pub const TRACE_BILL_KIND_VOUCHER: &str = "voucher_no";

pub const TRACE_BILL_KINDS: &[&str] = &[
    TRACE_BILL_KIND_DELIVERY,
    TRACE_BILL_KIND_PURCHASE,
    TRACE_BILL_KIND_SALES,
    TRACE_BILL_KIND_WAYBILL,
    TRACE_BILL_KIND_CUSTOMER,
    TRACE_BILL_KIND_PRODUCTION,
    TRACE_BILL_KIND_QUALITY,
    TRACE_BILL_KIND_RETURN,
    TRACE_BILL_KIND_INVOICE,
    TRACE_BILL_KIND_VOUCHER,
];

/// 单据类型合法性判定（纯函数，供属性测试与 resolver 共用）。
pub fn is_valid_trace_bill_kind(kind: &str) -> bool {
    TRACE_BILL_KINDS.contains(&kind)
}

/// 通用业务环节接入追溯链的事实入参（生产/质检/回收）
#[derive(Debug, Clone)]
pub struct CustomStageArgs {
    pub product_id: i32,
    pub batch_no: String,
    pub color_no: String,
    pub dye_lot_no: Option<String>,
    pub grade: String,
    pub quantity_meters: rust_decimal::Decimal,
    pub quantity_kg: rust_decimal::Decimal,
    pub warehouse_id: i32,
    pub supplier_id: Option<i32>,
    pub customer_id: Option<i32>,
    pub workshop_id: Option<i32>,
    pub stage: String,
    pub bill_no: String,
    pub bill_id: i32,
    pub purpose: String,
    pub occurred_at: chrono::DateTime<chrono::Utc>,
    pub process_params: Option<serde_json::Value>,
    pub remarks: Option<String>,
    pub user_id: i32,
}

/// 业务追溯服务
#[derive(Debug, Clone)]
pub struct BusinessTraceService {
    db: Arc<DatabaseConnection>,
}

#[allow(dead_code, reason = "预留")]
impl BusinessTraceService {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    /// 按五维 ID 查询完整追溯链
    pub async fn find_trace_chain_by_five_dimension(
        &self,
        five_dimension_id: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::FiveDimensionId.eq(five_dimension_id))
            .order_by(business_trace_chain::Column::CreatedAt, Order::Asc)
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 按追溯链 ID 查询
    pub async fn find_trace_chain_by_id(
        &self,
        trace_chain_id: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::TraceChainId.eq(trace_chain_id))
            .order_by(business_trace_chain::Column::CreatedAt, Order::Asc)
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 正向追溯：从供应商到客户
    pub async fn forward_trace(
        &self,
        supplier_id: i32,
        batch_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        // 找到所有从该供应商开始的追溯链
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::SupplierId.eq(supplier_id))
            .filter(business_trace_chain::Column::BatchNo.eq(batch_no))
            .filter(business_trace_chain::Column::CurrentStage.eq("PURCHASE_RECEIPT"))
            .order_by(business_trace_chain::Column::CreatedAt, Order::Asc)
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 反向追溯：从客户到供应商
    pub async fn backward_trace(
        &self,
        customer_id: i32,
        batch_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        // 找到所有到该客户的追溯链
        let traces = business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CustomerId.eq(customer_id))
            .filter(business_trace_chain::Column::BatchNo.eq(batch_no))
            .filter(business_trace_chain::Column::CurrentStage.eq("SALES_DELIVERY"))
            .order_by(business_trace_chain::Column::CreatedAt, Order::Desc)
            .all(&*self.db)
            .await?;

        // 完整的反向追溯：递归查询 previous_trace_id
        let mut all_traces = traces;
        let mut trace_ids: Vec<i32> = all_traces.iter().map(|t| t.id).collect();

        while !trace_ids.is_empty() {
            let parent_traces = business_trace_chain::Entity::find()
                .filter(business_trace_chain::Column::PreviousTraceId.is_in(trace_ids.clone()))
                .all(&*self.db)
                .await?;

            if parent_traces.is_empty() {
                break;
            }

            trace_ids = parent_traces.iter().map(|t| t.id).collect();
            all_traces.extend(parent_traces);
        }

        // 按创建时间排序
        all_traces.sort_by_key(|a| a.created_at);

        Ok(all_traces)
    }
}

/// 业务追溯链富化出参：实体全字段 + 单次 LEFT JOIN 富化的名称与匹号。
/// 名称字段一律来自主数据表真实列，禁止 format! 造假名或逐行再查。
#[derive(Debug, Clone, FromQueryResult, Serialize, Deserialize)]
pub struct TraceChainEnrichedRow {
    pub id: i32,
    pub trace_chain_id: String,
    pub five_dimension_id: String,
    pub product_id: i32,
    pub batch_no: String,
    pub color_no: String,
    pub dye_lot_no: Option<String>,
    pub grade: String,
    pub current_stage: String,
    pub current_bill_type: String,
    pub current_bill_no: String,
    pub current_bill_id: i32,
    pub previous_trace_id: Option<i32>,
    pub next_trace_id: Option<i32>,
    pub quantity_meters: Decimal,
    pub quantity_kg: Decimal,
    pub warehouse_id: i32,
    pub supplier_id: Option<i32>,
    pub customer_id: Option<i32>,
    pub workshop_id: Option<i32>,
    pub trace_status: String,
    pub stage_occurred_at: Option<DateTime<Utc>>,
    pub stage_purpose: Option<String>,
    pub process_params: Option<Json>,
    pub remarks: Option<String>,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<i32>,
    pub product_name: Option<String>,
    pub supplier_name: Option<String>,
    pub customer_name: Option<String>,
    pub warehouse_name: Option<String>,
    pub piece_no: Option<String>,
}

impl BusinessTraceService {
    /// 按五维 ID 查询完整追溯链并单次 LEFT JOIN 富化产品/供应商/客户/仓库名称。
    async fn find_enriched_chain_by_five_dimension(
        &self,
        five_dimension_id: &str,
    ) -> Result<Vec<TraceChainEnrichedRow>, AppError> {
        let product_rel: RelationDef = business_trace_chain::Entity::belongs_to(product::Entity)
            .from(business_trace_chain::Column::ProductId)
            .to(product::Column::Id)
            .into();
        let supplier_rel: RelationDef = business_trace_chain::Entity::belongs_to(supplier::Entity)
            .from(business_trace_chain::Column::SupplierId)
            .to(supplier::Column::Id)
            .into();
        let customer_rel: RelationDef = business_trace_chain::Entity::belongs_to(customer::Entity)
            .from(business_trace_chain::Column::CustomerId)
            .to(customer::Column::Id)
            .into();
        let warehouse_rel: RelationDef =
            business_trace_chain::Entity::belongs_to(warehouse::Entity)
                .from(business_trace_chain::Column::WarehouseId)
                .to(warehouse::Column::Id)
                .into();

        business_trace_chain::Entity::find()
            .column_as(product::Column::Name, "product_name")
            .column_as(supplier::Column::SupplierName, "supplier_name")
            .column_as(customer::Column::CustomerName, "customer_name")
            .column_as(warehouse::Column::Name, "warehouse_name")
            .join(JoinType::LeftJoin, product_rel)
            .join(JoinType::LeftJoin, supplier_rel)
            .join(JoinType::LeftJoin, customer_rel)
            .join(JoinType::LeftJoin, warehouse_rel)
            .filter(business_trace_chain::Column::FiveDimensionId.eq(five_dimension_id))
            .order_by(business_trace_chain::Column::CreatedAt, Order::Asc)
            .into_model::<TraceChainEnrichedRow>()
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 一次批量查询用 (product_id, batch_no, color_no, dye_lot_no) 维度回填匹号，
    /// 避免按每笔链节点逐行查询；匹号与批次为一对多时按字典序取首匹，不复制链节点行。
    async fn fill_piece_no(&self, rows: &mut [TraceChainEnrichedRow]) -> Result<(), AppError> {
        let batches: HashSet<String> = rows.iter().map(|r| r.batch_no.clone()).collect();
        if batches.is_empty() {
            return Ok(());
        }
        let pieces = inventory_piece::Entity::find()
            .filter(inventory_piece::Column::BatchNo.is_in(batches))
            .all(&*self.db)
            .await?;
        let mut by_dim: HashMap<(i32, String, String, String), String> = HashMap::new();
        for p in pieces {
            let key = (p.product_id, p.batch_no, p.color_no, p.dye_lot_no);
            by_dim.entry(key).or_insert(p.piece_no);
        }
        for row in rows.iter_mut() {
            let key = (
                row.product_id,
                row.batch_no.clone(),
                row.color_no.clone(),
                row.dye_lot_no.clone().unwrap_or_default(),
            );
            row.piece_no = by_dim.get(&key).cloned();
        }
        Ok(())
    }

    /// 判断单号对应的业务单据本身是否已建立（与是否已产生追溯链节点无关）。
    /// 用于区分「单据不存在」与「单据已建但下游节点尚未发生」。
    pub async fn bill_exists(&self, bill_kind: &str, bill_no: &str) -> Result<bool, AppError> {
        let exists = match bill_kind {
            TRACE_BILL_KIND_DELIVERY => sales_delivery::Entity::find()
                .filter(sales_delivery::Column::DeliveryNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_PURCHASE => purchase_order::Entity::find()
                .filter(purchase_order::Column::OrderNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_SALES => sales_order::Entity::find()
                .filter(sales_order::Column::OrderNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_WAYBILL => logistics_waybill::Entity::find()
                .filter(logistics_waybill::Column::TrackingNumber.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_CUSTOMER => customer::Entity::find()
                .filter(customer::Column::CustomerCode.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_PRODUCTION => production_order::Entity::find()
                .filter(production_order::Column::OrderNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_QUALITY => quality_inspection_record::Entity::find()
                .filter(quality_inspection_record::Column::InspectionNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_RETURN => sales_return::Entity::find()
                .filter(sales_return::Column::ReturnNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_INVOICE => ar_invoice::Entity::find()
                .filter(ar_invoice::Column::InvoiceNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            TRACE_BILL_KIND_VOUCHER => voucher::Entity::find()
                .filter(voucher::Column::VoucherNo.eq(bill_no))
                .one(&*self.db)
                .await?
                .is_some(),
            _ => false,
        };
        Ok(exists)
    }

    /// 五维追溯·单据号检索解析：把单据号解析为该批货关联的完整追溯链。
    ///
    /// 单号 → 链锚点映射：
    /// - delivery_no（出货单号）：直查链 SALES_DELIVERY 节点；
    /// - purchase_no（采购单号）：purchase_orders.order_no → 其收货单 order_id → 链 PURCHASE_RECEIPT
    ///   节点（链里 current_bill_no 存的是收货单号 receipt_no，不是采购单号）；
    /// - sales_no（销售单号）：sales_orders.order_no → 出货单 order_id → 链 SALES_DELIVERY 节点；
    /// - waybill_no（运单号）：logistics_waybills.tracking_number → order_id+order_type →
    ///   销售走 sales_delivery / 采购走 purchase_receipt → 链节点；
    /// - customer_code（客户编码）：customers.customer_code → customer_id → 该客户所有 SALES_DELIVERY 节点；
    /// - production_no（生产订单号）：production_orders.order_no → 链 PRODUCTION_OUTPUT 节点；
    /// - quality_no（质检单号）：quality_inspection_records.inspection_no → 链 QUALITY_INSPECTION 节点；
    /// - return_no（退货单号）：sales_returns.return_no → 链 SALES_RETURN 节点；
    /// - invoice_no（应收单号）：ar_invoices.invoice_no → 出货链节点，缺出货单时按自带批次维度命中链节点；
    /// - voucher_no（凭证号）：vouchers.voucher_no → 生产单/批次维度命中链节点。
    ///
    /// 锚点按 five_dimension_id 去重后逐链取完整节点（复用 find_trace_chain_by_five_dimension）。
    /// 找不到返回空 Vec，由调用方转 404。
    pub async fn resolve_trace_by_bill(
        &self,
        bill_kind: &str,
        bill_no: &str,
    ) -> Result<Vec<TraceChainEnrichedRow>, AppError> {
        // 前置校验：合法类型以 TRACE_BILL_KINDS 为唯一来源，非法类型直接拒绝（与 match 的 other
        // 分支同口径，提前拦截使非法类型文案不依赖 match 兜底）。
        if !is_valid_trace_bill_kind(bill_kind) {
            return Err(AppError::validation_displayable(format!(
                "不支持的单据类型：{}（可选 {}）",
                bill_kind,
                TRACE_BILL_KINDS.join(" / ")
            )));
        }
        let anchors: Vec<business_trace_chain::Model> = match bill_kind {
            TRACE_BILL_KIND_DELIVERY => self.anchors_by_delivery_no(bill_no).await?,
            TRACE_BILL_KIND_PURCHASE => self.anchors_by_purchase_no(bill_no).await?,
            TRACE_BILL_KIND_SALES => self.anchors_by_sales_no(bill_no).await?,
            TRACE_BILL_KIND_WAYBILL => self.anchors_by_waybill_no(bill_no).await?,
            TRACE_BILL_KIND_CUSTOMER => self.anchors_by_customer_code(bill_no).await?,
            TRACE_BILL_KIND_PRODUCTION => self.anchors_by_production_no(bill_no).await?,
            TRACE_BILL_KIND_QUALITY => self.anchors_by_quality_no(bill_no).await?,
            TRACE_BILL_KIND_RETURN => self.anchors_by_return_no(bill_no).await?,
            TRACE_BILL_KIND_INVOICE => self.anchors_by_invoice_no(bill_no).await?,
            TRACE_BILL_KIND_VOUCHER => self.anchors_by_voucher_no(bill_no).await?,
            other => {
                return Err(AppError::validation_displayable(format!(
                    "不支持的单据类型：{}（可选 {}）",
                    other,
                    TRACE_BILL_KINDS.join(" / ")
                )));
            }
        };

        let mut dim_ids: Vec<String> = anchors
            .iter()
            .map(|a| a.five_dimension_id.clone())
            .collect();
        dim_ids.sort();
        dim_ids.dedup();
        let mut result: Vec<TraceChainEnrichedRow> = Vec::new();
        for dim in dim_ids {
            let chain = self.find_enriched_chain_by_five_dimension(&dim).await?;
            result.extend(chain);
        }
        result.sort_by_key(|a| a.created_at);
        self.fill_piece_no(&mut result).await?;
        Ok(result)
    }

    /// 出货单号直查链 SALES_DELIVERY 节点。
    async fn anchors_by_delivery_no(
        &self,
        delivery_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("SALES_DELIVERY"))
            .filter(business_trace_chain::Column::CurrentBillNo.eq(delivery_no))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 采购单号 → 收货单 order_id 集合 → 链 PURCHASE_RECEIPT 节点。
    async fn anchors_by_purchase_no(
        &self,
        purchase_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let po = purchase_order::Entity::find()
            .filter(purchase_order::Column::OrderNo.eq(purchase_no))
            .one(&*self.db)
            .await?;
        let po = match po {
            Some(p) => p,
            None => return Ok(Vec::new()),
        };
        let receipts = purchase_receipt::Entity::find()
            .filter(purchase_receipt::Column::OrderId.eq(po.id))
            .all(&*self.db)
            .await?;
        let receipt_nos: Vec<String> = receipts.into_iter().map(|r| r.receipt_no).collect();
        if receipt_nos.is_empty() {
            return Ok(Vec::new());
        }
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("PURCHASE_RECEIPT"))
            .filter(business_trace_chain::Column::CurrentBillNo.is_in(receipt_nos))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 销售单号 → 出货单 order_id 集合 → 链 SALES_DELIVERY 节点。
    async fn anchors_by_sales_no(
        &self,
        sales_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let so = sales_order::Entity::find()
            .filter(sales_order::Column::OrderNo.eq(sales_no))
            .one(&*self.db)
            .await?;
        let so = match so {
            Some(s) => s,
            None => return Ok(Vec::new()),
        };
        let deliveries = sales_delivery::Entity::find()
            .filter(sales_delivery::Column::OrderId.eq(so.id))
            .all(&*self.db)
            .await?;
        let delivery_nos: Vec<String> = deliveries.into_iter().map(|d| d.delivery_no).collect();
        if delivery_nos.is_empty() {
            return Ok(Vec::new());
        }
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("SALES_DELIVERY"))
            .filter(business_trace_chain::Column::CurrentBillNo.is_in(delivery_nos))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 运单号 → order_id+order_type → 销售走 delivery / 采购走 receipt → 链节点。
    async fn anchors_by_waybill_no(
        &self,
        waybill_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let waybills = logistics_waybill::Entity::find()
            .filter(logistics_waybill::Column::TrackingNumber.eq(waybill_no))
            .all(&*self.db)
            .await?;
        let mut result: Vec<business_trace_chain::Model> = Vec::new();
        for wb in waybills {
            match wb.order_type.as_deref() {
                Some("sales_order") => {
                    let dels = sales_delivery::Entity::find()
                        .filter(sales_delivery::Column::OrderId.eq(wb.order_id))
                        .all(&*self.db)
                        .await?;
                    let nos: Vec<String> = dels.into_iter().map(|d| d.delivery_no).collect();
                    if !nos.is_empty() {
                        result.extend(
                            business_trace_chain::Entity::find()
                                .filter(
                                    business_trace_chain::Column::CurrentBillType
                                        .eq("SALES_DELIVERY"),
                                )
                                .filter(business_trace_chain::Column::CurrentBillNo.is_in(nos))
                                .all(&*self.db)
                                .await?,
                        );
                    }
                }
                Some("purchase_order") => {
                    let receipts = purchase_receipt::Entity::find()
                        .filter(purchase_receipt::Column::OrderId.eq(wb.order_id))
                        .all(&*self.db)
                        .await?;
                    let nos: Vec<String> = receipts.into_iter().map(|r| r.receipt_no).collect();
                    if !nos.is_empty() {
                        result.extend(
                            business_trace_chain::Entity::find()
                                .filter(
                                    business_trace_chain::Column::CurrentBillType
                                        .eq("PURCHASE_RECEIPT"),
                                )
                                .filter(business_trace_chain::Column::CurrentBillNo.is_in(nos))
                                .all(&*self.db)
                                .await?,
                        );
                    }
                }
                _ => {}
            }
        }
        Ok(result)
    }

    /// 客户编码 → customer_id → 该客户所有 SALES_DELIVERY 链节点。
    async fn anchors_by_customer_code(
        &self,
        customer_code: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let cust = customer::Entity::find()
            .filter(customer::Column::CustomerCode.eq(customer_code))
            .one(&*self.db)
            .await?;
        let cust = match cust {
            Some(c) => c,
            None => return Ok(Vec::new()),
        };
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("SALES_DELIVERY"))
            .filter(business_trace_chain::Column::CustomerId.eq(cust.id))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 生产订单号 → 链 PRODUCTION_OUTPUT 节点。
    ///
    /// 按 current_bill_id 命中（链节点落的是生产订单主键），不依赖链里冗余的
    /// current_bill_no 文本，历史行号口径差异同样可命中。
    async fn anchors_by_production_no(
        &self,
        production_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let order = production_order::Entity::find()
            .filter(production_order::Column::OrderNo.eq(production_no))
            .one(&*self.db)
            .await?;
        let order = match order {
            Some(o) => o,
            None => return Ok(Vec::new()),
        };
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("PRODUCTION_OUTPUT"))
            .filter(business_trace_chain::Column::CurrentBillId.eq(order.id))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 质检单号 → 链 QUALITY_INSPECTION 节点。
    ///
    /// 质检记录落链时 current_bill_no 写的是 `QC-{id}` 而非业务单号
    /// inspection_no，故按 current_bill_id（质检记录主键）命中，两种口径都能查到。
    async fn anchors_by_quality_no(
        &self,
        quality_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let record = quality_inspection_record::Entity::find()
            .filter(quality_inspection_record::Column::InspectionNo.eq(quality_no))
            .one(&*self.db)
            .await?;
        let record = match record {
            Some(r) => r,
            None => return Ok(Vec::new()),
        };
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("QUALITY_INSPECTION"))
            .filter(business_trace_chain::Column::CurrentBillId.eq(record.id))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 退货单号 → 链 SALES_RETURN 节点。
    async fn anchors_by_return_no(
        &self,
        return_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let ret = sales_return::Entity::find()
            .filter(sales_return::Column::ReturnNo.eq(return_no))
            .one(&*self.db)
            .await?;
        let ret = match ret {
            Some(r) => r,
            None => return Ok(Vec::new()),
        };
        business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::CurrentBillType.eq("SALES_RETURN"))
            .filter(business_trace_chain::Column::CurrentBillId.eq(ret.id))
            .all(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 应收单号 → 出货链节点；无出货单时按应收自带的批次/色号/缸号维度命中链节点。
    async fn anchors_by_invoice_no(
        &self,
        invoice_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let inv = ar_invoice::Entity::find()
            .filter(ar_invoice::Column::InvoiceNo.eq(invoice_no))
            .one(&*self.db)
            .await?;
        let inv = match inv {
            Some(i) => i,
            None => return Ok(Vec::new()),
        };
        let mut delivery_nos: Vec<String> = Vec::new();
        if let Some(so_no) = inv.sales_order_no.as_deref().filter(|s| !s.is_empty()) {
            let so = sales_order::Entity::find()
                .filter(sales_order::Column::OrderNo.eq(so_no))
                .one(&*self.db)
                .await?;
            if let Some(so) = so {
                let deliveries = sales_delivery::Entity::find()
                    .filter(sales_delivery::Column::OrderId.eq(so.id))
                    .all(&*self.db)
                    .await?;
                delivery_nos.extend(deliveries.into_iter().map(|d| d.delivery_no));
            }
        }
        if let Some(src) = inv.source_bill_no.as_deref().filter(|s| !s.is_empty()) {
            let delivery = sales_delivery::Entity::find()
                .filter(sales_delivery::Column::DeliveryNo.eq(src))
                .one(&*self.db)
                .await?;
            if let Some(delivery) = delivery {
                delivery_nos.push(delivery.delivery_no);
            }
        }
        let mut anchors: Vec<business_trace_chain::Model> = Vec::new();
        if !delivery_nos.is_empty() {
            anchors.extend(
                business_trace_chain::Entity::find()
                    .filter(business_trace_chain::Column::CurrentBillType.eq("SALES_DELIVERY"))
                    .filter(business_trace_chain::Column::CurrentBillNo.is_in(delivery_nos))
                    .all(&*self.db)
                    .await?,
            );
        }
        anchors.extend(
            self.anchors_by_batch_dimension(
                inv.batch_no.as_deref(),
                inv.color_no.as_deref(),
                inv.dye_lot_no.as_deref(),
            )
            .await?,
        );
        Ok(anchors)
    }

    /// 凭证号 → 生产单链节点与批次维度链节点。
    async fn anchors_by_voucher_no(
        &self,
        voucher_no: &str,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let v = voucher::Entity::find()
            .filter(voucher::Column::VoucherNo.eq(voucher_no))
            .one(&*self.db)
            .await?;
        let v = match v {
            Some(x) => x,
            None => return Ok(Vec::new()),
        };
        let mut anchors: Vec<business_trace_chain::Model> = Vec::new();
        if let Some(po_no) = v.production_order_no.as_deref().filter(|s| !s.is_empty()) {
            anchors.extend(self.anchors_by_production_no(po_no).await?);
        }
        anchors.extend(
            self.anchors_by_batch_dimension(
                v.batch_no.as_deref(),
                v.color_no.as_deref(),
                v.dye_lot_no.as_deref(),
            )
            .await?,
        );
        Ok(anchors)
    }

    /// 批次/色号/缸号 → 链节点（财务单据自带批次维度时的兜底锚点）。
    ///
    /// 三项全空时不命中任何链节点（不拿空条件全表扫）。
    async fn anchors_by_batch_dimension(
        &self,
        batch_no: Option<&str>,
        color_no: Option<&str>,
        dye_lot_no: Option<&str>,
    ) -> Result<Vec<business_trace_chain::Model>, AppError> {
        let batch = batch_no.filter(|s| !s.is_empty());
        let color = color_no.filter(|s| !s.is_empty());
        let dye_lot = dye_lot_no.filter(|s| !s.is_empty());
        if batch.is_none() && color.is_none() && dye_lot.is_none() {
            return Ok(Vec::new());
        }
        let mut query = business_trace_chain::Entity::find();
        if let Some(b) = batch {
            query = query.filter(business_trace_chain::Column::BatchNo.eq(b));
        }
        if let Some(c) = color {
            query = query.filter(business_trace_chain::Column::ColorNo.eq(c));
        }
        if let Some(d) = dye_lot {
            query = query.filter(business_trace_chain::Column::DyeLotNo.eq(d));
        }
        query.all(&*self.db).await.map_err(AppError::from)
    }

    /// 创建追溯快照
    pub async fn create_snapshot(
        &self,
        trace_chain_id: &str,
    ) -> Result<business_trace_snapshot::Model, AppError> {
        // 查询追溯链
        let traces = self.find_trace_chain_by_id(trace_chain_id).await?;

        if traces.is_empty() {
            return Err(AppError::not_found("追溯链不存在"));
        }

        let first_trace = &traces[0];
        let last_trace = traces
            .last()
            .ok_or_else(|| AppError::not_found("No trace found"))?;

        // 第一个环节有供应商，最后一个环节有客户
        let supplier_name = Self::fetch_supplier_name(&self.db, first_trace.supplier_id).await?;
        let customer_name = Self::fetch_customer_name(&self.db, last_trace.customer_id).await?;
        let trace_path = Self::build_trace_path(&traces);

        let active_snapshot = Self::build_snapshot_active_model(
            trace_chain_id,
            first_trace,
            last_trace,
            supplier_name,
            customer_name,
            trace_path,
        );

        active_snapshot
            .insert(&*self.db)
            .await
            .map_err(AppError::from)
    }

    /// 查询供应商名称（supplier_id 为 None 时返回 None）
    async fn fetch_supplier_name(
        db: &DatabaseConnection,
        supplier_id: Option<i32>,
    ) -> Result<Option<String>, AppError> {
        use crate::models::supplier;
        match supplier_id {
            Some(id) => Ok(supplier::Entity::find_by_id(id)
                .one(db)
                .await?
                .map(|s| s.supplier_name)),
            None => Ok(None),
        }
    }

    /// 查询客户名称（customer_id 为 None 时返回 None）
    async fn fetch_customer_name(
        db: &DatabaseConnection,
        customer_id: Option<i32>,
    ) -> Result<Option<String>, AppError> {
        use crate::models::customer;
        match customer_id {
            Some(id) => Ok(customer::Entity::find_by_id(id)
                .one(db)
                .await?
                .map(|c| c.customer_name)),
            None => Ok(None),
        }
    }

    /// 构建追溯路径 JSON（stage/bill_type/bill_no/quantity_meters/warehouse_id/created_at）
    fn build_trace_path(traces: &[business_trace_chain::Model]) -> serde_json::Value {
        json!(
            traces
                .iter()
                .map(|t| {
                    json!({
                        "stage": t.current_stage,
                        "bill_type": t.current_bill_type,
                        "bill_no": t.current_bill_no,
                        "quantity_meters": t.quantity_meters.to_string(),
                        "warehouse_id": t.warehouse_id,
                        "created_at": t.created_at
                    })
                })
                .collect::<Vec<_>>()
        )
    }

    /// 构建追溯快照 ActiveModel（聚合首/末环节信息与供应商/客户名称）
    fn build_snapshot_active_model(
        trace_chain_id: &str,
        first_trace: &business_trace_chain::Model,
        last_trace: &business_trace_chain::Model,
        supplier_name: Option<String>,
        customer_name: Option<String>,
        trace_path: serde_json::Value,
    ) -> business_trace_snapshot::ActiveModel {
        business_trace_snapshot::ActiveModel {
            id: Default::default(),
            trace_chain_id: Set(trace_chain_id.to_string()),
            five_dimension_id: Set(first_trace.five_dimension_id.clone()),
            product_id: Set(first_trace.product_id),
            batch_no: Set(first_trace.batch_no.clone()),
            color_no: Set(first_trace.color_no.clone()),
            grade: Set(first_trace.grade.clone()),
            current_stage: Set(last_trace.current_stage.clone()),
            warehouse_id: Set(last_trace.warehouse_id),
            current_quantity_meters: Set(last_trace.quantity_meters),
            current_quantity_kg: Set(last_trace.quantity_kg),
            supplier_name: Set(supplier_name),
            customer_name: Set(customer_name),
            trace_path: Set(trace_path),
            snapshot_time: Set(Utc::now()),
        }
    }

    // ============================================================
    // V15 P2-06 业务追溯生产者（producer）
    //
    // 背景：业务追溯三张表（chain/snapshot/assist_links）此前只有读侧 producer，
    //      任何上游业务（采购收货、库存出入库、生产、委外、销售发货）直接 INSERT
    //      都可能绕过 V15 新增的 UNIQUE / CHECK / 触发器约束，触发 500。
    //
    // 本节提供"符合约束语义"的高层写入助手：
    //   * upsert_chain_node：处理 head/tail 唯一、自环检测、shape 校验。
    //   * link_assist：      通过 chain_id 找到 head.id 再插 link，避开直接持有 id。
    //   * upsert_snapshot：  依赖 V15 触发器做"存在 head + 字段自洽"校验，
    //                       重复 trace_chain_id 时改为 UPDATE（与"每 chain 一份最新"语义一致）。
    //
    // 上游业务只需调用这三个方法即可享受约束保护，无需了解 PG 层细节。
    // ============================================================

    /// 插入或更新一个 chain 节点（同 trace_chain_id 内部按 (current_stage, current_bill_no) 幂等）
    ///
    /// * 若同一 (trace_chain_id, current_stage, current_bill_no) 已存在，则原地更新数量/仓库/供应商/客户。
    /// * is_head = true 时，把同 trace_chain_id 其它 head 的 previous_trace_id 置为新节点 id，
    ///   从而保证 partial unique (trace_chain_id) WHERE previous_trace_id IS NULL 不冲突。
    /// * is_tail = true 时同理。
    ///
    /// 调用方必须把 new_node 的必填字段（trace_chain_id/current_stage/current_bill_no/...）置为 Set，
    /// 否则内部 try_as_ref() 返回 None 时视为服务端内部不变量违例，直接 AppError::internal。
    /// 按创建时间重排某条链的全部节点指针，使 previous/next 首尾相连。
    ///
    /// 追溯链节点按 created_at 先后成链：排序后首节点 previous=NULL（链头）、
    /// 末节点 next=NULL（链尾），中间节点 previous/next 指向相邻节点。
    /// 这样恰好满足既有唯一约束「同 trace_chain_id 仅一个 previous=NULL（头）
    /// 与一个 next=NULL（尾）」，且让 forward/backward 能真正沿指针游走，
    /// 而非退化为「同链按时间排序」。幂等：指针已正确则跳过该行 update。
    async fn relink_chain_pointers(&self, trace_chain_id: &str) -> Result<(), AppError> {
        use sea_orm::ActiveValue;
        let nodes = business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::TraceChainId.eq(trace_chain_id))
            .order_by(business_trace_chain::Column::CreatedAt, Order::Asc)
            .order_by(business_trace_chain::Column::Id, Order::Asc)
            .all(&*self.db)
            .await?;
        let len = nodes.len();
        for i in 0..len {
            let prev = if i > 0 { Some(nodes[i - 1].id) } else { None };
            let next = if i + 1 < len {
                Some(nodes[i + 1].id)
            } else {
                None
            };
            if nodes[i].previous_trace_id == prev && nodes[i].next_trace_id == next {
                continue;
            }
            let mut upd: business_trace_chain::ActiveModel = nodes[i].clone().into();
            upd.previous_trace_id = ActiveValue::Set(prev);
            upd.next_trace_id = ActiveValue::Set(next);
            upd.update(&*self.db).await.map_err(AppError::from)?;
        }
        Ok(())
    }

    pub async fn upsert_chain_node(
        &self,
        new_node: business_trace_chain::ActiveModel,
        is_head: bool,
        is_tail: bool,
    ) -> Result<business_trace_chain::Model, AppError> {
        use sea_orm::ActiveValue;

        // 必填字段先取出（不能 Set 为 NotSet）
        let trace_chain_id = match new_node.trace_chain_id.try_as_ref() {
            Some(v) => v.clone(),
            None => {
                return Err(AppError::internal("chain 缺少 trace_chain_id"));
            }
        };
        let current_stage = match new_node.current_stage.try_as_ref() {
            Some(v) => v.clone(),
            None => {
                return Err(AppError::internal("chain 缺少 current_stage"));
            }
        };
        let current_bill_no = match new_node.current_bill_no.try_as_ref() {
            Some(v) => v.clone(),
            None => {
                return Err(AppError::internal("chain 缺少 current_bill_no"));
            }
        };

        // 反向预检：自环 (由 CHECK 触发，但前置报 AppError 更友好)
        if let (Some(prev), Some(next)) = (
            new_node.previous_trace_id.try_as_ref(),
            new_node.next_trace_id.try_as_ref(),
        ) {
            if prev == next {
                return Err(AppError::internal(
                    "chain 节点禁止 previous_trace_id == next_trace_id 自环",
                ));
            }
        }

        // 量化字段非负（CHECK 也会兜底）
        if let (Some(qm), Some(qk)) = (
            new_node.quantity_meters.try_as_ref(),
            new_node.quantity_kg.try_as_ref(),
        ) {
            if *qm < rust_decimal::Decimal::ZERO || *qk < rust_decimal::Decimal::ZERO {
                return Err(AppError::internal("chain 数量字段禁止负值"));
            }
        }

        // 若 (trace_chain_id, current_stage, current_bill_no) 已存在则更新
        let existing = business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::TraceChainId.eq(trace_chain_id.clone()))
            .filter(business_trace_chain::Column::CurrentStage.eq(current_stage.clone()))
            .filter(business_trace_chain::Column::CurrentBillNo.eq(current_bill_no.clone()))
            .one(&*self.db)
            .await?;

        let saved = if let Some(prev_model) = existing {
            let mut upd: business_trace_chain::ActiveModel = prev_model.clone().into();
            if let ActiveValue::Set(q) = new_node.quantity_meters {
                upd.quantity_meters = ActiveValue::Set(q);
            }
            if let ActiveValue::Set(q) = new_node.quantity_kg {
                upd.quantity_kg = ActiveValue::Set(q);
            }
            if let ActiveValue::Set(w) = new_node.warehouse_id {
                upd.warehouse_id = ActiveValue::Set(w);
            }
            if let ActiveValue::Set(s) = new_node.supplier_id {
                upd.supplier_id = ActiveValue::Set(s);
            }
            if let ActiveValue::Set(c) = new_node.customer_id {
                upd.customer_id = ActiveValue::Set(c);
            }
            if let ActiveValue::Set(p) = new_node.previous_trace_id {
                upd.previous_trace_id = ActiveValue::Set(p);
            }
            if let ActiveValue::Set(n) = new_node.next_trace_id {
                upd.next_trace_id = ActiveValue::Set(n);
            }
            if let ActiveValue::Set(s) = new_node.trace_status {
                upd.trace_status = ActiveValue::Set(s);
            }
            upd.update(&*self.db).await.map_err(AppError::from)?
        } else {
            new_node.insert(&*self.db).await.map_err(AppError::from)?
        };

        // 指针连线：按创建时间重排整链 previous/next，让正反查沿链游走而非同链排序。
        // is_head/is_tail 入参仅作调用方语义提示，实际头尾由排序结果决定（首=头、末=尾）。
        let _ = (is_head, is_tail);
        self.relink_chain_pointers(&trace_chain_id).await?;

        Ok(saved)
    }

    /// 关联一条辅助核算记录到 chain head（trace_id 由 trace_chain_id 解析）
    pub async fn link_assist(
        &self,
        trace_chain_id: &str,
        mut assist: business_trace_assist_link::ActiveModel,
    ) -> Result<business_trace_assist_link::Model, AppError> {
        let head = business_trace_chain::Entity::find()
            .filter(business_trace_chain::Column::TraceChainId.eq(trace_chain_id.to_string()))
            .filter(business_trace_chain::Column::PreviousTraceId.is_null())
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found("追溯链 head 节点不存在"))?;

        assist.id = Default::default();
        assist.trace_id = Set(head.id);
        assist.insert(&*self.db).await.map_err(AppError::from)
    }

    /// 写入一份 chain 最新快照（重复 trace_chain_id 时原地刷新）
    ///
    /// 依赖 V15 触发器做"存在 head + 字段自洽"校验；本方法对"同一 chain 多次调用"
    /// 自动改写为 UPDATE（每 chain 仅保留一份当前快照）。
    pub async fn upsert_snapshot(
        &self,
        trace_chain_id: &str,
        first: &business_trace_chain::Model,
        last: &business_trace_chain::Model,
        supplier_name: Option<String>,
        customer_name: Option<String>,
    ) -> Result<business_trace_snapshot::Model, AppError> {
        let trace_path = Self::build_trace_path(&[first.clone(), last.clone()]);

        let existing = business_trace_snapshot::Entity::find()
            .filter(business_trace_snapshot::Column::TraceChainId.eq(trace_chain_id.to_string()))
            .one(&*self.db)
            .await?;

        if let Some(prev) = existing {
            let mut upd: business_trace_snapshot::ActiveModel = prev.into();
            upd.current_stage = Set(last.current_stage.clone());
            upd.warehouse_id = Set(last.warehouse_id);
            upd.current_quantity_meters = Set(last.quantity_meters);
            upd.current_quantity_kg = Set(last.quantity_kg);
            upd.supplier_name = Set(supplier_name);
            upd.customer_name = Set(customer_name);
            upd.trace_path = Set(trace_path);
            upd.snapshot_time = Set(Utc::now());
            upd.update(&*self.db).await.map_err(AppError::from)
        } else {
            let active = Self::build_snapshot_active_model(
                trace_chain_id,
                first,
                last,
                supplier_name,
                customer_name,
                trace_path,
            );
            active.insert(&*self.db).await.map_err(AppError::from)
        }
    }

    /// 销售退货/回收接入追溯链（best-effort）：记录 SALES_RETURN 环节。
    ///
    /// 退货单自带 warehouse_id/customer_id 真实值，明细带 product/batch/color/dye_lot/数量。
    /// How 记退货原因文本（若有）——回收环节无工艺参数，不伪造设备数据。
    pub async fn record_return_stage(
        &self,
        order: &crate::models::sales_return::Model,
        items: &[crate::models::sales_return_item::Model],
        user_id: i32,
    ) {
        for item in items {
            let params = serde_json::json!({
                "reason": order.reason,
            });
            self.record_custom_stage(CustomStageArgs {
                product_id: item.product_id,
                batch_no: item.batch_no.clone(),
                color_no: item.color_no.clone(),
                dye_lot_no: Some(item.dye_lot_no.clone()),
                grade: String::new(),
                quantity_meters: item.quantity,
                quantity_kg: item.quantity_alt,
                warehouse_id: order.warehouse_id,
                supplier_id: None,
                customer_id: Some(order.customer_id),
                workshop_id: None,
                stage: "SALES_RETURN".to_string(),
                bill_no: order.return_no.clone(),
                bill_id: order.id,
                purpose: "RECYCLE".to_string(),
                occurred_at: chrono::Utc::now(),
                process_params: Some(params),
                remarks: order.remarks.clone(),
                user_id,
            })
            .await;
        }
    }

    /// 质检记录接入追溯链（best-effort）：记录 QUALITY_INSPECTION 环节。
    ///
    /// 仓库从该批次库存行反查（真实来源，查不到则跳过写链，不伪造）；
    /// grade 用质检定级真实值；How 记录检验结果/缺陷类型等真实质检数据。
    pub async fn record_quality_stage(
        &self,
        record: &crate::models::quality_inspection_record::Model,
        user_id: i32,
    ) {
        use crate::models::inventory_stock;

        let batch_no = match record.batch_no.as_deref().filter(|b| !b.is_empty()) {
            Some(b) => b.to_string(),
            None => {
                tracing::warn!(inspection_id = record.id, "质检追溯链跳过：记录无批次号");
                return;
            }
        };
        let stock = inventory_stock::Entity::find()
            .filter(inventory_stock::Column::ProductId.eq(record.product_id))
            .filter(inventory_stock::Column::BatchNo.eq(batch_no.clone()))
            .one(&*self.db)
            .await
            .ok()
            .flatten();
        let warehouse_id = match stock.map(|s| s.warehouse_id) {
            Some(w) => w,
            None => {
                tracing::warn!(
                    inspection_id = record.id,
                    "质检追溯链跳过：未找到该批次库存行仓库（不伪造默认仓）"
                );
                return;
            }
        };
        let params = serde_json::json!({
            "inspection_result": record.inspection_result,
            "defect_type": record.defect_type,
            "inspection_type": record.inspection_type,
        });
        self.record_custom_stage(CustomStageArgs {
            product_id: record.product_id,
            batch_no: batch_no.clone(),
            color_no: record.color_no.clone().unwrap_or_default(),
            dye_lot_no: record.dye_lot_no.clone(),
            grade: record.grade.clone().unwrap_or_default(),
            quantity_meters: record.total_qty,
            quantity_kg: rust_decimal::Decimal::ZERO,
            warehouse_id,
            supplier_id: None,
            customer_id: None,
            workshop_id: None,
            stage: "QUALITY_INSPECTION".to_string(),
            bill_no: format!("QC-{}", record.id),
            bill_id: record.id,
            purpose: "QC".to_string(),
            occurred_at: chrono::Utc::now(),
            process_params: Some(params),
            remarks: None,
            user_id,
        })
        .await;
    }

    /// 生产订单完成接入追溯链（best-effort）：记录 PRODUCTION_OUTPUT 环节。
    ///
    /// warehouse_id 从该生产订单的成品入库流水反查（真实来源，不伪造默认仓）；
    /// grade 空串（生产订单无等级字段，空串是真实"未分级"）；
    /// How 从 production_recipe 取配方（设备/克重/浴比/液量）组 JSONB。
    pub async fn record_production_stage(
        &self,
        order: &crate::models::production_order::Model,
        user_id: i32,
    ) {
        use crate::models::{inventory_transaction, production_recipe};

        // 成品入库仓库：从该生产订单的 PRODUCTION_OUTPUT 流水反查（取最近一笔）
        let tx = inventory_transaction::Entity::find()
            .filter(inventory_transaction::Column::SourceBillType.eq("production_order"))
            .filter(inventory_transaction::Column::SourceBillId.eq(i64::from(order.id)))
            .order_by(inventory_transaction::Column::CreatedAt, Order::Desc)
            .one(&*self.db)
            .await
            .ok()
            .flatten();
        let warehouse_id = match tx.map(|t| t.warehouse_id) {
            Some(w) => w,
            None => {
                tracing::warn!(
                    production_order = %order.order_no,
                    "生产完成追溯链跳过：未找到成品入库流水仓库（不伪造默认仓）"
                );
                return;
            }
        };

        // How：从 production_recipe 取配方参数（设备/克重/浴比/液量）
        let params = production_recipe::Entity::find()
            .filter(production_recipe::Column::WorkOrderId.eq(order.id))
            .one(&*self.db)
            .await
            .ok()
            .flatten()
            .map(|r| {
                serde_json::json!({
                    "equipment_no": r.equipment_no,
                    "fabric_weight": r.fabric_weight.to_string(),
                    "liquor_ratio": r.liquor_ratio,
                    "bath_volume": r.bath_volume.map(|v| v.to_string()),
                })
            });

        let qty = order.actual_quantity.unwrap_or(order.planned_quantity);
        self.record_custom_stage(CustomStageArgs {
            product_id: order.product_id,
            batch_no: order.batch_no.clone(),
            color_no: order.color_no.clone(),
            dye_lot_no: Some(order.dye_lot_no.clone()),
            grade: String::new(),
            quantity_meters: qty,
            quantity_kg: rust_decimal::Decimal::ZERO,
            warehouse_id,
            supplier_id: None,
            customer_id: None,
            workshop_id: order.work_center_id,
            stage: "PRODUCTION_OUTPUT".to_string(),
            bill_no: order.order_no.clone(),
            bill_id: order.id,
            purpose: "PRODUCTION".to_string(),
            occurred_at: chrono::Utc::now(),
            process_params: params,
            remarks: None,
            user_id,
        })
        .await;
    }

    /// 通用业务环节接入追溯链（生产/质检/回收等非收货、非发货环节）。
    ///
    /// 入参是环节事实：产品/批次/色号/缸号/等级、数量、仓库/车间/供应商/客户、单据号、
    /// 环节类型（current_stage）、业务目的（Why）、发生时间（When）、工艺参数（How）。
    /// 生成与既有 purchase/sale 同规则的 trace_chain_id/five_dimension_id，
    /// 走 upsert_chain_node（内部 relink 整链指针）。best-effort：失败仅记日志不阻塞业务。
    pub async fn record_custom_stage(&self, args: CustomStageArgs) {
        use crate::models::business_trace_chain;
        use sea_orm::ActiveValue::Set;

        let trace_chain_id = format!("TC-{}-{}-{}", args.batch_no, args.product_id, args.color_no);
        let five_dimension_id =
            format!("FD-{}-{}-{}", args.product_id, args.batch_no, args.color_no);
        let node = business_trace_chain::ActiveModel {
            trace_chain_id: Set(trace_chain_id.clone()),
            five_dimension_id: Set(five_dimension_id),
            product_id: Set(args.product_id),
            batch_no: Set(args.batch_no.clone()),
            color_no: Set(args.color_no.clone()),
            dye_lot_no: Set(args.dye_lot_no.clone()),
            grade: Set(args.grade.clone()),
            current_stage: Set(args.stage.clone()),
            current_bill_type: Set(args.stage.clone()),
            current_bill_no: Set(args.bill_no.clone()),
            current_bill_id: Set(args.bill_id),
            previous_trace_id: Set(None),
            next_trace_id: Set(None),
            quantity_meters: Set(args.quantity_meters),
            quantity_kg: Set(args.quantity_kg),
            warehouse_id: Set(args.warehouse_id),
            supplier_id: Set(args.supplier_id),
            customer_id: Set(args.customer_id),
            workshop_id: Set(args.workshop_id),
            stage_occurred_at: Set(Some(args.occurred_at)),
            stage_purpose: Set(Some(args.purpose.clone())),
            process_params: Set(args.process_params.clone()),
            trace_status: Set("ACTIVE".to_string()),
            remarks: Set(args.remarks.clone()),
            created_at: Set(chrono::Utc::now()),
            created_by: Set(Some(args.user_id)),
            id: Default::default(),
        };
        if let Err(e) = self.upsert_chain_node(node, false, false).await {
            tracing::warn!(
                trace_chain_id = %trace_chain_id,
                bill_no = %args.bill_no,
                stage = %args.stage,
                "业务环节追溯链写入失败（best-effort）：{}",
                e
            );
        }
    }

    /// 采购收货接入：为入库单每条明细创建追溯链 head 节点（best-effort，失败仅记日志不阻塞业务）
    /// trace_chain_id 生成规则：TC-{batch_no}-{product_id}-{color_no}，batch_no 为空时用 product_id+时间戳
    pub async fn record_purchase_receipt(
        &self,
        receipt: &crate::models::purchase_receipt::Model,
        items: &[crate::models::purchase_receipt_item::Model],
        user_id: i32,
    ) {
        use crate::models::business_trace_chain;
        use rust_decimal::Decimal;

        for item in items {
            let batch_no = item.batch_no.clone().unwrap_or_default();
            let color_no = item.color_code.clone().unwrap_or_default();
            let grade = item.grade.clone().unwrap_or_default();
            // trace_chain_id：batch_no 非空用批次键，为空用 product_id+时间戳保证唯一
            let trace_chain_id = if batch_no.is_empty() {
                format!(
                    "TC-{}-{}",
                    item.product_id,
                    chrono::Utc::now().timestamp_millis()
                )
            } else {
                format!("TC-{}-{}-{}", batch_no, item.product_id, color_no)
            };

            let node = business_trace_chain::ActiveModel {
                trace_chain_id: Set(trace_chain_id),
                five_dimension_id: Set(format!("FD-{}-{}-{}", item.product_id, batch_no, color_no)),
                product_id: Set(item.product_id),
                batch_no: Set(batch_no),
                color_no: Set(color_no),
                dye_lot_no: Set(item.internal_dye_lot_no.clone()),
                grade: Set(grade),
                current_stage: Set("PURCHASE_RECEIPT".to_string()),
                current_bill_type: Set("PURCHASE_RECEIPT".to_string()),
                current_bill_no: Set(receipt.receipt_no.clone()),
                current_bill_id: Set(receipt.id),
                previous_trace_id: Set(None),
                next_trace_id: Set(None),
                quantity_meters: Set(item.quantity),
                quantity_kg: Set(item.quantity_alt.unwrap_or(Decimal::ZERO)),
                warehouse_id: Set(receipt.warehouse_id),
                supplier_id: Set(Some(receipt.supplier_id)),
                customer_id: Set(None),
                workshop_id: Set(None),
                trace_status: Set("ACTIVE".to_string()),
                remarks: Set(None),
                stage_occurred_at: Set(Some(receipt.created_at)),
                stage_purpose: Set(Some("PURCHASE".to_string())),
                process_params: Set(None),
                created_at: Set(chrono::Utc::now()),
                created_by: Set(Some(user_id)),
                ..Default::default()
            };

            // best-effort：失败仅记日志，不阻塞采购收货业务
            if let Err(e) = self.upsert_chain_node(node, true, false).await {
                tracing::warn!(
                    "业务追溯 chain head 写入失败 receipt={} item={}: {}",
                    receipt.id,
                    item.id,
                    e
                );
            }
        }
    }

    /// 销售发货接入：为发货单每条明细创建追溯链 tail 节点（best-effort，失败仅记日志不阻塞业务）
    /// trace_chain_id 通过 batch_no+product_id+color_no 与采购收货 head 节点对齐
    pub async fn record_sales_delivery(
        &self,
        delivery: &crate::models::sales_delivery::Model,
        items: &[crate::models::sales_delivery_item::Model],
        user_id: i32,
    ) {
        use crate::models::business_trace_chain;
        use rust_decimal::Decimal;

        for item in items {
            let batch_no = item.batch_no.clone();
            let color_no = item.color_no.clone();
            let trace_chain_id = if batch_no.is_empty() {
                format!(
                    "TC-{}-{}",
                    item.product_id,
                    chrono::Utc::now().timestamp_millis()
                )
            } else {
                format!("TC-{}-{}-{}", batch_no, item.product_id, color_no)
            };

            let node = business_trace_chain::ActiveModel {
                trace_chain_id: Set(trace_chain_id.clone()),
                five_dimension_id: Set(format!("FD-{}-{}-{}", item.product_id, batch_no, color_no)),
                product_id: Set(item.product_id),
                batch_no: Set(batch_no.clone()),
                color_no: Set(color_no.clone()),
                dye_lot_no: Set(Some(item.dye_lot_no.clone())),
                grade: Set("N/A".to_string()),
                current_stage: Set("SALES_DELIVERY".to_string()),
                current_bill_type: Set("SALES_DELIVERY".to_string()),
                current_bill_no: Set(delivery.delivery_no.clone()),
                current_bill_id: Set(delivery.id),
                previous_trace_id: Set(None),
                next_trace_id: Set(None),
                quantity_meters: Set(item.quantity),
                quantity_kg: Set(Decimal::ZERO),
                warehouse_id: Set(delivery.warehouse_id),
                supplier_id: Set(None),
                customer_id: Set(Some(delivery.customer_id)),
                workshop_id: Set(None),
                trace_status: Set("COMPLETED".to_string()),
                remarks: Set(None),
                stage_occurred_at: Set(Some(delivery.created_at)),
                stage_purpose: Set(Some("SALE".to_string())),
                process_params: Set(None),
                created_at: Set(chrono::Utc::now()),
                created_by: Set(Some(user_id)),
                ..Default::default()
            };

            if let Err(e) = self.upsert_chain_node(node, false, true).await {
                // 链节点写入失败必须留痕可追：error 日志 + 落死信补偿记录。
                // 旧实现仅 warn，进程重启后失败痕迹丢失，「已发货但追溯链缺失」无从排查。
                tracing::error!(
                    "业务追溯 chain tail 写入失败 delivery={} item={} chain={}: {}",
                    delivery.id,
                    item.id,
                    trace_chain_id,
                    e
                );
                if let Err(dead_err) =
                    crate::services::event_retry_service::EventRetryService::new(self.db.clone())
                        .dead_letter_now(
                            "BUSINESS_TRACE_SALES_DELIVERY",
                            serde_json::json!({
                                "delivery_id": delivery.id,
                                "delivery_no": delivery.delivery_no,
                                "item_id": item.id,
                                "product_id": item.product_id,
                                "batch_no": batch_no,
                                "color_no": color_no,
                                "trace_chain_id": trace_chain_id,
                            }),
                            "SALES_DELIVERY 追溯链节点写入失败",
                            &e.to_string(),
                        )
                        .await
                {
                    tracing::error!(
                        "业务追溯 chain tail 写入失败死信落库失败 delivery={}: {}",
                        delivery.id,
                        dead_err
                    );
                }
            }

            // 刷新 chain 快照：查询 head 节点 + 当前 tail 节点
            let head = business_trace_chain::Entity::find()
                .filter(business_trace_chain::Column::TraceChainId.eq(&trace_chain_id))
                .filter(business_trace_chain::Column::CurrentStage.eq("PURCHASE_RECEIPT"))
                .one(&*self.db)
                .await
                .ok()
                .flatten();
            let tail = business_trace_chain::Entity::find()
                .filter(business_trace_chain::Column::TraceChainId.eq(&trace_chain_id))
                .filter(business_trace_chain::Column::CurrentStage.eq("SALES_DELIVERY"))
                .one(&*self.db)
                .await
                .ok()
                .flatten();
            if let (Some(first), Some(last)) = (head, tail) {
                if let Err(e) = self
                    .upsert_snapshot(&trace_chain_id, &first, &last, None, None)
                    .await
                {
                    tracing::warn!("业务追溯 snapshot 刷新失败 chain={}: {}", trace_chain_id, e);
                }
            }
        }
    }

    /// 关联辅助单据到追溯链 head（best-effort）
    pub async fn link_assist_to_chain(
        &self,
        trace_chain_id: &str,
        assist_type: &str,
        assist_id: i32,
        assist_code: &str,
        assist_name: &str,
    ) {
        use crate::models::business_trace_assist_link;
        let assist = business_trace_assist_link::ActiveModel {
            assist_type: Set(assist_type.to_string()),
            assist_id: Set(assist_id),
            assist_code: Set(assist_code.to_string()),
            assist_name: Set(assist_name.to_string()),
            remarks: Set(None),
            ..Default::default()
        };
        if let Err(e) = self.link_assist(trace_chain_id, assist).await {
            tracing::warn!(
                "业务追溯 assist link 写入失败 chain={}: {}",
                trace_chain_id,
                e
            );
        }
    }
}
