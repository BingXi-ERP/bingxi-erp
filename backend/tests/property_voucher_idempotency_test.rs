//! 属性测试：凭证按来源单幂等——同一 (source_type, source_bill_id) 至多 1 张凭证。
//!
//! 不变量背景：应付/应收审核在业务事务提交后生成记账凭证；同来源单若重复入账，
//! 借贷虽仍平衡，但负债、收入、应收会成倍虚增，报表与对账失真。防线有两层：
//! - 状态门：非 DRAFT 的单据再次审核直接拒绝，不进入生成环节；
//! - 生成前查重：按 (source_type, source_bill_id) 查得既有凭证即跳过
//!   （生成环节被重触发——如死信补偿回放——时的兜底）。
//!
//! 覆盖策略（无 mock、真链路）：真 PG（test_common::setup_test_db，连已迁移库并
//! 清空业务表，nextest 配置层 max-threads=1 保证用例间不并发互清），
//! service→voucher 四步（create/submit/review/post）真实跑通；凭证号经
//! `pg_advisory_xact_lock` 取号、科目（1405/2202/1122/6001）来自迁移种子，
//! 只能活库执行。断言不看日志只数行：任一层防线失效都会让同来源凭证行数 ≥2。

mod test_common;

use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};

use bingxi_backend::models::status::ap_invoice::INVOICE_AUDITED;
use bingxi_backend::models::status::common::{STATUS_APPROVED, STATUS_DRAFT};
use bingxi_backend::models::status::voucher::VOUCHER_POSTED;
use bingxi_backend::models::{ap_invoice, ar_invoice, customer, supplier, voucher};
use bingxi_backend::services::ap_invoice_service::ApInvoiceService;
use bingxi_backend::services::ar_invoice_service::ArInvoiceService;

const TEST_USER_ID: i32 = 1;

/// 纳秒时间戳做夹具唯一后缀：用例在 nextest 串行组内顺序执行，纳秒级足够错开。
fn unique_tag() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("系统时间早于 Unix 纪元")
        .as_nanos() as u64
}

