//! Task 1 契约测试：通知已读状态机 + OA 公告读者可见性收口
//!
//! 钉住两组行为（均为修复前的真实缺陷面）：
//! 1. `mark_as_read` 只推进 UNREAD→READ，不得把业务处理终态 PROCESSED 降级为
//!    READ、不得覆盖既有 read_at/processed_at/updated_at（点开已处理消息的详情
//!    或重复标记都不能改写处理事实）。
//! 2. `OaAnnouncementService::{list_for_user, get_for_user}` 在 `can_manage=false`
//!    时读者仅可见 PUBLISHED 且 visibility_scope 命中的公告：草稿/归档/不可见
//!    公告不得出现在列表，详情面统一 404（不得经 ID 探测存在性）；显式请求
//!    非 PUBLISHED 筛选按 403 拒绝，而非静默清空；`can_manage=true` 保留全状态。
//! 3. `notification_type` 查询面只接受已批准的 INTERNAL/EMAIL/SMS/SYSTEM 四值；
//!    `WEBHOOK` 是 Model 侧入库渠道词表值、不是查询维度，必须按未知值 400 拒绝
//!    （已批准规格口径，纯函数测试直接钉住，不依赖数据库）。
//!
//! 依赖真实 PostgreSQL（`setup_test_db` 缺 `TEST_DATABASE_URL` 直接 panic）的用例
//! 由远程 CI 复验；类型筛选口径测试为纯函数测试，无需数据库。

mod test_common;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use bingxi_backend::handlers::notification_handler::parse_notification_type_filter;
use bingxi_backend::models::notification::{
    ActiveModel as NotificationActive, Entity as NotificationEntity, NotificationPriority,
    NotificationStatus, NotificationType,
};
use bingxi_backend::models::oa_announcement::{
    ActiveModel as OaAnnouncementActive, Entity as OaAnnouncementEntity,
};
use bingxi_backend::models::user::ActiveModel as UserActive;
use bingxi_backend::services::notification_service::NotificationService;
use bingxi_backend::services::oa_announcement_service::{
    OaAnnouncementQuery, OaAnnouncementService,
};
use bingxi_backend::utils::error::AppError;
use chrono::Utc;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};
use std::sync::Arc;
use test_common::setup_test_db;

