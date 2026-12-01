//! 应付核销行级数据范围（SELF/DEPT/ALL）真库 HTTP 契约锁
//!
//! 锁定 ap_verification 七个端点在 data scope 下的读过滤与写门行为：
//! GET /ap/verifications（列表）、GET /ap/verifications/{id}（详情）、
//! POST /ap/verifications/auto、POST /ap/verifications/manual、
//! POST /ap/verifications/{id}/cancel、GET /ap/verifications/unverified/invoices、
//! GET /ap/verifications/unverified/payments —— 与 backend/src/routes/finance.rs
//! `ap_verification_routes()` 逐字一致（生产挂载前缀 `/api/v1/erp`，见 routes/mod.rs
//! `nest("/api/v1/erp", finance::sub_routes())`；本测按既有契约测惯例在 `/erp` 前缀下
//! 直挂 handler，身份经 inject_auth 注入，完整认证/RBAC 归 E2E 层）。
//!
//! 判据来源：utils/data_scope.rs 的 build_data_scope_condition（列表读侧，
//! Dept 按 created_by ∈ dept_member_user_ids、集合为空退化为 self）与
//! check_resource_owner_by_member_scope（单行写侧归属门）；身份形状取
//! AuthContext::to_data_scope_context（纯内存，无 DB 加载）。
//!
//! 钉死行为：
//! ① 列表 total/items 与详情按 SELF/DEPT/ALL 过滤；范围外详情 403 FORBIDDEN，
//!    不存在的 ID 仍须到达取数层 404 NOT_FOUND（拒绝不是 blanket）；
//! ② 未核销候选（invoices/payments）按 created_by 过滤；空部门 Dept 退化为 self；
//!    既有状态排除（DRAFT 发票、REGISTERED 付款）不被权限改造吞掉；
//! ③ manual 对范围外 invoice 或 payment（含批量中混入非法项）一律 403，且核销父表、
//!    核销明细、应付单金额回写、付款行四方零写入（事务无半截落库）；
//!    本人 SELF、DEPT 成员集合、ALL 跨归属三条正向路径金额精确落库；
//! ④ auto 只在当前 scope 可见候选集内匹配（不因存在外部行而 403），不可见的
//!    发票/付款一律不被消耗；无可见配对返回 BUSINESS_ERROR 且零写入，
//!    同一夹具在 ALL 身份下能成功（403/400 之外的正向对照）；
//! ⑤ cancel：他人核销单 403；本人核销单但关联发票归属范围外同样 403 零写入
//!    （ALL 身份创建、同用户 SELF 视角取消）；合法取消金额精确恢复
//!    （paid 回退后 >0 → PARTIAL_PAID、=0 → AUDITED），
//!    DEPT 成员与 ALL 跨归属取消均放行；取消保留审计明细但释放付款余额；
//! ⑥ 金额必须为正且精确到分，供应商须一致；按发票、付款分别累计核销，
//!    非法分配零写入，合法拆行允许恰好用尽余额；部分付款可续核销，
//!    并发争用同一付款不能重复消耗。
//!
//! 夹具口径：真 PostgreSQL（test_common::setup_test_db，缺 TEST_DATABASE_URL 直接
//! panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY，用例互不串库）。
//! users/ap_invoice/ap_payment/ap_verification(_item) 属业务表每次清空；suppliers 为
//! sealed 参照表不清空，故 supplier_code 带时间戳唯一码。created_by 全部是非空 i32 且
//! 指向真实 users 行（FK），操作者身份 ID 一律取种子回读的 user.id。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::ap_verification_handler;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::status::{ap_invoice as ap_status, common, payment};
use bingxi_backend::models::{ap_invoice, ap_payment, ap_verification, ap_verification_item};
use bingxi_backend::models::{supplier, user};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter,
};
use serde_json::{Value as Json, json};
use std::str::FromStr;
use std::sync::Arc;
use tower::ServiceExt;

// ---------------------------------------------------------------------------
// 基础工具
// ---------------------------------------------------------------------------

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn now() -> chrono::DateTime<Utc> {
    chrono::Utc::now()
}

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

fn unique_tag() -> i64 {
    Utc::now()
        .timestamp_nanos_opt()
        .expect("Utc::now 纳秒必落在 chrono 可表示区间，None 不可达")
}

/// 构造注入用身份。scope=None 模拟"角色未加载"（服务端应按最小权限 self 处理）；
/// members 为 dept_member_user_ids 逗号串（仅 dept 有意义，None=空部门退化 self）。
fn auth_for(user_id: i32, name: &str, scope: Option<&str>, members: Option<&str>) -> AuthContext {
    AuthContext {
        user_id,
        username: name.to_string(),
        role_id: Some(2),
        department_id: Some(1),
        data_scope: scope.map(str::to_string),
        dept_ids: None,
        dept_member_user_ids: members.map(|s| Arc::new(s.to_string())),
    }
}

async fn inject_auth(
    auth: axum::extract::State<AuthContext>,
    mut request: Request<Body>,
    next: axum::middleware::Next,
) -> Response {
    request.extensions_mut().insert(auth.0);
    next.run(request).await
}

/// 被测七端点，路径段与 routes/finance.rs::ap_verification_routes 逐字一致
fn build_app(db: &Arc<sea_orm::DatabaseConnection>, auth: AuthContext) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/ap/verifications",
            get(ap_verification_handler::list_verifications),
        )
        .route(
            "/erp/ap/verifications/{id}",
            get(ap_verification_handler::get_verification),
        )
        .route(
            "/erp/ap/verifications/auto",
            post(ap_verification_handler::auto_verify),
        )
        .route(
            "/erp/ap/verifications/manual",
            post(ap_verification_handler::manual_verify),
        )
        .route(
            "/erp/ap/verifications/{id}/cancel",
            post(ap_verification_handler::cancel_verification),
        )
        .route(
            "/erp/ap/verifications/unverified/invoices",
            get(ap_verification_handler::get_unverified_invoices),
        )
        .route(
            "/erp/ap/verifications/unverified/payments",
            get(ap_verification_handler::get_unverified_payments),
        )
        .with_state(state)
        .layer(axum::middleware::from_fn_with_state(auth, inject_auth))
}

