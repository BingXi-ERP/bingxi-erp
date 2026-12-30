//! 报价单指导价预查与批量透出契约锁（后端线）
//!
//! 锁口径（与 `services/quotation_guide_price_service.rs` 单行审批门同源）：
//! - 指导价来源是 `product_color_price.base_price`（默认色价，未绑定特定客户），
//!   再按客户等级套折扣（仅 VIP 95 折），得到该行的「应价」作为比较基准；
//! - 创建态预查接口 `resolve_for_item` 必须与审批门 `guide_price_map` 逐字符同口径，
//!   杜绝两套规则分叉（选行、折扣、生效期、币种全部一致）；
//! - 取不到（无色号候选 / 无生效色价 / 未审批 / 禁用 / 未绑定币种）返回 None，
//!   绝不以 0 冒充指导价。
//!
//! 夹具：真库 `setup_test_db()`（已迁移 PostgreSQL），直接按固定 id 播种色价行
//! （`product_color_price` 主表无外键，可直接插入）。

mod test_common;

use bingxi_backend::decs;
use bingxi_backend::models::{product, product_color, product_color_price};
use bingxi_backend::services::quotation_guide_price_service::QuotationGuidePriceService;
use bingxi_backend::services::test_common::setup_test_db;
use chrono::{NaiveDate, Utc};
use sea_orm::{ActiveModelTrait, DatabaseConnection, Set};
use std::sync::Arc;

const PRICE_A: i64 = 71001; // 通用行（无客户等级）base_price 100，2026-01-01 生效
const PRICE_B: i64 = 71002; // VIP 行（客户等级 VIP）base_price 100
const PRICE_C: i64 = 71003; // 未审批行（approval_status=pending）
const PRICE_D: i64 = 71004; // 禁用行（is_active=false）
const PRICE_E: i64 = 71005; // 过期行（effective_to=2026-06-30）
const PRICE_F: i64 = 71006; // 客户专属行（customer_id 有值）
const PRICE_G: i64 = 71007; // USD 行（币种与 CNY 查询不匹配）

fn now() -> chrono::DateTime<Utc> {
    Utc::now()
}

/// 播种色价行：先按唯一后缀插入真实产品与色号（`product_color_prices` 的
/// product_id/color_id 外键指向这两表），再播种色价行，候选过滤口径与
/// `find_candidate_rows` 逐列对齐。
struct ColorPriceSeed {
    id: i64,
    base_price: rust_decimal::Decimal,
    currency: &'static str,
    customer_level: Option<&'static str>,
    flag: i32,
}

