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
use sea_orm::{
    ColumnTrait, Condition, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};
use serde::{Deserialize, Serialize};

use crate::container::AppState;
use crate::models::{
    customer, logistics_waybill, production_order, sales_contract, sales_order, sales_quotation,
};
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

/// 报价单搜索响应（数据库 LIKE 兜底形态，与前端 GlobalSearch 报价单分组逐键对齐）
#[derive(Debug, Serialize)]
pub struct QuotationSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<QuotationHit>,
}

/// 报价单搜索响应行
#[derive(Debug, Serialize)]
pub struct QuotationHit {
    pub id: i64,
    pub quotation_no: String,
    pub customer_name: String,
    pub status: String,
}

/// 销售合同搜索响应（数据库 LIKE 形态，字段与前端 GlobalSearch 合同分组逐键对齐）
#[derive(Debug, Serialize)]
pub struct SalesContractSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<SalesContractHit>,
}

/// 销售合同搜索响应行
#[derive(Debug, Serialize)]
pub struct SalesContractHit {
    pub id: i32,
    pub contract_no: String,
    pub contract_name: String,
    pub customer_name: Option<String>,
    pub status: String,
}

/// 运单搜索响应（数据库 LIKE 形态，字段与前端 GlobalSearch 运单分组逐键对齐）
#[derive(Debug, Serialize)]
pub struct WaybillSearchResponse {
    pub total: i64,
    pub took_ms: i64,
    pub hits: Vec<WaybillHit>,
}

