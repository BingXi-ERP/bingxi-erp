//! 属性测试：收货转应付金额守恒——账面应付 = 收货不含税基 + 进项税，且幂等不重复生成。
//!
//! 不变量背景：采购收货转入应付时，若账面额与收货单金额脱钩（取错列、漏加进项税、
//! 或重复生成两张应付），付款核销会把负债多冲/双冲，对账与资产负债表失真。
//!
//! 本测试锁定三个不变量（收货行不回指采购订单行时进项税恒为 0，价税取值退化为纯守恒，
//! 使断言不依赖税率推导；税率路径由既有 purchase_receipt 契约测试覆盖）：
//! 1. `ap_invoice.amount == receipt.total_amount`（进项税=0 时含税=不含税）；
//! 2. `unpaid_amount == amount` 且 `paid_amount == 0`（新生成的应付未核销）；
//! 3. 同一入库单重复结算被拒，且该来源应付行数恒为 1（不双生）。
//!
//! 覆盖策略：真 PG（setup_test_db 已迁移并清库；nextest 配置层 max-threads=1），走实时
//! `ApInvoiceService::auto_generate_from_receipt`——含质检门、取号（pg_advisory_xact_lock）、
//! 建单、提交后生成应付凭证全链路，无 mock。

mod test_common;

use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    Set,
};

use bingxi_backend::models::status::purchase_inventory::purchase_receipt as purchase_receipt_status;
use bingxi_backend::models::status::purchase_inventory::purchase_receipt_inspection;
use bingxi_backend::models::{
    ap_invoice, product, purchase_receipt, purchase_receipt_item, supplier, warehouse,
};
use bingxi_backend::services::ap_invoice_service::ApInvoiceService;

const TEST_USER_ID: i32 = 1;

fn unique_tag() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("系统时间早于 Unix 纪元")
        .as_nanos() as u64
}

fn dec(s: &str) -> Decimal {
    s.parse::<Decimal>().expect("合法十进制字面量")
}

