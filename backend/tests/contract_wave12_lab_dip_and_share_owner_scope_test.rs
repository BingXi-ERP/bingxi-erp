//! 化验室打样（lab_dip）与客户团队协作/共享（customer_team_share）行级归属门契约锁。
//!
//! IR 六要素：
//! - 目的（功能）：钉死"每个 lab_dip 写端点、每个团队/共享读端点在落库/出参前必须经
//!   `data_scope` 判定源，越权即 403+FORBIDDEN、绝不降级成空列表或静默 None"。
//! - 判据：本人 ⇒ 2xx 且回读如实（写族断言字段/状态真实变更）；他人 ⇒ 403+FORBIDDEN
//!   且写族回读断言零写入 / 状态零漂移；身份自报族另加"query 传他人 user_id 不得越权"。
//!   Dept 范围另立断言：本人行 / 归属人∈可见成员集合的行 ⇒ 2xx 且状态如实流转；归属人
//!   ∉ 可见成员集合的他人行 ⇒ 403+FORBIDDEN 且状态零漂移。
//! - 依据：打样通知单/小样无 department_id 列，各写端点按 `created_by` 走
//!   `check_resource_owner_by_member_scope(ctx, owner)`（本函数与列表侧 `apply_data_scope`
//!   的 Dept 判据同源）——All=任意行；Dept=本人行或归属人 ∈ 可见部门成员集合
//!   `dept_member_user_ids`（集合为空退化仅本人）；Self_=仅本人行；`created_by` 为 NULL
//!   的历史行一律拒绝。团队成员/共享的客户维度读门借 customers 的真实
//!   `owner_id`/`department_id` 同函数判定，身份自报主体则按 `to_data_scope_context` 的
//!   可见成员集合判定。本锁既以 self 范围会话取证"本人可、他人 403+FORBIDDEN"，
//!   也以 Dept 范围会话取证上述"本人可/可见成员可/非可见成员 403+状态零漂移"。
//! - 夹具：真 PostgreSQL（`test_common::setup_test_db()`），禁 sqlite/mock/`#[ignore]`。
//! - 覆盖：PUT/DELETE 打样通知单、start-sampling/submit/approve/reject/restart/complete
//!   状态流转、PUT/DELETE 打样小样、团队成员 by-customer/by-user/check、共享
//!   by-customer/by-user/check 共 16 个站点（不含到期清理维护作业）。
//! - 边界：到期清理 `expire-overdue` 为全局维护作业、无归属主体，不在本锁范围。

mod test_common;

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode},
    middleware::{Next, from_fn_with_state},
    response::Response,
    routing::{delete, get, post, put},
};
use bingxi_backend::container::AppState;
use bingxi_backend::handlers::customer_team_share_handler::{
    check_share_permission, is_team_member, list_customer_shares, list_team_members,
    list_user_shares, list_user_teams, list_visible_customer_shares,
};
use bingxi_backend::handlers::lab_dip_handler::{
    approve_ok_sample, complete_request, delete_request, delete_sample, reject_and_redo,
    restart_sampling, start_sampling, submit_to_customer, update_request, update_sample,
};
use bingxi_backend::middleware::auth_context::AuthContext;
use bingxi_backend::middleware::rls_context::{RlsGuc, install_rls_pool_hooks, with_rls_context};
use bingxi_backend::models::status::lab_dip_request as req_status;
use bingxi_backend::models::status::lab_dip_sample as sample_status;
use bingxi_backend::models::{
    customer, customer_share, customer_team_member, lab_dip_request, lab_dip_sample, user,
};
use bingxi_backend::services::crm::customer_team_share_service::CustomerTeamShareService;
use chrono::{Duration, Utc};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectOptions, ConnectionTrait, Database,
    DatabaseConnection, DbBackend, EntityTrait, QueryFilter, Statement,
};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

const USER_A: i32 = 7101;
const USER_B: i32 = 7102;
// Dept 用例的"可见成员"同事：与 A 同部门（department_id=1），且被显式写入 A 的
// dept_member_user_ids；USER_B 不在该集合内，用来区分"可见成员"与"非可见成员"，
// 确保 Dept 放行/拒绝由成员集合真实驱动、非靠巧合。
const USER_C: i32 = 7103;
// 部门 ID 取迁移种子已存在的 1（departments 为参照种子表，不自建；users/customers
// 的 department_id 外键指向它，用 7xxx 会触发 FK 违例）。
const DEPT_ID: i32 = 1;

const CUST_A: i32 = 7201;
const CUST_B: i32 = 7202;

const R_A_PENDING: i32 = 7301;
const R_A_SAMPLING: i32 = 7302;
const R_A_SUBMITTED: i32 = 7303;
const R_A_SUBMITTED_REJECT: i32 = 7304;
const R_A_REJECTED: i32 = 7305;
const R_A_APPROVED: i32 = 7306;
const R_B_PENDING: i32 = 7311;
// USER_C（Dept 可见成员）归属的 pending 单，用于"Dept 用户改可见成员行 ⇒ 2xx 且状态流转"。
const R_C_PENDING: i32 = 7312;

const S_A_UPD: i32 = 7401;
const S_A_DEL: i32 = 7402;
const S_A_UNDER_SAMPLING: i32 = 7403;
const S_A_UNDER_SUBMITTED: i32 = 7404;
const S_B_PENDING: i32 = 7411;

const TEAM_A: i64 = 7501;
const TEAM_B: i64 = 7502;
const SHARE_A: i64 = 7601;
const SHARE_B: i64 = 7602;
const SHARE_C_ACTIVE: i64 = 7603;
const SHARE_C_REVOKED: i64 = 7604;

fn make_auth(user_id: i32) -> AuthContext {
    AuthContext {
        user_id,
        username: format!("owner_scope_{user_id}"),
        role_id: Some(2),
        department_id: Some(DEPT_ID),
        // self 范围：跨归属一律拒；本人行放行。这是最紧的水平越权判据。
        data_scope: Some("self".to_string()),
        dept_ids: None,
        dept_member_user_ids: None,
    }
}

/// Dept 范围会话：actor 的可见成员集合为 visible_members（CSV 由 auth 中间件注入，
/// 语义即"归属人∈此集合的行按部门经理可见可写"）。集合显式不含 actor 之外的他人
/// （如 USER_B），以真数据区分"可见成员"与"非可见成员"，杜绝靠巧合通过。
fn make_auth_dept(actor: i32, visible_members: &[i32]) -> AuthContext {
    AuthContext {
        user_id: actor,
        username: format!("owner_scope_{actor}"),
        role_id: Some(2),
        department_id: Some(DEPT_ID),
        data_scope: Some("dept".to_string()),
        dept_ids: Some(Arc::new(DEPT_ID.to_string())),
        dept_member_user_ids: Some(Arc::new(
            visible_members
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(","),
        )),
    }
}

