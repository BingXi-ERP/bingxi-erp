//! 属性测试（真库并发）：5 生产域状态机 TOCTOU 不变量。
//!
//! 历史缺陷族「状态机 TOCTOU（6 生产域 begin+lock_exclusive）」：并发读同一行状态时，
//! 若无行锁贯穿读-判-写，多个事务可同时通过状态门导致丢失更新或终态复活。
//! flow_card 域已有同范式测试（property_flow_card_toctou_test.rs），本文件补齐其余 5 域：
//! dye_batch / chemical_requisition / wage_record / energy_allocation / outsourcing_order。
//!
//! 统一不变量：对同一源状态行并发 N 次转移，因 `find_by_id(...).lock_exclusive()`
//! 串行化读-判-写，恒有 **恰好 1 个成功、N-1 个冲突**，终态为目���状态（无复活、无二次成功）。
//!
//! 真库用例：`#[ignore]` + `TEST_DATABASE_URL`，由 CI `ci-test-rust-ignored`
//! （`--run-ignored only --test-threads=1`）执行；缺失即 panic，不静默回退 sqlite。
//! 各域表均无 FK 约束，夹具只需单行标量列。

mod test_common;

use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sea_orm::entity::prelude::DateTimeWithTimeZone;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set};
use tokio::sync::Barrier;

use bingxi_backend::models::status::quality_dyeing::dye_batch_rework_status;
use bingxi_backend::models::status::wage_energy_chemical_business::{
    chemical_requisition_status, energy_record_status, outsourcing_order_status, wage_record_status,
};
use bingxi_backend::models::{
    chemical_requisition, dye_batch_rework, energy_allocation_record, outsourcing_order,
    wage_record,
};
use bingxi_backend::services::chemical_service::ChemicalRequisitionService;
use bingxi_backend::services::dye_batch_state_machine_service::DyeBatchReworkService;
use bingxi_backend::services::energy_ops::allocation_record::EnergyAllocationRecordService;
use bingxi_backend::services::outsourcing_service::OutsourcingOrderService;
use bingxi_backend::services::wage_service::WageRecordService;
use bingxi_backend::utils::error::AppError;

/// 并发数：3 足以暴露 TOCTOU（行锁串行化后恰 1 成功），又不拖慢真库 job。
const N: usize = 3;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).expect("合法日期")
}

/// 断言一组并发结果：恰 1 Ok、N-1 个 BusinessError 且文案含 `guard_fragment`。
fn assert_exactly_one_wins<T>(
    results: Vec<Result<T, AppError>>,
    guard_fragment: &str,
    domain: &str,
) -> usize {
    let mut ok = 0usize;
    let mut conflict = 0usize;
    for r in results {
        match r {
            Ok(_) => ok += 1,
            Err(e @ AppError::BusinessError(_)) => {
                assert!(
                    e.to_string().contains(guard_fragment),
                    "{domain}: 冲突必须命中状态门文案 {guard_fragment:?}，实际: {e}"
                );
                conflict += 1;
            }
            Err(other) => panic!("{domain}: 未预期错误分支: {other}"),
        }
    }
    assert_eq!(ok, 1, "{domain}: N={N} 并发必须恰好 1 个成功，实际 {ok}");
    assert_eq!(
        conflict,
        N - 1,
        "{domain}: N={N} 并发必须恰好 N-1 个冲突，实际 {conflict}"
    );
    ok
}

async fn run_concurrent<F, Fut, T>(make_call: F) -> Vec<Result<T, AppError>>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Result<T, AppError>> + Send + 'static,
    T: Send + 'static,
{
    let barrier = Arc::new(Barrier::new(N + 1));
    let mut handles = Vec::with_capacity(N);
    for _ in 0..N {
        let barrier = Arc::clone(&barrier);
        let call = make_call();
        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            call.await
        }));
    }
    barrier.wait().await;
    let mut out = Vec::with_capacity(N);
    for h in handles {
        out.push(h.await.expect("并发任务不得 panic"));
    }
    out
}

/// dye_batch 回修单：draft → approved，并发审批恰 1 成功。
#[ignore]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dye_batch_rework_approve_exactly_one_wins() {
    let db = Arc::new(test_common::setup_test_db().await);
    let now: DateTimeWithTimeZone = Utc::now().into();
    let id = dye_batch_rework::ActiveModel {
        original_batch_id: Set(1),
        original_batch_no: Set("RB-TOCTOU".to_string()),
        rework_type: Set("rework".to_string()),
        rework_reason: Set("并发测试".to_string()),
        original_status: Set("completed".to_string()),
        status: Set(dye_batch_rework_status::DRAFT.to_string()),
        is_deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&*db)
    .await
    .expect("插入 draft 回修单")
    .id;

    let results = run_concurrent(|| {
        let db = Arc::clone(&db);
        async move { DyeBatchReworkService::new(db).approve(id, 1).await }
    })
    .await;
    assert_exactly_one_wins(results, "只有草稿状态的回修单可审批", "dye_batch_rework");

    let row = dye_batch_rework::Entity::find_by_id(id)
        .one(&*db)
        .await
        .expect("回读")
        .expect("行存在");
    assert_eq!(
        row.status,
        dye_batch_rework_status::APPROVED,
        "终态必须 approved"
    );
}

