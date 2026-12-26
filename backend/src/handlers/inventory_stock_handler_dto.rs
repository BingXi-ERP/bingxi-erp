//! 库存处理器请求/响应 DTO 结构体
//!
//! 拆分自 inventory_stock_handler.rs：原 7 个 DTO 独立成文件。

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use validator::Validate;

#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize, Validate)]
pub struct CreateStockFabricRequest {
    #[validate(range(min = 1, message = "仓库ID必须大于0"))]
    pub warehouse_id: i32,
    #[validate(range(min = 1, message = "产品ID必须大于0"))]
    pub product_id: i32,
    /// 批次号
    #[validate(length(min = 1, max = 50, message = "批次号长度必须在1-50个字符之间"))]
    pub batch_no: String,
    /// 色号。白坯布允许为空：None / 空串均按白坯处理（落库列 NOT NULL，空串表达白坯，
    /// 与 models/inventory_stock.rs 的 `color_no: String` 口径一致）。
    /// 「染色布（色号非空）必须带缸号」「白坯缸号归一为 None」的联动必填唯一权威是
    /// `services::inv::fabric_class::validate_fabric_trace`（写入前由 handler 委托），
    /// 本 DTO 不重复写判定规则，避免双权威漂移。
    #[validate(length(max = 50, message = "色号长度不能超过50个字符"))]
    pub color_no: Option<String>,
    /// 缸号（是否与色号联动必填由 validate_fabric_trace 判定，此处只限格式）
    #[validate(length(max = 50, message = "缸号长度不能超过50个字符"))]
    pub dye_lot_no: Option<String>,
    /// 等级
    #[validate(length(min = 1, max = 20, message = "等级长度必须在1-20个字符之间"))]
    pub grade: String,
    /// 数量（米）
    pub quantity_meters: Decimal,
    /// 数量（公斤）- 可选，会自动计算
    pub quantity_kg: Option<Decimal>,
    /// 克重 (g/m²)
    pub gram_weight: Option<Decimal>,
    /// 幅宽 (cm)
    pub width: Option<Decimal>,
    /// 库位 ID
    pub location_id: Option<i32>,
    /// 货架号
    #[validate(length(max = 50, message = "货架号长度不能超过50个字符"))]
    pub shelf_no: Option<String>,
    /// 层号
    #[validate(length(max = 50, message = "层号长度不能超过50个字符"))]
    pub layer_no: Option<String>,
    /// 匹号（手动录入，染色布出库四维的第四维基础数据；
    /// 提供时建库同步写 inventory_piece，发货匹号下拉即可命中）
    #[validate(length(max = 50, message = "匹号长度不能超过50个字符"))]
    pub piece_no: Option<String>,
    /// 仓位（库位编码/位置文本，可选）
    #[validate(length(max = 50, message = "仓位长度不能超过50个字符"))]
    pub bin_location: Option<String>,
}

