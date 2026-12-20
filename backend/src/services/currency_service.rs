use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::DatabaseConnection;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use std::sync::Arc;

use crate::models::currency::{Entity as CurrencyEntity, Model as CurrencyModel};
use crate::models::exchange_rate::{
    ActiveModel as RateActiveModel, Entity as RateEntity, Model as RateModel,
};
use crate::utils::error::AppError;
use crate::utils::pagination::paginate_with_total;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExchangeRateHistoryModel {
    pub id: i32,
    pub from_currency: String,
    pub to_currency: String,
    pub rate: Decimal,
    pub effective_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub source: Option<String>,
    pub created_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConversionResult {
    pub from_currency: String,
    pub to_currency: String,
    pub original_amount: Decimal,
    pub converted_amount: Decimal,
    pub exchange_rate: Decimal,
    pub conversion_date: NaiveDate,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExternalRateResponse {
    pub from_currency: String,
    pub to_currency: String,
    pub rate: Decimal,
    pub timestamp: chrono::DateTime<Utc>,
    pub source: String,
}

pub struct CurrencyService {
    db: Arc<DatabaseConnection>,
}

impl CurrencyService {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    pub async fn list_currencies(&self) -> Result<Vec<CurrencyModel>, AppError> {
        let models = CurrencyEntity::find()
            .order_by_asc(crate::models::currency::Column::Code)
            .all(&*self.db)
            .await?;

        Ok(models)
    }

    pub async fn get_base_currency(&self) -> Result<Option<CurrencyModel>, AppError> {
        let model = CurrencyEntity::find()
            .filter(crate::models::currency::Column::IsBase.eq(true))
            .one(&*self.db)
            .await?;

        Ok(model)
    }

    /// 新建币种：code 唯一预检（撞 UNIQUE 会退化成 DATABASE_ERROR，须前置转业务错误）+
    /// is_base 互斥（与 set_base_currency 同范式，事务内先把既有本位币置 false）。
    pub async fn create_currency(
        &self,
        code: String,
        name: String,
        symbol: Option<String>,
        is_base: bool,
        precision: Option<i32>,
    ) -> Result<CurrencyModel, AppError> {
        let code = code.trim().to_uppercase();
        let name = name.trim().to_string();
        if code.is_empty() {
            return Err(AppError::validation_displayable("币种代码不能为空"));
        }
        if name.is_empty() {
            return Err(AppError::validation_displayable("币种名称不能为空"));
        }
        if let Some(p) = precision {
            if !(0..=8).contains(&p) {
                return Err(AppError::validation_displayable(
                    "币种精度必须在 0 到 8 之间",
                ));
            }
        }

        let txn = self.db.begin().await?;

        // code 唯一预检：库级有 UNIQUE，但裸撞约束对外只剩脱敏「数据库错误」，故前置点名。
        let dup = CurrencyEntity::find()
            .filter(crate::models::currency::Column::Code.eq(&code))
            .one(&txn)
            .await?;
        if dup.is_some() {
            return Err(AppError::business_displayable(format!(
                "币种代码 {} 已存在",
                code
            )));
        }

        // is_base 互斥：同事务内把既有本位币置 false，保证全局只有一枚本位币。
        if is_base {
            let all_currencies = CurrencyEntity::find().all(&txn).await?;
            for c in all_currencies {
                if c.is_base == Some(true) {
                    let mut active: crate::models::currency::ActiveModel = c.into();
                    active.is_base = Set(Some(false));
                    active.update(&txn).await?;
                }
            }
        }

        let now = Utc::now();
        let active = crate::models::currency::ActiveModel {
            id: sea_orm::ActiveValue::NotSet,
            code: Set(code),
            name: Set(name),
            symbol: Set(symbol),
            precision: Set(precision),
            is_base: Set(Some(is_base)),
            is_active: Set(Some(true)),
            is_deleted: Set(Some(false)),
            created_at: Set(now),
            updated_at: Set(now),
        };
        let created = active.insert(&txn).await?;

        txn.commit().await?;

        Ok(created)
    }

    /// 删除币种（Issue #1554 业务拍板补端点）。
    ///
    /// - 本位币禁止删除（先切其他本位币，与 set_base_currency 互斥口径对齐）。
    /// - 引用校验前置：币种以 code 字符串被业务表引用（无数据库 FK），逐表计数后
    ///   返回带具体引用类型的中文业务错误，而非放行删除后留下孤儿引用数据。
    /// - 汇率记录（exchange_rates.from_currency/to_currency）是该币种的市场行情
    ///   派生数据，随币种级联删除，不作为阻断引用。
    pub async fn delete_currency(&self, currency_id: i32) -> Result<(), AppError> {
        tracing::info!("正在删除币种：{}", currency_id);

        let txn = self.db.begin().await?;

        let model = CurrencyEntity::find_by_id(currency_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("币种不存在：{}", currency_id)))?;

        if model.is_base == Some(true) {
            return Err(AppError::business_displayable(
                "本位币不能删除，请先将其他币种设为本位币".to_string(),
            ));
        }

        let code = model.code.clone();

        // (计数, 引用类型名)；顺序即用户看到的优先级（先单据后档案）。
        macro_rules! count_refs {
            ($entity:ident, $col:expr) => {{
                $entity::Entity::find()
                    .filter($col.eq(code.clone()))
                    .count(&txn)
                    .await?
            }};
        }

        use crate::models::{
            ap_invoice, ap_payment, ap_payment_request, color_price_history, custom_order,
            customer_color_price, fund_account, product_color_price, purchase_order,
            purchase_price, sales_price, sales_quotation,
        };

        let checks: Vec<(u64, &'static str)> = vec![
            (
                count_refs!(ap_invoice, ap_invoice::Column::Currency),
                "应付发票",
            ),
            (
                count_refs!(ap_payment, ap_payment::Column::Currency),
                "付款记录",
            ),
            (
                count_refs!(ap_payment_request, ap_payment_request::Column::Currency),
                "应付付款申请",
            ),
            (
                count_refs!(purchase_order, purchase_order::Column::Currency),
                "采购订单",
            ),
            (
                count_refs!(sales_quotation, sales_quotation::Column::Currency),
                "报价单",
            ),
            (
                count_refs!(custom_order, custom_order::Column::Currency),
                "定制订单",
            ),
            (
                count_refs!(fund_account, fund_account::Column::Currency),
                "资金账户",
            ),
            (
                count_refs!(purchase_price, purchase_price::Column::Currency),
                "采购价目",
            ),
            (
                count_refs!(sales_price, sales_price::Column::Currency),
                "销售价目",
            ),
            (
                count_refs!(product_color_price, product_color_price::Column::Currency),
                "产品色号价格",
            ),
            (
                count_refs!(customer_color_price, customer_color_price::Column::Currency),
                "客户色号价格",
            ),
            (
                count_refs!(color_price_history, color_price_history::Column::Currency),
                "色号价格历史",
            ),
        ];
        for (count, label) in checks {
            if count > 0 {
                return Err(AppError::business_displayable(format!(
                    "该币种已被{}引用，无法删除",
                    label
                )));
            }
        }

        // 汇率派生数据随币种级联删除（from/to 任一端命中即属该币种行情）
        let rates_deleted = crate::models::exchange_rate::Entity::delete_many()
            .filter(
                sea_orm::Condition::any()
                    .add(crate::models::exchange_rate::Column::FromCurrency.eq(code.clone()))
                    .add(crate::models::exchange_rate::Column::ToCurrency.eq(code.clone())),
            )
            .exec(&txn)
            .await?
            .rows_affected;

        CurrencyEntity::delete_many()
            .filter(crate::models::currency::Column::Id.eq(currency_id))
            .exec(&txn)
            .await?;

        txn.commit().await?;

        tracing::info!(
            "币种删除成功：{}（级联删除汇率 {} 条）",
            currency_id,
            rates_deleted
        );
        Ok(())
    }

    /// 设置基础币种（本位币）：事务内先将所有币种 is_base 置 false，再将目标币种置 true
    pub async fn set_base_currency(&self, currency_id: i32) -> Result<CurrencyModel, AppError> {
        let txn = self.db.begin().await?;

        // 校验目标币种存在
        let target = CurrencyEntity::find_by_id(currency_id)
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("币种不存在：{}", currency_id)))?;

        // 先将所有币种 is_base 置 false
        let all_currencies = CurrencyEntity::find().all(&txn).await?;
        for c in all_currencies {
            if c.is_base == Some(true) {
                let mut active: crate::models::currency::ActiveModel = c.into();
                active.is_base = Set(Some(false));
                active.update(&txn).await?;
            }
        }

        // 再将目标币种 is_base 置 true
        let mut target_active: crate::models::currency::ActiveModel = target.into();
        target_active.is_base = Set(Some(true));
        let updated = target_active.update(&txn).await?;

        txn.commit().await?;

        Ok(updated)
    }

    pub async fn list_exchange_rates(
        &self,
        from_currency: Option<String>,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<RateModel>, u64), AppError> {
        let mut select = RateEntity::find();

        if let Some(from) = from_currency {
            select = select.filter(crate::models::exchange_rate::Column::FromCurrency.eq(from));
        }

        // 批次 257 修复：接入 paginate_with_total 统一分页逻辑（内部已处理 saturating_sub(1) 偏移）
        let paginator = select
            .order_by_desc(crate::models::exchange_rate::Column::EffectiveDate)
            .paginate(&*self.db, page_size);

        let (models, total) = paginate_with_total(paginator, page.clamp(1, 1000)).await?;

        Ok((models, total))
    }

    pub async fn get_exchange_rate(
        &self,
        from_currency: &str,
        to_currency: &str,
    ) -> Result<Option<RateModel>, AppError> {
        let model = RateEntity::find()
            .filter(crate::models::exchange_rate::Column::FromCurrency.eq(from_currency))
            .filter(crate::models::exchange_rate::Column::ToCurrency.eq(to_currency))
            .order_by_desc(crate::models::exchange_rate::Column::EffectiveDate)
            .one(&*self.db)
            .await?;

        Ok(model)
    }

    pub async fn create_exchange_rate(
        &self,
        from_currency: String,
        to_currency: String,
        rate: Decimal,
        effective_date: NaiveDate,
    ) -> Result<RateModel, AppError> {
        // TS-S-6 安全加固（2026-06-26）：ISO 4217 币种码校验 + 汇率范围校验
        validate_currency_code(&from_currency)?;
        validate_currency_code(&to_currency)?;
        if rate <= Decimal::ZERO {
            return Err(AppError::business_displayable("汇率必须大于0"));
        }
        // P0-1 历史缺陷值防护（与 ap_invoice_service.rs:92-95 同语义）：
        // 0.01 曾导致本位币换算被缩小 100 倍，任何入口都不得写入
        if rate == Decimal::new(1, 2) {
            return Err(AppError::business(
                "汇率不能为0.01（P0-1历史缺陷值，本位币汇率应为1.0）",
            ));
        }

        let active_model = RateActiveModel {
            from_currency: Set(from_currency),
            to_currency: Set(to_currency),
            rate: Set(rate),
            effective_date: Set(effective_date),
            source: Set(Some("manual".to_string())),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        };

        let model = active_model.insert(&*self.db).await?;

        Ok(model)
    }

    /// 获取汇率历史记录
    pub async fn get_exchange_rate_history(
        &self,
        from_currency: &str,
        to_currency: &str,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
        page: u64,
        page_size: u64,
    ) -> Result<(Vec<ExchangeRateHistoryModel>, u64), AppError> {
        let mut select = RateEntity::find()
            .filter(crate::models::exchange_rate::Column::FromCurrency.eq(from_currency))
            .filter(crate::models::exchange_rate::Column::ToCurrency.eq(to_currency));

        if let Some(start) = start_date {
            select = select.filter(crate::models::exchange_rate::Column::EffectiveDate.gte(start));
        }

        if let Some(end) = end_date {
            select = select.filter(crate::models::exchange_rate::Column::EffectiveDate.lte(end));
        }

        // 批次 257 修复：接入 paginate_with_total 统一分页逻辑（内部已处理 saturating_sub(1) 偏移）
        let paginator = select
            .order_by_desc(crate::models::exchange_rate::Column::EffectiveDate)
            .paginate(&*self.db, page_size);

        let (models, total) = paginate_with_total(paginator, page.clamp(1, 1000)).await?;

        let history: Vec<ExchangeRateHistoryModel> = models
            .into_iter()
            .map(|m| ExchangeRateHistoryModel {
                id: m.id,
                from_currency: m.from_currency,
                to_currency: m.to_currency,
                rate: m.rate,
                effective_date: m.effective_date,
                end_date: None,
                source: m.source,
                created_at: m.created_at,
            })
            .collect();

        Ok((history, total))
    }

    /// 本位币自动换算
    /// 将指定金额从源币种换算为目标币种（通常是本位币）
    pub async fn convert_amount(
        &self,
        from_currency: &str,
        to_currency: &str,
        amount: Decimal,
        conversion_date: Option<NaiveDate>,
    ) -> Result<ConversionResult, AppError> {
        // 如果源币种和目标币种相同，直接返回
        if from_currency == to_currency {
            return Ok(ConversionResult {
                from_currency: from_currency.to_string(),
                to_currency: to_currency.to_string(),
                original_amount: amount,
                converted_amount: amount,
                exchange_rate: Decimal::ONE,
                conversion_date: conversion_date.unwrap_or_else(|| Utc::now().date_naive()),
            });
        }

        // 获取汇率
        let rate_model = self.get_exchange_rate(from_currency, to_currency).await?;

        let rate = match rate_model {
            Some(model) => model.rate,
            None => {
                // 尝试通过本位币进行间接换算
                let base_currency = self.get_base_currency().await?;
                match base_currency {
                    Some(base) => {
                        let from_to_base =
                            self.get_exchange_rate(from_currency, &base.code).await?;
                        let base_to_target =
                            self.get_exchange_rate(&base.code, to_currency).await?;

                        match (from_to_base, base_to_target) {
                            (Some(f2b), Some(b2t)) => f2b.rate * b2t.rate,
                            _ => {
                                return Err(AppError::business(format!(
                                    "无法找到 {} 到 {} 的汇率",
                                    from_currency, to_currency
                                )));
                            }
                        }
                    }
                    None => return Err(AppError::business("未配置本位币")),
                }
            }
        };

        // P3 维度 4 修复（批次 87）：汇率换算补 round_dp(2) 精度归一化
        let converted_amount = (amount * rate).round_dp(2);

        Ok(ConversionResult {
            from_currency: from_currency.to_string(),
            to_currency: to_currency.to_string(),
            original_amount: amount,
            converted_amount,
            exchange_rate: rate,
            conversion_date: conversion_date.unwrap_or_else(|| Utc::now().date_naive()),
        })
    }

    /// 获取外部汇率（真实外部API调用）
    pub async fn fetch_external_rate(
        &self,
        from_currency: &str,
        to_currency: &str,
    ) -> Result<ExternalRateResponse, AppError> {
        // TS-S-6 安全加固（2026-06-26）：ISO 4217 币种码校验，防止 SSRF / 路径操纵
        validate_currency_code(from_currency)?;
        validate_currency_code(to_currency)?;

        // M7 修复（v8 复审）：API URL 从环境变量读取，避免硬编码
        let api_base = std::env::var("EXCHANGE_RATE_API_URL")
            .unwrap_or_else(|_| "https://api.exchangerate-api.com/v4/latest".to_string());
        let url = format!("{}/{}", api_base, from_currency);

        tracing::info!("调用外部汇率API: {} -> {}", from_currency, to_currency);

        // 规则 12 合规：SSRF 防护 - validate_url_and_resolve 校验 URL 并返回安全 IP 列表，
        // resolve_to_addrs 固定连接 IP，消除 DNS Rebinding TOCTOU 漏洞
        let (host, safe_addrs) = crate::utils::ssrf_guard::validate_url_and_resolve(&url)?;

        // 禁止重定向 + 固定 IP 连接，防止 SSRF
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(&host, &safe_addrs)
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|e| AppError::business(format!("HTTP 客户端构建失败: {}", e)))?;

        // V15 P1 20.1-A：注入 traceparent 到汇率 API 出站请求
        let traceparent = crate::observability::trace_context::traceparent_from_current_span();
        let response = client
            .get(&url)
            .header(
                crate::observability::trace_context::TRACEPARENT_HEADER,
                traceparent,
            )
            .send()
            .await
            .map_err(|e| AppError::business(format!("汇率API请求失败: {}", e)))?;

        if !response.status().is_success() {
            return Err(AppError::business(format!(
                "汇率API返回错误: {}",
                response.status()
            )));
        }

        let body = response
            .text()
            .await
            .map_err(|e| AppError::business(format!("读取汇率API响应失败: {}", e)))?;

        let api_response: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| AppError::business(format!("解析汇率API响应失败: {}", e)))?;

        let rates = api_response
            .get("rates")
            .and_then(|r| r.as_object())
            .ok_or_else(|| AppError::business("汇率API响应格式错误"))?;

        let rate = rates
            .get(to_currency)
            .and_then(|r| r.as_f64())
            .ok_or_else(|| {
                AppError::business(format!("未找到汇率: {} -> {}", from_currency, to_currency))
            })?;

        let decimal_rate = crate::utils::decimal::from_f64(rate).unwrap_or(Decimal::ZERO);

        Ok(ExternalRateResponse {
            from_currency: from_currency.to_string(),
            to_currency: to_currency.to_string(),
            rate: decimal_rate,
            timestamp: Utc::now(),
            source: "exchangerate-api.com".to_string(),
        })
    }

    /// 同步外部汇率并保存到数据库
    pub async fn sync_external_rate(
        &self,
        from_currency: &str,
        to_currency: &str,
    ) -> Result<RateModel, AppError> {
        let external_rate = self.fetch_external_rate(from_currency, to_currency).await?;

        let today = Utc::now().date_naive();

        // 保存到数据库
        let model = self
            .create_exchange_rate(
                external_rate.from_currency,
                external_rate.to_currency,
                external_rate.rate,
                today,
            )
            .await?;

        Ok(model)
    }

    /// 批量同步所有活跃币种的汇率
    pub async fn sync_all_rates(&self) -> Result<Vec<RateModel>, AppError> {
        let base_currency = self.get_base_currency().await?;
        let base_code = match base_currency {
            Some(base) => base.code,
            None => return Err(AppError::business("未配置本位币")),
        };

        let currencies = self.list_currencies().await?;
        let mut results = Vec::new();

        for currency in &currencies {
            if currency.code == base_code {
                continue;
            }

            match self.sync_external_rate(&base_code, &currency.code).await {
                Ok(model) => {
                    results.push(model);
                    tracing::info!("同步汇率成功: {} -> {}", base_code, currency.code);
                }
                Err(e) => {
                    tracing::warn!("同步汇率失败: {} -> {} - {}", base_code, currency.code, e);
                }
            }
        }

        Ok(results)
    }

    /// 获取支持的币种列表
    pub async fn get_supported_currencies(&self) -> Result<Vec<String>, AppError> {
        let currencies = self.list_currencies().await?;
        Ok(currencies.iter().map(|c| c.code.clone()).collect())
    }
}

