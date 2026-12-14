//! 99 并发吞吐基准：把「99 人同时在线」变成可度量的 CI 数据。
//!
//! 现有四个 benchmark 都是单线程纯函数微基准（ns~µs），无法回答并发下 P95/吞吐。
//! 本基准取请求热路径上的两个纯 CPU 函数（RBAC 权限匹配、数量换算），用 tokio
//! 并发 99 个任务重复执行，测 99 并发下每轮总耗时与吞吐。
//!
//! 注意：这不替代真后端 + DB 的 99 VU 端到端压测（那需要单独 k6/oha 资产），
//! 但它是 CI 里可稳定复现的并发基线：任何让热路径串行化的改动都会在这里显形。
//! 性能要求：99 并发 × 每任务 N 次调用无明显放大（线性于任务数，无锁竞争尖峰）。

use bingxi_backend::middleware::permission::matches_permission;
use bingxi_backend::models::role_permission;
use bingxi_backend::services::inventory_stock_service::InventoryStockService;
use chrono::Utc;
use criterion::{Criterion, black_box, criterion_group, criterion_main};
use rust_decimal::Decimal;
use std::str::FromStr;
use std::sync::Arc;

const CONCURRENT_USERS: usize = 99;

fn permission_model() -> role_permission::Model {
    role_permission::Model {
        id: 1,
        role_id: 1,
        resource_type: "sales-orders".to_string(),
        resource_id: None,
        action: "read".to_string(),
        allowed: true,
        permission_code: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

/// RBAC 匹配在 99 并发下的吞吐（每任务重复 2000 次）。
fn bench_permission_match_99_concurrent(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let p = Arc::new(permission_model());

    c.bench_function("rbac_match_99_concurrent", |b| {
        b.iter(|| {
            rt.block_on(async {
                let mut tasks = Vec::with_capacity(CONCURRENT_USERS);
                for _ in 0..CONCURRENT_USERS {
                    let p = p.clone();
                    tasks.push(tokio::spawn(async move {
                        for _ in 0..2_000 {
                            black_box(matches_permission(
                                &p,
                                black_box("sales-orders"),
                                black_box(None),
                                black_box("read"),
                            ));
                        }
                    }));
                }
                for task in tasks {
                    task.await.expect("并发任务不得 panic");
                }
            });
        });
    });
}

/// 数量换算在 99 并发下的吞吐（每任务重复 1000 次）。
fn bench_quantity_conversion_99_concurrent(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let meters = Decimal::from_str("1000.5").expect("字面量合法");
    let gram = Some(Decimal::from_str("250.0").expect("字面量合法"));
    let width = Some(Decimal::from_str("1.5").expect("字面量合法"));

    c.bench_function("quantity_conversion_99_concurrent", |b| {
        b.iter(|| {
            rt.block_on(async {
                let mut tasks = Vec::with_capacity(CONCURRENT_USERS);
                for _ in 0..CONCURRENT_USERS {
                    let meters = meters;
                    let gram = gram.clone();
                    let width = width.clone();
                    tasks.push(tokio::spawn(async move {
                        for _ in 0..1_000 {
                            black_box(InventoryStockService::resolve_quantity_kg(
                                black_box(None),
                                black_box(meters),
                                black_box(gram),
                                black_box(width),
                            ));
                        }
                    }));
                }
                for task in tasks {
                    task.await.expect("并发任务不得 panic");
                }
            });
        });
    });
}

criterion_group!(
    benches,
    bench_permission_match_99_concurrent,
    bench_quantity_conversion_99_concurrent
);
criterion_main!(benches);