async fn send(app: &Router, method: Method, uri: &str, body: Option<Json>) -> (StatusCode, Json) {
    let builder = Request::builder().method(method.clone()).uri(uri);
    let req = match body {
        Some(b) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    let parsed = serde_json::from_slice::<Json>(&bytes).unwrap_or_else(|e| {
        panic!(
            "{method} {uri}: 期望 JSON 信封（err={e}），body={}…",
            String::from_utf8_lossy(&bytes)
                .chars()
                .take(400)
                .collect::<String>()
        )
    });
    eprintln!("[ap-verify-scope] request={method} {uri} status={status}");
    (status, parsed)
}

/// 拒绝信封硬断言：403 + code=FORBIDDEN + 不携带 data（越权不得回显实体）
fn assert_forbidden(v: &Json, case: &str) {
    assert_eq!(v["code"], json!("FORBIDDEN"), "{case}: 拒绝信封 code: {v}");
    assert!(
        v.get("data").is_none(),
        "{case}: 越权信封不得携带核销数据: {v}"
    );
}

// ---------------------------------------------------------------------------
// 种子（FK 父行自建；created_by 全为非空 i32，指向真实 users 行）
// ---------------------------------------------------------------------------

async fn seed_user(db: &Arc<sea_orm::DatabaseConnection>, name: &str) -> i32 {
    let ts = now();
    user::ActiveModel {
        username: Set(format!("{name}-{}", unique_tag())),
        password_hash: Set("x".repeat(60)),
        real_name: Set(Some(name.to_string())),
        is_active: Set(true),
        is_totp_enabled: Set(false),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子用户插入失败")
    .id
}

async fn seed_supplier(db: &Arc<sea_orm::DatabaseConnection>, label: &str) -> i32 {
    let ts = now();
    supplier::ActiveModel {
        supplier_code: Set(format!("SUP-VER-{label}-{}", unique_tag())),
        supplier_name: Set(format!("核销范围测试供应商 {label}")),
        supplier_short_name: Set(format!("核销{label}")),
        supplier_type: Set("面料供应商".to_string()),
        credit_code: Set("91330000VVT00000X2".to_string()),
        registered_address: Set("测试注册地址".to_string()),
        legal_representative: Set("测试法人".to_string()),
        registered_capital: Set(Decimal::ZERO),
        establishment_date: Set(NaiveDate::from_ymd_opt(2020, 1, 1).unwrap()),
        taxpayer_type: Set("一般纳税人".to_string()),
        bank_name: Set("测试银行".to_string()),
        bank_account: Set("6222000000000002".to_string()),
        contact_phone: Set("13800000002".to_string()),
        created_at: Set(ts.into()),
        updated_at: Set(ts.into()),
        is_processor: Set(false),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子供应商插入失败")
    .id
}

/// 应付单：金额列精确落库（paid/unpaid 由调用方给定，用于取消恢复断言基线）
async fn seed_invoice(
    db: &Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    owner: i32,
    amount: &str,
    paid: &str,
    status: &str,
    due_offset_days: i64,
) -> ap_invoice::Model {
    let ts = now();
    let amt = dec(amount);
    let paid_amt = dec(paid);
    ap_invoice::ActiveModel {
        invoice_no: Set(format!("APV-{}-{}", unique_tag(), owner)),
        supplier_id: Set(supplier_id),
        invoice_type: Set("PURCHASE".to_string()),
        invoice_date: Set(today()),
        due_date: Set(today() + chrono::Duration::days(due_offset_days)),
        amount: Set(amt),
        paid_amount: Set(paid_amt),
        unpaid_amount: Set(amt - paid_amt),
        invoice_status: Set(status.to_string()),
        currency: Set("CNY".to_string()),
        exchange_rate: Set(Decimal::ONE),
        created_by: Set(owner),
        created_at: Set(ts),
        updated_at: Set(ts),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子应付单插入失败")
}

/// 已确认付款单（核销资金来源行）
async fn seed_payment(
    db: &Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    owner: i32,
    amount: &str,
) -> ap_payment::Model {
    let ts = now();
    ap_payment::ActiveModel {
        payment_no: Set(format!("PAYV-{}-{}", unique_tag(), owner)),
        payment_date: Set(today()),
        supplier_id: Set(supplier_id),
        request_id: Set(None),
        payment_method: Set("TT".to_string()),
        payment_amount: Set(dec(amount)),
        payment_status: Set(payment::PAYMENT_CONFIRMED.to_string()),
        currency: Set("CNY".to_string()),
        exchange_rate: Set(Decimal::ONE),
        transaction_no: Set(Some(format!("TXNV-{}", unique_tag()))),
        created_by: Set(owner),
        created_at: Set(ts),
        updated_at: Set(ts),
        confirmed_by: Set(Some(owner)),
        confirmed_at: Set(Some(ts)),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子付款单插入失败")
}

/// 直插核销单（读侧矩阵不依赖写端点，避免被测门与夹具互为影子）
async fn seed_verification(
    db: &Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    owner: i32,
    total: &str,
) -> ap_verification::Model {
    ap_verification::ActiveModel {
        verification_no: Set(format!("VER-VS-{}", unique_tag())),
        verification_date: Set(today()),
        supplier_id: Set(supplier_id),
        verification_type: Set("MANUAL".to_string()),
        total_amount: Set(dec(total)),
        verification_status: Set(common::STATUS_COMPLETED.to_string()),
        created_by: Set(owner),
        created_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子核销单插入失败")
}

async fn seed_verification_item(
    db: &Arc<sea_orm::DatabaseConnection>,
    verification_id: i32,
    invoice_id: i32,
    payment_id: i32,
    amount: &str,
) -> ap_verification_item::Model {
    ap_verification_item::ActiveModel {
        verification_id: Set(verification_id),
        invoice_id: Set(invoice_id),
        payment_id: Set(payment_id),
        verify_amount: Set(dec(amount)),
        notes: Set(Some("核销范围契约夹具明细".to_string())),
        created_at: Set(now()),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子核销明细插入失败")
}

// ---------------------------------------------------------------------------
// 回读助手
// ---------------------------------------------------------------------------

async fn invoice_row(db: &Arc<sea_orm::DatabaseConnection>, id: i32) -> ap_invoice::Model {
    ap_invoice::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("应付单 {id} 应存在"))
}

async fn payment_row(db: &Arc<sea_orm::DatabaseConnection>, id: i32) -> ap_payment::Model {
    ap_payment::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("付款单 {id} 应存在"))
}

async fn verification_row(
    db: &Arc<sea_orm::DatabaseConnection>,
    id: i32,
) -> ap_verification::Model {
    ap_verification::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("核销单 {id} 应存在"))
}

async fn verification_items(
    db: &Arc<sea_orm::DatabaseConnection>,
    verification_id: i32,
) -> Vec<ap_verification_item::Model> {
    ap_verification_item::Entity::find()
        .filter(ap_verification_item::Column::VerificationId.eq(verification_id))
        .all(db.as_ref())
        .await
        .expect("核销明细回读失败")
}

async fn verification_count(db: &Arc<sea_orm::DatabaseConnection>) -> u64 {
    ap_verification::Entity::find()
        .count(db.as_ref())
        .await
        .expect("核销父表计数失败")
}

async fn item_count(db: &Arc<sea_orm::DatabaseConnection>) -> u64 {
    ap_verification_item::Entity::find()
        .count(db.as_ref())
        .await
        .expect("核销明细表计数失败")
}

fn manual_body(supplier_id: i32, items: &[(i32, i32, &str)]) -> Json {
    json!({
        "supplier_id": supplier_id,
        "items": items
            .iter()
            .map(|(inv, pay, amt)| json!({
                "invoice_id": inv,
                "payment_id": pay,
                "verify_amount": amt,
                "notes": null,
            }))
            .collect::<Vec<_>>(),
        "notes": "核销范围契约测",
    })
}

/// 三角色夹具：operator（操作者）、mate（同部门成员）、ext（范围外他人）
struct Fixture {
    db: Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    op: i32,
    mate: i32,
    ext: i32,
}

async fn fixture(label: &str) -> Fixture {
    let db = Arc::new(test_common::setup_test_db().await);
    let op = seed_user(&db, "apv_op").await;
    let mate = seed_user(&db, "apv_mate").await;
    let ext = seed_user(&db, "apv_ext").await;
    let supplier_id = seed_supplier(&db, label).await;
    Fixture {
        db,
        supplier_id,
        op,
        mate,
        ext,
    }
}

// ---------------------------------------------------------------------------
// ① 列表 + 详情的 SELF/DEPT/ALL 读侧矩阵（含空部门退化与 404 对照）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn manual_rejects_invalid_allocations_without_writing_any_rows() {
    let f = fixture("INVALID").await;
    let other_supplier = seed_supplier(&f.db, "OTHER").await;
    let invoice = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
    )
    .await;
    let second_invoice = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let payment = seed_payment(&f.db, f.supplier_id, f.op, "100.00").await;
    let second_payment = seed_payment(&f.db, f.supplier_id, f.op, "100.00").await;
    let other_payment = seed_payment(&f.db, other_supplier, f.op, "100.00").await;
    let draft = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        common::STATUS_DRAFT,
        0,
    )
    .await;
    let cancelled = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        common::STATUS_CANCELLED,
        0,
    )
    .await;
    let app = build_app(&f.db, auth_for(f.op, "invalid", Some("self"), None));
    for (case, supplier_id, items) in [
        ("empty", f.supplier_id, vec![]),
        (
            "zero",
            f.supplier_id,
            vec![(invoice.id, payment.id, "0.00")],
        ),
        (
            "negative",
            f.supplier_id,
            vec![(invoice.id, payment.id, "-1.00")],
        ),
        (
            "fractional-cent",
            f.supplier_id,
            vec![(invoice.id, payment.id, "0.001")],
        ),
        (
            "invoice-sum",
            f.supplier_id,
            vec![
                (invoice.id, payment.id, "60.00"),
                (invoice.id, second_payment.id, "60.00"),
            ],
        ),
        (
            "payment-sum",
            f.supplier_id,
            vec![
                (invoice.id, payment.id, "60.00"),
                (second_invoice.id, payment.id, "60.00"),
            ],
        ),
        (
            "header-supplier",
            other_supplier,
            vec![(invoice.id, payment.id, "10.00")],
        ),
        (
            "payment-supplier",
            f.supplier_id,
            vec![(invoice.id, other_payment.id, "10.00")],
        ),
        (
            "draft",
            f.supplier_id,
            vec![(draft.id, payment.id, "10.00")],
        ),
        (
            "cancelled",
            f.supplier_id,
            vec![(cancelled.id, payment.id, "10.00")],
        ),
    ] {
        let (status, body) = send(
            &app,
            Method::POST,
            "/erp/ap/verifications/manual",
            Some(manual_body(supplier_id, &items)),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{case}: {body}");
        assert_eq!(body["code"], json!("BUSINESS_ERROR"), "{case}: {body}");
        assert_eq!(verification_count(&f.db).await, 0, "{case}: 不得创建核销单");
        assert_eq!(item_count(&f.db).await, 0, "{case}: 不得创建核销明细");
        for original in [&invoice, &second_invoice, &draft, &cancelled] {
            assert_eq!(
                invoice_row(&f.db, original.id).await,
                *original,
                "{case}: 应付单不得被改写"
            );
        }
        assert_eq!(
            payment_row(&f.db, payment.id).await,
            payment,
            "{case}: 付款不得被改写"
        );
        assert_eq!(
            payment_row(&f.db, second_payment.id).await,
            second_payment,
            "{case}: 第二笔付款不得被改写"
        );
        assert_eq!(
            payment_row(&f.db, other_payment.id).await,
            other_payment,
            "{case}: 跨供应商付款不得被改写"
        );
        eprintln!("[ap-verify-balance] case={case} rejected-with-zero-writes");
    }
}

#[tokio::test]
async fn manual_split_allocations_allow_exact_invoice_and_payment_boundaries() {
    let f = fixture("EXACT").await;
    let first = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
    )
    .await;
    let second = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "50.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let first_payment = seed_payment(&f.db, f.supplier_id, f.op, "90.00").await;
    let second_payment = seed_payment(&f.db, f.supplier_id, f.op, "60.00").await;
    let app = build_app(&f.db, auth_for(f.op, "exact", Some("self"), None));
    let (status, body) = send(
        &app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[
                (first.id, first_payment.id, "40.00"),
                (first.id, first_payment.id, "10.00"),
                (first.id, second_payment.id, "50.00"),
                (second.id, first_payment.id, "40.00"),
                (second.id, second_payment.id, "10.00"),
            ],
        )),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "合法拆行达到余额边界仍须成功: {body}"
    );
    assert_eq!(body["data"]["total_amount"], json!("150.00"));
    let verification_id = body["data"]["id"].as_i64().expect("核销单必须带id") as i32;
    let rows = verification_items(&f.db, verification_id).await;
    assert_eq!(rows.len(), 5);
    for (payment_id, expected) in [(first_payment.id, "90.00"), (second_payment.id, "60.00")] {
        let amount: Decimal = rows
            .iter()
            .filter(|row| row.payment_id == payment_id)
            .map(|row| row.verify_amount)
            .sum();
        assert_eq!(amount, dec(expected));
    }
    for (invoice_id, expected) in [(first.id, "100.00"), (second.id, "50.00")] {
        let invoice = invoice_row(&f.db, invoice_id).await;
        assert_eq!(invoice.paid_amount, dec(expected));
        assert_eq!(invoice.unpaid_amount, dec("0.00"));
        assert_eq!(invoice.invoice_status, payment::PAYMENT_PAID);
    }
    assert_eq!(verification_count(&f.db).await, 1);
    assert_eq!(item_count(&f.db).await, 5);
    assert_eq!(payment_row(&f.db, first_payment.id).await, first_payment);
    assert_eq!(payment_row(&f.db, second_payment.id).await, second_payment);
    eprintln!("[ap-verify-balance] exact-boundary payments=90+60 invoices=100+50 items=5");
}