/// chemical 领用单：draft → approved，并发审批恰 1 成功。
#[ignore]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chemical_requisition_approve_exactly_one_wins() {
    let db = Arc::new(test_common::setup_test_db().await);
    let now: DateTimeWithTimeZone = Utc::now().into();
    let id = chemical_requisition::ActiveModel {
        requisition_no: Set("CR-TOCTOU".to_string()),
        requisition_type: Set("production".to_string()),
        requisition_date: Set(d(2026, 12, 13)),
        status: Set(chemical_requisition_status::DRAFT.to_string()),
        total_amount: Set(Decimal::ZERO),
        is_deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&*db)
    .await
    .expect("插入 draft 领用单")
    .id;

    let results = run_concurrent(|| {
        let db = Arc::clone(&db);
        async move { ChemicalRequisitionService::new(db).approve(id, 1).await }
    })
    .await;
    assert_exactly_one_wins(results, "仅草稿(draft)状态可审批", "chemical_requisition");

    let row = chemical_requisition::Entity::find_by_id(id)
        .one(&*db)
        .await
        .expect("回读")
        .expect("行存在");
    assert_eq!(
        row.status,
        chemical_requisition_status::APPROVED,
        "终态必须 approved"
    );
}

/// wage 工资单：confirmed → paid，并发发放恰 1 成功。
#[ignore]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wage_record_pay_exactly_one_wins() {
    let db = Arc::new(test_common::setup_test_db().await);
    let now: DateTimeWithTimeZone = Utc::now().into();
    let id = wage_record::ActiveModel {
        record_no: Set("WR-TOCTOU".to_string()),
        period_start: Set(d(2026, 12, 1)),
        period_end: Set(d(2026, 12, 31)),
        total_workers: Set(1),
        total_step_records: Set(1),
        total_qualified_quantity: Set(Decimal::ZERO),
        total_duration_minutes: Set(0),
        total_amount: Set(Decimal::ZERO),
        status: Set(wage_record_status::CONFIRMED.to_string()),
        is_deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&*db)
    .await
    .expect("插入 confirmed 工资单")
    .id;

    let results = run_concurrent(|| {
        let db = Arc::clone(&db);
        async move { WageRecordService::new(db).pay(id, 1).await }
    })
    .await;
    assert_exactly_one_wins(results, "仅已确认(confirmed)状态可发放", "wage_record");

    let row = wage_record::Entity::find_by_id(id)
        .one(&*db)
        .await
        .expect("回读")
        .expect("行存在");
    assert_eq!(row.status, wage_record_status::PAID, "终态必须 paid");
}

/// energy 分摊记录：draft → confirmed，并发确认恰 1 成功（allocated_cost=0 关凭证副作用）。
#[ignore]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn energy_allocation_confirm_exactly_one_wins() {
    let db = Arc::new(test_common::setup_test_db().await);
    let now: DateTimeWithTimeZone = Utc::now().into();
    let id = energy_allocation_record::ActiveModel {
        allocation_no: Set("EA-TOCTOU".to_string()),
        period_start: Set(now),
        period_end: Set(now),
        meter_type: Set("electricity".to_string()),
        allocation_basis: Set("quantity".to_string()),
        total_consumption: Set(Decimal::ZERO),
        total_cost: Set(Decimal::ZERO),
        allocation_basis_value: Set(Decimal::ZERO),
        allocation_ratio: Set(Decimal::ZERO),
        allocated_consumption: Set(Decimal::ZERO),
        // allocated_cost=0：确认时的凭证副作用立即短路，测试零副作用
        allocated_cost: Set(Decimal::ZERO),
        status: Set(energy_record_status::DRAFT.to_string()),
        is_deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&*db)
    .await
    .expect("插入 draft 分摊记录")
    .id;

    let results = run_concurrent(|| {
        let db = Arc::clone(&db);
        async move {
            EnergyAllocationRecordService::new(db)
                .confirm(id, Some(1))
                .await
        }
    })
    .await;
    assert_exactly_one_wins(results, "仅草稿(draft)状态可确认", "energy_allocation");

    let row = energy_allocation_record::Entity::find_by_id(id)
        .one(&*db)
        .await
        .expect("回读")
        .expect("行存在");
    assert_eq!(
        row.status,
        energy_record_status::CONFIRMED,
        "终态必须 confirmed"
    );
}

/// outsourcing 外协单：settled → closed，并发关闭恰 1 成功。
#[ignore]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outsourcing_order_close_exactly_one_wins() {
    let db = Arc::new(test_common::setup_test_db().await);
    let now: DateTimeWithTimeZone = Utc::now().into();
    let id = outsourcing_order::ActiveModel {
        order_no: Set("OO-TOCTOU".to_string()),
        order_type: Set("processing".to_string()),
        supplier_id: Set(1),
        issue_date: Set(d(2026, 12, 1)),
        issue_quantity: Set(Decimal::ZERO),
        issue_unit: Set("meters".to_string()),
        return_quantity: Set(Decimal::ZERO),
        loss_quantity: Set(Decimal::ZERO),
        material_cost: Set(Decimal::ZERO),
        processing_fee: Set(Decimal::ZERO),
        freight_fee: Set(Decimal::ZERO),
        tax_amount: Set(Decimal::ZERO),
        abnormal_loss_amount: Set(Decimal::ZERO),
        total_cost: Set(Decimal::ZERO),
        unit_cost: Set(Decimal::ZERO),
        status: Set(outsourcing_order_status::SETTLED.to_string()),
        is_deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&*db)
    .await
    .expect("插入 settled 外协单")
    .id;

    let results = run_concurrent(|| {
        let db = Arc::clone(&db);
        async move { OutsourcingOrderService::new(db).close_order(id).await }
    })
    .await;
    assert_exactly_one_wins(results, "仅已结算(settled)状态可关闭", "outsourcing_order");

    let row = outsourcing_order::Entity::find_by_id(id)
        .one(&*db)
        .await
        .expect("回读")
        .expect("行存在");
    assert_eq!(
        row.status,
        outsourcing_order_status::CLOSED,
        "终态必须 closed"
    );
}
