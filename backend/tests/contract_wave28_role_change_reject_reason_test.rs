//! 契约锁：IAM 角色变更审批「拒绝必须带原因」+ 原因持久化回读闭环。
//!
//! 钉死的不变量（判据 = services/role_change_approval_service.rs::reject）：
//! 1. 反向锁：拒绝载荷 comments 缺省 / 全空白 / 超 255 字符（列宽 VARCHAR(255)）
//!    一律 ValidationErrorDisplayable 拒绝，且单据状态与两级审批列零写入
//!    （失败后仍 pending_l1，approver1_* 全空——原因缺失绝不静默落一条无因驳回）。
//! 2. 正向锁：带原因拒绝成功，原因 trim 后落当前层级 approverN_comment，
//!    status=rejected；get_by_id 回读可见（申请人详情/审批记录同一数据源）。
//! 3. 层级分派锁：pending_l2 单据被拒时原因落 approver2_*，approver1_* 保持
//!    一级通过时的原意见不被覆盖。
//!
//! 夹具口径：真 PostgreSQL（setup_test_db，缺 TEST_DATABASE_URL 直接 panic）；
//! role_change_approvals 不在 SEALED_REFERENCE_TABLES，属逐用例清空业务表。
//! 必须 cargo test -- --test-threads=1 串行跑（夹具全表 TRUNCATE 互斥）。

mod test_common;

use std::sync::Arc;

use bingxi_backend::services::role_change_approval_service::{
    ApproveRoleChangeRequest, CreateRoleChangeApprovalRequest, RoleChangeApprovalService,
};
use bingxi_backend::utils::error::AppError;
use test_common::setup_test_db;

const APPLICANT_ID: i32 = 998_101;
const APPROVER_L1_ID: i32 = 998_102;
const APPROVER_L2_ID: i32 = 998_103;

fn create_req() -> CreateRoleChangeApprovalRequest {
    CreateRoleChangeApprovalRequest {
        change_type: "assign_role".to_string(),
        target_user_id: Some(APPLICANT_ID),
        target_role_id: 1,
        target_role_code: "admin".to_string(),
        proposed_permission_id: None,
        proposed_resource_type: None,
        proposed_action: None,
        proposed_allowed: None,
    }
}

async fn new_pending(service: &RoleChangeApprovalService) -> i32 {
    let created = service
        .create_request(APPLICANT_ID, "rca_lock_applicant".to_string(), create_req())
        .await
        .expect("夹具：创建审批单应成功");
    created.id
}

/// 反向锁：缺 comments 键拒绝 → 可外显校验错误，且单据零写入仍可回读为 pending_l1。
#[tokio::test]
async fn reject_without_reason_is_rejected_and_row_untouched() {
    let db = setup_test_db().await;
    let service = RoleChangeApprovalService::new(Arc::new(db));
    let id = new_pending(&service).await;

    let err = service
        .reject(
            id,
            APPROVER_L1_ID,
            ApproveRoleChangeRequest { comments: None },
        )
        .await
        .expect_err("缺原因拒绝必须被拦下");
    match err {
        AppError::ValidationErrorDisplayable(msg) => {
            assert!(msg.contains("原因"), "错误文案应点名原因缺失: {msg}");
        }
        other => panic!("期望 ValidationErrorDisplayable，实际 {other:?}"),
    }

    let after = service.get_by_id(id).await.expect("详情应可读回");
    assert_eq!(after.status, "pending_l1");
    assert_eq!(after.approver1_comment, None);
    assert_eq!(after.approver1_id, None);
}

/// 反向锁：全空白 comments 视同缺失。
#[tokio::test]
async fn reject_with_blank_reason_is_rejected() {
    let db = setup_test_db().await;
    let service = RoleChangeApprovalService::new(Arc::new(db));
    let id = new_pending(&service).await;

    let err = service
        .reject(
            id,
            APPROVER_L1_ID,
            ApproveRoleChangeRequest {
                comments: Some("   \u{3000} ".to_string()),
            },
        )
        .await
        .expect_err("全空白原因必须被拦下");
    assert!(
        matches!(err, AppError::ValidationErrorDisplayable(_)),
        "空白拒绝应走可外显校验错误: {err:?}"
    );
}

/// 反向锁：超列宽（256 字符）在入库前拦截，避免落库 500。
#[tokio::test]
async fn reject_with_overlong_reason_is_rejected() {
    let db = setup_test_db().await;
    let service = RoleChangeApprovalService::new(Arc::new(db));
    let id = new_pending(&service).await;

    let err = service
        .reject(
            id,
            APPROVER_L1_ID,
            ApproveRoleChangeRequest {
                comments: Some("长".repeat(256)),
            },
        )
        .await
        .expect_err("超长原因必须被拦下");
    match err {
        AppError::ValidationErrorDisplayable(msg) => {
            assert!(msg.contains("255"), "错误文案应点名列宽上限: {msg}");
        }
        other => panic!("期望 ValidationErrorDisplayable，实际 {other:?}"),
    }
}

/// 正向锁：带原因拒绝成功，原因 trim 落 approver1_comment，详情回读可见。
#[tokio::test]
async fn reject_with_reason_persists_and_is_readable_in_detail() {
    let db = setup_test_db().await;
    let service = RoleChangeApprovalService::new(Arc::new(db));
    let id = new_pending(&service).await;

    let updated = service
        .reject(
            id,
            APPROVER_L1_ID,
            ApproveRoleChangeRequest {
                comments: Some("  目标角色权限过大  ".to_string()),
            },
        )
        .await
        .expect("带原因拒绝应成功");
    assert_eq!(updated.status, "rejected");
    assert_eq!(updated.approver1_id, Some(APPROVER_L1_ID));
    assert_eq!(
        updated.approver1_comment.as_deref(),
        Some("目标角色权限过大")
    );
    assert!(updated.approver1_at.is_some());

    let detail = service.get_by_id(id).await.expect("详情应可读回");
    assert_eq!(detail.status, "rejected");
    assert_eq!(
        detail.approver1_comment.as_deref(),
        Some("目标角色权限过大"),
        "申请人可见处（详情端点同一数据源）应回显拒绝原因"
    );
}

/// 层级分派锁：pending_l2 被拒时原因落 approver2_*，approver1_comment 不被覆盖。
#[tokio::test]
async fn reject_at_l2_stores_approver2_comment_without_clobbering_l1() {
    let db = setup_test_db().await;
    let service = RoleChangeApprovalService::new(Arc::new(db));
    let id = new_pending(&service).await;

    service
        .approve_l1(
            id,
            APPROVER_L1_ID,
            ApproveRoleChangeRequest {
                comments: Some("一级同意".to_string()),
            },
        )
        .await
        .expect("一级审批应成功");

    let updated = service
        .reject(
            id,
            APPROVER_L2_ID,
            ApproveRoleChangeRequest {
                comments: Some("二级不同意".to_string()),
            },
        )
        .await
        .expect("二级拒绝应成功");
    assert_eq!(updated.status, "rejected");
    assert_eq!(updated.approver1_comment.as_deref(), Some("一级同意"));
    assert_eq!(updated.approver2_comment.as_deref(), Some("二级不同意"));
    assert_eq!(updated.approver2_id, Some(APPROVER_L2_ID));
}