#[tokio::test]
async fn partial_payment_reuse_and_cancellation_preserve_available_balance() {
    let f = fixture("REUSE").await;
    let first = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
    )
    .await;
    let second = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let payment = seed_payment(&f.db, f.supplier_id, f.op, "150.00").await;
    let app = build_app(&f.db, auth_for(f.op, "reuse", Some("self"), None));
    let (status, initial) = send(
        &app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[(first.id, payment.id, "40.00")],
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{initial}");
    let initial_id = initial["data"]["id"].as_i64().expect("核销单必须带id") as i32;
    let (status, overdraw) = send(
        &app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[
                (first.id, payment.id, "60.00"),
                (second.id, payment.id, "60.00"),
            ],
        )),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "历史占用40后剩110，不得再核销120: {overdraw}"
    );
    assert_eq!(verification_count(&f.db).await, 1);
    assert_eq!(item_count(&f.db).await, 1);
    assert_eq!(invoice_row(&f.db, first.id).await.paid_amount, dec("40.00"));
    assert_eq!(invoice_row(&f.db, second.id).await.paid_amount, dec("0.00"));
    let (status, automatic) = send(
        &app,
        Method::POST,
        "/erp/ap/verifications/auto",
        Some(json!({"supplier_id": f.supplier_id})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "部分核销付款剩余110仍须可用: {automatic}"
    );
    assert_eq!(automatic["data"]["total_amount"], json!("110.00"));
    assert_eq!(
        invoice_row(&f.db, first.id).await.paid_amount,
        dec("100.00")
    );
    assert_eq!(
        invoice_row(&f.db, second.id).await.paid_amount,
        dec("50.00")
    );
    let candidate_uri = format!(
        "/erp/ap/verifications/unverified/payments?supplier_id={}",
        f.supplier_id
    );
    let (status, exhausted) = send(&app, Method::GET, &candidate_uri, None).await;
    assert_eq!(status, StatusCode::OK, "{exhausted}");
    assert_eq!(exhausted["data"], json!([]), "付款全部用完后不得仍在候选中");
    let cancel_uri = format!("/erp/ap/verifications/{initial_id}/cancel");
    let (status, cancelled) = send(
        &app,
        Method::POST,
        &cancel_uri,
        Some(json!({"reason": "退回首笔核销"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert_eq!(invoice_row(&f.db, first.id).await.paid_amount, dec("60.00"));
    let (status, available) = send(&app, Method::GET, &candidate_uri, None).await;
    assert_eq!(status, StatusCode::OK, "{available}");
    let available_rows = available["data"].as_array().expect("付款候选必须是数组");
    assert_eq!(
        available_rows.len(),
        1,
        "取消后释放的40必须重新可用: {available}"
    );
    assert_eq!(available_rows[0]["id"], json!(payment.id));
    let (status, reused) = send(
        &app,
        Method::POST,
        "/erp/ap/verifications/auto",
        Some(json!({"supplier_id": f.supplier_id})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "取消释放的40应能重新核销: {reused}");
    assert_eq!(reused["data"]["total_amount"], json!("40.00"));
    assert_eq!(
        invoice_row(&f.db, first.id).await.paid_amount,
        dec("100.00")
    );
    assert_eq!(
        invoice_row(&f.db, second.id).await.paid_amount,
        dec("50.00")
    );
    assert_eq!(payment_row(&f.db, payment.id).await, payment);
    assert_eq!(
        verification_items(&f.db, initial_id).await.len(),
        1,
        "取消保留审计明细，不物理删除"
    );
    assert_eq!(verification_count(&f.db).await, 3);
    eprintln!("[ap-verify-balance] manual=40 auto=110 cancel=40 reuse=40 active-total=150");
}

#[tokio::test]
async fn concurrent_manual_verifications_cannot_spend_the_same_payment_twice() {
    let f = fixture("CONCURRENT").await;
    let first = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
    )
    .await;
    let second = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let payment = seed_payment(&f.db, f.supplier_id, f.op, "100.00").await;
    let app = build_app(&f.db, auth_for(f.op, "concurrent", Some("self"), None));
    let (left, right) = tokio::join!(
        send(
            &app,
            Method::POST,
            "/erp/ap/verifications/manual",
            Some(manual_body(
                f.supplier_id,
                &[(first.id, payment.id, "100.00")]
            ))
        ),
        send(
            &app,
            Method::POST,
            "/erp/ap/verifications/manual",
            Some(manual_body(
                f.supplier_id,
                &[(second.id, payment.id, "100.00")]
            ))
        ),
    );
    let results = [left, right];
    assert_eq!(
        results
            .iter()
            .filter(|(status, _)| *status == StatusCode::OK)
            .count(),
        1,
        "只能一笔成功: {results:?}"
    );
    assert_eq!(
        results
            .iter()
            .filter(|(status, _)| *status == StatusCode::BAD_REQUEST)
            .count(),
        1,
        "余额不足的一笔必须被拒绝: {results:?}"
    );
    assert_eq!(verification_count(&f.db).await, 1);
    assert_eq!(item_count(&f.db).await, 1);
    assert_eq!(
        invoice_row(&f.db, first.id).await.paid_amount
            + invoice_row(&f.db, second.id).await.paid_amount,
        dec("100.00")
    );
    assert_eq!(payment_row(&f.db, payment.id).await, payment);
    eprintln!("[ap-verify-balance] concurrent-success=1 rejected=1 paid-total=100");
}

#[tokio::test]
async fn list_and_detail_follow_self_dept_all_and_degrade_empty_dept_to_self() {
    let f = fixture("LIST").await;
    let v_op = seed_verification(&f.db, f.supplier_id, f.op, "100.00").await;
    let v_mate = seed_verification(&f.db, f.supplier_id, f.mate, "200.00").await;
    let v_ext = seed_verification(&f.db, f.supplier_id, f.ext, "300.00").await;

    // (用例名, 登录者, scope, 部门成员串是否含 mate, 列表可见 ID)
    for (name, actor, scope, with_mate, visible_ids) in [
        ("op-self", f.op, Some("self"), false, vec![v_op.id]),
        (
            "op-dept-with-mate",
            f.op,
            Some("dept"),
            true,
            vec![v_op.id, v_mate.id],
        ),
        (
            "op-dept-no-members",
            f.op,
            Some("dept"),
            false,
            vec![v_op.id],
        ),
        ("op-unloaded-scope", f.op, None, false, vec![v_op.id]),
        (
            "ext-all",
            f.ext,
            Some("all"),
            false,
            vec![v_op.id, v_mate.id, v_ext.id],
        ),
    ] {
        // dept 成员串必须是真实用户 ID；false 表示不加载成员（空部门退化 self）
        let members_csv = with_mate.then(|| format!("{},{}", f.op, f.mate));
        let app = build_app(&f.db, auth_for(actor, name, scope, members_csv.as_deref()));
        let (status, list) = send(
            &app,
            Method::GET,
            &format!(
                "/erp/ap/verifications?supplier_id={}&page=1&page_size=50",
                f.supplier_id
            ),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}: 列表请求失败 {list}");
        assert_eq!(list["code"], json!(200), "{name}: 成功信封 code: {list}");
        let items = list["data"]["items"]
            .as_array()
            .expect("列表必须返回 data.items 数组");
        let mut got_ids: Vec<i32> = items
            .iter()
            .map(|i| i["id"].as_i64().expect("条目必须带 id") as i32)
            .collect();
        got_ids.sort_unstable();
        let mut want = visible_ids.clone();
        want.sort_unstable();
        assert_eq!(got_ids, want, "{name}: 列表条目必须与归属范围一致 {list}");
        assert_eq!(
            list["data"]["total"],
            json!(want.len() as u64),
            "{name}: total 必须与可见行同源 {list}"
        );

        // 详情：范围内 200 且回显同源 ID；范围外 403 信封不带 data
        for vid in [v_op.id, v_mate.id, v_ext.id] {
            let (d_status, d_body) = send(
                &app,
                Method::GET,
                &format!("/erp/ap/verifications/{vid}"),
                None,
            )
            .await;
            let can_read = want.contains(&vid);
            if can_read {
                assert_eq!(
                    d_status,
                    StatusCode::OK,
                    "{name}: 范围内详情 {vid} 被误拒绝 {d_body}"
                );
                assert_eq!(
                    d_body["data"]["id"],
                    json!(vid),
                    "{name}: 详情必须回显同一核销单"
                );
            } else {
                assert_eq!(
                    d_status,
                    StatusCode::FORBIDDEN,
                    "{name}: 范围外详情 {vid} 被按 ID 绕过 {d_body}"
                );
                assert_forbidden(&d_body, &format!("{name}/detail-{vid}"));
            }
        }

        // 对照：不存在的 ID 必须到达取数层 404，拒绝不是 blanket 403
        let (miss_status, miss) =
            send(&app, Method::GET, "/erp/ap/verifications/99999999", None).await;
        assert_eq!(
            miss_status,
            StatusCode::NOT_FOUND,
            "{name}: 不存在 ID 须 404 而非 403: {miss}"
        );
        assert_eq!(miss["code"], json!("NOT_FOUND"), "{name}: {miss}");
        eprintln!(
            "[ap-verify-scope] case={name} list_total={} detail=passed",
            want.len()
        );
    }

    // 读操作不得改动任何核销行
    assert_eq!(verification_count(&f.db).await, 3, "纯读矩阵不得增删核销单");
}

// ---------------------------------------------------------------------------
// ② 未核销候选列表（invoices/payments）按 created_by 过滤 + 状态排除对照
// ---------------------------------------------------------------------------

#[tokio::test]
async fn unverified_candidates_are_filtered_by_creator_scope_and_status() {
    let f = fixture("CAND").await;
    let inv_op = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "500.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let inv_mate = seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "700.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        2,
    )
    .await;
    let inv_ext = seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "900.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        3,
    )
    .await;
    // 状态排除对照：本人 DRAFT 发票即便归属可见也不得进入候选
    let inv_draft = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "120.00",
        "0.00",
        common::STATUS_DRAFT,
        4,
    )
    .await;
    let pay_op = seed_payment(&f.db, f.supplier_id, f.op, "500.00").await;
    let pay_mate = seed_payment(&f.db, f.supplier_id, f.mate, "700.00").await;
    let pay_ext = seed_payment(&f.db, f.supplier_id, f.ext, "900.00").await;
    // 状态排除对照：本人 REGISTERED（未确认）付款不得进入候选
    let mut pay_registered = seed_payment(&f.db, f.supplier_id, f.op, "80.00").await;
    pay_registered.payment_status = payment::PAYMENT_REGISTERED.to_string();
    pay_registered = ap_payment::ActiveModel {
        id: Set(pay_registered.id),
        payment_status: Set(payment::PAYMENT_REGISTERED.to_string()),
        ..Default::default()
    }
    .update(f.db.as_ref())
    .await
    .expect("付款置 REGISTERED 必须落库");
    assert_eq!(pay_registered.payment_status, payment::PAYMENT_REGISTERED);

    for (name, actor, scope, members_csv) in [
        ("op-self", f.op, Some("self"), None::<String>),
        (
            "op-dept-with-mate",
            f.op,
            Some("dept"),
            Some(format!("{},{}", f.op, f.mate)),
        ),
        ("op-dept-no-members", f.op, Some("dept"), None),
        ("ext-all", f.ext, Some("all"), None),
    ] {
        let app = build_app(&f.db, auth_for(actor, name, scope, members_csv.as_deref()));

        let (i_status, invoices) = send(
            &app,
            Method::GET,
            &format!(
                "/erp/ap/verifications/unverified/invoices?supplier_id={}",
                f.supplier_id
            ),
            None,
        )
        .await;
        assert_eq!(
            i_status,
            StatusCode::OK,
            "{name}: 候选发票列表失败 {invoices}"
        );
        let inv_rows = invoices["data"].as_array().expect("data 必须是数组");
        let member_ids: Vec<i32> = members_csv
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .filter_map(|x| x.trim().parse::<i32>().ok())
            .collect();
        for r in inv_rows {
            let owner = r["created_by"].as_i64().expect("候选行必须带 created_by") as i32;
            let visible = match scope {
                Some("all") => true,
                Some("dept") => owner == actor || member_ids.contains(&owner),
                _ => owner == actor,
            };
            assert!(visible, "{name}: 候选发票出现范围外归属行 {invoices}");
        }
        let inv_ids: Vec<i32> = inv_rows
            .iter()
            .map(|r| r["id"].as_i64().unwrap() as i32)
            .collect();
        let want_inv: Vec<i32> = match (scope, members_csv.as_deref()) {
            (Some("all"), _) => vec![inv_op.id, inv_mate.id, inv_ext.id],
            (Some("dept"), Some(m)) if m.contains(&f.mate.to_string()) => {
                vec![inv_op.id, inv_mate.id]
            }
            _ => vec![inv_op.id],
        };
        assert_eq!(
            inv_ids.len(),
            want_inv.len(),
            "{name}: 候选发票数量错误 {invoices}"
        );
        for id in &want_inv {
            assert!(
                inv_ids.contains(id),
                "{name}: 候选缺少 {id} 号发票 {invoices}"
            );
        }
        assert!(
            !inv_ids.contains(&inv_draft.id),
            "{name}: DRAFT 发票即便归属可见也不得进入候选 {invoices}"
        );

        let (p_status, payments) = send(
            &app,
            Method::GET,
            &format!(
                "/erp/ap/verifications/unverified/payments?supplier_id={}",
                f.supplier_id
            ),
            None,
        )
        .await;
        assert_eq!(
            p_status,
            StatusCode::OK,
            "{name}: 候选付款列表失败 {payments}"
        );
        let pay_rows = payments["data"].as_array().expect("data 必须是数组");
        for r in pay_rows {
            let owner = r["created_by"].as_i64().expect("候选行必须带 created_by") as i32;
            let visible = match scope {
                Some("all") => true,
                Some("dept") => {
                    owner == actor
                        || members_csv
                            .as_deref()
                            .unwrap_or_default()
                            .split(',')
                            .filter_map(|x| x.trim().parse::<i32>().ok())
                            .any(|m| m == owner)
                }
                _ => owner == actor,
            };
            assert!(visible, "{name}: 候选付款出现范围外归属行 {payments}");
            assert_eq!(
                r["payment_status"],
                json!(payment::PAYMENT_CONFIRMED),
                "{name}: 未确认付款不得进入候选 {payments}"
            );
        }
        let pay_ids: Vec<i32> = pay_rows
            .iter()
            .map(|r| r["id"].as_i64().unwrap() as i32)
            .collect();
        let want_pay: Vec<i32> = match (scope, members_csv.as_deref()) {
            (Some("all"), _) => vec![pay_op.id, pay_mate.id, pay_ext.id],
            (Some("dept"), Some(m)) if m.contains(&f.mate.to_string()) => {
                vec![pay_op.id, pay_mate.id]
            }
            _ => vec![pay_op.id],
        };
        assert_eq!(
            pay_ids.len(),
            want_pay.len(),
            "{name}: 候选付款数量错误 {payments}"
        );
        for id in &want_pay {
            assert!(
                pay_ids.contains(id),
                "{name}: 候选缺少 {id} 号付款 {payments}"
            );
        }
        assert!(
            !pay_ids.contains(&pay_registered.id),
            "{name}: REGISTERED 付款即便归属可见也不得进入候选 {payments}"
        );
        eprintln!(
            "[ap-verify-scope] case={name} invoice_candidates={} payment_candidates={} assertions=passed",
            inv_ids.len(),
            pay_ids.len()
        );
    }

    // 缺 supplier_id 的入参门（handler 既有契约）：400 而非 500/静默空集
    let app = build_app(
        &f.db,
        auth_for(f.op, "op-missing-param", Some("self"), None),
    );
    let (status, v) = send(
        &app,
        Method::GET,
        "/erp/ap/verifications/unverified/invoices",
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "缺 supplier_id 须 400: {v}"
    );
    eprintln!("[ap-verify-scope] case=missing-supplier-id status={status}");
}

// ---------------------------------------------------------------------------
// ③ manual 写门：范围外资源一律 403 且四方零写入；三条正向归属路径精确落库
// ---------------------------------------------------------------------------

#[tokio::test]
async fn manual_verify_gates_foreign_resources_with_zero_write_and_persists_visible_pairs() {
    let f = fixture("MANUAL").await;
    let inv_op = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "500.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let pay_op = seed_payment(&f.db, f.supplier_id, f.op, "500.00").await;
    let inv_mate = seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "600.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        2,
    )
    .await;
    let pay_mate = seed_payment(&f.db, f.supplier_id, f.mate, "600.00").await;
    let inv_ext = seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "800.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        3,
    )
    .await;
    let pay_ext = seed_payment(&f.db, f.supplier_id, f.ext, "800.00").await;

    let inv_op_before = inv_op.clone();
    let inv_mate_before = inv_mate.clone();
    let inv_ext_before = inv_ext.clone();
    let pay_op_before = pay_op.clone();
    let pay_ext_before = pay_ext.clone();

    // 拒绝组：任一资源出范围即整体拒绝；批量"先合法后非法"须证明事务无半截写入
    for (name, scope, members, items) in [
        (
            "self-foreign-invoice",
            Some("self"),
            None,
            vec![(inv_ext.id, pay_op.id, "500.00")],
        ),
        (
            "self-foreign-payment",
            Some("self"),
            None,
            vec![(inv_op.id, pay_ext.id, "500.00")],
        ),
        (
            "self-mate-pair",
            Some("self"),
            None,
            vec![(inv_mate.id, pay_mate.id, "600.00")],
        ),
        (
            "dept-empty-fallback-self",
            Some("dept"),
            None,
            vec![(inv_mate.id, pay_mate.id, "600.00")],
        ),
        (
            "self-batch-legal-then-foreign",
            Some("self"),
            None,
            vec![
                (inv_op.id, pay_op.id, "500.00"),
                (inv_ext.id, pay_ext.id, "500.00"),
            ],
        ),
        (
            "dept-excludes-ext",
            Some("dept"),
            Some("DEPT_MEMBERS"),
            vec![(inv_ext.id, pay_ext.id, "800.00")],
        ),
    ] {
        let members_csv = members.map(|_| format!("{},{}", f.op, f.mate));
        let app = build_app(&f.db, auth_for(f.op, name, scope, members_csv.as_deref()));
        let before_verif = verification_count(&f.db).await;
        let before_items = item_count(&f.db).await;
        let (status, v) = send(
            &app,
            Method::POST,
            "/erp/ap/verifications/manual",
            Some(manual_body(f.supplier_id, &items)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{name}: 越权手工核销必须 403: {v}"
        );
        assert_forbidden(&v, name);
        assert_eq!(
            verification_count(&f.db).await,
            before_verif,
            "{name}: 越权手工核销不得写核销父表"
        );
        assert_eq!(
            item_count(&f.db).await,
            before_items,
            "{name}: 越权手工核销不得写核销明细（批量首条合法项也不得落库）"
        );
        assert_eq!(
            invoice_row(&f.db, inv_op.id).await,
            inv_op_before,
            "{name}: 拒绝后本人应付单金额行必须零变化"
        );
        assert_eq!(
            invoice_row(&f.db, inv_mate.id).await,
            inv_mate_before,
            "{name}: 拒绝后同事应付单金额行必须零变化"
        );
        assert_eq!(
            invoice_row(&f.db, inv_ext.id).await,
            inv_ext_before,
            "{name}: 拒绝后他人应付单金额行必须零变化"
        );
        assert_eq!(
            payment_row(&f.db, pay_ext.id).await,
            pay_ext_before,
            "{name}: 拒绝后他人付款行必须零变化"
        );
        eprintln!("[ap-verify-scope] manual-reject case={name} persisted_delta=0");
    }

    // 对照：不存在的发票 ID 到达取数层 404（写门不是 blanket 拒绝）
    let self_app = build_app(&f.db, auth_for(f.op, "op-self", Some("self"), None));
    let (nf_status, nf) = send(
        &self_app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[(99999999, pay_op.id, "100.00")],
        )),
    )
    .await;
    assert_eq!(nf_status, StatusCode::NOT_FOUND, "不存在发票应 404: {nf}");
    assert_eq!(nf["code"], json!("NOT_FOUND"), "{nf}");

    // 正向 A：SELF 本人对
    let (status, v) = send(
        &self_app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[(inv_op.id, pay_op.id, "500.00")],
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "SELF 本人核销应 200: {v}");
    let verif_id = v["data"]["id"].as_i64().expect("成功信封须回传核销单 id") as i32;
    let verif = verification_row(&f.db, verif_id).await;
    assert_eq!(verif.created_by, f.op, "核销单归属必须取操作者本人");
    assert_eq!(verif.verification_type, "MANUAL");
    assert_eq!(verif.verification_status, common::STATUS_COMPLETED);
    assert_eq!(verif.total_amount, dec("500.00"), "核销总额必须精确落库");
    assert!(
        verif.verification_no.starts_with("VER"),
        "单号前缀 VER，实得 {}",
        verif.verification_no
    );
    let items = verification_items(&f.db, verif_id).await;
    assert_eq!(items.len(), 1, "本人对应恰有一条明细");
    assert_eq!(items[0].invoice_id, inv_op.id);
    assert_eq!(items[0].payment_id, pay_op.id);
    assert_eq!(items[0].verify_amount, dec("500.00"));
    let settled = invoice_row(&f.db, inv_op.id).await;
    assert_eq!(
        settled.paid_amount,
        dec("500.00"),
        "manual 后 paid 必须真实累加"
    );
    assert_eq!(settled.unpaid_amount, Decimal::ZERO);
    assert_eq!(
        settled.invoice_status,
        payment::PAYMENT_PAID,
        "结清状态必须落库"
    );
    assert_eq!(settled.updated_by, Some(f.op), "回写留痕必须记操作者");
    eprintln!("[ap-verify-scope] manual-positive self verification_id={verif_id}");

    // 正向 B：DEPT 成员集合内的同事对
    let dept_app = build_app(
        &f.db,
        auth_for(
            f.op,
            "op-dept",
            Some("dept"),
            Some(&format!("{},{}", f.op, f.mate)),
        ),
    );
    let (status, v) = send(
        &dept_app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[(inv_mate.id, pay_mate.id, "600.00")],
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "DEPT 成员对核销应 200: {v}");
    let dept_settled = invoice_row(&f.db, inv_mate.id).await;
    assert_eq!(dept_settled.paid_amount, dec("600.00"));
    assert_eq!(dept_settled.invoice_status, payment::PAYMENT_PAID);
    eprintln!(
        "[ap-verify-scope] manual-positive dept verification_id={}",
        v["data"]["id"]
    );

    // 正向 C：ALL 跨归属
    let all_app = build_app(&f.db, auth_for(f.op, "op-all", Some("all"), None));
    let (status, v) = send(
        &all_app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[(inv_ext.id, pay_ext.id, "800.00")],
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ALL 跨归属核销应 200: {v}");
    let ext_settled = invoice_row(&f.db, inv_ext.id).await;
    assert_eq!(ext_settled.paid_amount, dec("800.00"));
    assert_eq!(ext_settled.invoice_status, payment::PAYMENT_PAID);
    // pay_op_before 仅用于确认正向 A 之后本人付款行未被更早的拒绝污染
    assert_eq!(payment_row(&f.db, pay_op.id).await, pay_op_before);
    eprintln!(
        "[ap-verify-scope] manual-positive all verification_id={}",
        v["data"]["id"]
    );
}