async fn seed_supplier(db: &DatabaseConnection, tag: u64) -> i32 {
    let now = Utc::now();
    supplier::ActiveModel {
        supplier_code: Set(format!("SUP-IDEM-{tag:020}")),
        supplier_name: Set("幂等契约测试供应商".to_string()),
        supplier_short_name: Set("幂等契约供应".to_string()),
        supplier_type: Set("面料供应商".to_string()),
        credit_code: Set(format!("91330000ID{:08}", tag % 100_000_000)),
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

/// 手工来源应付单（source_type=MANUAL 才会触发确认凭证生成），草稿态、含税额 0。
async fn seed_ap_invoice(db: &DatabaseConnection, supplier_id: i32, tag: u64) -> i32 {
    let now = Utc::now();
    ap_invoice::ActiveModel {
        invoice_no: Set(format!("AP-IDEM-{tag:020}")),
        supplier_id: Set(supplier_id),
        invoice_type: Set("PURCHASE".to_string()),
        source_type: Set(Some("MANUAL".to_string())),
        invoice_date: Set(NaiveDate::from_ymd_opt(2026, 6, 1).expect("合法日期")),
        due_date: Set(NaiveDate::from_ymd_opt(2026, 7, 1).expect("合法日期")),
        payment_terms: Set(30),
        amount: Set(Decimal::from(1000)),
        paid_amount: Set(Decimal::ZERO),
        unpaid_amount: Set(Decimal::from(1000)),
        invoice_status: Set(STATUS_DRAFT.to_string()),
        currency: Set("CNY".to_string()),
        exchange_rate: Set(Decimal::ONE),
        tax_amount: Set(Decimal::ZERO),
        created_by: Set(TEST_USER_ID),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 ap_invoice 失败")
    .id
}

async fn seed_customer(db: &DatabaseConnection, tag: u64) -> i32 {
    let now = Utc::now();
    customer::ActiveModel {
        customer_code: Set(format!("C-IDEM-{tag:020}")),
        customer_name: Set("幂等契约测试客户".to_string()),
        credit_limit: Set(Decimal::ZERO),
        payment_terms: Set(30),
        status: Set("active".to_string()),
        customer_type: Set(bingxi_backend::constants::customer_type::OTHER.to_string()),
        owner_id: Set(TEST_USER_ID),
        created_by: Set(Some(TEST_USER_ID)),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 customers 父行失败")
    .id
}

/// 草稿态应收单，含税额 1000、税额空（生成侧按 0 处理，借 1122 = 贷 6001）。
async fn seed_ar_invoice(db: &DatabaseConnection, customer_id: i32, tag: u64) -> i32 {
    let now = Utc::now();
    ar_invoice::ActiveModel {
        invoice_no: Set(format!("AR-IDEM-{tag:020}")),
        invoice_date: Set(NaiveDate::from_ymd_opt(2026, 6, 1).expect("合法日期")),
        due_date: Set(NaiveDate::from_ymd_opt(2026, 7, 1).expect("合法日期")),
        customer_id: Set(customer_id),
        invoice_amount: Set(Decimal::from(1000)),
        received_amount: Set(Decimal::ZERO),
        unpaid_amount: Set(Decimal::from(1000)),
        status: Set(STATUS_DRAFT.to_string()),
        approval_status: Set(STATUS_DRAFT.to_string()),
        created_by: Set(TEST_USER_ID),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种 ar_invoice 失败")
    .id
}

/// 预置一张既有凭证，模拟"生成环节已入账、生成被再次触发"的重放场景。
async fn seed_existing_voucher(
    db: &DatabaseConnection,
    source_type: &str,
    source_bill_id: i32,
    tag: u64,
) -> String {
    let now = Utc::now();
    let voucher_no = format!("SEED-IDEM-{tag:020}");
    voucher::ActiveModel {
        voucher_no: Set(voucher_no.clone()),
        voucher_type: Set("记".to_string()),
        voucher_date: Set(NaiveDate::from_ymd_opt(2026, 6, 1).expect("合法日期")),
        source_type: Set(Some(source_type.to_string())),
        source_module: Set(Some("ap".to_string())),
        source_bill_id: Set(Some(i64::from(source_bill_id))),
        source_bill_no: Set(Some(format!("SEED-BILL-{tag:020}"))),
        status: Set(VOUCHER_POSTED.to_string()),
        attachment_count: Set(0),
        created_by: Set(TEST_USER_ID),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .expect("夹具：种既有凭证失败");
    voucher_no
}

/// 按来源单 ID 取全部凭证行（不筛 source_type，任何类型的重复都算破不变量）。
async fn vouchers_of_bill(db: &DatabaseConnection, source_bill_id: i32) -> Vec<voucher::Model> {
    voucher::Entity::find()
        .filter(voucher::Column::SourceBillId.eq(i64::from(source_bill_id)))
        .all(db)
        .await
        .expect("凭证行查询失败")
}

#[tokio::test]
async fn ap_manual_approve_generates_exactly_one_voucher_and_repeat_is_rejected() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let supplier_id = seed_supplier(&db, tag).await;
    let invoice_id = seed_ap_invoice(&db, supplier_id, tag).await;
    let service = ApInvoiceService::new(Arc::new(db.clone()));

    let approved = service
        .approve(invoice_id, TEST_USER_ID)
        .await
        .expect("草稿态首次审核应成功");
    assert_eq!(
        approved.invoice_status, INVOICE_AUDITED,
        "审核后状态应为 AUDITED"
    );

    let rows = vouchers_of_bill(&db, invoice_id).await;
    assert_eq!(
        rows.len(),
        1,
        "首次审核应恰生成 1 张确认凭证；为 0 时凭证生成失败已落 event_dead_letters，须先看补偿记录：{:?}",
        rows.iter().map(|v| &v.voucher_no).collect::<Vec<_>>()
    );
    assert_eq!(
        rows[0].source_type.as_deref(),
        Some("AP_INVOICE"),
        "确认凭证的 source_type 应为 AP_INVOICE"
    );
    assert_eq!(
        rows[0].source_bill_id,
        Some(i64::from(invoice_id)),
        "凭证必须挂在本应付单来源上"
    );

    let repeat = service.approve(invoice_id, TEST_USER_ID).await;
    assert!(repeat.is_err(), "非草稿状态再次审核必须被状态门拒绝");
    let rows_after = vouchers_of_bill(&db, invoice_id).await;
    assert_eq!(
        rows_after.len(),
        1,
        "重复审核被拒后凭证行数必须仍为 1，实际 {:?}",
        rows_after.iter().map(|v| &v.voucher_no).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn ap_confirm_generation_skipped_when_source_voucher_already_exists() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let supplier_id = seed_supplier(&db, tag).await;
    let invoice_id = seed_ap_invoice(&db, supplier_id, tag).await;
    let seeded_no = seed_existing_voucher(&db, "AP_INVOICE", invoice_id, tag).await;
    let service = ApInvoiceService::new(Arc::new(db.clone()));

    service
        .approve(invoice_id, TEST_USER_ID)
        .await
        .expect("审核业务本身应成功（生成环节是提交后的旁路）");

    let rows = vouchers_of_bill(&db, invoice_id).await;
    assert_eq!(
        rows.len(),
        1,
        "同来源已存在凭证时生成环节必须跳过，不得出现第 2 张：{:?}",
        rows.iter().map(|v| &v.voucher_no).collect::<Vec<_>>()
    );
    assert_eq!(
        rows[0].voucher_no, seeded_no,
        "留下的必须是既有的那张凭证，不得重建新号"
    );
}

#[tokio::test]
async fn ar_approve_generates_exactly_one_revenue_voucher_and_repeat_is_rejected() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let customer_id = seed_customer(&db, tag).await;
    let invoice_id = seed_ar_invoice(&db, customer_id, tag).await;
    let service = ArInvoiceService::new(Arc::new(db.clone()));

    let approved = service
        .approve(invoice_id, TEST_USER_ID)
        .await
        .expect("草稿态首次审核应成功");
    assert_eq!(approved.status, STATUS_APPROVED, "审核后状态应为 APPROVED");

    let rows = vouchers_of_bill(&db, invoice_id).await;
    assert_eq!(
        rows.len(),
        1,
        "首次审核应恰生成 1 张收入确认凭证；为 0 时凭证生成失败已落 event_dead_letters，须先看补偿记录：{:?}",
        rows.iter().map(|v| &v.voucher_no).collect::<Vec<_>>()
    );
    assert_eq!(
        rows[0].source_type.as_deref(),
        Some("AR_INVOICE"),
        "收入确认凭证的 source_type 应为 AR_INVOICE"
    );

    let repeat = service.approve(invoice_id, TEST_USER_ID).await;
    assert!(repeat.is_err(), "非草稿状态再次审核必须被状态门拒绝");
    let rows_after = vouchers_of_bill(&db, invoice_id).await;
    assert_eq!(
        rows_after.len(),
        1,
        "重复审核被拒后凭证行数必须仍为 1，实际 {:?}",
        rows_after.iter().map(|v| &v.voucher_no).collect::<Vec<_>>()
    );
}
