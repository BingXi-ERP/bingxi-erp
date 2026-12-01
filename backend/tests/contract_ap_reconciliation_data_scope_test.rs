//! 供应商对账（ap_reconciliation）行级数据范围（SELF/DEPT/ALL）真库 HTTP 契约锁
//!
//! 锁定八个端点在 data scope 下的读过滤、写归属门与汇总隔离：
//! GET /ap/reconciliations（列表）、GET /ap/reconciliations/{id}（详情）、
//! POST /ap/reconciliations/generate（生成）、POST /ap/reconciliations/{id}/confirm（确认）、
//! POST /ap/reconciliations/{id}/dispute（争议）、POST /ap/reconciliations/auto（自动对账）、
//! GET /ap/reconciliations/summary（供应商应付汇总）、
//! GET /ap/invoices/{id}/relations（发票关联）——路径段与 backend/src/routes/finance.rs
//! `ap_reconciliation_routes()` 逐字一致（生产挂载前缀 `/api/v1/erp`，见 routes/mod.rs
//! `nest("/api/v1/erp", finance::sub_routes())`；本测按既有契约测惯例在 `/erp` 前缀下
//! 直挂 handler，身份经 inject_auth 注入，完整认证/RBAC 归 E2E 层）。
//!
//! 判据来源：utils/data_scope.rs 的 build_data_scope_condition（列表读侧，Dept 按
//! created_by ∈ dept_member_user_ids、空成员集合退化 self）与
//! check_resource_owner_by_member_scope（单行写侧归属门，ap_reconciliation 无
//! owner/department 列，归属即 created_by 自归属）；身份形状取
//! AuthContext::to_data_scope_context（Dept 成员集合必含本人，纯内存无 DB 加载）。
//!
//! 钉死行为：
//! ① 列表 items/total 与详情按 SELF/DEPT/ALL 过滤，分页 total 与可见集同源；
//!    范围外详情 403 FORBIDDEN 且信封不回显实体；不存在的 ID 仍到达取数层
//!    404 NOT_FOUND（拒绝不是 blanket 403）；
//! ② confirm/dispute 的归属门先于状态门：他人对账单无论原状态 PENDING/CONFIRMED/
//!    DISPUTED 一律 403，拒绝后数据库行逐字段不变（reconciliation_status、
//!    confirmed_by/confirmed_at、disputed_by/disputed_at/disputed_reason、notes、
//!    四个余额列），也不新增行、不生成凭证副作用行；本人 CONFIRMED 单确认走 400
//!    BUSINESS_ERROR，证明状态门独立在归属门之后仍然可达；
//! ③ generate 的期初余额（invoice_date < start）、本期应付合计、本期付款合计与
//!    期末余额在 SELF/DEPT/ALL 三档下得到互不相同的精确 Decimal；DRAFT/CANCELLED
//!    发票、REGISTERED 付款、区间外日期的行即便归属可见也不计入（既有口径控制）；
//!    生成行 created_by 取操作者本人，状态 PENDING，单号 REC 前缀；
//! ④ summary 聚合与 auto_reconcile_all 的 invoice_count/payment_count 及金额只统计
//!    可见归属行；他人独占的供应商在 SELF 视角下 summary 无条目、auto 金额全零，
//!    同一供应商在 ALL 视角金额严格更大（正向对照，防"全部拒绝"假绿）；
//! ⑤ /ap/invoices/{id}/relations：他人发票 403（不得借关联端点枚举他人付款明细），
//!    本人发票的付款行按 ctx 下推（SELF 只见本人付款、DEPT 见成员付款、ALL 见全部），
//!    PURCHASE_RECEIPT 来源行与发票金额同源；不存在发票 404。
//!
//! 夹具口径：真 PostgreSQL（test_common::setup_test_db，缺 TEST_DATABASE_URL 直接
//! panic，禁 sqlite 回退；每次调用 TRUNCATE 业务表并 RESTART IDENTITY，用例互不串库）。
//! users/ap_invoice/ap_payment/ap_reconciliation 属业务表每次清空；suppliers 为 sealed
//! 参照表不清空，故 supplier_code 带时间戳唯一码，各用例独立新建供应商并按 id 过滤。
//! created_by 全部是非空 i32 且指向真实 users 行（FK），操作者身份 ID 一律取种子回读的
//! user.id。断言基线不放宽：拒绝后行不变用 Model 全字段 PartialEq，金额用 Decimal
//! 精确比较（rust_decimal serde 出参为字符串，json_dec 还原后比较）。

mod test_common;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::ap_reconciliation_handler;
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::models::status::reconcile_result;
use bingxi_backend::models::status::{
    ap_invoice as ap_status, ap_reconciliation as rec_status, common, payment,
};
use bingxi_backend::models::{ap_invoice, ap_payment, ap_reconciliation, supplier, user};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, EntityTrait, PaginatorTrait};
use serde_json::{Value as Json, json};
use std::str::FromStr;
use std::sync::Arc;
use tower::ServiceExt;

// ---------------------------------------------------------------------------
// 基础工具
// ---------------------------------------------------------------------------

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap_or_else(|e| panic!("夹具十进制字面量非法 {s}: {e}"))
}

/// 从响应 JSON 取 Decimal 字段：rust_decimal serde 形态是字符串，数字即契约违例
fn json_dec(v: &Json, field: &str, case: &str) -> Decimal {
    let s = v[field].as_str().unwrap_or_else(|| {
        panic!(
            "{case}: 字段 {field} 应为 Decimal 字符串，实得 {}",
            &v[field]
        )
    });
    dec(s)
}

fn now() -> chrono::DateTime<Utc> {
    chrono::Utc::now()
}

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

fn day(offset: i64) -> NaiveDate {
    today() + chrono::Duration::days(offset)
}

fn unique_tag() -> i64 {
    Utc::now()
        .timestamp_nanos_opt()
        .expect("Utc::now 纳秒必落在 chrono 可表示区间，None 不可达")
}

/// 构造注入用身份。scope=None 模拟"角色未加载"（服务端应按最小权限 self 处理）；
/// members 为 dept_member_user_ids 逗号串（仅 dept 有意义；to_data_scope_context
/// 会把本人并入集合，故空成员串语义等价"只见本人"）。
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