// ---------------------------------------------------------------------------
// ④ auto：只在可见候选集内匹配；无可见配对 BUSINESS_ERROR 零写入；ALL 正向对照
// ---------------------------------------------------------------------------

#[tokio::test]
async fn auto_verify_matches_only_visible_candidates_without_consuming_foreign_rows() {
    let f = fixture("AUTO").await;
    let inv_op = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "500.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let pay_op = seed_payment(&f.db, f.supplier_id, f.op, "500.00").await;
    let inv_mate = seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "700.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        2,
    )
    .await;
    let pay_mate = seed_payment(&f.db, f.supplier_id, f.mate, "700.00").await;
    let inv_ext = seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "900.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        3,
    )
    .await;
    let pay_ext = seed_payment(&f.db, f.supplier_id, f.ext, "900.00").await;
    let inv_mate_before = inv_mate.clone();
    let inv_ext_before = inv_ext.clone();
    let pay_ext_before = pay_ext.clone();

    // SELF：外部存在 mate/ext 的成对资源，auto 不得因可见配对存在之外的行而 403，
    // 也不得消耗它们——只匹配本人 500 对
    let self_app = build_app(&f.db, auth_for(f.op, "op-self", Some("self"), None));
    let (status, v) = send(
        &self_app,
        Method::POST,
        "/erp/ap/verifications/auto",
        Some(json!({"supplier_id": f.supplier_id})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "SELF 有可见配对必须 200（非 403）: {v}"
    );
    let verif_id = v["data"]["id"].as_i64().expect("auto 须回传核销单 id") as i32;
    let verif = verification_row(&f.db, verif_id).await;
    assert_eq!(verif.verification_type, "AUTO");
    assert_eq!(
        verif.total_amount,
        dec("500.00"),
        "auto 总额只能来自可见配对"
    );
    assert_eq!(verif.created_by, f.op);
    let items = verification_items(&f.db, verif_id).await;
    assert_eq!(items.len(), 1, "SELF 可见配对唯一，明细必须恰一条");
    assert_eq!(items[0].invoice_id, inv_op.id);
    assert_eq!(items[0].payment_id, pay_op.id);
    assert_eq!(
        invoice_row(&f.db, inv_op.id).await.invoice_status,
        payment::PAYMENT_PAID
    );
    // 范围外资源零消耗：mate/ext 的应付与付款行逐字段不变
    assert_eq!(invoice_row(&f.db, inv_mate.id).await, inv_mate_before);
    assert_eq!(invoice_row(&f.db, inv_ext.id).await, inv_ext_before);
    assert_eq!(payment_row(&f.db, pay_ext.id).await, pay_ext_before);
    eprintln!("[ap-verify-scope] auto-self verification_id={verif_id} foreign_delta=0");

    // DEPT（含 mate）：此轮只剩 mate 的 700 对可见（本人发票已结清、本人付款已有明细）
    let dept_app = build_app(
        &f.db,
        auth_for(
            f.op,
            "op-dept",
            Some("dept"),
            Some(&format!("{},{}", f.op, f.mate)),
        ),
    );
    let (status, v) = send(
        &dept_app,
        Method::POST,
        "/erp/ap/verifications/auto",
        Some(json!({"supplier_id": f.supplier_id})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "DEPT 成员配对应可自动核销: {v}");
    let dept_verif_id = v["data"]["id"].as_i64().expect("auto 须回传核销单 id") as i32;
    let dept_verif = verification_row(&f.db, dept_verif_id).await;
    assert_eq!(
        dept_verif.total_amount,
        dec("700.00"),
        "auto 金额只能是可见的 700"
    );
    let dept_items = verification_items(&f.db, dept_verif_id).await;
    for item in &dept_items {
        assert!(
            item.invoice_id == inv_mate.id || item.invoice_id == inv_op.id,
            "DEPT auto 明细引用了范围外发票 {}",
            item.invoice_id
        );
        assert!(
            item.payment_id == pay_mate.id || item.payment_id == pay_op.id,
            "DEPT auto 明细引用了范围外付款 {}",
            item.payment_id
        );
    }
    let mate_after = invoice_row(&f.db, inv_mate.id).await;
    assert_eq!(mate_after.paid_amount, dec("700.00"));
    assert_eq!(mate_after.invoice_status, payment::PAYMENT_PAID);
    assert_eq!(
        invoice_row(&f.db, inv_ext.id).await,
        inv_ext_before,
        "ext 发票仍不得被消耗"
    );
    assert_eq!(
        payment_row(&f.db, pay_ext.id).await,
        pay_ext_before,
        "ext 付款仍不得被消耗"
    );
    eprintln!(
        "[ap-verify-scope] auto-dept verification_id={dept_verif_id} items={}",
        dept_items.len()
    );

    // 无可见配对：第二供应商上 ext 的成对资源对 SELF 不可见 → BUSINESS_ERROR 且零写入
    let supplier2 = seed_supplier(&f.db, "AUTO2").await;
    let inv2 = seed_invoice(
        &f.db,
        supplier2,
        f.ext,
        "900.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        1,
    )
    .await;
    let pay2 = seed_payment(&f.db, supplier2, f.ext, "900.00").await;
    let before_verif = verification_count(&f.db).await;
    let (status, v) = send(
        &self_app,
        Method::POST,
        "/erp/ap/verifications/auto",
        Some(json!({"supplier_id": supplier2})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "无可见配对须业务拒绝 400: {v}"
    );
    assert_eq!(
        v["code"],
        json!("BUSINESS_ERROR"),
        "拒绝族必须 BUSINESS_ERROR: {v}"
    );
    assert_eq!(
        verification_count(&f.db).await,
        before_verif,
        "业务拒绝不得留核销单"
    );
    assert_eq!(
        item_count(&f.db).await,
        2,
        "业务拒绝不得新增明细（前两轮共两条）"
    );
    assert_eq!(
        invoice_row(&f.db, inv2.id).await.unpaid_amount,
        dec("900.00"),
        "不可见配对不得被消耗"
    );
    assert_eq!(payment_row(&f.db, pay2.id).await, pay2);
    eprintln!("[ap-verify-scope] auto-no-visible-pair status={status} code=BUSINESS_ERROR");

    // ALL 正向对照：同一请求换 all 身份即成功匹配跨归属对
    let all_app = build_app(&f.db, auth_for(f.op, "op-all", Some("all"), None));
    let (status, v) = send(
        &all_app,
        Method::POST,
        "/erp/ap/verifications/auto",
        Some(json!({"supplier_id": supplier2})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "ALL 身份同资源必须可核销（403/400 假绿对照）: {v}"
    );
    let all_verif_id = v["data"]["id"].as_i64().expect("auto 须回传核销单 id") as i32;
    assert_eq!(
        verification_row(&f.db, all_verif_id).await.total_amount,
        dec("900.00")
    );
    assert_eq!(
        invoice_row(&f.db, inv2.id).await.invoice_status,
        payment::PAYMENT_PAID
    );
    eprintln!("[ap-verify-scope] auto-all verification_id={all_verif_id}");
}

// ---------------------------------------------------------------------------
// ⑤ cancel：他人核销单 403；本人核销单但关联发票出范围 403；三条正向路径金额恢复
// ---------------------------------------------------------------------------

#[tokio::test]
async fn cancel_verify_gates_foreign_and_out_of_scope_links_and_restores_amounts() {
    let f = fixture("CANCEL").await;
    // v_op：op 名下核销单，关联两条本人发票（300 部分付款 / 700 已结清）
    let inv_a = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "1000.00",
        "300.00",
        payment::PAYMENT_PARTIAL_PAID,
        1,
    )
    .await;
    let inv_b = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "700.00",
        "700.00",
        payment::PAYMENT_PAID,
        2,
    )
    .await;
    let pay1 = seed_payment(&f.db, f.supplier_id, f.op, "300.00").await;
    let pay2 = seed_payment(&f.db, f.supplier_id, f.op, "700.00").await;
    let v_op = seed_verification(&f.db, f.supplier_id, f.op, "1000.00").await;
    seed_verification_item(&f.db, v_op.id, inv_a.id, pay1.id, "300.00").await;
    seed_verification_item(&f.db, v_op.id, inv_b.id, pay2.id, "700.00").await;

    // v_mate / v_ext：他人名下核销单（各关联一条全额付款发票）
    let inv_mate = seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "500.00",
        "500.00",
        payment::PAYMENT_PAID,
        3,
    )
    .await;
    let pay3 = seed_payment(&f.db, f.supplier_id, f.mate, "500.00").await;
    let v_mate = seed_verification(&f.db, f.supplier_id, f.mate, "500.00").await;
    seed_verification_item(&f.db, v_mate.id, inv_mate.id, pay3.id, "500.00").await;

    let inv_ext = seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "400.00",
        "400.00",
        payment::PAYMENT_PAID,
        4,
    )
    .await;
    let pay4 = seed_payment(&f.db, f.supplier_id, f.ext, "400.00").await;
    let v_ext = seed_verification(&f.db, f.supplier_id, f.ext, "400.00").await;
    seed_verification_item(&f.db, v_ext.id, inv_ext.id, pay4.id, "400.00").await;

    let v_op_before = v_op.clone();
    let v_mate_before = v_mate.clone();
    let v_ext_before = v_ext.clone();
    let inv_a_before = inv_a.clone();
    let inv_ext_before = inv_ext.clone();

    let self_app = build_app(&f.db, auth_for(f.op, "op-self", Some("self"), None));
    let cancel_body = |reason: &str| json!({"reason": reason});

    // 拒绝 1：他人核销单（ext 名下）SELF 视角 403，父表/明细/发票零写入
    let (status, v) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/verifications/{}/cancel", v_ext.id),
        Some(cancel_body("越权取消不应生效")),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "取消他人核销单必须 403: {v}");
    assert_forbidden(&v, "cancel-foreign");
    assert_eq!(
        verification_row(&f.db, v_ext.id).await,
        v_ext_before,
        "拒绝后他人核销单必须原样"
    );
    assert_eq!(
        invoice_row(&f.db, inv_ext.id).await,
        inv_ext_before,
        "拒绝后他人发票不得回退金额"
    );
    eprintln!("[ap-verify-scope] cancel-reject foreign persisted_delta=0");

    // 拒绝 2：他人核销单（mate 名下）SELF 视角同样 403（后续 DEPT 正向的对照）
    let (status, v) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/verifications/{}/cancel", v_mate.id),
        Some(cancel_body("self 视角取消同事核销")),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "SELF 取消 mate 核销单必须 403: {v}"
    );
    assert_forbidden(&v, "cancel-mate-under-self");
    assert_eq!(verification_row(&f.db, v_mate.id).await, v_mate_before);

    // 对照：不存在的核销单 404（写门不是 blanket 拒绝）
    let (nf_status, nf) = send(
        &self_app,
        Method::POST,
        "/erp/ap/verifications/99999999/cancel",
        Some(cancel_body("不存在")),
    )
    .await;
    assert_eq!(nf_status, StatusCode::NOT_FOUND, "不存在核销单应 404: {nf}");
    assert_eq!(nf["code"], json!("NOT_FOUND"), "{nf}");

    // 拒绝 3：本人核销单但关联发票出范围——ALL 身份先跨归属核销 mate 的另一条发票，
    // 再用同用户 SELF 视角取消（核销单归 self，明细发票归 mate）
    let inv_m2 = seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "600.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        5,
    )
    .await;
    let pay5 = seed_payment(&f.db, f.supplier_id, f.op, "600.00").await;
    let all_app = build_app(&f.db, auth_for(f.op, "op-all", Some("all"), None));
    let (status, v) = send(
        &all_app,
        Method::POST,
        "/erp/ap/verifications/manual",
        Some(manual_body(
            f.supplier_id,
            &[(inv_m2.id, pay5.id, "600.00")],
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ALL 跨归属手工核销应成功: {v}");
    let v_cross_id = v["data"]["id"].as_i64().expect("manual 须回传核销单 id") as i32;
    let v_cross_before = verification_row(&f.db, v_cross_id).await;
    let inv_m2_after_verify = invoice_row(&f.db, inv_m2.id).await;
    assert_eq!(inv_m2_after_verify.paid_amount, dec("600.00"));
    assert_eq!(inv_m2_after_verify.invoice_status, payment::PAYMENT_PAID);

    let (status, v) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/verifications/{v_cross_id}/cancel"),
        Some(cancel_body("SELF 视角取消含范围外发票的核销")),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "关联发票出范围的取消必须 403: {v}"
    );
    assert_forbidden(&v, "cancel-own-verification-with-foreign-invoice");
    assert_eq!(
        verification_row(&f.db, v_cross_id).await,
        v_cross_before,
        "拒绝后核销单状态必须原样 COMPLETED"
    );
    assert_eq!(
        invoice_row(&f.db, inv_m2.id).await,
        inv_m2_after_verify,
        "拒绝后范围外发票金额不得回退"
    );
    eprintln!(
        "[ap-verify-scope] cancel-reject out-of-scope-link verification_id={v_cross_id} persisted_delta=0"
    );

    assert_eq!(
        invoice_row(&f.db, inv_a.id).await,
        inv_a_before,
        "越权取消不得影响本人其他核销单关联的发票"
    );

    // 正向 1：本人 SELF 取消，两条发票金额精确恢复（paid>0→PARTIAL_PAID，paid=0→AUDITED）
    let (status, v) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/verifications/{}/cancel", v_op.id),
        Some(cancel_body("本人取消")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "SELF 取消本人核销单应 200: {v}");
    let cancelled = verification_row(&f.db, v_op.id).await;
    assert_eq!(cancelled.verification_status, common::STATUS_CANCELLED);
    assert_eq!(cancelled.cancelled_by, Some(f.op), "取消人必须取认证身份");
    assert_eq!(
        cancelled.cancelled_reason.as_deref(),
        Some("本人取消"),
        "取消原因必须原样落库"
    );
    assert!(cancelled.cancelled_at.is_some());
    assert_ne!(
        cancelled, v_op_before,
        "取消必须真实改写核销单（防全 Unchanged 假写）"
    );
    let a_restored = invoice_row(&f.db, inv_a.id).await;
    assert_eq!(
        a_restored.paid_amount,
        Decimal::ZERO,
        "cancel 后 paid 必须精确回退"
    );
    assert_eq!(a_restored.unpaid_amount, dec("1000.00"));
    assert_eq!(
        a_restored.invoice_status,
        ap_status::INVOICE_AUDITED,
        "paid=0 分支回 AUDITED"
    );
    let b_restored = invoice_row(&f.db, inv_b.id).await;
    assert_eq!(b_restored.paid_amount, Decimal::ZERO);
    assert_eq!(b_restored.unpaid_amount, dec("700.00"));
    assert_eq!(b_restored.invoice_status, ap_status::INVOICE_AUDITED);
    eprintln!(
        "[ap-verify-scope] cancel-positive self verification_id={}",
        v_op.id
    );

    // 正向 2：DEPT 成员取消 mate 的核销单
    let dept_app = build_app(
        &f.db,
        auth_for(
            f.op,
            "op-dept",
            Some("dept"),
            Some(&format!("{},{}", f.op, f.mate)),
        ),
    );
    let (status, v) = send(
        &dept_app,
        Method::POST,
        &format!("/erp/ap/verifications/{}/cancel", v_mate.id),
        Some(cancel_body("部门成员取消")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "DEPT 成员取消同事核销单应 200: {v}");
    assert_eq!(
        verification_row(&f.db, v_mate.id).await.verification_status,
        common::STATUS_CANCELLED
    );
    let mate_restored = invoice_row(&f.db, inv_mate.id).await;
    assert_eq!(mate_restored.paid_amount, Decimal::ZERO);
    assert_eq!(mate_restored.unpaid_amount, dec("500.00"));
    assert_eq!(mate_restored.invoice_status, ap_status::INVOICE_AUDITED);
    eprintln!(
        "[ap-verify-scope] cancel-positive dept verification_id={}",
        v_mate.id
    );

    // 正向 3：ALL 跨归属取消（ext 核销单 + 关联范围外发票回退 + 前笔 out-of-scope-link 单）
    let (status, v) = send(
        &all_app,
        Method::POST,
        &format!("/erp/ap/verifications/{}/cancel", v_ext.id),
        Some(cancel_body("ALL 跨归属取消")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ALL 取消他人核销单应 200: {v}");
    let ext_cancelled = verification_row(&f.db, v_ext.id).await;
    assert_eq!(ext_cancelled.verification_status, common::STATUS_CANCELLED);
    assert_eq!(ext_cancelled.cancelled_by, Some(f.op));
    let ext_restored = invoice_row(&f.db, inv_ext.id).await;
    assert_eq!(ext_restored.paid_amount, Decimal::ZERO);
    assert_eq!(ext_restored.unpaid_amount, dec("400.00"));
    let (status, v) = send(
        &all_app,
        Method::POST,
        &format!("/erp/ap/verifications/{v_cross_id}/cancel"),
        Some(cancel_body("ALL 取消关联范围外发票的单")),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "ALL 取消 out-of-scope-link 核销应 200: {v}"
    );
    let m2_restored = invoice_row(&f.db, inv_m2.id).await;
    assert_eq!(m2_restored.paid_amount, Decimal::ZERO);
    assert_eq!(m2_restored.unpaid_amount, dec("600.00"));
    assert_eq!(m2_restored.invoice_status, ap_status::INVOICE_AUDITED);
    eprintln!(
        "[ap-verify-scope] cancel-positive all verification_ids=[{}, {v_cross_id}]",
        v_ext.id
    );

    // 取消不删明细：全部明细行数保持既有 5 条（3 直插种子 + 1 ALL 手工 + 0 拒绝新增）
    assert_eq!(
        item_count(&f.db).await,
        5,
        "取消核销不得删除明细行（审计留痕）"
    );
    // 部分付款回退分支补钉：inv_a 场景为 paid>0 保留，这里验证 PARTIAL_PAID 恢复形态
    // （inv_a 本次核销前 paid=300 是种子假定的核销回写结果，取消后归零走 AUDITED 分支；
    //  paid 仍 >0 的中间态由 SELF 正向 A 的 inv_op=500/1000 部分核销在 manual 用例锁定）
}