// =====================================================
// TS-S-6 安全加固：币种码校验
// =====================================================

/// L5 修复（v8 复审）：常见 ISO 4217 币种码白名单
/// 防止任意 3 字母组合通过校验（如 "ZZZ"）
const SUPPORTED_CURRENCY_CODES: &[&str] = &[
    "USD", "EUR", "CNY", "JPY", "GBP", "AUD", "CAD", "CHF", "HKD", "SGD", "KRW", "INR", "BRL",
    "RUB", "ZAR", "MXN", "NZD", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "TRY", "ILS", "AED",
    "SAR", "THB", "IDR", "MYR", "PHP", "VND", "TWD", "KZT", "UAH", "RON", "BGN", "HRK", "ISK",
    "MTL",
];

/// 校验 ISO 4217 币种码：必须为 3 个大写字母且在常见币种白名单中
pub fn validate_currency_code(code: &str) -> Result<(), AppError> {
    if code.len() != 3 {
        return Err(AppError::business(format!(
            "币种码 {code} 不是有效的 ISO 4217 代码（必须为3个字符）"
        )));
    }
    if !code.chars().all(|c| c.is_ascii_uppercase()) {
        return Err(AppError::business(format!(
            "币种码 {code} 不是有效的 ISO 4217 代码（必须为大写字母）"
        )));
    }
    // L5 修复：校验币种码是否在常见 ISO 4217 白名单中
    if !SUPPORTED_CURRENCY_CODES.contains(&code) {
        return Err(AppError::business(format!(
            "币种码 {code} 不在支持的 ISO 4217 币种列表中"
        )));
    }
    Ok(())
}