/// 运单搜索响应行
#[derive(Debug, Serialize)]
pub struct WaybillHit {
    pub id: i32,
    pub order_id: i32,
    pub order_type: Option<String>,
    pub logistics_company: String,
    pub tracking_number: String,
    pub status: Option<String>,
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
/// ES 报错或 0 命中时回退数据库 LIKE（客户名/编码），未配置 ES 的部署同样可搜客户名。
pub async fn search_customers(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<CustomerSearchResponse>>, AppError> {
    let keyword = params.q.clone().unwrap_or_default();
    let query: SearchQuery = params.into();
    let result = match state.search_client.search(indices::CUSTOMERS, &query).await {
        Ok(result) => result,
        Err(e) => {
            tracing::warn!(
                error = %e,
                keyword = %keyword,
                "客户 ES 搜索失败，转为数据库 LIKE 兜底"
            );
            let hits = fallback_customer_hits(&state.db, &keyword).await?;
            return Ok(Json(ApiResponse::success(CustomerSearchResponse {
                total: hits.len() as i64,
                took_ms: 0,
                hits,
            })));
        }
    };

    let hits: Vec<CustomerDoc> = result
        .hits
        .into_iter()
        .filter_map(|hit| serde_json::from_value(hit.source).ok())
        .collect();
    if hits.is_empty() {
        let fallback = fallback_customer_hits(&state.db, &keyword).await?;
        return Ok(Json(ApiResponse::success(CustomerSearchResponse {
            total: fallback.len() as i64,
            took_ms: result.took_ms,
            hits: fallback,
        })));
    }

    Ok(Json(ApiResponse::success(CustomerSearchResponse {
        total: result.total,
        took_ms: result.took_ms,
        hits,
    })))
}

/// 数据库 LIKE 兜底查询客户（客户名或编码），按主键倒序取前 20 行。
async fn fallback_customer_hits(
    db: &DatabaseConnection,
    keyword: &str,
) -> Result<Vec<CustomerDoc>, AppError> {
    if keyword.trim().is_empty() {
        return Ok(Vec::new());
    }
    let pattern = safe_like_pattern(keyword);
    let rows = customer::Entity::find()
        .filter(
            Condition::any()
                .add(customer::Column::CustomerName.like(pattern.clone()))
                .add(customer::Column::CustomerCode.like(pattern)),
        )
        .order_by_desc(customer::Column::Id)
        .limit(20)
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| CustomerDoc {
            id: row.id,
            code: row.customer_code,
            name: row.customer_name,
            contact_person: row.contact_person,
            phone: row.contact_phone,
            email: row.contact_email,
            address: row.address,
            tier: row.tier.unwrap_or_default(),
        })
        .collect())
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

/// GET /search/quotations?q=...；按报价单号 LIKE 匹配，客户名一次批量补全（无逐行 N+1）。
/// 全局搜索此前只覆盖销售/生产单号，报价单号无匹配；本端点与销售单号同形态走数据库真值，
/// 不依赖 ES 索引（未配置 ES 的环境同样可搜）。
pub async fn search_quotations(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<QuotationSearchResponse>>, AppError> {
    let keyword = params.q.unwrap_or_default();
    if keyword.trim().is_empty() {
        return Ok(Json(ApiResponse::success(QuotationSearchResponse {
            total: 0,
            took_ms: 0,
            hits: Vec::new(),
        })));
    }
    let quotations = sales_quotation::Entity::find()
        .filter(sales_quotation::Column::QuotationNo.like(safe_like_pattern(&keyword)))
        .order_by_desc(sales_quotation::Column::Id)
        .limit(20)
        .all(&*state.db)
        .await?;
    let customer_ids: Vec<i32> = quotations.iter().map(|q| q.customer_id).collect();
    let customer_names = if customer_ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        customer::Entity::find()
            .filter(customer::Column::Id.is_in(customer_ids.iter().copied()))
            .all(&*state.db)
            .await?
            .into_iter()
            .map(|row| (row.id, row.customer_name))
            .collect()
    };
    let hits: Vec<QuotationHit> = quotations
        .into_iter()
        .map(|q| QuotationHit {
            id: q.id,
            quotation_no: q.quotation_no,
            customer_name: customer_names
                .get(&q.customer_id)
                .cloned()
                .unwrap_or_default(),
            status: q.status,
        })
        .collect();
    Ok(Json(ApiResponse::success(QuotationSearchResponse {
        total: hits.len() as i64,
        took_ms: 0,
        hits,
    })))
}

/// GET /search/sales-contracts?q=...；按合同单号/合同名称 LIKE 匹配，不与 ES 索引耦合
/// （全局搜索此前只覆盖销售/生产单号与报价单号，销售合同无匹配）。
pub async fn search_sales_contracts(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<SalesContractSearchResponse>>, AppError> {
    let keyword = params.q.unwrap_or_default();
    if keyword.trim().is_empty() {
        return Ok(Json(ApiResponse::success(SalesContractSearchResponse {
            total: 0,
            took_ms: 0,
            hits: Vec::new(),
        })));
    }
    let pattern = safe_like_pattern(&keyword);
    let contracts = sales_contract::Entity::find()
        .filter(
            Condition::any()
                .add(sales_contract::Column::ContractNo.like(pattern.clone()))
                .add(sales_contract::Column::ContractName.like(pattern)),
        )
        .order_by_desc(sales_contract::Column::Id)
        .limit(20)
        .all(&*state.db)
        .await?;
    let hits: Vec<SalesContractHit> = contracts
        .into_iter()
        .map(|c| SalesContractHit {
            id: c.id,
            contract_no: c.contract_no,
            contract_name: c.contract_name,
            customer_name: c.customer_name,
            status: c.status,
        })
        .collect();
    Ok(Json(ApiResponse::success(SalesContractSearchResponse {
        total: hits.len() as i64,
        took_ms: 0,
        hits,
    })))
}

/// GET /search/waybills?q=...；按运单号/物流公司 LIKE 匹配（运单并入发货单口径，运单号即出货单号）。
pub async fn search_waybills(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<ApiResponse<WaybillSearchResponse>>, AppError> {
    let keyword = params.q.unwrap_or_default();
    if keyword.trim().is_empty() {
        return Ok(Json(ApiResponse::success(WaybillSearchResponse {
            total: 0,
            took_ms: 0,
            hits: Vec::new(),
        })));
    }
    let pattern = safe_like_pattern(&keyword);
    let waybills = logistics_waybill::Entity::find()
        .filter(
            Condition::any()
                .add(logistics_waybill::Column::TrackingNumber.like(pattern.clone()))
                .add(logistics_waybill::Column::LogisticsCompany.like(pattern)),
        )
        .order_by_desc(logistics_waybill::Column::Id)
        .limit(20)
        .all(&*state.db)
        .await?;
    let hits: Vec<WaybillHit> = waybills
        .into_iter()
        .map(|w| WaybillHit {
            id: w.id,
            order_id: w.order_id,
            order_type: w.order_type,
            logistics_company: w.logistics_company,
            tracking_number: w.tracking_number,
            status: w.status,
        })
        .collect();
    Ok(Json(ApiResponse::success(WaybillSearchResponse {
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