#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct StockResponse {
    pub id: i32,
    pub warehouse_id: i32,
    pub product_id: i32,
    pub quantity_on_hand: Decimal,
    pub quantity_available: Decimal,
    pub quantity_reserved: Decimal,
    pub reorder_point: Decimal,
    /// 库存上限（  P1-4：新增，支持 OverStock 告警阈值展示）
    pub max_stock_point: Decimal,
    pub bin_location: Option<String>,
    // ===== 库位事实（录入面 POST /inventory/stock/fabric 提交 shelf_no 与 layer_no）=====
    // 这两列是"这一卷在哪个架子的哪一层"的唯一记录：写入方把它们落库，投影若不携带，
    // 列表与详情（同走 StockResponse）就永远看不见录入值，编辑回显也取不到原值。
    // DB 可空列按 Option 出参，未录入即 null。
    /// 货架号（inventory_stocks.shelf_no 真实列直映）
    pub shelf_no: Option<String>,
    /// 层号（inventory_stocks.layer_no 真实列直映）
    pub layer_no: Option<String>,
    // ===== 面料行业四维库存维度（产品→批次/匹号→色号→缸号）=====
    // 库存行按这组维度唯一区分，响应缺它们时前端四维列表与四维查询都无法成立
    /// 批次号（面料匹号/批次）
    pub batch_no: String,
    /// 色号
    pub color_no: String,
    /// 缸号
    pub dye_lot_no: Option<String>,
    /// 等级（一等品/二等品/等外品）
    pub grade: String,
    /// 库存状态（正常/报废/已删除，见 models::status::purchase_inventory::inventory_stock_status；
    /// 冻结/待检从未有写入方，前端不得提供这两个筛选项）
    pub stock_status: String,
    /// 质量状态（合格/不合格/待检）
    pub quality_status: String,
    /// 已发货数量（销售发货累计）
    pub quantity_shipped: Decimal,
    /// 在途数量（采购收货累计）
    pub quantity_incoming: Decimal,
    /// 数量（米，主计量）
    pub quantity_meters: Decimal,
    /// 数量（公斤，辅计量）
    pub quantity_kg: Decimal,
    // ===== 面料物理规格（录入面 POST /inventory/stock/fabric 提交 gram_weight 与 width）=====
    // 克重与幅宽是这一批面料的计量事实（米↔公斤换算与用量、缩水率核算都读这两列）：
    // 写入方已落库，投影若不携带，列表与详情（同走 StockResponse）就永远读不回录入值，
    // 编辑回显也取不到原值。DB 可空列按 Option 出参，未录入即 null；直映不换算。
    /// 克重（inventory_stocks.gram_weight 真实列直映，单位 g/m²，口径同 models/inventory_stock.rs）
    pub gram_weight: Option<Decimal>,
    /// 幅宽（inventory_stocks.width 真实列直映，单位 cm，口径同 models/inventory_stock.rs）
    pub width: Option<Decimal>,
    // ===== 主数据名称（库存表只存 ID，列表/详情/导出按名称展示）=====
    /// 产品编码
    pub product_code: Option<String>,
    /// 产品名称
    pub product_name: Option<String>,
    /// 仓库名称
    pub warehouse_name: Option<String>,
    /// 乐观锁版本号（`inventory_stocks.version` 真实列直映，见 models/inventory_stock.rs）——
    /// `UpdateStockWithVersionRequest.version` 必填，本字段是该版本号在前端的唯一合法来源；
    /// 缺它则编辑链路只能在 serde/乐观锁比对处失败，禁止以 0 之类假值替代。
    pub version: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// JSON 三态反序列化适配器（RFC 7386 JSON Merge Patch 的"键缺席 ≠ 显式 null"语义所需）。
///
/// 为何需要：serde_json 对 `Option<Option<T>>` 的默认反序列化在遇到 JSON null 时
/// 直接调 visit_none()，把"显式 null"塌成外层 `None`，与"键缺席"不可区分。
/// 本适配器把字段先按内层 `Option<T>` 反序列化再包一层：
/// 键缺席（配合 `#[serde(default)]`）= `None`、显式 null = `Some(None)`、有值 = `Some(Some(v))`。
/// 与 handlers/department_handler.rs 中同名适配器形状一致（跨域合并到共享工具需动
/// utils，超出本批授权范围，各域 handler 内私有定义）。
fn double_option<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Deserialize::deserialize(de).map(Some)
}

/// 更新库存请求（乐观锁）
///
/// 字段语义 = 显式三态部分更新（对齐 RFC 7386 JSON Merge Patch）：
/// 键缺席=保持原值、显式 `null`=清空为 NULL（仅 DB 可空列）、有值=覆盖。
/// NOT NULL 列（quantity_on_hand/quantity_available/quantity_reserved/reorder_point/
/// max_stock_point/reorder_quantity，inventory_stocks 模型为非 Option Decimal 列）
/// 不开 null 清空，显式 null 在 handler 写库前被拒绝。version 保持必填裸值（非更新列，
/// 是乐观锁比对键）。
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize, Validate)]
pub struct UpdateStockWithVersionRequest {
    /// NOT NULL 列——显式 null 被 handler 拒绝
    #[serde(default, deserialize_with = "double_option")]
    pub quantity_on_hand: Option<Option<Decimal>>,
    /// NOT NULL 列——显式 null 被 handler 拒绝
    #[serde(default, deserialize_with = "double_option")]
    pub quantity_available: Option<Option<Decimal>>,
    /// NOT NULL 列——显式 null 被 handler 拒绝
    #[serde(default, deserialize_with = "double_option")]
    pub quantity_reserved: Option<Option<Decimal>>,
    /// NOT NULL 列——显式 null 被 handler 拒绝
    #[serde(default, deserialize_with = "double_option")]
    pub reorder_point: Option<Option<Decimal>>,
    /// NOT NULL 列——显式 null 被 handler 拒绝
    #[serde(default, deserialize_with = "double_option")]
    pub max_stock_point: Option<Option<Decimal>>,
    /// NOT NULL 列——显式 null 被 handler 拒绝
    #[serde(default, deserialize_with = "double_option")]
    pub reorder_quantity: Option<Option<Decimal>>,
    /// 货位：DB 可空列 bin_location（inventory_stocks 模型 Option<String>）——显式 null 清空
    #[serde(default, deserialize_with = "double_option")]
    pub bin_location: Option<Option<String>>,
    pub version: i32,
    /// 捕获未开放编辑的追溯字段，包括显式 null，避免被 Serde 静默忽略后返回假成功。
    #[serde(flatten)]
    pub extra_fields: std::collections::BTreeMap<String, serde_json::Value>,
}