async fn inject_auth(
    State(auth): State<AuthContext>,
    mut req: Request<Body>,
    next: Next,
) -> Response {
    req.extensions_mut().insert(auth.clone());
    next.run(req).await
}

async fn call(app: &Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(v) => {
            let bytes = serde_json::to_vec(&v).unwrap();
            builder
                .header("content-type", "application/json")
                .body(Body::from(bytes))
                .unwrap()
        }
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "响应非 JSON（{uri}）: {e}; body={}",
                String::from_utf8_lossy(&bytes)
            )
        }),
    )
}

fn assert_403_forbidden(status: StatusCode, v: &Value, label: &str) {
    assert_eq!(status, StatusCode::FORBIDDEN, "{label} 必须 403: {v}");
    assert_eq!(v["code"], "FORBIDDEN", "{label} 信封 code 契约: {v}");
    assert!(
        v["message"].is_string() && v["trace_id"].is_string(),
        "{label} 失败信封键齐全: {v}"
    );
}

async fn seed(db: &sea_orm::DatabaseConnection) {
    for uid in [USER_A, USER_B, USER_C] {
        user::ActiveModel {
            id: Set(uid),
            username: Set(format!("owner_scope_{uid}")),
            password_hash: Set("test-only-not-a-real-hash".to_string()),
            is_active: Set(true),
            is_totp_enabled: Set(false),
            department_id: Set(Some(DEPT_ID)),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    for (cid, owner) in [(CUST_A, USER_A), (CUST_B, USER_B)] {
        customer::ActiveModel {
            id: Set(cid),
            customer_code: Set(format!("CUS-{cid}")),
            customer_name: Set(format!("归属门测试客户-{cid}")),
            credit_limit: Set(rust_decimal::Decimal::ZERO),
            payment_terms: Set(30),
            status: Set("active".to_string()),
            customer_type: Set("retail".to_string()),
            owner_id: Set(owner),
            department_id: Set(Some(DEPT_ID)),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    // (id, created_by, status, customer_id)
    for (rid, owner, status, cust) in [
        (R_A_PENDING, USER_A, req_status::PENDING, CUST_A),
        (R_A_SAMPLING, USER_A, req_status::SAMPLING, CUST_A),
        (R_A_SUBMITTED, USER_A, req_status::SUBMITTED, CUST_A),
        (R_A_SUBMITTED_REJECT, USER_A, req_status::SUBMITTED, CUST_A),
        (R_A_REJECTED, USER_A, req_status::REJECTED, CUST_A),
        (R_A_APPROVED, USER_A, req_status::APPROVED, CUST_A),
        (R_B_PENDING, USER_B, req_status::PENDING, CUST_B),
        (R_C_PENDING, USER_C, req_status::PENDING, CUST_A),
    ] {
        lab_dip_request::ActiveModel {
            id: Set(rid),
            request_no: Set(format!("LD-SEED-{rid}")),
            customer_id: Set(Some(cust)),
            light_source: Set("D65".to_string()),
            sample_versions: Set(4),
            required_date: Set(Utc::now().date_naive()),
            status: Set(status.to_string()),
            is_deleted: Set(false),
            created_by: Set(Some(owner)),
            created_at: Set(Utc::now().fixed_offset()),
            updated_at: Set(Utc::now().fixed_offset()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    // (id, request_id, created_by, matching_result)
    for (sid, rid, owner, matching) in [
        (S_A_UPD, R_A_PENDING, USER_A, sample_status::PENDING),
        (S_A_DEL, R_A_PENDING, USER_A, sample_status::PENDING),
        (
            S_A_UNDER_SAMPLING,
            R_A_SAMPLING,
            USER_A,
            sample_status::PENDING,
        ),
        (
            S_A_UNDER_SUBMITTED,
            R_A_SUBMITTED,
            USER_A,
            sample_status::PENDING,
        ),
        (S_B_PENDING, R_B_PENDING, USER_B, sample_status::PENDING),
    ] {
        lab_dip_sample::ActiveModel {
            id: Set(sid),
            request_id: Set(rid),
            version_label: Set(format!("V{sid}")),
            version_seq: Set(1),
            matching_result: Set(matching.to_string()),
            resample_status: Set(Some("none".to_string())),
            is_deleted: Set(false),
            created_by: Set(Some(owner)),
            created_at: Set(Utc::now().fixed_offset()),
            updated_at: Set(Utc::now().fixed_offset()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    // 团队成员（表无 Default 派生，逐列 Set）
    for (tid, cid, uid, role) in [
        (TEAM_A, CUST_A, USER_A, "primary"),
        (TEAM_B, CUST_B, USER_B, "member"),
    ] {
        customer_team_member::ActiveModel {
            id: Set(tid),
            customer_id: Set(cid),
            user_id: Set(uid),
            user_name: Set(Some(format!("owner_scope_{uid}"))),
            team_role: Set(role.to_string()),
            is_active: Set(true),
            joined_at: Set(Utc::now()),
            left_at: Set(None),
            notes: Set(None),
            created_by: Set(Some(uid)),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
        }
        .insert(db)
        .await
        .unwrap();
    }

    // 共享记录（表无 Default 派生，逐列 Set）：C 收到两条跨 self 范围共享，
    // 其中一条已撤销；A/B 各自的共享用于锁定非接收方不得枚举。
    let now = Utc::now();
    for (ordinal, (shid, cid, by_u, to_u, perm, status)) in [
        (
            SHARE_A,
            CUST_A,
            USER_B,
            USER_A,
            "view",
            customer_share::SHARE_STATUS_ACTIVE,
        ),
        (
            SHARE_B,
            CUST_B,
            USER_A,
            USER_B,
            "full",
            customer_share::SHARE_STATUS_ACTIVE,
        ),
        (
            SHARE_C_ACTIVE,
            CUST_B,
            USER_B,
            USER_C,
            "edit",
            customer_share::SHARE_STATUS_ACTIVE,
        ),
        (
            SHARE_C_REVOKED,
            CUST_A,
            USER_B,
            USER_C,
            "view",
            customer_share::SHARE_STATUS_REVOKED,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let shared_at = now - Duration::seconds((4 - ordinal) as i64);
        let revoked = status == customer_share::SHARE_STATUS_REVOKED;
        customer_share::ActiveModel {
            id: Set(shid),
            customer_id: Set(cid),
            shared_by_user_id: Set(by_u),
            shared_by_user_name: Set(Some(format!("owner_scope_{by_u}"))),
            shared_to_user_id: Set(to_u),
            shared_to_user_name: Set(Some(format!("owner_scope_{to_u}"))),
            permission: Set(perm.to_string()),
            status: Set(status.to_string()),
            shared_at: Set(shared_at),
            expire_at: Set(None),
            revoked_at: Set(if revoked { Some(shared_at) } else { None }),
            revoked_by: Set(if revoked { Some(by_u) } else { None }),
            revoke_reason: Set(if revoked {
                Some("share scope fixture revoked".to_string())
            } else {
                None
            }),
            share_reason: Set(None),
            created_at: Set(shared_at),
            updated_at: Set(shared_at),
        }
        .insert(db)
        .await
        .unwrap();
    }
}

async fn build_app(auth: AuthContext) -> (Router, Arc<sea_orm::DatabaseConnection>) {
    let db = Arc::new(test_common::setup_test_db().await);
    seed(&db).await;
    let state = AppState {
        db: db.clone(),
        ..Default::default()
    };
    let app = Router::new()
        .route("/lab-dip/requests/{id}", put(update_request))
        .route("/lab-dip/requests/{id}", delete(delete_request))
        .route(
            "/lab-dip/requests/{id}/start-sampling",
            post(start_sampling),
        )
        .route("/lab-dip/requests/{id}/submit", post(submit_to_customer))
        .route("/lab-dip/requests/{id}/approve", post(approve_ok_sample))
        .route("/lab-dip/requests/{id}/reject", post(reject_and_redo))
        .route("/lab-dip/requests/{id}/restart", post(restart_sampling))
        .route("/lab-dip/requests/{id}/complete", post(complete_request))
        .route("/lab-dip/samples/{id}", put(update_sample))
        .route("/lab-dip/samples/{id}", delete(delete_sample))
        .route(
            "/customer-team-members/by-customer/{customer_id}",
            get(list_team_members),
        )
        .route("/customer-team-members/by-user", get(list_user_teams))
        .route("/customer-team-members/check", get(is_team_member))
        .route("/customer-shares", get(list_visible_customer_shares))
        .route("/customer-shares/by-customer", get(list_customer_shares))
        .route("/customer-shares/by-user", get(list_user_shares))
        .route("/customer-shares/check", get(check_share_permission))
        .with_state(state)
        .layer(from_fn_with_state(auth, inject_auth));
    (app, db)
}

struct ShareRlsEvidence {
    current_user: String,
    is_superuser: bool,
    has_bypassrls: bool,
    bound_user_id: Option<String>,
    bound_dept_ids: Option<String>,
    rls_enabled: bool,
    rls_forced: bool,
    has_customers_policy: bool,
    customer_rows: Vec<(i32, i32, Option<i32>)>,
    customer_ids: Vec<i32>,
    share_ids: Vec<i64>,
    customer_a_revoked_ids: Vec<i64>,
    customer_a_active_ids: Vec<i64>,
    customer_b_active_ids: Vec<i64>,
}

/// 在真实连接池钩子设置的 GUC 下取证客户 RLS 与共享列表；所有查询错误原样返回，
/// 由调用方先恢复表策略再断言，避免把环境缺失变成跳过或假绿。
async fn collect_share_rls_evidence(
    db: &DatabaseConnection,
    service: &CustomerTeamShareService,
    auth: AuthContext,
) -> Result<ShareRlsEvidence, bingxi_backend::utils::error::AppError> {
    let ctx = auth.to_data_scope_context();
    let guc = RlsGuc {
        user_id: auth.user_id,
        dept_ids: auth.dept_ids.clone(),
    };
    with_rls_context(Some(guc), async {
        let identity = db
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT current_user AS current_user, \
                        rolsuper AS is_superuser, \
                        rolbypassrls AS has_bypassrls \
                 FROM pg_catalog.pg_roles WHERE rolname = current_user"
                    .to_string(),
            ))
            .await?
            .ok_or_else(|| {
                bingxi_backend::utils::error::AppError::database(
                    "RLS 当前角色探针查询未返回行".to_string(),
                )
            })?;
        let current_user = identity.try_get::<String>("", "current_user")?;
        let is_superuser = identity.try_get::<bool>("", "is_superuser")?;
        let has_bypassrls = identity.try_get::<bool>("", "has_bypassrls")?;

        let settings = db
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT current_setting('app.user_id', true) AS user_id, \
                 NULLIF(current_setting('app.dept_ids', true), '') AS dept_ids"
                    .to_string(),
            ))
            .await?
            .ok_or_else(|| {
                bingxi_backend::utils::error::AppError::database(
                    "RLS GUC 探针查询未返回行".to_string(),
                )
            })?;
        let bound_user_id = settings.try_get::<Option<String>>("", "user_id")?;
        let bound_dept_ids = settings.try_get::<Option<String>>("", "dept_ids")?;

        let policy = db
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT c.relrowsecurity AS rls_enabled, \
                        c.relforcerowsecurity AS rls_forced, \
                        EXISTS (SELECT 1 FROM pg_catalog.pg_policy p \
                                WHERE p.polrelid = 'customers'::regclass \
                                  AND p.polname = 'customers_isolation') AS has_policy \
                 FROM pg_catalog.pg_class c WHERE c.oid = 'customers'::regclass"
                    .to_string(),
            ))
            .await?
            .ok_or_else(|| {
                bingxi_backend::utils::error::AppError::database(
                    "customers RLS 策略探针查询未返回行".to_string(),
                )
            })?;
        let rls_enabled = policy.try_get::<bool>("", "rls_enabled")?;
        let rls_forced = policy.try_get::<bool>("", "rls_forced")?;
        let has_customers_policy = policy.try_get::<bool>("", "has_policy")?;

        let mut customer_rows: Vec<(i32, i32, Option<i32>)> = customer::Entity::find()
            .all(db)
            .await?
            .into_iter()
            .map(|row| (row.id, row.owner_id, row.department_id))
            .collect();
        customer_rows.sort_by_key(|row| row.0);
        let customer_ids = customer_rows.iter().map(|row| row.0).collect();

        let shares = service
            .list_visible_customer_shares(None, None, &ctx)
            .await?;
        let share_ids = shares.into_iter().map(|row| row.id).collect();
        let customer_a_revoked_ids = service
            .list_visible_customer_shares(
                Some(CUST_A),
                Some(customer_share::SHARE_STATUS_REVOKED.to_string()),
                &ctx,
            )
            .await?
            .into_iter()
            .map(|row| row.id)
            .collect();
        let customer_a_active_ids = service
            .list_visible_customer_shares(
                Some(CUST_A),
                Some(customer_share::SHARE_STATUS_ACTIVE.to_string()),
                &ctx,
            )
            .await?
            .into_iter()
            .map(|row| row.id)
            .collect();
        let customer_b_active_ids = service
            .list_visible_customer_shares(
                Some(CUST_B),
                Some(customer_share::SHARE_STATUS_ACTIVE.to_string()),
                &ctx,
            )
            .await?
            .into_iter()
            .map(|row| row.id)
            .collect();

        Ok(ShareRlsEvidence {
            current_user,
            is_superuser,
            has_bypassrls,
            bound_user_id,
            bound_dept_ids,
            rls_enabled,
            rls_forced,
            has_customers_policy,
            customer_rows,
            customer_ids,
            share_ids,
            customer_a_revoked_ids,
            customer_a_active_ids,
            customer_b_active_ids,
        })
    })
    .await
}

async fn reload_request(db: &sea_orm::DatabaseConnection, id: i32) -> lab_dip_request::Model {
    lab_dip_request::Entity::find_by_id(id)
        .filter(lab_dip_request::Column::IsDeleted.eq(false))
        .one(db)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("回读打样通知单 {id} 失败"))
}

async fn reload_sample(db: &sea_orm::DatabaseConnection, id: i32) -> lab_dip_sample::Model {
    lab_dip_sample::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("回读打样小样 {id} 失败"))
}

// ============================================================================
// lab_dip：更新打样通知单（PUT /requests/{id}）
// ============================================================================
// 修复前必红：handler 把会话写成 `_auth: AuthContext`，提取后丢弃，门不存在——
// 任意持 PUT /lab-dip/requests 权限键者对他人 R_B_PENDING 更新必返回 200 且落库，
// "他人 ⇒ 403" 与 "零漂移" 两条断言同时落空。

#[tokio::test]
async fn lab_dip_update_request_own_is_2xx_and_persists() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::PUT,
        &format!("/lab-dip/requests/{R_A_PENDING}"),
        Some(json!({ "light_source": "OWNMARK" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own 更新应 2xx: {v}");
    let row = reload_request(&db, R_A_PENDING).await;
    assert_eq!(row.light_source, "OWNMARK", "own 更新必须真实落库");
}

#[tokio::test]
async fn lab_dip_update_request_other_is_403_and_no_drift() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let before = reload_request(&db, R_B_PENDING).await;
    let (status, v) = call(
        &app,
        Method::PUT,
        &format!("/lab-dip/requests/{R_B_PENDING}"),
        Some(json!({ "light_source": "HACKMARK" })),
    )
    .await;
    assert_403_forbidden(status, &v, "他人更新打样通知单");
    let after = reload_request(&db, R_B_PENDING).await;
    assert_eq!(
        after.light_source, before.light_source,
        "403 后他人行不得被写入"
    );
    assert_eq!(after.status, before.status, "403 后他人行状态不得漂移");
}

// ============================================================================
// lab_dip：软删除打样通知单（DELETE /requests/{id}，仅 pending 可删）
// ============================================================================
// 修复前必红：`_auth` 丢弃 ⇒ 无门 ⇒ 他人 pending 单被软删（is_deleted=true）→ 200，
// 断言 "他人 ⇒ 403 + is_deleted 仍为 false" 必红。

#[tokio::test]
async fn lab_dip_delete_request_own_is_2xx_and_soft_deleted() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::DELETE,
        &format!("/lab-dip/requests/{R_A_PENDING}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own 删除应 2xx: {v}");
    // 软删除后 get_by_id 过滤 is_deleted=false 查不到；直读全行确认已置位
    let row = lab_dip_request::Entity::find_by_id(R_A_PENDING)
        .one(&*db)
        .await
        .unwrap()
        .unwrap();
    assert!(row.is_deleted, "own 删除必须落库 is_deleted=true");
}

#[tokio::test]
async fn lab_dip_delete_request_other_is_403_and_not_deleted() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::DELETE,
        &format!("/lab-dip/requests/{R_B_PENDING}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人删除打样通知单");
    let after = lab_dip_request::Entity::find_by_id(R_B_PENDING)
        .one(&*db)
        .await
        .unwrap()
        .unwrap();
    assert!(!after.is_deleted, "403 后他人行不得被软删");
}

// ============================================================================
// lab_dip：状态流转 start-sampling / submit / approve / reject / restart / complete
// ============================================================================
// 修复前必红：`_auth` 丢弃 ⇒ 无门 ⇒ 他人 R_B_PENDING（pending 态）被任意流转，
// "他人 ⇒ 403 + 状态零漂移" 必红。

#[tokio::test]
async fn lab_dip_start_sampling_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_PENDING}/start-sampling"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own 开始打样应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_A_PENDING).await.status,
        req_status::SAMPLING,
        "own 流转必须真实推进状态"
    );
}

