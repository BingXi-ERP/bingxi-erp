//! 库存处理器：事务/汇总查询业务（list_transactions + get_inventory_summary + get_stock_by_product + get_stock_alerts）
//!
//! 拆分自 inventory_stock_handler.rs：原 4 个查询 fn + tests 独立成文件。

use crate::container::AppState;
use crate::middleware::auth_context::AuthContext;
use crate::models::dto::PageRequest;
use crate::models::inventory_transaction;
use crate::services::inventory_stock_service::InventoryStockService;
use crate::utils::data_scope::{DataScopeContext, apply_data_scope};
use crate::utils::error::AppError;
use crate::utils::pagination::paginate_with_total;
use crate::utils::response::{ApiResponse, PaginatedResponse};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use rust_decimal::Decimal;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};

use super::inventory_stock_handler_dto::{
    InventorySummaryItem, ListStockFabricParams, ListTransactionParams, StockAlertQuery,
    StockAlertRow, TransactionResponse,
};

pub async fn list_transactions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(params): Query<ListTransactionParams>,
) -> Result<Json<ApiResponse<PaginatedResponse<TransactionResponse>>>, AppError> {
    // 页码采用 1-based 约定，由 paginate_with_total 内部转换为 0-based
    let page = params.page.unwrap_or(1).clamp(1, 1000); // 批次 95 P3-3~8：分页 clamp 防 DoS
    let page_size = params.page_size.unwrap_or(20).clamp(1, 100);

    let (transactions, total) = list_transactions_in_scope(
        &state.db,
        params,
        page,
        page_size,
        &auth.to_data_scope_context(),
    )
    .await?;

    let transaction_responses: Vec<TransactionResponse> = transactions
        .into_iter()
        .map(|txn| TransactionResponse {
            id: txn.id,
            transaction_type: txn.transaction_type,
            product_id: txn.product_id,
            warehouse_id: txn.warehouse_id,
            batch_no: txn.batch_no,
            color_no: txn.color_no,
            dye_lot_no: txn.dye_lot_no,
            quantity_meters: txn.quantity_meters,
            quantity_kg: txn.quantity_kg,
            quantity_before_meters: txn.quantity_before_meters.unwrap_or(Decimal::ZERO),
            quantity_before_kg: txn.quantity_before_kg.unwrap_or(Decimal::ZERO),
            quantity_after_meters: txn.quantity_after_meters.unwrap_or(Decimal::ZERO),
            quantity_after_kg: txn.quantity_after_kg.unwrap_or(Decimal::ZERO),
            source_bill_type: txn.source_bill_type,
            source_bill_no: txn.source_bill_no,
            remarks: txn.notes,
            created_at: txn.created_at,
        })
        .collect();

    Ok(Json(crate::utils::response::ApiResponse::success(
        PaginatedResponse::new(transaction_responses, total, page, page_size),
    )))
}

/// 库存流水归属过滤：created_by 是本表真实写入列，行级范围在构造查询时下推，
/// items 与 total 取自同一查询；筛选/排序/分页口径与库存流水服务的列表查询一致。
/// 本表无 department_id 列，dept 分支按可见部门成员集合过滤归属人。
async fn list_transactions_in_scope(
    db: &sea_orm::DatabaseConnection,
    params: ListTransactionParams,
    page: u64,
    page_size: u64,
    ctx: &DataScopeContext,
) -> Result<(Vec<inventory_transaction::Model>, u64), AppError> {
    let mut query = apply_data_scope(
        inventory_transaction::Entity::find(),
        ctx,
        inventory_transaction::Column::CreatedBy,
        inventory_transaction::Column::CreatedBy,
    )
    .order_by(
        inventory_transaction::Column::CreatedAt,
        sea_orm::Order::Asc,
    );

    if let Some(batch) = params.batch_no {
        query = query.filter(inventory_transaction::Column::BatchNo.eq(batch));
    }
    if let Some(color) = params.color_no {
        query = query.filter(inventory_transaction::Column::ColorNo.eq(color));
    }
    if let Some(pid) = params.product_id {
        query = query.filter(inventory_transaction::Column::ProductId.eq(pid));
    }
    if let Some(wid) = params.warehouse_id {
        query = query.filter(inventory_transaction::Column::WarehouseId.eq(wid));
    }
    if let Some(transaction_type) = params.transaction_type {
        query = query.filter(inventory_transaction::Column::TransactionType.eq(transaction_type));
    }
    if let Some(start_date) = params.start_date {
        query = query.filter(inventory_transaction::Column::CreatedAt.gte(start_date));
    }
    if let Some(end_date) = params.end_date {
        query = query.filter(inventory_transaction::Column::CreatedAt.lte(end_date));
    }

    paginate_with_total(query.paginate(db, page_size), page).await
}