impl UpdateStockWithVersionRequest {
    pub fn validate_trace_write(&self) -> Result<(), crate::utils::error::AppError> {
        for field in ["dye_lot_no", "color_no", "batch_no", "grade"] {
            if self.extra_fields.contains_key(field) {
                tracing::warn!(field, "库存编辑拒绝直接修改追溯字段");
                return Err(crate::utils::error::AppError::validation_displayable(
                    "库存编辑不允许修改缸号、色号、批次或等级，请通过原入库业务核对追溯信息",
                ));
            }
        }
        Ok(())
    }
}

#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize, Validate)]
pub struct ListStockParams {
    #[validate(range(min = 0, message = "页码不能为负数"))]
    pub page: Option<u64>,
    #[validate(range(min = 1, max = 100, message = "每页数量必须在1-100之间"))]
    pub page_size: Option<u64>,
    #[validate(range(min = 1, message = "仓库ID必须大于0"))]
    pub warehouse_id: Option<i32>,
    #[validate(range(min = 1, message = "产品ID必须大于0"))]
    pub product_id: Option<i32>,
    /// 产品编码/名称关键词（列表筛选栏的输入框，与导出共用同一口径）
    pub keyword: Option<String>,
    /// 色号筛选（面料四维查询维度之一）
    pub color_no: Option<String>,
    /// 缸号筛选（面料四维查询维度之一）
    pub dye_lot_no: Option<String>,
    /// 批次/匹号筛选（面料四维查询维度之一）
    pub batch_no: Option<String>,
    /// 库存状态筛选（取 inventory_stocks.stock_status 的真实主数据值：正常/报废/已删除）；
    /// 不传时按在库口径排除软删除行
    pub stock_status: Option<String>,
}

/// 库存预警行（GET /inventory/stock/alerts 的出参单元）
///
/// 数量类字段是 Decimal 的字符串序列化（与 `StockResponse` 同口径）；产品编码/名称/单位/仓库名称
/// 按 ID 批量带出——预警要能被处置（去补货、找仓管），只给 ID 就成不了决策依据。
/// `alert_type` 取值见 `services::stock_alert::compute_alert_type`，前端词表在
/// `constants/stock-alert-type.ts`，两侧必须同步。
#[derive(Debug, Clone, Serialize)]
pub struct StockAlertRow {
    pub id: i32,
    pub product_id: i32,
    pub product_code: Option<String>,
    pub product_name: Option<String>,
    /// 产品计量单位（products.unit）
    pub unit: Option<String>,
    pub warehouse_id: i32,
    pub warehouse_name: Option<String>,
    pub quantity_on_hand: String,
    pub quantity_available: String,
    pub quantity_reserved: String,
    /// 补货点（低于它即 low_stock 告警）
    pub reorder_point: String,
    pub max_stock_point: String,
    pub expiry_date: Option<String>,
    pub last_movement_date: Option<String>,
    /// 台账状态（正常/报废/已删除）
    pub stock_status: String,
    pub alert_type: String,
}

/// 预警列表查询入参：分页真实生效（此前 page/page_size 被完全忽略并返回全量）
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct StockAlertQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub warehouse_id: Option<i32>,
    pub product_id: Option<i32>,
}

#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct LowStockParams {
    pub warehouse_id: Option<i32>,
    pub product_id: Option<i32>,
    pub batch_no: Option<String>,
}

// ========== 面料行业库存管理接口 ==========

/// 按批次 + 色号查询库存（面料行业版）
#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct ListStockFabricParams {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub warehouse_id: Option<i32>,
    pub product_id: Option<i32>,
    pub batch_no: Option<String>,
    pub color_no: Option<String>,
    pub grade: Option<String>,
}