/// 被测八端点，路径段与 routes/finance.rs::ap_reconciliation_routes 逐字一致
/// （print/print-xlsx 两个导出端点不在本契约面内）
fn build_app(db: &Arc<sea_orm::DatabaseConnection>, auth: AuthContext) -> Router {
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    Router::new()
        .route(
            "/erp/ap/reconciliations",
            get(ap_reconciliation_handler::list_reconciliations),
        )
        .route(
            "/erp/ap/reconciliations/{id}",
            get(ap_reconciliation_handler::get_reconciliation),
        )
        .route(
            "/erp/ap/reconciliations/generate",
            post(ap_reconciliation_handler::generate_reconciliation),
        )
        .route(
            "/erp/ap/reconciliations/{id}/confirm",
            post(ap_reconciliation_handler::confirm_reconciliation),
        )
        .route(
            "/erp/ap/reconciliations/{id}/dispute",
            post(ap_reconciliation_handler::dispute_reconciliation),
        )
        .route(
            "/erp/ap/reconciliations/auto",
            post(ap_reconciliation_handler::auto_reconcile_all),
        )
        .route(
            "/erp/ap/reconciliations/summary",
            get(ap_reconciliation_handler::get_supplier_summary),
        )
        .route(
            "/erp/ap/invoices/{id}/relations",
            get(ap_reconciliation_handler::get_invoice_relations),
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
    eprintln!("[ap-rec-scope] request={method} {uri} status={status}");
    (status, parsed)
}

/// 拒绝信封硬断言：403 + code=FORBIDDEN + 不携带 data（越权不得回显对账实体）
fn assert_forbidden(v: &Json, case: &str) {
    assert_eq!(v["code"], json!("FORBIDDEN"), "{case}: 拒绝信封 code: {v}");
    assert!(
        v.get("data").is_none(),
        "{case}: 越权信封不得携带对账数据: {v}"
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
        supplier_code: Set(format!("SUP-REC-{label}-{}", unique_tag())),
        supplier_name: Set(format!("对账范围测试供应商 {label}")),
        supplier_short_name: Set(format!("对账{label}")),
        supplier_type: Set("面料供应商".to_string()),
        credit_code: Set(format!("91330000RCT{:08}", unique_tag() % 100_000_000)),
        registered_address: Set("测试注册地址".to_string()),
        legal_representative: Set("测试法人".to_string()),
        registered_capital: Set(Decimal::ZERO),
        establishment_date: Set(NaiveDate::from_ymd_opt(2020, 1, 1).unwrap()),
        taxpayer_type: Set("一般纳税人".to_string()),
        bank_name: Set("测试银行".to_string()),
        bank_account: Set(format!("622200{:010}", unique_tag() % 10_000_000_000)),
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

/// 应付单：金额精确落库，day_offset 控制发票日期（期初/区间/区间外三档）
async fn seed_invoice(
    db: &Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    owner: i32,
    amount: &str,
    paid: &str,
    status: &str,
    day_offset: i64,
    due_offset: i64,
) -> ap_invoice::Model {
    let ts = now();
    let amt = dec(amount);
    let paid_amt = dec(paid);
    ap_invoice::ActiveModel {
        invoice_no: Set(format!("APR-{}-{}", unique_tag(), owner)),
        supplier_id: Set(supplier_id),
        invoice_type: Set("PURCHASE".to_string()),
        invoice_date: Set(day(day_offset)),
        due_date: Set(day(due_offset)),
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

/// 付款单：status 传 payment 词表常量（CONFIRMED 才进对账/汇总口径）
async fn seed_payment(
    db: &Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    owner: i32,
    amount: &str,
    day_offset: i64,
    status: &str,
) -> ap_payment::Model {
    let ts = now();
    ap_payment::ActiveModel {
        payment_no: Set(format!("PAYR-{}-{}", unique_tag(), owner)),
        payment_date: Set(day(day_offset)),
        supplier_id: Set(supplier_id),
        request_id: Set(None),
        payment_method: Set("TT".to_string()),
        payment_amount: Set(dec(amount)),
        payment_status: Set(status.to_string()),
        currency: Set("CNY".to_string()),
        exchange_rate: Set(Decimal::ONE),
        transaction_no: Set(Some(format!("TXNR-{}", unique_tag()))),
        created_by: Set(owner),
        created_at: Set(ts),
        updated_at: Set(ts),
        confirmed_by: Set(if status == payment::PAYMENT_CONFIRMED {
            Some(owner)
        } else {
            None
        }),
        confirmed_at: Set(if status == payment::PAYMENT_CONFIRMED {
            Some(ts)
        } else {
            None
        }),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子付款单插入失败")
}

/// 直插对账单（读侧矩阵与归属门不依赖 generate/confirm 端点，避免被测门与夹具互为影子）；
/// CONFIRMED/DISPUTED 种子自带 confirmed_by/at 与 disputed_by/at/reason，供拒绝后
/// "原字段不被覆盖"对照。四个余额列取互异值，任何一列被改写都能被行级等值断言抓到。
async fn seed_reconciliation(
    db: &Arc<sea_orm::DatabaseConnection>,
    supplier_id: i32,
    owner: i32,
    status: &str,
    notes: Option<&str>,
) -> ap_reconciliation::Model {
    let ts = now();
    let confirmed = status == rec_status::CONFIRMED;
    let disputed = status == rec_status::DISPUTED;
    ap_reconciliation::ActiveModel {
        reconciliation_no: Set(format!("RECS-{}", unique_tag())),
        supplier_id: Set(supplier_id),
        start_date: Set(day(-30)),
        end_date: Set(day(-1)),
        opening_balance: Set(dec("100.10")),
        total_invoice: Set(dec("200.20")),
        total_payment: Set(dec("50.05")),
        closing_balance: Set(dec("250.25")),
        reconciliation_status: Set(status.to_string()),
        notes: Set(notes.map(str::to_string)),
        created_by: Set(owner),
        created_at: Set(ts),
        confirmed_by: Set(if confirmed { Some(owner) } else { None }),
        confirmed_at: Set(if confirmed { Some(ts) } else { None }),
        disputed_by: Set(if disputed { Some(owner) } else { None }),
        disputed_at: Set(if disputed { Some(ts) } else { None }),
        disputed_reason: Set(if disputed {
            Some("种子争议原因".to_string())
        } else {
            None
        }),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .expect("种子对账单插入失败")
}

// ---------------------------------------------------------------------------
// 回读助手
// ---------------------------------------------------------------------------

async fn reconciliation_row(
    db: &Arc<sea_orm::DatabaseConnection>,
    id: i32,
) -> ap_reconciliation::Model {
    ap_reconciliation::Entity::find_by_id(id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("对账单 {id} 应存在"))
}

async fn reconciliation_count(db: &Arc<sea_orm::DatabaseConnection>) -> u64 {
    ap_reconciliation::Entity::find()
        .count(db.as_ref())
        .await
        .expect("对账表计数失败")
}

fn generate_body(supplier_id: i32, start: NaiveDate, end: NaiveDate) -> Json {
    json!({
        "supplier_id": supplier_id,
        "start_date": start,
        "end_date": end,
        "notes": "数据范围契约测",
    })
}

/// 在 auto/summary 返回数组里按 supplier_id 取唯一条目
fn pick_supplier_entry<'a>(arr: &'a [Json], supplier_id: i32, case: &str) -> &'a Json {
    let mut hits = arr
        .iter()
        .filter(|e| e["supplier_id"] == json!(supplier_id))
        .peekable();
    hits.next()
        .unwrap_or_else(|| panic!("{case}: 结果数组缺少供应商 {supplier_id} 条目: {arr:?}"));
    assert!(
        hits.next().is_none(),
        "{case}: 供应商 {supplier_id} 出现重复条目: {arr:?}"
    );
    // 重新定位返回引用
    arr.iter()
        .find(|e| e["supplier_id"] == json!(supplier_id))
        .expect("上一步已证明存在")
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
    let op = seed_user(&db, "apr_op").await;
    let mate = seed_user(&db, "apr_mate").await;
    let ext = seed_user(&db, "apr_ext").await;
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
// ① 列表 + 详情的 SELF/DEPT/ALL 读侧矩阵（含分页 total、空部门退化、404 对照）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_and_detail_follow_self_dept_all_scopes_with_total_and_404() {
    let f = fixture("LIST").await;
    let r_op1 = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.op,
        rec_status::PENDING,
        Some("本人一"),
    )
    .await;
    let r_op2 = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.op,
        rec_status::DISPUTED,
        Some("本人二"),
    )
    .await;
    let r_mate = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.mate,
        rec_status::CONFIRMED,
        Some("同事"),
    )
    .await;
    let r_ext = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::PENDING,
        Some("他人"),
    )
    .await;

    // (用例名, 登录者, scope, 部门成员串是否含 mate, 列表可见 ID)
    for (name, actor, scope, with_mate, visible_ids) in [
        (
            "op-self",
            f.op,
            Some("self"),
            false,
            vec![r_op1.id, r_op2.id],
        ),
        (
            "op-dept-with-mate",
            f.op,
            Some("dept"),
            true,
            vec![r_op1.id, r_op2.id, r_mate.id],
        ),
        (
            "op-dept-no-members",
            f.op,
            Some("dept"),
            false,
            vec![r_op1.id, r_op2.id],
        ),
        (
            "op-unloaded-scope",
            f.op,
            None,
            false,
            vec![r_op1.id, r_op2.id],
        ),
        ("ext-self", f.ext, Some("self"), false, vec![r_ext.id]),
        (
            "mate-all",
            f.mate,
            Some("all"),
            false,
            vec![r_op1.id, r_op2.id, r_mate.id, r_ext.id],
        ),
    ] {
        let members_csv = with_mate.then(|| format!("{},{}", f.op, f.mate));
        let app = build_app(&f.db, auth_for(actor, name, scope, members_csv.as_deref()));
        let (status, list) = send(
            &app,
            Method::GET,
            &format!(
                "/erp/ap/reconciliations?supplier_id={}&page=1&page_size=50",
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
        for rid in [r_op1.id, r_op2.id, r_mate.id, r_ext.id] {
            let (d_status, d_body) = send(
                &app,
                Method::GET,
                &format!("/erp/ap/reconciliations/{rid}"),
                None,
            )
            .await;
            if want.contains(&rid) {
                assert_eq!(
                    d_status,
                    StatusCode::OK,
                    "{name}: 范围内详情 {rid} 被误拒绝 {d_body}"
                );
                assert_eq!(
                    d_body["data"]["id"],
                    json!(rid),
                    "{name}: 详情必须回显同一对账单"
                );
            } else {
                assert_eq!(
                    d_status,
                    StatusCode::FORBIDDEN,
                    "{name}: 范围外详情 {rid} 被按 ID 绕过 {d_body}"
                );
                assert_forbidden(&d_body, &format!("{name}/detail-{rid}"));
            }
        }

        // 对照：不存在的 ID 必须到达取数层 404，拒绝不是 blanket 403
        let (miss_status, miss) =
            send(&app, Method::GET, "/erp/ap/reconciliations/99999999", None).await;
        assert_eq!(
            miss_status,
            StatusCode::NOT_FOUND,
            "{name}: 不存在 ID 须 404 而非 403: {miss}"
        );
        assert_eq!(miss["code"], json!("NOT_FOUND"), "{name}: {miss}");
        eprintln!(
            "[ap-rec-scope] case={name} list_total={} detail=passed",
            want.len()
        );
    }

    // 分页：ALL 视角 4 行，page_size=2 逐页取完，total 恒等于可见集且页间条目互斥
    let all_app = build_app(&f.db, auth_for(f.mate, "all-paging", Some("all"), None));
    let mut seen: Vec<i32> = Vec::new();
    for page in 1..=3u8 {
        let (status, list) = send(
            &all_app,
            Method::GET,
            &format!(
                "/erp/ap/reconciliations?supplier_id={}&page={}&page_size=2",
                f.supplier_id, page
            ),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "分页 page={page} 失败 {list}");
        assert_eq!(
            list["data"]["total"],
            json!(4u64),
            "分页 total 恒为可见集大小: {list}"
        );
        let items = list["data"]["items"].as_array().expect("items 数组");
        let expect_len = match page {
            1 | 2 => 2,
            _ => 0,
        };
        assert_eq!(items.len(), expect_len, "page={page} 页内行数: {list}");
        for i in items {
            let id = i["id"].as_i64().unwrap() as i32;
            assert!(!seen.contains(&id), "page={page} 与先前页重复条目 {id}");
            seen.push(id);
        }
    }
    let mut want_all = vec![r_op1.id, r_op2.id, r_mate.id, r_ext.id];
    want_all.sort_unstable();
    seen.sort_unstable();
    assert_eq!(seen, want_all, "逐页并集必须等于 ALL 可见全集");

    // 读操作不得改动任何对账行
    assert_eq!(
        reconciliation_count(&f.db).await,
        4,
        "纯读矩阵不得增删对账单"
    );
}

// ---------------------------------------------------------------------------
// ② confirm 归属门：他人单任意原状态一律 403 且数据库行零变化；三条正向路径落库
// ---------------------------------------------------------------------------

#[tokio::test]
async fn confirm_reconciliation_gates_ownership_before_status_gate() {
    let f = fixture("CONFIRM").await;
    // ext 名下三种原状态各一张：归属门必须先于状态门（PENDING 本可通过状态门，
    // CONFIRMED/DISPUTED 本应 400，实际一律 403 才证明归属判定在前）
    let r_ext_pending = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::PENDING,
        Some("他人待确认"),
    )
    .await;
    let r_ext_confirmed = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::CONFIRMED,
        Some("他人已确认"),
    )
    .await;
    let r_ext_disputed = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::DISPUTED,
        Some("他人有争议"),
    )
    .await;
    let r_mate = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.mate,
        rec_status::PENDING,
        Some("同事待确认"),
    )
    .await;
    let r_op_pending = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.op,
        rec_status::PENDING,
        Some("本人待确认"),
    )
    .await;
    let r_op_confirmed = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.op,
        rec_status::CONFIRMED,
        Some("本人已确认"),
    )
    .await;

    let self_app = build_app(&f.db, auth_for(f.op, "op-self", Some("self"), None));
    let before_count = reconciliation_count(&f.db).await;

    // 拒绝组：他人（ext×3 状态）与同事（mate，SELF 视角）一律 403，行逐字段不变
    for (name, rec) in [
        ("ext-pending", &r_ext_pending),
        ("ext-confirmed", &r_ext_confirmed),
        ("ext-disputed", &r_ext_disputed),
        ("mate-pending", &r_mate),
    ] {
        let snapshot = reconciliation_row(&f.db, rec.id).await;
        let (status, v) = send(
            &self_app,
            Method::POST,
            &format!("/erp/ap/reconciliations/{}/confirm", rec.id),
            Some(json!({})),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{name}: 越权确认必须 403: {v}"
        );
        assert_forbidden(&v, name);
        let after = reconciliation_row(&f.db, rec.id).await;
        assert_eq!(after, snapshot, "{name}: 拒绝后数据库行必须逐字段不变");
        assert_eq!(
            after.reconciliation_status, snapshot.reconciliation_status,
            "{name}: 拒绝后状态不得改写"
        );
        assert_eq!(
            after.confirmed_by, snapshot.confirmed_by,
            "{name}: confirmed_by 不得改写"
        );
        assert_eq!(after.notes, snapshot.notes, "{name}: notes 不得改写");
        assert_eq!(
            reconciliation_count(&f.db).await,
            before_count,
            "{name}: 拒绝不得新增对账行"
        );
        eprintln!("[ap-rec-scope] confirm-reject case={name} persisted_delta=0");
    }

    // 对照：不存在的对账单 404（写门不是 blanket 拒绝）
    let (nf_status, nf) = send(
        &self_app,
        Method::POST,
        "/erp/ap/reconciliations/99999999/confirm",
        Some(json!({})),
    )
    .await;
    assert_eq!(nf_status, StatusCode::NOT_FOUND, "不存在对账单应 404: {nf}");
    assert_eq!(nf["code"], json!("NOT_FOUND"), "{nf}");

    // 状态门独立可达：本人 CONFIRMED 单确认 → 400 BUSINESS_ERROR（而非 403/404）
    let (st_status, st) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/reconciliations/{}/confirm", r_op_confirmed.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        st_status,
        StatusCode::BAD_REQUEST,
        "本人已确认单再确认应 400: {st}"
    );
    assert_eq!(st["code"], json!("BUSINESS_ERROR"), "{st}");
    assert_eq!(
        reconciliation_row(&f.db, r_op_confirmed.id).await,
        r_op_confirmed,
        "状态拒绝同样不得改行"
    );

    // 正向 1：SELF 确认本人 PENDING 单
    let snapshot_pending = reconciliation_row(&f.db, r_op_pending.id).await;
    let (status, v) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/reconciliations/{}/confirm", r_op_pending.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "SELF 确认本人单应 200: {v}");
    assert_eq!(v["code"], json!(200), "{v}");
    let confirmed = reconciliation_row(&f.db, r_op_pending.id).await;
    assert_eq!(confirmed.reconciliation_status, rec_status::CONFIRMED);
    assert_eq!(confirmed.confirmed_by, Some(f.op), "确认人必须取认证身份");
    assert!(confirmed.confirmed_at.is_some());
    assert_eq!(
        confirmed.notes, snapshot_pending.notes,
        "确认只动状态/确认留痕"
    );
    assert_eq!(confirmed.closing_balance, snapshot_pending.closing_balance);
    assert_ne!(
        confirmed, snapshot_pending,
        "确认必须真实改写数据库行（防全 Unchanged 假写）"
    );
    eprintln!(
        "[ap-rec-scope] confirm-positive self reconciliation_id={}",
        r_op_pending.id
    );

    // 正向 2：DEPT 成员确认同事 PENDING 单（确认人记操作者而非归属人）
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
        &format!("/erp/ap/reconciliations/{}/confirm", r_mate.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "DEPT 成员确认同事单应 200: {v}");
    let mate_confirmed = reconciliation_row(&f.db, r_mate.id).await;
    assert_eq!(mate_confirmed.reconciliation_status, rec_status::CONFIRMED);
    assert_eq!(mate_confirmed.confirmed_by, Some(f.op));
    eprintln!(
        "[ap-rec-scope] confirm-positive dept reconciliation_id={}",
        r_mate.id
    );

    // 正向 3：ALL 跨归属确认他人 PENDING 单（与拒绝组同单对照）
    let all_app = build_app(&f.db, auth_for(f.op, "op-all", Some("all"), None));
    let (status, v) = send(
        &all_app,
        Method::POST,
        &format!("/erp/ap/reconciliations/{}/confirm", r_ext_pending.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ALL 跨归属确认应 200: {v}");
    let ext_confirmed = reconciliation_row(&f.db, r_ext_pending.id).await;
    assert_eq!(ext_confirmed.reconciliation_status, rec_status::CONFIRMED);
    assert_eq!(ext_confirmed.confirmed_by, Some(f.op));
    assert_eq!(
        reconciliation_count(&f.db).await,
        before_count,
        "确认走原行 UPDATE，不得新增对账行"
    );
    eprintln!(
        "[ap-rec-scope] confirm-positive all reconciliation_id={}",
        r_ext_pending.id
    );
}

// ---------------------------------------------------------------------------
// ③ dispute 归属门：他人单任意原状态一律 403 且争议字段保持 NULL；正向落库留痕
// ---------------------------------------------------------------------------

#[tokio::test]
async fn dispute_reconciliation_gates_foreign_and_persists_dispute_fields() {
    let f = fixture("DISPUTE").await;
    let r_ext_pending = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::PENDING,
        Some("他人待议"),
    )
    .await;
    let r_ext_confirmed = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::CONFIRMED,
        Some("他人已确认"),
    )
    .await;
    let r_ext_disputed = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.ext,
        rec_status::DISPUTED,
        Some("他人已议"),
    )
    .await;
    let r_mate = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.mate,
        rec_status::PENDING,
        Some("同事"),
    )
    .await;
    let r_op_pending = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.op,
        rec_status::PENDING,
        Some("本人待议"),
    )
    .await;
    let r_op_confirmed = seed_reconciliation(
        &f.db,
        f.supplier_id,
        f.op,
        rec_status::CONFIRMED,
        Some("本人已确认"),
    )
    .await;

    let self_app = build_app(&f.db, auth_for(f.op, "op-self", Some("self"), None));
    let before_count = reconciliation_count(&f.db).await;

    // 拒绝组：他人三状态 + SELF 视角同事单，403 且 disputed_* 保持原值、状态不改写
    for (name, rec) in [
        ("ext-pending", &r_ext_pending),
        ("ext-confirmed", &r_ext_confirmed),
        ("ext-disputed", &r_ext_disputed),
        ("mate-pending", &r_mate),
    ] {
        let snapshot = reconciliation_row(&f.db, rec.id).await;
        let (status, v) = send(
            &self_app,
            Method::POST,
            &format!("/erp/ap/reconciliations/{}/dispute", rec.id),
            Some(json!({"reason": "越权争议不应生效"})),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "{name}: 越权争议必须 403: {v}"
        );
        assert_forbidden(&v, name);
        let after = reconciliation_row(&f.db, rec.id).await;
        assert_eq!(after, snapshot, "{name}: 拒绝后数据库行必须逐字段不变");
        assert_eq!(after.reconciliation_status, snapshot.reconciliation_status);
        assert_eq!(
            after.disputed_reason, snapshot.disputed_reason,
            "{name}: 争议原因不得被覆盖"
        );
        eprintln!("[ap-rec-scope] dispute-reject case={name} persisted_delta=0");
    }

    // 对照：不存在的对账单 404
    let (nf_status, nf) = send(
        &self_app,
        Method::POST,
        "/erp/ap/reconciliations/99999999/dispute",
        Some(json!({"reason": "不存在"})),
    )
    .await;
    assert_eq!(nf_status, StatusCode::NOT_FOUND, "不存在对账单应 404: {nf}");
    assert_eq!(nf["code"], json!("NOT_FOUND"), "{nf}");

    // 状态门独立可达：本人 CONFIRMED 单争议 → 400 BUSINESS_ERROR
    let (st_status, st) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/reconciliations/{}/dispute", r_op_confirmed.id),
        Some(json!({"reason": "已确认不应可争议"})),
    )
    .await;
    assert_eq!(
        st_status,
        StatusCode::BAD_REQUEST,
        "本人已确认单争议应 400: {st}"
    );
    assert_eq!(st["code"], json!("BUSINESS_ERROR"), "{st}");
    assert_eq!(
        reconciliation_row(&f.db, r_op_confirmed.id).await,
        r_op_confirmed,
        "状态拒绝不得改写已确认单"
    );

    // 正向 1：SELF 争议本人 PENDING 单，三字段完整落库
    let (status, v) = send(
        &self_app,
        Method::POST,
        &format!("/erp/ap/reconciliations/{}/dispute", r_op_pending.id),
        Some(json!({"reason": "金额与入库单不符"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "SELF 争议本人单应 200: {v}");
    let disputed = reconciliation_row(&f.db, r_op_pending.id).await;
    assert_eq!(disputed.reconciliation_status, rec_status::DISPUTED);
    assert_eq!(disputed.disputed_by, Some(f.op), "争议人必须取认证身份");
    assert!(disputed.disputed_at.is_some());
    assert_eq!(
        disputed.disputed_reason.as_deref(),
        Some("金额与入库单不符"),
        "争议原因必须原样落库"
    );
    eprintln!(
        "[ap-rec-scope] dispute-positive self reconciliation_id={}",
        r_op_pending.id
    );

    // 正向 2：DEPT 成员争议同事单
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
        &format!("/erp/ap/reconciliations/{}/dispute", r_mate.id),
        Some(json!({"reason": "部门复核提出争议"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "DEPT 成员争议同事单应 200: {v}");
    let mate_disputed = reconciliation_row(&f.db, r_mate.id).await;
    assert_eq!(mate_disputed.reconciliation_status, rec_status::DISPUTED);
    assert_eq!(mate_disputed.disputed_by, Some(f.op));
    eprintln!(
        "[ap-rec-scope] dispute-positive dept reconciliation_id={}",
        r_mate.id
    );

    // 正向 3：ALL 跨归属争议他人单（与拒绝组同单对照）
    let all_app = build_app(&f.db, auth_for(f.op, "op-all", Some("all"), None));
    let (status, v) = send(
        &all_app,
        Method::POST,
        &format!("/erp/ap/reconciliations/{}/dispute", r_ext_pending.id),
        Some(json!({"reason": "ALL 跨归属争议"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ALL 跨归属争议应 200: {v}");
    let ext_disputed = reconciliation_row(&f.db, r_ext_pending.id).await;
    assert_eq!(ext_disputed.reconciliation_status, rec_status::DISPUTED);
    assert_eq!(ext_disputed.disputed_by, Some(f.op));
    assert_eq!(
        reconciliation_count(&f.db).await,
        before_count,
        "争议走原行 UPDATE，不得新增对账行"
    );
    eprintln!(
        "[ap-rec-scope] dispute-positive all reconciliation_id={}",
        r_ext_pending.id
    );
}

// ---------------------------------------------------------------------------
// ④ generate 金额隔离：期初/本期应付/本期付款/期末在 SELF/DEPT/ALL 三档精确不同，
//    状态与日期既有口径控制不被权限改造吞掉
// ---------------------------------------------------------------------------

#[tokio::test]
async fn generate_reconciliation_isolates_opening_totals_and_controls_under_each_scope() {
    let f = fixture("GEN").await;
    let start = day(-5);
    let end = day(5);

    // 期初（invoice_date < start， unpaid 计入）
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "50.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        -20,
        -1,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "70.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        -20,
        -1,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "90.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        -20,
        -1,
    )
    .await;
    // 区间内应付（amount 计入 total_invoice）
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        10,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "200.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        10,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "300.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        10,
    )
    .await;
    // 口径控制（归属可见但不计入）：DRAFT、CANCELLED、区间外日期
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "60.00",
        "0.00",
        common::STATUS_DRAFT,
        0,
        10,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "70.00",
        "0.00",
        common::STATUS_CANCELLED,
        0,
        10,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "120.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        30,
        40,
    )
    .await;
    // 区间内已确认付款（payment_amount 计入 total_payment）
    seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "40.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.mate,
        "10.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.ext,
        "60.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    // 口径控制：REGISTERED（未确认）与区间外日期的本人付款不计入
    seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "500.00",
        0,
        payment::PAYMENT_REGISTERED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "500.00",
        30,
        payment::PAYMENT_CONFIRMED,
    )
    .await;

    // (用例名, scope, 是否含 mate 成员, opening, total_invoice, total_payment, closing)
    for (name, scope, with_mate, opening, inv, pay, closing) in [
        (
            "self",
            Some("self"),
            false,
            "50.00",
            "100.00",
            "40.00",
            "110.00",
        ),
        (
            "dept-with-mate",
            Some("dept"),
            true,
            "120.00",
            "300.00",
            "50.00",
            "370.00",
        ),
        (
            "all",
            Some("all"),
            false,
            "210.00",
            "600.00",
            "110.00",
            "700.00",
        ),
    ] {
        let members_csv = with_mate.then(|| format!("{},{}", f.op, f.mate));
        let app = build_app(&f.db, auth_for(f.op, name, scope, members_csv.as_deref()));
        let before_count = reconciliation_count(&f.db).await;
        let (status, v) = send(
            &app,
            Method::POST,
            "/erp/ap/reconciliations/generate",
            Some(generate_body(f.supplier_id, start, end)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}: 生成对账单失败 {v}");
        assert_eq!(v["code"], json!(200), "{name}: 成功信封 code: {v}");
        let rid = v["data"]["id"].as_i64().expect("生成须回传对账单 id") as i32;

        // 响应与落库行双向核对，四个金额全部精确到 Decimal
        let row = reconciliation_row(&f.db, rid).await;
        assert_eq!(
            row.reconciliation_no, v["data"]["reconciliation_no"],
            "{name}: 单号响应与落库同源"
        );
        for (label, resp, stored, want) in [
            (
                "opening_balance",
                json_dec(&v["data"], "opening_balance", name),
                row.opening_balance,
                dec(opening),
            ),
            (
                "total_invoice",
                json_dec(&v["data"], "total_invoice", name),
                row.total_invoice,
                dec(inv),
            ),
            (
                "total_payment",
                json_dec(&v["data"], "total_payment", name),
                row.total_payment,
                dec(pay),
            ),
            (
                "closing_balance",
                json_dec(&v["data"], "closing_balance", name),
                row.closing_balance,
                dec(closing),
            ),
        ] {
            assert_eq!(resp, want, "{name}: 响应 {label} 应隔离到 scope 可见集");
            assert_eq!(stored, want, "{name}: 落库 {label} 与响应同源");
        }
        assert_eq!(row.created_by, f.op, "{name}: 生成行归属必须取操作者");
        assert_eq!(row.reconciliation_status, rec_status::PENDING);
        assert!(
            row.reconciliation_no.starts_with("REC"),
            "{name}: 单号前缀 REC，实得 {}",
            row.reconciliation_no
        );
        assert_eq!(
            reconciliation_count(&f.db).await,
            before_count + 1,
            "{name}: 每次生成恰落一行"
        );
        eprintln!(
            "[ap-rec-scope] generate case={name} opening={opening} inv={inv} pay={pay} closing={closing}"
        );
    }
}

// ---------------------------------------------------------------------------
// ⑤ summary 聚合 + auto_reconcile_all 计数与金额不泄漏他人归属行（正向对照齐全）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn summary_and_auto_reconcile_do_not_leak_foreign_figures() {
    let f = fixture("SUM").await;
    let start = day(-5);
    let end = day(5);

    // 供应商 1：op/mate/ext 归属混排
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "400.00",
        "400.00",
        payment::PAYMENT_PAID,
        0,
        10,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "300.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        -3,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        "44.45",
        ap_status::INVOICE_AUDITED,
        -20,
        -1,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.mate,
        "150.00",
        "50.00",
        ap_status::INVOICE_AUDITED,
        0,
        20,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "900.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        -5,
    )
    .await;
    seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "120.00",
        "53.34",
        ap_status::INVOICE_AUDITED,
        -20,
        5,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "40.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.mate,
        "10.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.ext,
        "600.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "50.00",
        0,
        payment::PAYMENT_REGISTERED,
    )
    .await;
    seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "500.00",
        30,
        payment::PAYMENT_CONFIRMED,
    )
    .await;

    // 供应商 2：全部行归 ext——SELF 视角必须"整条不可见"，是最强的泄漏哨兵
    let supplier2 = seed_supplier(&f.db, "SUM2").await;
    seed_invoice(
        &f.db,
        supplier2,
        f.ext,
        "888.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        -2,
    )
    .await;
    seed_payment(
        &f.db,
        supplier2,
        f.ext,
        "111.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;

    // ---- summary 读侧矩阵 ----
    // (用例名, scope, 含 mate, 供应商1 期望: count/amount/paid/unpaid/paid_cnt/partial/overdue_cnt/overdue_amt)
    for (name, scope, with_mate, count, amount, paid, unpaid, paid_cnt, partial, od_cnt, od_amt) in [
        (
            "sum-self",
            Some("self"),
            false,
            3u64,
            "800.00",
            "444.45",
            "355.55",
            1u64,
            1u64,
            2u64,
            "355.55",
        ),
        (
            "sum-dept",
            Some("dept"),
            true,
            4,
            "950.00",
            "494.45",
            "455.55",
            1,
            2,
            2,
            "355.55",
        ),
        (
            "sum-all",
            Some("all"),
            false,
            6,
            "1970.00",
            "547.79",
            "1422.21",
            1,
            3,
            3,
            "1255.55",
        ),
    ] {
        let members_csv = with_mate.then(|| format!("{},{}", f.op, f.mate));
        let app = build_app(&f.db, auth_for(f.op, name, scope, members_csv.as_deref()));
        let (status, v) = send(
            &app,
            Method::GET,
            &format!(
                "/erp/ap/reconciliations/summary?supplier_id={}",
                f.supplier_id
            ),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}: summary 请求失败 {v}");
        let arr = v["data"].as_array().expect("summary data 必须是数组");
        let entry = pick_supplier_entry(arr, f.supplier_id, name);
        assert_eq!(
            entry["total_invoice_count"],
            json!(count),
            "{name}: 可见发票数: {entry}"
        );
        assert_eq!(
            json_dec(entry, "total_invoice_amount", name),
            dec(amount),
            "{name}: 应付总额"
        );
        assert_eq!(
            json_dec(entry, "total_paid_amount", name),
            dec(paid),
            "{name}: 已付总额"
        );
        assert_eq!(
            json_dec(entry, "total_unpaid_amount", name),
            dec(unpaid),
            "{name}: 未付总额"
        );
        assert_eq!(
            entry["paid_invoice_count"],
            json!(paid_cnt),
            "{name}: 结清数"
        );
        assert_eq!(
            entry["partial_paid_invoice_count"],
            json!(partial),
            "{name}: 部分付款数"
        );
        assert_eq!(
            entry["overdue_invoice_count"],
            json!(od_cnt),
            "{name}: 逾期数"
        );
        assert_eq!(
            json_dec(entry, "overdue_amount", name),
            dec(od_amt),
            "{name}: 逾期金额"
        );
        eprintln!("[ap-rec-scope] summary case={name} count={count} amount={amount}");

        // 他人独占供应商：SELF 视角无任何条目；ALL 视角出现精确条目（正向对照）
        let (s2_status, s2) = send(
            &app,
            Method::GET,
            &format!("/erp/ap/reconciliations/summary?supplier_id={supplier2}"),
            None,
        )
        .await;
        assert_eq!(s2_status, StatusCode::OK, "{name}: 供应商2 summary: {s2}");
        let s2_arr = s2["data"].as_array().expect("data 数组");
        match scope {
            Some("all") => {
                let e2 = pick_supplier_entry(s2_arr, supplier2, &format!("{name}/s2"));
                assert_eq!(
                    e2["total_invoice_count"],
                    json!(1u64),
                    "{name}: ALL 应见他人单: {e2}"
                );
                assert_eq!(json_dec(e2, "total_invoice_amount", name), dec("888.00"));
            }
            _ => {
                assert!(
                    s2_arr.iter().all(|e| e["supplier_id"] != json!(supplier2)),
                    "{name}: 范围外供应商不得出现在 summary（金额泄漏哨兵）: {s2}"
                );
            }
        }
    }

    // ---- auto_reconcile_all 计数与金额 ----
    // (用例名, scope, 含 mate, invoice_count, payment_count, opening, inv, pay, closing)
    let all_app = build_app(&f.db, auth_for(f.op, "auto-all", Some("all"), None));
    let self_app = build_app(&f.db, auth_for(f.op, "auto-self", Some("self"), None));
    let dept_app = build_app(
        &f.db,
        auth_for(
            f.op,
            "auto-dept",
            Some("dept"),
            Some(&format!("{},{}", f.op, f.mate)),
        ),
    );
    for (name, app, invoice_count, payment_count, opening, inv, pay, closing) in [
        (
            "auto-self",
            &self_app,
            2u64,
            1u64,
            "55.55",
            "700.00",
            "40.00",
            "715.55",
        ),
        (
            "auto-dept",
            &dept_app,
            3,
            2,
            "55.55",
            "850.00",
            "50.00",
            "855.55",
        ),
        (
            "auto-all", &all_app, 4, 3, "122.21", "1750.00", "650.00", "1222.21",
        ),
    ] {
        let (status, v) = send(
            app,
            Method::POST,
            "/erp/ap/reconciliations/auto",
            Some(json!({"start_date": start, "end_date": end})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}: auto 请求失败 {v}");
        let arr = v["data"].as_array().expect("auto data 必须是结果数组");
        let entry = pick_supplier_entry(arr, f.supplier_id, name);
        assert_ne!(
            entry["status"],
            json!(reconcile_result::FAILED),
            "{name}: 本供应商自动对账不得失败: {entry}"
        );
        assert_eq!(
            entry["invoice_count"],
            json!(invoice_count),
            "{name}: 可见发票计数: {entry}"
        );
        assert_eq!(
            entry["payment_count"],
            json!(payment_count),
            "{name}: 可见付款计数: {entry}"
        );
        assert_eq!(
            json_dec(entry, "opening_balance", name),
            dec(opening),
            "{name}: 期初"
        );
        assert_eq!(
            json_dec(entry, "total_invoice", name),
            dec(inv),
            "{name}: 本期应付"
        );
        assert_eq!(
            json_dec(entry, "total_payment", name),
            dec(pay),
            "{name}: 本期付款"
        );
        assert_eq!(
            json_dec(entry, "closing_balance", name),
            dec(closing),
            "{name}: 期末"
        );

        // 他人独占供应商：SELF/DEPT 视角计数与金额必须为零（不外泄 888/111）；
        // ALL 视角得到精确非零值（正向对照）
        let e2 = pick_supplier_entry(arr, supplier2, &format!("{name}/s2"));
        match name {
            "auto-all" => {
                assert_eq!(e2["invoice_count"], json!(1u64), "ALL 应见他人行: {e2}");
                assert_eq!(json_dec(e2, "total_invoice", name), dec("888.00"));
                assert_eq!(json_dec(e2, "total_payment", name), dec("111.00"));
            }
            _ => {
                assert_eq!(
                    e2["invoice_count"],
                    json!(0u64),
                    "{name}: 他人发票不得进入计数: {e2}"
                );
                assert_eq!(
                    e2["payment_count"],
                    json!(0u64),
                    "{name}: 他人付款不得进入计数: {e2}"
                );
                assert_eq!(json_dec(e2, "total_invoice", name), Decimal::ZERO);
                assert_eq!(json_dec(e2, "total_payment", name), Decimal::ZERO);
            }
        }

        // auto 生成的对账行真实落库且归属操作者
        let rid = entry["reconciliation_id"]
            .as_i64()
            .expect("成功条目须带对账单 id") as i32;
        assert_ne!(rid, 0, "{name}: 非失败条目的 id 不应为 0");
        let row = reconciliation_row(&f.db, rid).await;
        assert_eq!(row.created_by, f.op, "{name}: auto 落库行归属操作者");
        assert_eq!(
            row.total_invoice,
            dec(inv),
            "{name}: auto 落库金额与响应同源"
        );
        eprintln!(
            "[ap-rec-scope] auto case={name} inv_count={invoice_count} pay_count={payment_count} closing={closing}"
        );
    }
}

// ---------------------------------------------------------------------------
// ⑥ 发票关联端点：他人发票 403；本人发票的付款行按 ctx 下推；来源行金额同源
// ---------------------------------------------------------------------------

#[tokio::test]
async fn invoice_relations_gate_foreign_invoice_and_scope_payment_rows() {
    let f = fixture("REL").await;
    let mut inv_op = seed_invoice(
        &f.db,
        f.supplier_id,
        f.op,
        "400.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        10,
    )
    .await;
    inv_op = ap_invoice::ActiveModel {
        id: Set(inv_op.id),
        source_type: Set(Some("PURCHASE_RECEIPT".to_string())),
        source_id: Set(Some(777)),
        ..Default::default()
    }
    .update(f.db.as_ref())
    .await
    .expect("发票置 PURCHASE_RECEIPT 来源必须落库");
    assert_eq!(inv_op.source_type.as_deref(), Some("PURCHASE_RECEIPT"));
    let inv_ext = seed_invoice(
        &f.db,
        f.supplier_id,
        f.ext,
        "900.00",
        "0.00",
        ap_status::INVOICE_AUDITED,
        0,
        10,
    )
    .await;
    let pay_op = seed_payment(
        &f.db,
        f.supplier_id,
        f.op,
        "100.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    let pay_mate = seed_payment(
        &f.db,
        f.supplier_id,
        f.mate,
        "200.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;
    let pay_ext = seed_payment(
        &f.db,
        f.supplier_id,
        f.ext,
        "300.00",
        0,
        payment::PAYMENT_CONFIRMED,
    )
    .await;

    // (用例名, scope, 含 mate, 期望可见付款 ID)
    for (name, scope, with_mate, want_pay) in [
        ("rel-self", Some("self"), false, vec![pay_op.id]),
        ("rel-dept", Some("dept"), true, vec![pay_op.id, pay_mate.id]),
        (
            "rel-all",
            Some("all"),
            false,
            vec![pay_op.id, pay_mate.id, pay_ext.id],
        ),
    ] {
        let members_csv = with_mate.then(|| format!("{},{}", f.op, f.mate));
        let app = build_app(&f.db, auth_for(f.op, name, scope, members_csv.as_deref()));

        // 他人发票：self/dept 403 且信封不回显关联明细；All 范围放行
        // （ensure_visible_by_scope 对 all 不过滤归属，付费行应为 want_pay 全集）
        let (status, v) = send(
            &app,
            Method::GET,
            &format!("/erp/ap/invoices/{}/relations", inv_ext.id),
            None,
        )
        .await;
        if scope == Some("all") {
            assert_eq!(
                status,
                StatusCode::OK,
                "{name}: All 范围查他人发票关联应 200: {v}"
            );
            let rows = v["data"].as_array().expect("data 必须是关联数组");
            let mut pay_ids: Vec<i32> = rows
                .iter()
                .filter(|r| r["source_type"] == json!("PAYMENT"))
                .map(|r| r["source_id"].as_i64().expect("付款行须带 source_id") as i32)
                .collect();
            pay_ids.sort_unstable();
            let mut want = want_pay.clone();
            want.sort_unstable();
            assert_eq!(
                pay_ids, want,
                "{name}: All 范围付款行必须恰为全量可见集合 {v}"
            );
        } else {
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{name}: 他人发票关联必须 403: {v}"
            );
            assert_forbidden(&v, &format!("{name}/foreign-invoice"));
        }

        // 对照：不存在发票 404（归属门不是 blanket 拒绝）
        let (nf_status, nf) = send(
            &app,
            Method::GET,
            "/erp/ap/invoices/99999999/relations",
            None,
        )
        .await;
        assert_eq!(
            nf_status,
            StatusCode::NOT_FOUND,
            "{name}: 不存在发票应 404: {nf}"
        );
        assert_eq!(nf["code"], json!("NOT_FOUND"), "{nf}");

        // 正向：本人发票——来源行 + 可见付款行
        let (status, v) = send(
            &app,
            Method::GET,
            &format!("/erp/ap/invoices/{}/relations", inv_op.id),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{name}: 本人发票关联应 200: {v}");
        let rows = v["data"].as_array().expect("data 必须是关联数组");
        let mut pay_ids: Vec<i32> = rows
            .iter()
            .filter(|r| r["source_type"] == json!("PAYMENT"))
            .map(|r| r["source_id"].as_i64().expect("付款行须带 source_id") as i32)
            .collect();
        pay_ids.sort_unstable();
        let mut want = want_pay.clone();
        want.sort_unstable();
        assert_eq!(pay_ids, want, "{name}: 付款行必须恰为可见归属集合 {v}");
        assert_eq!(
            rows.iter()
                .filter(|r| r["source_type"] == json!("PAYMENT"))
                .count(),
            want_pay.len(),
            "{name}: 不可见付款行不得出现 {v}"
        );
        let receipt_rows: Vec<&Json> = rows
            .iter()
            .filter(|r| r["source_type"] == json!("PURCHASE_RECEIPT"))
            .collect();
        assert_eq!(receipt_rows.len(), 1, "{name}: 入库单来源行应恰一条 {v}");
        assert_eq!(receipt_rows[0]["source_id"], json!(777));
        assert_eq!(
            json_dec(receipt_rows[0], "amount", name),
            dec("400.00"),
            "{name}: 来源行金额与发票同源"
        );
        assert_eq!(receipt_rows[0]["invoice_id"], json!(inv_op.id));
        assert_eq!(receipt_rows[0]["invoice_no"], json!(inv_op.invoice_no));
        eprintln!(
            "[ap-rec-scope] relations case={name} payment_rows={}",
            pay_ids.len()
        );
    }

    // 纯读端点不得写对账表
    assert_eq!(
        reconciliation_count(&f.db).await,
        0,
        "relations 纯读不得产生对账行"
    );
}