#[tokio::test]
async fn lab_dip_start_sampling_other_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/start-sampling"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人流转 start-sampling");
    assert_eq!(
        reload_request(&db, R_B_PENDING).await.status,
        req_status::PENDING,
        "403 后他人单状态不得漂移"
    );
}

#[tokio::test]
async fn lab_dip_submit_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_SAMPLING}/submit"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own submit 应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_A_SAMPLING).await.status,
        req_status::SUBMITTED,
        "own submit 必须推进到 submitted"
    );
}

#[tokio::test]
async fn lab_dip_submit_other_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/submit"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人 submit 越权");
    assert_eq!(
        reload_request(&db, R_B_PENDING).await.status,
        req_status::PENDING,
        "403 后他人单状态不得漂移"
    );
}

#[tokio::test]
async fn lab_dip_approve_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_SUBMITTED}/approve"),
        Some(json!({ "sample_id": S_A_UNDER_SUBMITTED, "comment": "OK" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own approve 应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_A_SUBMITTED).await.status,
        req_status::APPROVED,
        "own approve 必须推进到 approved"
    );
    assert_eq!(
        reload_sample(&db, S_A_UNDER_SUBMITTED)
            .await
            .matching_result,
        sample_status::SELECTED,
        "选中 OK 样必须置 selected"
    );
}