/// 种一个测试用户（列写法与仓库既有夹具同范式：NOT NULL 无 DB 默认的列全部显式 Set）
async fn seed_user(db: &sea_orm::DatabaseConnection, name: &str) -> i32 {
    let now = Utc::now();
    let u = UserActive {
        username: Set(name.to_string()),
        password_hash: Set("x".repeat(60)),
        real_name: Set(Some(name.to_string())),
        is_active: Set(true),
        is_totp_enabled: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
    u.id
}

#[tokio::test]
async fn processed_notification_is_not_downgraded_by_mark_as_read() {
    let db = Arc::new(setup_test_db().await);
    let service = NotificationService::new(db.clone());
    let user_id = seed_user(&db, "notify-processed-guard").await;
    let now = Utc::now();
    // PROCESSED 通知必然先经历 READ：read_at/processed_at 都已落值
    let read_at = now - chrono::Duration::hours(2);
    let processed_at = now - chrono::Duration::hours(1);

    let created = NotificationActive {
        user_id: Set(user_id),
        notification_type: Set(NotificationType::System),
        title: Set("已处理的通知".to_string()),
        content: Set("夹具内容".to_string()),
        priority: Set(NotificationPriority::Normal),
        status: Set(NotificationStatus::Processed),
        read_at: Set(Some(read_at)),
        processed_at: Set(Some(processed_at)),
        created_at: Set(now),
        updated_at: Set(processed_at),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    // 以落库回读值为基准比较（避免 chrono 纳秒与 Postgres 微秒精度的假差异）
    let before = NotificationEntity::find_by_id(created.id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap();

    service
        .mark_as_read(created.id, user_id)
        .await
        .expect("标记自己的已处理通知应幂等成功，不得报错");

    let after = NotificationEntity::find_by_id(created.id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap();

    // 终态不被降级：PROCESSED 保持 PROCESSED
    assert_eq!(
        after.status,
        NotificationStatus::Processed,
        "mark_as_read 不得把 PROCESSED 降级为 READ（点开详情/重复已读都不行）"
    );
    assert_eq!(after.read_at, before.read_at, "已读时间不得被覆盖");
    assert_eq!(
        after.processed_at, before.processed_at,
        "处理时间不得被覆盖"
    );
    assert_eq!(
        after.updated_at, before.updated_at,
        "非 UNREAD 的通知应直接幂等返回，不得空刷 updated_at"
    );

    // 正向钉：UNREAD→READ 仍正常工作，read_at 落值
    let unread = NotificationActive {
        user_id: Set(user_id),
        notification_type: Set(NotificationType::Internal),
        title: Set("未读的通知".to_string()),
        content: Set("夹具内容".to_string()),
        priority: Set(NotificationPriority::Normal),
        status: Set(NotificationStatus::Unread),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    service
        .mark_as_read(unread.id, user_id)
        .await
        .expect("标记自己的未读通知为已读应成功");

    let unread_after = NotificationEntity::find_by_id(unread.id)
        .one(db.as_ref())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unread_after.status, NotificationStatus::Read);
    assert!(unread_after.read_at.is_some(), "UNREAD→READ 必须落 read_at");

    // 越权负例：他人通知仍按 403 拒绝（所有权校验不因新守卫被绕过）
    let other_user = seed_user(&db, "notify-processed-other").await;
    let err = service
        .mark_as_read(created.id, other_user)
        .await
        .expect_err("非本人不得推进他人通知状态");
    assert_eq!(
        err.into_response().status(),
        StatusCode::FORBIDDEN,
        "越权标记已读必须 403，不得被吞成 2xx/500"
    );
}

#[tokio::test]
async fn oa_reader_cannot_list_or_read_unpublished_or_invisible_announcement() {
    let db = Arc::new(setup_test_db().await);
    let service = OaAnnouncementService::new(db.clone());
    let now = Utc::now();

    let user = UserActive {
        username: Set("oa-reader".to_string()),
        password_hash: Set("test-only".to_string()),
        is_active: Set(true),
        is_totp_enabled: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    let draft = OaAnnouncementActive {
        title: Set("draft".to_string()),
        content: Set("draft".to_string()),
        announcement_type: Set("NOTICE".to_string()),
        publish_date: Set(now.date_naive()),
        effective_date: Set(now.date_naive()),
        publisher_id: Set(user.id),
        status: Set("DRAFT".to_string()),
        is_top: Set(false),
        visibility_scope: Set("ALL".to_string()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    let published = OaAnnouncementActive {
        title: Set("published".to_string()),
        content: Set("published".to_string()),
        announcement_type: Set("NOTICE".to_string()),
        publish_date: Set(now.date_naive()),
        effective_date: Set(now.date_naive()),
        publisher_id: Set(user.id),
        status: Set("PUBLISHED".to_string()),
        is_top: Set(false),
        visibility_scope: Set("ALL".to_string()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    // PUBLISHED 但 visibility_scope=CUSTOM 且不含当前用户：对读者不可见
    let invisible = OaAnnouncementActive {
        title: Set("invisible-published".to_string()),
        content: Set("invisible".to_string()),
        announcement_type: Set("NOTICE".to_string()),
        publish_date: Set(now.date_naive()),
        effective_date: Set(now.date_naive()),
        publisher_id: Set(user.id),
        status: Set("PUBLISHED".to_string()),
        is_top: Set(false),
        visibility_scope: Set("CUSTOM".to_string()),
        visible_scope_config: Set(Some(serde_json::json!({ "user_ids": [user.id + 1000] }))),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    let query = OaAnnouncementQuery {
        status: None,
        announcement_type: None,
        is_top: None,
        page: None,
        page_size: None,
    };
    let page = service
        .list_for_user(query, user.id, None, None, false)
        .await
        .unwrap();
    // 读者列表：仅可见的 PUBLISHED 公告（草稿与不可见公告都不出现）
    assert!(
        page.items.iter().all(|item| item.status == "PUBLISHED"),
        "can_manage=false 的列表不得混入非 PUBLISHED 状态"
    );
    assert!(
        page.items.iter().any(|item| item.id == published.id),
        "读者应能列出对其可见的 PUBLISHED 公告"
    );
    assert!(
        !page.items.iter().any(|item| item.id == draft.id),
        "读者列表不得出现 DRAFT 公告"
    );
    assert!(
        !page.items.iter().any(|item| item.id == invisible.id),
        "读者列表不得出现 visibility_scope 未命中的公告"
    );

    // 详情面：读者读草稿 → 404（不是 403，不暴露存在性）
    let err = service
        .get_for_user(draft.id, user.id, None, None, false)
        .await
        .expect_err("读者不得读取草稿详情");
    assert_eq!(err.into_response().status(), StatusCode::NOT_FOUND);

    // 详情面：读者读"已发布但不可见"的公告 → 同样 404
    let err = service
        .get_for_user(invisible.id, user.id, None, None, false)
        .await
        .expect_err("读者不得读取 scope 未命中的公告详情");
    assert_eq!(err.into_response().status(), StatusCode::NOT_FOUND);

    // 详情面：读者读对其可见的 PUBLISHED 公告 → 正常返回
    let got = service
        .get_for_user(published.id, user.id, None, None, false)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.id, published.id);

    // 读者显式筛 DRAFT → 403 拒绝（permission_denied），不是静默空列表
    let draft_filter = OaAnnouncementQuery {
        status: Some("DRAFT".to_string()),
        announcement_type: None,
        is_top: None,
        page: None,
        page_size: None,
    };
    let err: AppError = service
        .list_for_user(draft_filter, user.id, None, None, false)
        .await
        .expect_err("读者显式请求非 PUBLISHED 筛选必须被拒");
    assert_eq!(err.into_response().status(), StatusCode::FORBIDDEN);

    // 管理者面正向钉：can_manage=true 不受状态收口（草稿可按 ID 直读、可按筛选列出）
    let manage_filter = OaAnnouncementQuery {
        status: Some("DRAFT".to_string()),
        announcement_type: None,
        is_top: None,
        page: None,
        page_size: None,
    };
    let admin_page = service
        .list_for_user(manage_filter, user.id, None, None, true)
        .await
        .unwrap();
    assert!(
        admin_page.items.iter().any(|item| item.id == draft.id),
        "管理者应能按 DRAFT 筛出自己的草稿（收口不得反向锁死管理面）"
    );
    let admin_got = service
        .get_for_user(draft.id, user.id, None, None, true)
        .await
        .unwrap();
    assert!(admin_got.is_some());

    // 宏生成裸 get 与手写口径一致性抽查：get_by_id 仍供管理面直读（不改变语义）
    assert!(
        OaAnnouncementEntity::find_by_id(draft.id)
            .one(db.as_ref())
            .await
            .unwrap()
            .is_some()
    );
}

/// 查询口径钉：`notification_type` 仅接受已批准的 4 个查询值；
/// `WEBHOOK`（Model 词表合法入库值）在查询面必须按未知值 400 拒绝。
#[test]
fn webhook_is_not_a_queryable_notification_type_and_returns_400() {
    // WEBHOOK 负例：显式点名拒绝，不得放行、不得静默降级为"无筛选"
    let err = parse_notification_type_filter(Some("WEBHOOK"))
        .expect_err("WEBHOOK 是 Model 入库渠道词表值，不是查询维度，必须被拒");
    assert_eq!(
        err.into_response().status(),
        StatusCode::BAD_REQUEST,
        "WEBHOOK 查询值必须映射为 400，不得是 500/403"
    );

    // 大小写/拼写变体同样按未知值拒绝（比较点与规格词表逐字符相同）
    for bogus in ["webhook", "Webhook", "PUSH", "unread", ""] {
        let err =
            parse_notification_type_filter(Some(bogus)).expect_err("非批准查询值不得被解析放行");
        assert_eq!(err.into_response().status(), StatusCode::BAD_REQUEST);
    }

    // 正向钉：已批准的 4 个查询值仍各自解析为对应变体
    assert_eq!(
        parse_notification_type_filter(Some("INTERNAL")).unwrap(),
        Some(NotificationType::Internal)
    );
    assert_eq!(
        parse_notification_type_filter(Some("EMAIL")).unwrap(),
        Some(NotificationType::Email)
    );
    assert_eq!(
        parse_notification_type_filter(Some("SMS")).unwrap(),
        Some(NotificationType::Sms)
    );
    assert_eq!(
        parse_notification_type_filter(Some("SYSTEM")).unwrap(),
        Some(NotificationType::System)
    );

    // 缺省不筛选：Ok(None)，不得报错
    assert_eq!(parse_notification_type_filter(None).unwrap(), None);
}
