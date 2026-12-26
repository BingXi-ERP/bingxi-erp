//! P9-8 搜索 API 路由（ 真实接入 SearchClient）
//!
//! 提供 3 个搜索端点：
//! - GET /search/sales-orders?q=...  销售订单搜索
//! - GET /search/customers?q=...      客户搜索
//! - GET /search/products?q=...       产品搜索
//!
//!  P0-1 修复：3 个端点从 stub 真实接入 SearchClient。
//! - 注入 AppState 获取 search_client
//! - 调用 search_client.search() 执行真实搜索
//! - 将 SearchResult<serde_json::Value> 反序列化为对应 Doc 类型
//! - 错误处理从 StatusCode 改为 AppError

use axum::Json;
use axum::extract::{Query, State};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect};
use serde::{Deserialize, Serialize};

use crate::container::AppState;
use crate::models::{customer, production_order, sales_order};
use crate::search::{CustomerDoc, DocType, ProductDoc, SalesOrderDoc, SearchQuery, indices};
use crate::utils::error::AppError;
use crate::utils::response::ApiResponse;
use crate::utils::sql_escape::safe_like_pattern;

/// 搜索端点
#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub from: Option<i64>,
    pub size: Option<i64>,
    pub status: Option<String>,
    pub tier: Option<String>,
    pub category: Option<String>,
}

impl From<SearchParams> for SearchQuery {
    fn from(p: SearchParams) -> Self {
        let mut q = SearchQuery::new();
        if let Some(keyword) = p.q {
            q = q.with_keyword(keyword);
        }
        if let Some(s) = p.status {
            q = q.with_filter("status", s);
        }
        if let Some(t) = p.tier {
            q = q.with_filter("tier", t);
        }
        if let Some(c) = p.category {
            q = q.with_filter("category", c);
        }
        if let (Some(f), Some(s)) = (p.from, p.size) {
            q = q.with_pagination(f, s);
        }
        q
    }
}

/// 销售订单搜索响应
#[derive(Debug, Serialize)]
pub struct SalesOrderSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<SalesOrderDoc>,
}

/// 客户搜索响应
#[derive(Debug, Serialize)]
pub struct CustomerSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<CustomerDoc>,
}

/// 产品搜索响应
#[derive(Debug, Serialize)]
pub struct ProductSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<ProductDoc>,
}

/// 生产订单搜索响应（数据库兜底形态，字段与前端 GlobalSearch 生产订单分组逐键对齐）
#[derive(Debug, Serialize)]
pub struct ProductionOrderSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<ProductionOrderHit>,
}

/// 生产订单搜索响应行
#[derive(Debug, Serialize)]
pub struct ProductionOrderHit {
    pub id: i32,
    pub order_no: String,
    pub status: String,
    pub product_id: i32,
}

/// 数据库 LIKE 兜底查询销售订单（ES 报错或 0 命中时启用）。
///
/// 查询 `sales_orders.order_no` LIKE 关键字，按主键倒序取前 20 行；客户名按命中的
/// 客户 ID 一次性批量补全（无逐行 N+1）。出参仍复用 ES 的 [`SalesOrderDoc`] 键形状，
/// 全局搜索只消费单号/客户名/金额/状态，明细项在搜索摘要中不展开，保持空数组。
async fn fallback_sales_order_hits(
    db: &DatabaseConnection,
    keyword: &str,
) -> Result<Vec<SalesOrderDoc>, AppError> {
    if keyword.trim().is_empty() {
        return Ok(Vec::new());
    }
    let orders = sales_order::Entity::find()
        .filter(sales_order::Column::OrderNo.like(safe_like_pattern(keyword)))
        .order_by_desc(sales_order::Column::Id)
        .limit(20)
        .all(db)
        .await?;
    let customer_ids: Vec<i32> = orders.iter().map(|order| order.customer_id).collect();
    let customer_names = if customer_ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        customer::Entity::find()
            .filter(customer::Column::Id.is_in(customer_ids.iter().copied()))
            .all(db)
            .await?
            .into_iter()
            .map(|row| (row.id, row.customer_name))
            .collect()
    };
    Ok(orders
        .into_iter()
        .map(|order| SalesOrderDoc {
            order_no: order.order_no,
            customer_id: order.customer_id,
            customer_name: customer_names
                .get(&order.customer_id)
                .cloned()
                .unwrap_or_default(),
            total_amount: order
                .total_amount
                .to_string()
                .parse::<f64>()
                .unwrap_or_default(),
            status: order.status,
            created_at: order.created_at,
            items: Vec::new(),
        })
        .collect())
}