#[tokio::test]
async fn lab_dip_approve_second_write_failure_rolls_back_both_rows() {
    use bingxi_backend::services::lab_dip_service::LabDipRequestService;
    use bingxi_backend::utils::error::AppError;
    use sea_orm::{ConnectOptions, ConnectionTrait, Database, DbBackend, Statement};

    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let base = Database::connect(url.clone()).await.unwrap();
    assert_eq!(base.get_database_backend(), DbBackend::Postgres);
    let schema = format!("lab_dip_atomic_{}", uuid::Uuid::new_v4().simple());
    eprintln!("[lab-dip-atomic] creating private schema {schema}");
    base.execute_raw(Statement::from_string(
        DbBackend::Postgres,
        format!("CREATE SCHEMA \"{schema}\""),
    ))
    .await
    .unwrap();
    for table in ["lab_dip_request", "lab_dip_sample"] {
        base.execute_raw(Statement::from_string(
            DbBackend::Postgres,
            format!(
                "CREATE TABLE \"{schema}\".\"{table}\" \
                 (LIKE public.\"{table}\" INCLUDING DEFAULTS INCLUDING CONSTRAINTS INCLUDING INDEXES)"
            ),
        ))
        .await
        .unwrap();
    }
    base.execute_raw(Statement::from_string(
        DbBackend::Postgres,
        format!(
            "ALTER TABLE \"{schema}\".lab_dip_sample \
             ADD CONSTRAINT lab_dip_atomic_reject_selected \
             CHECK (id <> 2 OR matching_result <> 'selected')"
        ),
    ))
    .await
    .unwrap();

    let mut options = ConnectOptions::new(url);
    options.set_schema_search_path(schema.clone());
    let db = Arc::new(Database::connect(options).await.unwrap());
    for table in ["lab_dip_request", "lab_dip_sample"] {
        let resolved = db
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT current_schema()::text AS active_schema, n.nspname::text AS table_schema \
                 FROM pg_catalog.pg_class c \
                 JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.oid = pg_catalog.to_regclass($1)",
                [table.into()],
            ))
            .await
            .unwrap()
            .expect("private entity table must resolve");
        assert_eq!(
            resolved.try_get::<String>("", "active_schema").unwrap(),
            schema
        );
        assert_eq!(
            resolved.try_get::<String>("", "table_schema").unwrap(),
            schema
        );
    }
    eprintln!("[lab-dip-atomic] both entity tables resolve to {schema}; CHECK installed");

    let now = Utc::now().fixed_offset();
    for id in [1, 2] {
        lab_dip_request::ActiveModel {
            id: Set(id),
            request_no: Set(format!("LD-ATOMIC-{id}")),
            customer_id: Set(None),
            light_source: Set("D65".to_string()),
            sample_versions: Set(4),
            required_date: Set(now.date_naive()),
            status: Set(req_status::SUBMITTED.to_string()),
            customer_approved_at: Set(None),
            customer_approval_comment: Set(None),
            approved_sample_id: Set(None),
            is_deleted: Set(false),
            created_by: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&*db)
        .await
        .unwrap();
        lab_dip_sample::ActiveModel {
            id: Set(id),
            request_id: Set(id),
            version_label: Set("A".to_string()),
            version_seq: Set(1),
            matching_result: Set(sample_status::PENDING.to_string()),
            resample_status: Set(Some("none".to_string())),
            is_deleted: Set(false),
            created_by: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&*db)
        .await
        .unwrap();
        let request = reload_request(&db, id).await;
        let sample = reload_sample(&db, id).await;
        assert_eq!(request.status, req_status::SUBMITTED);
        assert_eq!(request.customer_approved_at, None);
        assert_eq!(request.customer_approval_comment, None);
        assert_eq!(request.approved_sample_id, None);
        assert_eq!(sample.request_id, request.id);
        assert_eq!(sample.matching_result, sample_status::PENDING);
        assert!(!request.is_deleted && !sample.is_deleted);
    }
    let request_before = reload_request(&db, 2).await;
    let sample_before = reload_sample(&db, 2).await;
    let service = LabDipRequestService::new(db.clone());
    let positive = service
        .approve_ok_sample(1, 1, Some("positive control".to_string()))
        .await;
    let positive_request = reload_request(&db, 1).await;
    let positive_sample = reload_sample(&db, 1).await;
    eprintln!("[lab-dip-atomic] positive result: {positive:?}");
    let failure = service
        .approve_ok_sample(2, 2, Some("must roll back".to_string()))
        .await;
    let request_after = reload_request(&db, 2).await;
    let sample_after = reload_sample(&db, 2).await;
    eprintln!("[lab-dip-atomic] injected second-write result: {failure:?}");

    for table in ["lab_dip_sample", "lab_dip_request"] {
        base.execute_raw(Statement::from_string(
            DbBackend::Postgres,
            format!("DROP TABLE \"{schema}\".\"{table}\""),
        ))
        .await
        .unwrap();
    }
    base.execute_raw(Statement::from_string(
        DbBackend::Postgres,
        format!("DROP SCHEMA \"{schema}\""),
    ))
    .await
    .unwrap();
    eprintln!("[lab-dip-atomic] private tables and schema {schema} removed");

    assert_eq!(positive.unwrap(), positive_request);
    assert_eq!(positive_request.status, req_status::APPROVED);
    assert_eq!(positive_request.approved_sample_id, Some(1));
    assert_eq!(
        positive_request.customer_approval_comment.as_deref(),
        Some("positive control")
    );
    assert!(positive_request.customer_approved_at.is_some());
    assert_eq!(positive_sample.matching_result, sample_status::SELECTED);
    assert_eq!(
        positive_sample.approved_at,
        positive_request.customer_approved_at
    );
    assert_eq!(
        positive_request.updated_at,
        positive_request.customer_approved_at.unwrap()
    );
    assert_eq!(positive_sample.updated_at, positive_request.updated_at);
    assert!(
        matches!(&failure, Err(AppError::DatabaseError(_))),
        "second write must fail with DatabaseError: {failure:?}"
    );
    assert_eq!(
        sample_after, sample_before,
        "failed sample write must leave the entire row unchanged"
    );
    assert_eq!(
        request_after, request_before,
        "second-write failure must roll back the entire request row"
    );
}