#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct StockFabricResponse {
    pub id: i32,
    pub warehouse_id: i32,
    pub product_id: i32,
    pub batch_no: String,
    pub color_no: String,
    pub dye_lot_no: Option<String>,
    pub grade: String,
    pub quantity_on_hand: Decimal,
    pub quantity_available: Decimal,
    pub quantity_reserved: Decimal,
    pub quantity_meters: Decimal,
    pub quantity_kg: Decimal,
    pub gram_weight: Option<Decimal>,
    pub width: Option<Decimal>,
    pub bin_location: Option<String>,
    /// 货架号（inventory_stocks.shelf_no 真实列直映，录入面 CreateStockFabricRequest 提交）
    pub shelf_no: Option<String>,
    /// 层号（inventory_stocks.layer_no 真实列直映，录入面 CreateStockFabricRequest 提交）
    pub layer_no: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[allow(dead_code, reason = "反序列化输入字段")]
#[derive(Debug, Deserialize)]
pub struct ListTransactionParams {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub product_id: Option<i32>,
    pub warehouse_id: Option<i32>,
    pub batch_no: Option<String>,
    pub color_no: Option<String>,
    pub transaction_type: Option<String>,
    pub start_date: Option<chrono::NaiveDateTime>,
    pub end_date: Option<chrono::NaiveDateTime>,
}

#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Clone, Serialize)]
pub struct TransactionResponse {
    pub id: i32,
    pub transaction_type: String,
    pub product_id: i32,
    pub warehouse_id: i32,
    pub batch_no: String,
    pub color_no: String,
    /// 染缸批号（inventory_transactions.dye_lot_no，跨缸回退留痕的查询键）
    pub dye_lot_no: Option<String>,
    pub quantity_meters: Decimal,
    pub quantity_kg: Decimal,
    pub quantity_before_meters: Decimal,
    pub quantity_before_kg: Decimal,
    pub quantity_after_meters: Decimal,
    pub quantity_after_kg: Decimal,
    pub source_bill_type: Option<String>,
    pub source_bill_no: Option<String>,
    pub remarks: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[allow(dead_code, reason = "序列化输出字段")]
#[derive(Debug, Serialize)]
pub struct InventorySummaryItem {
    pub product_id: i32,
    pub product_name: String,
    pub batch_no: String,
    pub color_no: String,
    pub grade: String,
    pub total_quantity_meters: Decimal,
    pub total_quantity_kg: Decimal,
    pub warehouse_name: String,
}

#[cfg(test)]
mod tests {
    use super::UpdateStockWithVersionRequest;
    use crate::utils::error::AppError;
    use serde_json::{Value, json};

    #[test]
    fn reject_trace_fields_even_when_null_or_wrong_type() {
        for field in ["dye_lot_no", "color_no", "batch_no", "grade"] {
            for value in [Value::Null, json!("FORGED"), json!(42), json!({})] {
                let mut body = json!({ "version": 1, "bin_location": "A-01" });
                body[field] = value;
                let request: UpdateStockWithVersionRequest = serde_json::from_value(body).unwrap();
                assert!(matches!(
                    request.validate_trace_write(),
                    Err(AppError::ValidationErrorDisplayable(_))
                ));
            }
        }
    }

    #[test]
    fn allow_metadata_update_without_trace_fields() {
        for body in [
            json!({ "version": 1, "bin_location": "A-01" }),
            json!({ "version": 1, "bin_location": null }),
            json!({ "version": 1 }),
        ] {
            let request: UpdateStockWithVersionRequest = serde_json::from_value(body).unwrap();
            assert!(request.validate_trace_write().is_ok());
        }
    }

    #[test]
    fn flatten_keeps_double_option_three_state_semantics() {
        let request: UpdateStockWithVersionRequest = serde_json::from_value(json!({
            "version": 1,
            "quantity_on_hand": null,
            "quantity_available": "5",
            "quantity_reserved": null,
            "bin_location": null
        }))
        .expect("flatten 捕获未知字段后显式 null 仍须按 double_option 语义解析");
        assert!(matches!(request.quantity_on_hand, Some(None)));
        assert!(matches!(request.quantity_available, Some(Some(_))));
        assert!(matches!(request.quantity_reserved, Some(None)));
        assert!(matches!(request.bin_location, Some(None)));
        assert!(request.validate_trace_write().is_ok());
    }
}