async fn seed_color_prices(db: &Arc<DatabaseConnection>) -> (i64, i64) {
    let suffix = {
        // 每个用例独立 setup_test_db 清表，后缀用固定标记即可，不依赖时间戳
        "GPP"
    };
    let ts = now();
    let product_id = product::ActiveModel {
        name: Set(format!("指导价预查测试面料-{suffix}")),
        code: Set(format!("GP-PREVIEW-{suffix}")),
        unit: Set("米".to_string()),
        status: Set("active".to_string()),
        is_deleted: Set(false),
        product_type: Set("fabric".to_string()),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子产品插入失败")
    .id;

    let color_id = product_color::ActiveModel {
        product_id: Set(product_id),
        color_no: Set(format!("GP-PREVIEW-COLOR-{suffix}")),
        color_name: Set("预查测试色".to_string()),
        color_type: Set("常规色".to_string()),
        extra_cost: Set(decs!(0)),
        is_active: Set(true),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子色号插入失败")
    .id;

    let rows: Vec<ColorPriceSeed> = vec![
        ColorPriceSeed {
            id: PRICE_A,
            base_price: decs!(100),
            currency: "CNY",
            customer_level: None,
            flag: 0,
        },
        ColorPriceSeed {
            id: PRICE_B,
            base_price: decs!(100),
            currency: "CNY",
            customer_level: Some("VIP"),
            flag: 1,
        },
        ColorPriceSeed {
            id: PRICE_C,
            base_price: decs!(100),
            currency: "CNY",
            customer_level: None,
            flag: 2,
        },
        ColorPriceSeed {
            id: PRICE_D,
            base_price: decs!(100),
            currency: "CNY",
            customer_level: None,
            flag: 3,
        },
        ColorPriceSeed {
            id: PRICE_E,
            base_price: decs!(100),
            currency: "CNY",
            customer_level: None,
            flag: 4,
        },
        ColorPriceSeed {
            id: PRICE_F,
            base_price: decs!(100),
            currency: "CNY",
            customer_level: None,
            flag: 5,
        },
        ColorPriceSeed {
            id: PRICE_G,
            base_price: decs!(100),
            currency: "USD",
            customer_level: None,
            flag: 6,
        },
    ];
    for row in rows {
        let id = row.id;
        let base_price = row.base_price;
        let currency = row.currency;
        let customer_level = row.customer_level;
        let flag = row.flag;
        let mut active = product_color_price::ActiveModel {
            id: Set(id),
            product_id: Set(i64::from(product_id)),
            color_id: Set(i64::from(color_id)),
            currency: Set(currency.to_string()),
            base_price: Set(base_price),
            effective_from: Set(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()),
            effective_to: Set(None),
            customer_level: Set(customer_level.map(|l| l.to_string())),
            min_quantity: Set(Some(decs!(1))),
            notes: Set(None),
            created_at: Set(ts),
            updated_at: Set(ts),
            max_quantity: Set(Some(decs!(1000))),
            customer_id: Set(if flag == 5 { Some(9001) } else { None }),
            season: Set(None),
            is_active: Set(flag != 3),
            priority: Set(0),
            created_by: Set(Some(8102)),
            approved_by: Set(Some(8102)),
            approved_at: Set(Some(ts)),
            approval_status: Set(if flag == 2 {
                "PENDING".to_string()
            } else {
                "APPROVED".to_string()
            }),
        };
        if flag == 4 {
            active.effective_to = Set(Some(NaiveDate::from_ymd_opt(2026, 6, 30).unwrap()));
        }
        active
            .insert(db.as_ref())
            .await
            .unwrap_or_else(|e| panic!("种子色价 {id} 插入失败: {e}"));
    }
    (i64::from(product_id), i64::from(color_id))
}

/// test_guide_preview_prefers_customer_level_row
/// VIP 客户优先选客户等级行，并按 VIP 95 折得到应价（与审批门同口径）。
#[tokio::test]
async fn test_guide_preview_prefers_customer_level_row() {
    let db = Arc::new(setup_test_db().await);
    let (product_id, color_id) = seed_color_prices(&db).await;
    let date = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    let guide = QuotationGuidePriceService::resolve_for_item(
        &*db,
        product_id,
        Some(color_id),
        "CNY",
        Some("VIP"),
        date,
    )
    .await
    .unwrap();
    assert_eq!(guide, Some(decs!(95)), "VIP 行 100 元应打 95 折为 95");
}

/// test_guide_preview_generic_row_when_no_vip_level
/// 非 VIP 客户取无等级限制的通用行，无折扣。
#[tokio::test]
async fn test_guide_preview_generic_row_when_no_vip_level() {
    let db = Arc::new(setup_test_db().await);
    let (product_id, color_id) = seed_color_prices(&db).await;
    let date = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    let guide = QuotationGuidePriceService::resolve_for_item(
        &*db,
        product_id,
        Some(color_id),
        "CNY",
        Some("A"),
        date,
    )
    .await
    .unwrap();
    assert_eq!(guide, Some(decs!(100)), "A 级客户取通用行无折扣");
}

/// test_guide_preview_none_when_no_candidates
/// 候选为空（该组合无色价行）时返回 None，绝不造 0。
#[tokio::test]
async fn test_guide_preview_none_when_no_candidates() {
    let db = Arc::new(setup_test_db().await);
    let (product_id, color_id) = seed_color_prices(&db).await;
    let date = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    let got =
        QuotationGuidePriceService::resolve_for_item(&*db, 999999, Some(999999), "CNY", None, date)
            .await
            .unwrap();
    assert_eq!(got, None, "无候选色价行时不得伪造 0 指导价");
}

/// test_guide_preview_filters_by_currency_and_effective_period
/// 币种不符与不在生效期内的候选行必须被过滤掉。
#[tokio::test]
async fn test_guide_preview_filters_by_currency_and_effective_period() {
    let db = Arc::new(setup_test_db().await);
    let (product_id, color_id) = seed_color_prices(&db).await;
    let date = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let guide_usd = QuotationGuidePriceService::resolve_for_item(
        &*db,
        product_id,
        Some(color_id),
        "USD",
        None,
        date,
    )
    .await
    .unwrap();
    assert_eq!(
        guide_usd,
        Some(decs!(100)),
        "USD 查询应命中 USD 行，而非 CNY 行"
    );
    // 过期行：2026-06-30 到期，2026-12-01 查询不得入选
    let expired_product_id = product::ActiveModel {
        name: Set("过期色价测试面料".to_string()),
        code: Set("GP-EXPIRED".to_string()),
        unit: Set("米".to_string()),
        status: Set("active".to_string()),
        is_deleted: Set(false),
        product_type: Set("fabric".to_string()),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("过期组合产品插入失败")
    .id;
    let expired_color_id = product_color::ActiveModel {
        product_id: Set(expired_product_id),
        color_no: Set("GP-EXPIRED-COLOR".to_string()),
        color_name: Set("过期测试色".to_string()),
        color_type: Set("常规色".to_string()),
        extra_cost: Set(decs!(0)),
        is_active: Set(true),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("过期组合色号插入失败")
    .id;
    let expired = product_color_price::ActiveModel {
        id: Set(72002),
        product_id: Set(i64::from(expired_product_id)),
        color_id: Set(i64::from(expired_color_id)),
        currency: Set("CNY".to_string()),
        base_price: Set(decs!(200)),
        effective_from: Set(NaiveDate::from_ymd_opt(2025, 1, 1).unwrap()),
        effective_to: Set(Some(NaiveDate::from_ymd_opt(2026, 6, 30).unwrap())),
        customer_level: Set(None),
        min_quantity: Set(Some(decs!(1))),
        notes: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        max_quantity: Set(Some(decs!(1000))),
        customer_id: Set(None),
        season: Set(None),
        is_active: Set(true),
        priority: Set(0),
        created_by: Set(Some(8102)),
        approved_by: Set(Some(8102)),
        approved_at: Set(Some(now())),
        approval_status: Set("APPROVED".to_string()),
    };
    expired.insert(db.as_ref()).await.unwrap();
    let got = QuotationGuidePriceService::resolve_for_item(
        &*db,
        i64::from(expired_product_id),
        Some(i64::from(expired_color_id)),
        "CNY",
        None,
        date,
    )
    .await
    .unwrap();
    assert_eq!(got, None, "有效期外行不得入选指导价基准");
}

/// test_guide_preview_without_color_uses_product_default
/// 明细行未选色号时按产品默认指导价（同产品生效色价行）取价，且与审批门同口径套客户等级折扣。
#[tokio::test]
async fn test_guide_preview_without_color_uses_product_default() {
    let db = Arc::new(setup_test_db().await);
    let (product_id, _) = seed_color_prices(&db).await;
    let date = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    let got =
        QuotationGuidePriceService::resolve_for_item(&*db, product_id, None, "CNY", None, date)
            .await
            .unwrap();
    assert_eq!(got, Some(decs!(100)), "未选色号时取产品默认指导价 100");
    let vip = QuotationGuidePriceService::resolve_for_item(
        &*db,
        product_id,
        None,
        "CNY",
        Some("VIP"),
        date,
    )
    .await
    .unwrap();
    assert_eq!(vip, Some(decs!(95)), "未选色号的 VIP 行同样按 95 折取应价");
}