#[tokio::test]
async fn lab_dip_approve_other_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/approve"),
        Some(json!({ "sample_id": S_B_PENDING, "comment": "hack" })),
    )
    .await;
    assert_403_forbidden(status, &v, "他人 approve 越权");
    assert_eq!(
        reload_request(&db, R_B_PENDING).await.status,
        req_status::PENDING,
        "403 后他人单状态不得漂移"
    );
}

#[tokio::test]
async fn lab_dip_reject_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_SUBMITTED_REJECT}/reject"),
        Some(json!({ "comment": "重打" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own reject 应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_A_SUBMITTED_REJECT).await.status,
        req_status::REJECTED,
        "own reject 必须推进到 rejected"
    );
}

#[tokio::test]
async fn lab_dip_reject_other_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/reject"),
        Some(json!({ "comment": "hack" })),
    )
    .await;
    assert_403_forbidden(status, &v, "他人 reject 越权");
    assert_eq!(
        reload_request(&db, R_B_PENDING).await.status,
        req_status::PENDING,
        "403 后他人单状态不得漂移"
    );
}

#[tokio::test]
async fn lab_dip_restart_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_REJECTED}/restart"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own restart 应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_A_REJECTED).await.status,
        req_status::SAMPLING,
        "own restart 必须回到 sampling"
    );
}