async fn seed_supplier(db: &DatabaseConnection, tag: u64) -> i32 {
    let now = Utc::now();
    supplier::ActiveModel {
        supplier_code: Set(format!("SUP-RCV-{tag:020}")),
        supplier_name: Set("收货转应付守恒供应商".to_string()),
        supplier_short_name: Set("收货守恒供应".to_string()),
        supplier_type: Set("面料供应商".to_string()),
        credit_code: Set(format!("91330000RC{:08}", tag % 100_000_000)),
        registered_address: Set("测试注册地址".to_string()),
        legal_representative: Set("测试法人".to_string()),
        registered_capital: Set(Decimal::ZERO),
        establishment_date: Set(NaiveDate::from_ymd_opt(2020, 1, 1).expect("合法日期")),
        taxpayer_type: Set("一般纳税人".to_string()),
        bank_name: Set("测试银行".to_string()),
        bank_account: Set(format!("622200{:010}", tag % 10_000_000_000)),
        contact_phone: Set("0571-00000000".to_string()),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        is_processor: Set(false),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 suppliers 父行失败")
    .id
}

/// 种一行仓库：purchase_receipt.warehouse_id 有 FK 指向 warehouses，setup_test_db 清空业务表后
/// 不能假设 id=1 存在，必须自种父行。
async fn seed_warehouse(db: &DatabaseConnection, tag: u64) -> i32 {
    let now = Utc::now();
    warehouse::ActiveModel {
        warehouse_code: Set(format!("WH-RCV-{tag:020}")),
        name: Set(format!("收货守恒仓 {tag}")),
        is_default: Set(false),
        is_active: Set(true),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 warehouses 父行失败")
    .id
}

/// 质检合格、金额为 total_amount 的收货单；不回挂采购订单行（进项税恒 0，价税守恒可纯断言）。
async fn seed_receipt(
    db: &DatabaseConnection,
    supplier_id: i32,
    warehouse_id: i32,
    total: Decimal,
    tag: u64,
) -> i32 {
    let now = Utc::now();
    purchase_receipt::ActiveModel {
        receipt_no: Set(format!("GR-RCV-{tag:020}")),
        supplier_id: Set(supplier_id),
        receipt_date: Set(NaiveDate::from_ymd_opt(2026, 6, 1).expect("合法日期")),
        warehouse_id: Set(warehouse_id),
        inspection_status: Set(purchase_receipt_inspection::PASSED.to_string()),
        receipt_status: Set(purchase_receipt_status::DRAFT.to_string()),
        total_quantity: Set(Decimal::from(10)),
        total_quantity_alt: Set(Decimal::from(10)),
        total_amount: Set(total),
        created_by: Set(TEST_USER_ID),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 purchase_receipt 失败")
    .id
}

/// 种一行产品：purchase_receipt_item.product_id 有 FK 指向 products，setup_test_db 清空业务表后
/// 不能假设 id=1 存在，必须自种父行。
async fn seed_product(db: &DatabaseConnection, tag: u64) -> i32 {
    let now = Utc::now();
    product::ActiveModel {
        name: Set(format!("收货守恒坯布-{tag:020}")),
        code: Set(format!("PRD-RCV-{tag:020}")),
        unit: Set("米".to_string()),
        status: Set("active".to_string()),
        is_deleted: Set(false),
        product_type: Set("fabric".to_string()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 products 父行失败")
    .id
}

/// 收货明细行：不回指订单行（order_item_id=None）→ 进项税解析为 0。
async fn seed_receipt_item(
    db: &DatabaseConnection,
    receipt_id: i32,
    product_id: i32,
    quantity: Decimal,
    amount: Decimal,
    tag: u64,
) {
    purchase_receipt_item::ActiveModel {
        receipt_id: Set(receipt_id),
        order_item_id: Set(None),
        line_no: Set(1),
        product_id: Set(product_id),
        material_code: Set(format!("RCV-{tag:020}")),
        material_name: Set("收货守恒坯布".to_string()),
        batch_no: Set(Some(format!("B-{tag:020}"))),
        quantity: Set(quantity),
        quantity_alt: Set(Some(quantity)),
        unit_master: Set("米".to_string()),
        amount: Set(Some(amount)),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 purchase_receipt_item 失败");
}

async fn ap_invoices_of_receipt(
    db: &DatabaseConnection,
    receipt_id: i32,
) -> Vec<ap_invoice::Model> {
    ap_invoice::Entity::find()
        .filter(ap_invoice::Column::SourceType.eq("PURCHASE_RECEIPT"))
        .filter(ap_invoice::Column::SourceId.eq(receipt_id))
        .all(db)
        .await
        .expect("应付行查询失败")
}

#[tokio::test]
async fn receipt_to_payable_conserves_amount_and_rejects_duplicate() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let supplier_id = seed_supplier(&db, tag).await;
    let warehouse_id = seed_warehouse(&db, tag).await;
    let product_id = seed_product(&db, tag).await;
    let total = dec("2500.00");
    let receipt_id = seed_receipt(&db, supplier_id, warehouse_id, total, tag).await;
    seed_receipt_item(&db, receipt_id, product_id, Decimal::from(10), total, tag).await;

    let service = ApInvoiceService::new(Arc::new(db.clone()));
    let invoice = service
        .auto_generate_from_receipt(receipt_id, TEST_USER_ID)
        .await
        .expect("质检合格且未生成过应付的收货单应结算成功");

    // 不变量 1：进项税=0 时，账面应付恒等于收货不含税基
    assert_eq!(
        invoice.amount, total,
        "账面应付必须等于收货单金额（进项税=0 时含税=不含税），实际 {}",
        invoice.amount
    );
    // 不变量 2：新生成应付未核销
    assert_eq!(
        invoice.unpaid_amount, invoice.amount,
        "新生成的应付未核销，unpaid 必须等于 amount"
    );
    assert_eq!(
        invoice.paid_amount,
        Decimal::ZERO,
        "新生成应付的已付额必须为 0"
    );
    assert_eq!(
        invoice.source_id,
        Some(receipt_id),
        "应付必须回挂本收货单来源"
    );

    // 不变量 3：重复结算整单被拒，且来源应付行数恒为 1
    let repeat = service
        .auto_generate_from_receipt(receipt_id, TEST_USER_ID)
        .await;
    assert!(repeat.is_err(), "同一入库单重复结算必须被重复生成检查拒绝");
    let rows = ap_invoices_of_receipt(&db, receipt_id).await;
    assert_eq!(
        rows.len(),
        1,
        "同一入库单的应付行数必须恒为 1，实际 {} 行——重复生成检查被绕过会双生负债",
        rows.len()
    );
}

#[tokio::test]
async fn pending_inspection_receipt_is_rejected_before_any_payable_written() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let supplier_id = seed_supplier(&db, tag).await;
    let warehouse_id = seed_warehouse(&db, tag).await;
    let total = dec("1800.00");

    // 质检未完成的收货单：结算必须在写任何应付行之前被门控拒绝
    let now = Utc::now();
    let receipt_id = purchase_receipt::ActiveModel {
        receipt_no: Set(format!("GR-RCV-PEND-{tag:020}")),
        supplier_id: Set(supplier_id),
        receipt_date: Set(NaiveDate::from_ymd_opt(2026, 6, 1).expect("合法日期")),
        warehouse_id: Set(warehouse_id),
        inspection_status: Set(purchase_receipt_inspection::PENDING.to_string()),
        receipt_status: Set(purchase_receipt_status::DRAFT.to_string()),
        total_quantity: Set(Decimal::from(10)),
        total_quantity_alt: Set(Decimal::from(10)),
        total_amount: Set(total),
        created_by: Set(TEST_USER_ID),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&db)
    .await
    .expect("夹具：种 PENDING 收货单失败")
    .id;

    let service = ApInvoiceService::new(Arc::new(db.clone()));
    let result = service
        .auto_generate_from_receipt(receipt_id, TEST_USER_ID)
        .await;
    assert!(result.is_err(), "质检未完成的收货单必须被拒绝结算");

    let count = ap_invoice::Entity::find()
        .filter(ap_invoice::Column::SourceType.eq("PURCHASE_RECEIPT"))
        .filter(ap_invoice::Column::SourceId.eq(receipt_id))
        .count(&db)
        .await
        .expect("应付计数失败");
    assert_eq!(count, 0, "被门控拒绝时不得落任何应付行（拒绝须先于写入）");
}