/// GET /search/sales-orders?q=...； P0-1 修复：从 stub 真实接入 SearchClient
pub async fn search_sales_orders(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<SalesOrderSearchResponse>>, AppError> {
    let keyword = params.q.clone().unwrap_or_default();
    let query: SearchQuery = params.into();
    let result = match state
        .search_client
        .search(indices::SALES_ORDERS, &query)
        .await
    {
        Ok(result) => result,
        Err(e) => {
            tracing::warn!(
                error = %e,
                keyword = %keyword,
                "销售订单 ES 搜索失败，转为数据库 LIKE 兜底"
            );
            let hits = fallback_sales_order_hits(&state.db, &keyword).await?;
            return Ok(Json(ApiResponse::success(SalesOrderSearchResponse {
                total: hits.len() as i64,
                took_ms: 0,
                hits,
            })));
        }
    };

    // 将 serde_json::Value 反序列化为 SalesOrderDoc
    let hits: Vec<SalesOrderDoc> = result
        .hits
        .into_iter()
        .filter_map(|hit| serde_json::from_value(hit.source).ok())
        .collect();
    if hits.is_empty() {
        let fallback = fallback_sales_order_hits(&state.db, &keyword).await?;
        return Ok(Json(ApiResponse::success(SalesOrderSearchResponse {
            total: fallback.len() as i64,
            took_ms: result.took_ms,
            hits: fallback,
        })));
    }

    Ok(Json(ApiResponse::success(SalesOrderSearchResponse {
        total: result.total,
        took_ms: result.took_ms,
        hits,
    })))
}

/// GET /search/customers?q=...； P0-1 修复：从 stub 真实接入 SearchClient
pub async fn search_customers(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<CustomerSearchResponse>>, AppError> {
    let query: SearchQuery = params.into();
    let result = state
        .search_client
        .search(indices::CUSTOMERS, &query)
        .await
        .map_err(|e| AppError::internal(format!("搜索客户失败: {}", e)))?;

    let hits: Vec<CustomerDoc> = result
        .hits
        .into_iter()
        .filter_map(|hit| serde_json::from_value(hit.source).ok())
        .collect();

    Ok(Json(ApiResponse::success(CustomerSearchResponse {
        total: result.total,
        took_ms: result.took_ms,
        hits,
    })))
}

/// GET /search/products?q=...； P0-1 修复：从 stub 真实接入 SearchClient
pub async fn search_products(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<ProductSearchResponse>>, AppError> {
    let query: SearchQuery = params.into();
    let result = state
        .search_client
        .search(indices::PRODUCTS, &query)
        .await
        .map_err(|e| AppError::internal(format!("搜索产品失败: {}", e)))?;

    let hits: Vec<ProductDoc> = result
        .hits
        .into_iter()
        .filter_map(|hit| serde_json::from_value(hit.source).ok())
        .collect();

    Ok(Json(ApiResponse::success(ProductSearchResponse {
        total: result.total,
        took_ms: result.took_ms,
        hits,
    })))
}

/// GET /search/production-orders?q=...；生产订单按单号数据库 LIKE 搜索。
///
/// 生产订单未接入 ES 同步，直接查 `production_orders.order_no`，按主键倒序取前 20 行，
/// 返回前端全局搜索定位生产列表所需的最小真实列。
pub async fn search_production_orders(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<ProductionOrderSearchResponse>>, AppError> {
    let keyword = params.q.clone().unwrap_or_default();
    if keyword.trim().is_empty() {
        return Ok(Json(ApiResponse::success(ProductionOrderSearchResponse {
            total: 0,
            took_ms: 0,
            hits: Vec::new(),
        })));
    }
    let hits: Vec<ProductionOrderHit> = production_order::Entity::find()
        .filter(production_order::Column::OrderNo.like(safe_like_pattern(&keyword)))
        .order_by_desc(production_order::Column::Id)
        .limit(20)
        .all(&*state.db)
        .await?
        .into_iter()
        .map(|order| ProductionOrderHit {
            id: order.id,
            order_no: order.order_no,
            status: order.status,
            product_id: order.product_id,
        })
        .collect();
    Ok(Json(ApiResponse::success(ProductionOrderSearchResponse {
        total: hits.len() as i64,
        took_ms: 0,
        hits,
    })))
}

/// GET /search/doc-types - 列出可用文档类型 + 各索引文档数（  P2-D：接入 DocType + doc_count 公共 API；缺陷 5：覆盖全部 20 类业务索引）
pub async fn list_doc_types(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, AppError> {
    let types = DocType::all();
    let mut result: Vec<serde_json::Value> = Vec::with_capacity(types.len());
    for t in &types {
        let count = state.search_client.doc_count(t.index()).await;
        result.push(serde_json::json!({
            "type": format!("{:?}", t),
            "index": t.index(),
            "desc_zh": t.desc_zh(),
            "doc_count": count,
        }));
    }
    Ok(Json(ApiResponse::success(result)))
}