#[tokio::test]
async fn lab_dip_restart_other_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/restart"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人 restart 越权");
    assert_eq!(
        reload_request(&db, R_B_PENDING).await.status,
        req_status::PENDING,
        "403 后他人单状态不得漂移"
    );
}

#[tokio::test]
async fn lab_dip_complete_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_APPROVED}/complete"),
        Some(json!({ "production_recipe_id": 8801 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own complete 应 2xx: {v}");
    let row = reload_request(&db, R_A_APPROVED).await;
    assert_eq!(
        row.status,
        req_status::COMPLETED,
        "own complete 必须建库完成"
    );
    assert_eq!(
        row.production_recipe_id,
        Some(8801),
        "own complete 必须写入 production_recipe_id"
    );
}

#[tokio::test]
async fn lab_dip_complete_other_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/complete"),
        Some(json!({ "production_recipe_id": 9999 })),
    )
    .await;
    assert_403_forbidden(status, &v, "他人 complete 越权");
    let after = reload_request(&db, R_B_PENDING).await;
    assert_eq!(
        after.status,
        req_status::PENDING,
        "403 后他人单状态不得漂移"
    );
    assert_eq!(
        after.production_recipe_id, None,
        "403 后他人单不得被写入配方"
    );
}

// ============================================================================
// lab_dip：Dept 范围行级归属门（无 department_id 列，按 created_by∈可见成员集合判据）
// ============================================================================
// 判据来自 check_resource_owner_by_member_scope：Dept=本人行或归属人∈dept_member_user_ids。
// 用 USER_A 作部门经理、可见成员显式设为 [USER_A, USER_C]（USER_B 不在集合内）：
//   ① 本人行 R_A_PENDING ⇒ 2xx 且状态真实流转；
//   ② 可见成员行 R_C_PENDING（归属 USER_C）⇒ 2xx 且状态真实流转——此条专证放行由
//      成员集合驱动而非"仅本人"退化（若集合未被真正读取，本条必红）；
//   ③ 非可见成员行 R_B_PENDING（归属 USER_B）⇒ 403+FORBIDDEN 且状态零漂移。

#[tokio::test]
async fn lab_dip_start_sampling_dept_own_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth_dept(USER_A, &[USER_A, USER_C])).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_A_PENDING}/start-sampling"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "Dept 本人流转应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_A_PENDING).await.status,
        req_status::SAMPLING,
        "Dept 本人流转必须真实推进状态"
    );
}

#[tokio::test]
async fn lab_dip_start_sampling_dept_visible_member_is_2xx_and_status_moves() {
    let (app, db) = build_app(make_auth_dept(USER_A, &[USER_A, USER_C])).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_C_PENDING}/start-sampling"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "Dept 可见成员行流转应 2xx: {v}");
    assert_eq!(
        reload_request(&db, R_C_PENDING).await.status,
        req_status::SAMPLING,
        "Dept 改可见成员行必须真实推进状态（成员集合判据生效，非靠仅本人巧合）"
    );
}

