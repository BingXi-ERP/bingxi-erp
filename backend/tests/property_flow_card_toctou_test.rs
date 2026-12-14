//! 属性测试（真库并发）：流转卡状态机 TOCTOU 不变量。
//!
//! 历史缺陷族「状态机 TOCTOU（6 生产域 begin+lock_exclusive）」：并发读同一行状态时，
//! 若无行锁贯穿读-判-写，多个事务可同时通过状态门导致丢失更新或终态复活。
//! 本测试把该缺陷族收敛为一个对并发规模 N 成立的不变量：
//! 对同一张 `pending` 流转卡并发调用 `FlowCardService::schedule` N 次，
//! 由于实现里 `find_by_id(...).lock_exclusive()` 串行化了读-判-写，
//! 恒有 **恰好 1 个成功、N-1 个冲突**，且终态恒为 `scheduled`（非终态复活）。
//!
//! 确定性来源：并发串行由 PostgreSQL 行锁（FOR UPDATE）保证，非时序碰运气——
//! 后到事务在锁释放后读到已改写的 `scheduled`，走状态门 guard 报冲突。
//! 用 `Barrier` 保证 N 个任务齐发即可，无需 advisory-lock blocker（取号类竞态才需要）。
//!
//! 真库用例：需已迁移 PostgreSQL（`TEST_DATABASE_URL`），逐条 `#[ignore]`，
//! 由 CI 真库分片（`--run-ignored only`）执行；缺失即显式 panic，不静默回退 sqlite。
//! 零新增依赖。

mod test_common;

use std::sync::Arc;

use chrono::Utc;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set};
use tokio::sync::Barrier;

use bingxi_backend::models::production_flow_card;
use bingxi_backend::models::status::flow_card as card_status;
use bingxi_backend::services::flow_card_service::FlowCardService;
use bingxi_backend::utils::error::AppError;

/// 造一张 `pending` 流转卡。`production_order_id` 无外键约束，填常量即可免造订单；
/// NOT NULL 列全部显式赋值。
async fn seed_pending_card(db: &Arc<DatabaseConnection>) -> i32 {
    let now: DateTimeWithTimeZone = Utc::now().into();
    production_flow_card::ActiveModel {
        card_no: Set(format!(
            "FC-TOCTOU-{}",
            now.timestamp_nanos_opt().unwrap_or(0)
        )),
        barcode: Set(format!("FCBC-{}", now.timestamp_nanos_opt().unwrap_or(0))),
        production_order_id: Set(1),
        current_step_seq: Set(1),
        status: Set(card_status::PENDING.to_string()),
        priority: Set(5),
        is_deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&**db)
    .await
    .expect("插入 pending 流转卡")
    .id
}

/// 不变量：对同一 pending 卡并发 N 次 schedule，恰 1 个成功（scheduled）、N-1 个冲突。
/// 终态恒 scheduled，绝不出现第二次成功（无丢失更新、无终态复活）。
#[ignore]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_schedule_exactly_one_succeeds_for_any_n() {
    let db = test_common::setup_test_db().await;
    let db = Arc::new(db);
    for n in [2usize, 3, 5] {
        let card_id = seed_pending_card(&db).await;
        let barrier = Arc::new(Barrier::new(n + 1));
        let mut handles = Vec::with_capacity(n);
        for _ in 0..n {
            let db = Arc::clone(&db);
            let id = card_id;
            let barrier = Arc::clone(&barrier);
            handles.push(tokio::spawn(async move {
                barrier.wait().await;
                FlowCardService::new(db).schedule(id, None, None).await
            }));
        }
        barrier.wait().await;

        let mut ok_count = 0usize;
        let mut conflict_count = 0usize;
        for h in handles {
            let res = h.await.expect("schedule 任务不得 panic");
            match res {
                Ok(m) => {
                    assert_eq!(
                        m.status,
                        card_status::SCHEDULED,
                        "成功的 schedule 必须把卡推到 scheduled"
                    );
                    assert!(m.scheduled_at.is_some(), "成功路径必须写 scheduled_at");
                    ok_count += 1;
                }
                Err(e @ AppError::BusinessError(_)) => {
                    // 冲突路径：后到事务读到已改写的 scheduled，状态门拒绝 scheduled→scheduled
                    let msg = e.to_string();
                    assert!(
                        msg.contains("不允许从 scheduled 流转到 scheduled"),
                        "N-1 个后到事务必须命中 scheduled→scheduled 冲突，实际: {msg}"
                    );
                    conflict_count += 1;
                }
                Err(other) => {
                    let _ = other;
                    panic!("未预期错误分支: {other}");
                }
            }
        }
        assert_eq!(ok_count, 1, "N={n} 并发必须恰好 1 个成功，实际 {ok_count}");
        assert_eq!(
            conflict_count,
            n - 1,
            "N={n} 并发必须恰好 N-1 个冲突，实际 {conflict_count}"
        );

        // 终态钉定：回读该行，status 恒 scheduled，scheduled_at 非空
        let final_row = production_flow_card::Entity::find_by_id(card_id)
            .one(&**db)
            .await
            .expect("回读流转卡")
            .expect("流转卡行必须存在");
        assert_eq!(
            final_row.status,
            card_status::SCHEDULED,
            "并发结束后终态必须 scheduled，不得复活 pending"
        );
        assert!(
            final_row.scheduled_at.is_some(),
            "终态 scheduled 必须已写 scheduled_at"
        );
    }
}