/// 获取库存汇总（按批次 + 色号）；查询参数 - `page`: 页码，默认为1 - `page_size`: 每页大小，默认为20 - `warehouse_id`:
/// 仓库ID筛选 - `product_id`: 产品ID筛选 - `batch_no`: 批次号筛选 - `color_no`: 色号筛选 - `grade`: 等级筛选
pub async fn get_inventory_summary(
    State(state): State<AppState>,
    _auth: AuthContext,
    Query(params): Query<ListStockFabricParams>,
) -> Result<
    Json<
        crate::utils::response::ApiResponse<
            crate::utils::response::PaginatedResponse<InventorySummaryItem>,
        >,
    >,
    AppError,
> {
    let service = InventoryStockService::new(state.db.clone());

    let page = params.page.unwrap_or(1).clamp(1, 1000); // 批次 95 P3-3~8：分页 clamp 防 DoS
    let page_size = params.page_size.unwrap_or(20).clamp(1, 100);

    let (summary_items, total) = service
        .get_inventory_summary(
            crate::services::inventory_stock_query::InventorySummaryQuery {
                warehouse_id: params.warehouse_id,
                product_id: params.product_id,
                batch_no: params.batch_no,
                color_no: params.color_no,
                grade: params.grade,
                page,
                page_size,
            },
        )
        .await?;

    let summary: Vec<InventorySummaryItem> = summary_items
        .into_iter()
        .map(|item| InventorySummaryItem {
            product_id: item.product_id,
            product_name: item.product_name,
            batch_no: item.batch_no,
            color_no: item.color_no,
            grade: item.grade,
            total_quantity_meters: item.total_quantity_meters,
            total_quantity_kg: item.total_quantity_kg,
            warehouse_name: item.warehouse_name,
        })
        .collect();

    let paginated_response = crate::utils::response::PaginatedResponse {
        items: summary,
        total,
        page,
        page_size,
    };

    Ok(Json(crate::utils::response::ApiResponse::success(
        paginated_response,
    )))
}

pub async fn get_stock_by_product(
    _auth: AuthContext,
    State(state): State<AppState>,
    Path(product_id): Path<i32>,
    Query(query): Query<PageRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let service = InventoryStockService::new(state.db.clone());

    // v11 批次 36 修复：page_size clamp 防止 DoS（PageRequest 自带 limit 方法但此处未调用，直接透传原始值）
    let page_size = query.page_size.clamp(1, 100);
    // 批次 98 P2-A 修复（v5 复审）：page clamp 防 DoS
    let page = query.page.clamp(1, 1000);
    // service 已返回 AppError（DbErr 经 From<DbErr> 按约束名归 DATABASE_ERROR 族），
    // 直接 `?` 透传保留真实 status/code；此前 map_err(internal) 重包会把 4xx/分类错误
    // 伪装成 500 且把错误原文拼进入参文案（销售发货提交链取可发库存的实际站点）。
    let (stocks, total) = service
        .get_stock_by_product(product_id, page, page_size)
        .await?;

    let result = serde_json::json!({
        "items": stocks,
        "total": total,
        "page": page,
        "page_size": page_size,
    });

    Ok(Json(ApiResponse::success(result)))
}

/// 获取库存告警
/// GET /api/v1/erp/inventory/stock/alerts
pub async fn get_stock_alerts(
    _auth: AuthContext,
    State(state): State<AppState>,
    Query(query): Query<StockAlertQuery>,
) -> Result<Json<ApiResponse<PaginatedResponse<StockAlertRow>>>, AppError> {
    let service = InventoryStockService::new(state.db.clone());

    // 错误原样透传（保留 NotFound/Business 等分类），不再一律压成 internal
    let alerts = service.get_stock_alerts(query).await?;

    Ok(Json(ApiResponse::success(alerts)))
}