#[tokio::test]
async fn lab_dip_start_sampling_dept_non_visible_member_is_403_and_status_frozen() {
    let (app, db) = build_app(make_auth_dept(USER_A, &[USER_A, USER_C])).await;
    let before = reload_request(&db, R_B_PENDING).await;
    let (status, v) = call(
        &app,
        Method::POST,
        &format!("/lab-dip/requests/{R_B_PENDING}/start-sampling"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "Dept 非可见成员行流转越权");
    let after = reload_request(&db, R_B_PENDING).await;
    assert_eq!(
        after.status, before.status,
        "403 后非可见成员行状态不得漂移"
    );
    assert_eq!(
        after.status,
        req_status::PENDING,
        "403 后非可见成员行必须仍为 pending"
    );
}

// ============================================================================
// lab_dip：打样小样 PUT/DELETE（归属依据 lab_dip_sample.created_by）
// ============================================================================
// 修复前必红：`_auth` 丢弃 ⇒ 无门 ⇒ 他人小样被改/删，断言 "他人 ⇒ 403 + 零漂移" 必红。

#[tokio::test]
async fn lab_dip_update_sample_own_is_2xx_and_persists() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::PUT,
        &format!("/lab-dip/samples/{S_A_UPD}"),
        Some(json!({ "remarks": "OWNMARK" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own 更新小样应 2xx: {v}");
    assert_eq!(
        reload_sample(&db, S_A_UPD).await.remarks.as_deref(),
        Some("OWNMARK"),
        "own 更新必须真实落库"
    );
}

#[tokio::test]
async fn lab_dip_update_sample_other_is_403_and_no_drift() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let before = reload_sample(&db, S_B_PENDING).await;
    let (status, v) = call(
        &app,
        Method::PUT,
        &format!("/lab-dip/samples/{S_B_PENDING}"),
        Some(json!({ "remarks": "HACKMARK" })),
    )
    .await;
    assert_403_forbidden(status, &v, "他人更新小样");
    let after = reload_sample(&db, S_B_PENDING).await;
    assert_eq!(
        after.remarks, before.remarks,
        "403 后他人小样不得被写入 remarks"
    );
    assert_eq!(
        after.matching_result, before.matching_result,
        "403 后他人小样对色状态不得漂移"
    );
}

#[tokio::test]
async fn lab_dip_delete_sample_own_is_2xx_and_soft_deleted() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::DELETE,
        &format!("/lab-dip/samples/{S_A_DEL}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "own 删除小样应 2xx: {v}");
    assert!(
        reload_sample(&db, S_A_DEL).await.is_deleted,
        "own 删除必须落库 is_deleted=true"
    );
}

#[tokio::test]
async fn lab_dip_delete_sample_other_is_403_and_not_deleted() {
    let (app, db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::DELETE,
        &format!("/lab-dip/samples/{S_B_PENDING}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人删除小样");
    assert!(
        !reload_sample(&db, S_B_PENDING).await.is_deleted,
        "403 后他人小样不得被软删"
    );
}

// ============================================================================
// customer_team_share：根列表（客户数据范围 + 本人收到的共享）
// ============================================================================

#[tokio::test]
async fn share_root_list_self_scope_only_returns_visible_or_received_rows() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(&app, Method::GET, "/customer-shares", None).await;
    assert_eq!(status, StatusCode::OK, "根共享列表应 2xx: {v}");
    let rows = v["data"].as_array().unwrap();
    let ids: Vec<i64> = rows.iter().map(|row| row["id"].as_i64().unwrap()).collect();
    assert_eq!(
        ids,
        vec![SHARE_C_REVOKED, SHARE_A],
        "self 仅可见本人客户或本人收到的共享，且同一条记录不得重复: {v}"
    );

    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares?customer_id={CUST_B}&status=active"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "self 隐藏客户筛选应 2xx: {v}");
    assert!(
        v["data"].as_array().unwrap().is_empty(),
        "self 非接收方不得按 customer_id 枚举隐藏客户的共享: {v}"
    );
}

#[tokio::test]
async fn share_root_list_dept_scope_excludes_nonvisible_customer_rows() {
    let (app, _db) = build_app(make_auth_dept(USER_A, &[USER_A, USER_C])).await;
    let (status, v) = call(&app, Method::GET, "/customer-shares", None).await;
    assert_eq!(status, StatusCode::OK, "部门根共享列表应 2xx: {v}");
    let rows = v["data"].as_array().unwrap();
    let ids: Vec<i64> = rows.iter().map(|row| row["id"].as_i64().unwrap()).collect();
    assert_eq!(
        ids,
        vec![SHARE_C_REVOKED, SHARE_A],
        "部门范围按可见成员过滤，不得枚举非可见成员客户的共享: {v}"
    );
}

#[tokio::test]
async fn share_root_list_all_scope_returns_all_rows_and_applies_filters() {
    let auth = AuthContext {
        data_scope: Some("all".to_string()),
        ..make_auth(USER_A)
    };
    let (app, _db) = build_app(auth).await;
    let (status, v) = call(&app, Method::GET, "/customer-shares", None).await;
    assert_eq!(status, StatusCode::OK, "all 根共享列表应 2xx: {v}");
    let ids: Vec<i64> = v["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_i64().unwrap())
        .collect();
    assert_eq!(
        ids,
        vec![SHARE_C_REVOKED, SHARE_C_ACTIVE, SHARE_B, SHARE_A],
        "all 应返回全部共享且保持 shared_at 降序: {v}"
    );

    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares?customer_id={CUST_A}&status=active"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "筛选共享列表应 2xx: {v}");
    let rows = v["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "customer_id/status 筛选必须同时生效: {v}");
    assert_eq!(rows[0]["id"], json!(SHARE_A));
}

#[tokio::test]
async fn share_root_list_received_survives_customers_rls_and_hides_nonreceived_rows() {
    let fixture = test_common::setup_test_db().await;
    seed(&fixture).await;

    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
    let role_suffix = uuid::Uuid::new_v4().simple().to_string();
    let role_name = format!("rls_share_reader_{role_suffix}");
    let role_password = uuid::Uuid::new_v4().simple().to_string();
    let database_name = fixture
        .query_one_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT current_database() AS database_name".to_string(),
        ))
        .await
        .unwrap()
        .expect("RLS 夹具必须能读取当前数据库名")
        .try_get::<String>("", "database_name")
        .unwrap();
    let database_ident = database_name.replace('"', "\"\"");
    fixture
        .execute_unprepared(&format!(
            "CREATE ROLE \"{role_name}\" LOGIN PASSWORD '{role_password}' \
             NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOINHERIT; \
             GRANT CONNECT ON DATABASE \"{database_ident}\" TO \"{role_name}\"; \
             GRANT USAGE ON SCHEMA public TO \"{role_name}\"; \
             GRANT SELECT ON TABLE customers, customer_shares TO \"{role_name}\"; \
             GRANT EXECUTE ON FUNCTION app_dept_ids() TO \"{role_name}\""
        ))
        .await
        .expect("RLS 夹具必须能创建非超级用户只读角色");

    // 官方 PostgreSQL 镜像的 POSTGRES_USER 是超级用户，FORCE RLS 对它无效；
    // 取证必须切换到专用非超级用户连接，才能真正验证 customers 行级策略。
    fixture
        .execute_raw(Statement::from_string(
            DbBackend::Postgres,
            "ALTER TABLE customers FORCE ROW LEVEL SECURITY".to_string(),
        ))
        .await
        .unwrap();

    let mut reader_url = url::Url::parse(&url).expect("TEST_DATABASE_URL 必须是有效 URL");
    reader_url
        .set_username(&role_name)
        .expect("RLS 夹具角色名必须可写入 URL");
    reader_url
        .set_password(Some(&role_password))
        .expect("RLS 夹具密码必须可写入 URL");
    let mut options = ConnectOptions::new(reader_url.to_string());
    options.max_connections(1).min_connections(1);
    install_rls_pool_hooks(&mut options);
    let db = Arc::new(Database::connect(options).await.unwrap());

    let service = CustomerTeamShareService::new(db.clone());
    let recipient = collect_share_rls_evidence(&db, &service, make_auth(USER_C)).await;
    let owner = collect_share_rls_evidence(&db, &service, make_auth(USER_A)).await;
    let dept =
        collect_share_rls_evidence(&db, &service, make_auth_dept(USER_A, &[USER_A, USER_C])).await;
    db.close_by_ref()
        .await
        .expect("RLS 取证连接必须显式关闭后才能删除夹具角色");
    fixture
        .execute_raw(Statement::from_string(
            DbBackend::Postgres,
            "ALTER TABLE customers NO FORCE ROW LEVEL SECURITY".to_string(),
        ))
        .await
        .unwrap();
    fixture
        .execute_unprepared(&format!(
            "DROP OWNED BY \"{role_name}\"; DROP ROLE \"{role_name}\""
        ))
        .await
        .expect("RLS 夹具角色清理失败");

    let recipient = recipient.unwrap();
    let owner = owner.unwrap();
    let dept = dept.unwrap();
    for evidence in [&recipient, &owner, &dept] {
        assert_eq!(
            evidence.current_user, role_name,
            "取证必须使用专用 RLS 角色"
        );
        assert!(!evidence.is_superuser, "超级用户会绕过 RLS，取证无效");
        assert!(
            !evidence.has_bypassrls,
            "BYPASSRLS 角色会绕过 RLS，取证无效"
        );
        assert!(evidence.rls_enabled, "customers 必须启用真实 RLS");
        assert!(evidence.rls_forced, "取证必须避开表所有者绕过 RLS");
        assert!(
            evidence.has_customers_policy,
            "customers_isolation 必须来自真实迁移策略"
        );
    }
    assert_eq!(recipient.bound_user_id.as_deref(), Some("7103"));
    assert_eq!(recipient.bound_dept_ids, None);
    assert!(
        recipient.customer_ids.is_empty(),
        "self 接收方不得枚举客户行: {:?}",
        recipient.customer_rows
    );
    assert_eq!(
        recipient.share_ids,
        vec![SHARE_C_REVOKED, SHARE_C_ACTIVE],
        "接收方必须看到跨 self 范围的显式共享，并按 shared_at 降序去重"
    );
    assert_eq!(
        recipient.customer_a_revoked_ids,
        vec![SHARE_C_REVOKED],
        "received 支路必须保留 customer_id/status 筛选"
    );
    assert!(
        recipient.customer_a_active_ids.is_empty(),
        "接收方不得借筛选枚举同客户下发给非本人的 active 共享"
    );
    assert_eq!(
        recipient.customer_b_active_ids,
        vec![SHARE_C_ACTIVE],
        "接收方只能看到本人收到的那条，不得枚举同客户下发给 B 的共享"
    );

    assert_eq!(owner.bound_user_id.as_deref(), Some("7101"));
    assert_eq!(owner.customer_ids, vec![CUST_A]);
    assert_eq!(
        owner.share_ids,
        vec![SHARE_C_REVOKED, SHARE_A],
        "self 可见客户支路保持精确，且可见与 received 重叠只返回一次"
    );
    assert_eq!(owner.customer_a_active_ids, vec![SHARE_A]);
    assert!(
        owner.customer_b_active_ids.is_empty(),
        "self 非接收方不得枚举隐藏客户共享"
    );

    assert_eq!(dept.bound_user_id.as_deref(), Some("7101"));
    assert_eq!(dept.bound_dept_ids.as_deref(), Some("1"));
    assert_eq!(dept.customer_ids, vec![CUST_A, CUST_B]);
    assert_eq!(
        dept.share_ids,
        vec![SHARE_C_REVOKED, SHARE_A],
        "Dept 可见客户仍按应用层可见成员集合精确过滤，不因 RLS 部门更宽而放大"
    );
    assert_eq!(dept.customer_a_active_ids, vec![SHARE_A]);
    assert!(
        dept.customer_b_active_ids.is_empty(),
        "Dept 非可见成员客户共享不得枚举"
    );
}

// ============================================================================
// customer_team_share：by-customer（客户维度读门）
// ============================================================================
// 修复前必红：`_auth` 丢弃 ⇒ 无客户归属门 ⇒ 任意 customer_id 枚举他人团队成员/共享，
// 断言 "他人客户 ⇒ 403" 必红，本人客户 "2xx 且非空" 也因原先无门而无对照锁定。

#[tokio::test]
async fn share_list_team_members_own_customer_is_2xx_and_nonempty() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-team-members/by-customer/{CUST_A}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "本人客户团队成员应 2xx: {v}");
    assert!(
        !v["data"].as_array().unwrap().is_empty(),
        "本人客户应能列出自己的团队成员行"
    );
}

#[tokio::test]
async fn share_list_team_members_other_customer_is_403() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-team-members/by-customer/{CUST_B}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人客户团队成员");
    // 关键：越权不得降级成看着正常的空列表
    assert_ne!(v["code"], "OK", "越权读必须显式拒绝而非返回空 data");
}

#[tokio::test]
async fn share_list_customer_shares_own_is_2xx() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares/by-customer?customer_id={CUST_A}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "本人客户共享应 2xx: {v}");
}

#[tokio::test]
async fn share_list_customer_shares_other_is_403() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares/by-customer?customer_id={CUST_B}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "他人客户共享列表");
}

// ============================================================================
// customer_team_share：by-user / check（身份自报主体可见性门）
// ============================================================================
// 修复前必红：`_auth` 丢弃 + `q.user_id` 被当作身份来源 ⇒ 自报他人 user_id 即可
// 枚举他人团队/共享拓扑。断言 "query 传他人 user_id ⇒ 403（不得越权、不得返回他人数据）" 必红。

#[tokio::test]
async fn share_list_user_teams_self_is_2xx() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-team-members/by-user?user_id={USER_A}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "本人团队列表应 2xx: {v}");
    assert!(
        !v["data"].as_array().unwrap().is_empty(),
        "本人应能列出自己参与的团队行"
    );
}

#[tokio::test]
async fn share_list_user_teams_other_user_id_is_403() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-team-members/by-user?user_id={USER_B}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "自报他人 user_id 列团队");
}

#[tokio::test]
async fn share_is_team_member_self_is_2xx() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-team-members/check?customer_id={CUST_A}&user_id={USER_A}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "本人成员身份检查应 2xx: {v}");
    assert_eq!(v["data"], json!("primary"), "本人主负责人结果如实: {v}");
}

#[tokio::test]
async fn share_is_team_member_other_user_id_is_403() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-team-members/check?customer_id={CUST_B}&user_id={USER_B}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "自报他人 user_id 探测成员拓扑");
}

#[tokio::test]
async fn share_list_user_shares_self_is_2xx() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares/by-user?user_id={USER_A}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "本人收到共享应 2xx: {v}");
    assert!(
        !v["data"].as_array().unwrap().is_empty(),
        "本人应能列出自己收到的共享行"
    );
}

#[tokio::test]
async fn share_list_user_shares_other_user_id_is_403() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares/by-user?user_id={USER_B}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "自报他人 user_id 看他人共享列表");
}

#[tokio::test]
async fn share_check_permission_self_is_2xx() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares/check?customer_id={CUST_A}&user_id={USER_A}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "本人共享权限检查应 2xx: {v}");
    assert_eq!(v["data"], json!("view"), "本人被共享 view 结果如实: {v}");
}

#[tokio::test]
async fn share_check_permission_other_user_id_is_403() {
    let (app, _db) = build_app(make_auth(USER_A)).await;
    let (status, v) = call(
        &app,
        Method::GET,
        &format!("/customer-shares/check?customer_id={CUST_B}&user_id={USER_B}"),
        None,
    )
    .await;
    assert_403_forbidden(status, &v, "自报他人 user_id 探测授权拓扑");
}
