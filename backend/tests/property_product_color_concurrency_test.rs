//! 属性测试：同一产品下并发创建同一色号，至多 1 条落库、其余全部被拒。
//!
//! 不变量背景：产品色号唯一性没有库级 `(product_id, color_no)` 唯一约束（存量重复行
//! 会挡建库期），只能靠服务层"父行 lock_exclusive + 同事务复查"串行化。若去掉父行锁，
//! 两个并发请求都在对方提交前复查落空，各自插入 → 同产品同色号出现双行，下游配码/报价
//! 按色号聚合会重复计数且无法区分哪条有效。
//!
//! 覆盖策略（无 mock、真链路）：真 PG（test_common::setup_test_db，nextest 配置层
//! max-threads=1 保证用例间不并发互清），N 个任务经 Barrier 同时发车调用真实
//! `ProductService::create_product_color`；断言：
//! - 成功数恒为 1（父行锁串行化 + 复查拒绝）；
//! - 库内该 (product_id, color_no) 行数恒为 1；
//! - 不论哪条先赢，落库行的 color_name 必来自某个提交者（不串字段）。
//! 另用不同色号做正向对照：不同 color_no 并发不应互相阻塞拒绝（全部成功），
//! 防止把"父行锁"误写成"整表/整产品唯一"的过度收紧。

mod test_common;

use std::sync::Arc;

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    Set,
};
use tokio::sync::Barrier;

use bingxi_backend::models::{product, product_color};
use bingxi_backend::search::{ElasticClient, SearchClient};
use bingxi_backend::services::product_service::{CreateProductColorInput, ProductService};

/// 并发发车任务数：覆盖"多请求同时在父行锁前排队"的典型竞争窗口。
const N: usize = 8;

fn product_service(db: &DatabaseConnection) -> ProductService {
    let search_client: Arc<dyn SearchClient> = Arc::new(ElasticClient::mock());
    ProductService::new(Arc::new(db.clone()), search_client)
}

fn unique_tag() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("系统时间早于 Unix 纪元")
        .as_nanos() as u64
}

/// 直接种一行产品（本断言面是色号唯一性，与产品类型无关；product_type 取既有夹具同值）。
async fn seed_product(db: &DatabaseConnection, tag: u64) -> i32 {
    let now = Utc::now();
    product::ActiveModel {
        name: Set(format!("色号并发契约产品 {tag}")),
        code: Set(format!("PCC-{tag:020}")),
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

fn color_input(color_no: &str, color_name: &str) -> CreateProductColorInput {
    CreateProductColorInput {
        color_no: color_no.to_string(),
        color_name: color_name.to_string(),
        pantone_code: None,
        color_type: "常规色".to_string(),
        dye_formula: None,
        extra_cost: Decimal::ZERO,
        color_fastness_grade: None,
    }
}

async fn rows_of(
    db: &DatabaseConnection,
    product_id: i32,
    color_no: &str,
) -> Vec<product_color::Model> {
    product_color::Entity::find()
        .filter(product_color::Column::ProductId.eq(product_id))
        .filter(product_color::Column::ColorNo.eq(color_no))
        .all(db)
        .await
        .expect("色号行查询失败")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_same_color_creates_exactly_one_row() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let product_id = seed_product(&db, tag).await;
    let service = Arc::new(product_service(&db));
    let color_no = format!("C-SAME-{tag}");
    let barrier = Arc::new(Barrier::new(N + 1));

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let svc = Arc::clone(&service);
        let barrier = Arc::clone(&barrier);
        let color_no = color_no.clone();
        let color_name = format!("并发色-{i}");
        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            svc.create_product_color(product_id, color_input(&color_no, &color_name))
                .await
        }));
    }
    barrier.wait().await;

    let mut ok_names = Vec::new();
    let mut rejected = 0;
    for h in handles {
        match h.await.expect("并发任务不得 panic") {
            Ok(model) => ok_names.push(model.color_name),
            Err(_) => rejected += 1,
        }
    }

    assert_eq!(
        ok_names.len(),
        1,
        "同产品同色号并发创建必须恰 1 个成功，实际成功 {}、被拒 {}——父行 lock_exclusive 或复查被绕过",
        ok_names.len(),
        rejected
    );
    assert_eq!(rejected, N - 1, "其余 {} 个请求应全部被复查拒绝", N - 1);

    let rows = rows_of(&db, product_id, &color_no).await;
    assert_eq!(
        rows.len(),
        1,
        "库内该 (product_id, color_no) 行数必须恒为 1，实际 {} 行",
        rows.len()
    );
    assert!(
        ok_names.contains(&rows[0].color_name),
        "落库行的 color_name 必须来自某个成功提交者，实际 {} / 成功集 {:?}",
        rows[0].color_name,
        ok_names
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_distinct_colors_all_succeed_without_false_conflict() {
    let db = test_common::setup_test_db().await;
    let tag = unique_tag();
    let product_id = seed_product(&db, tag).await;
    let service = Arc::new(product_service(&db));
    let barrier = Arc::new(Barrier::new(N + 1));

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let svc = Arc::clone(&service);
        let barrier = Arc::clone(&barrier);
        let color_no = format!("C-DIST-{tag}-{i}");
        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            svc.create_product_color(product_id, color_input(&color_no, &format!("异色-{i}")))
                .await
        }));
    }
    barrier.wait().await;

    let mut success = 0;
    for h in handles {
        if h.await.expect("并发任务不得 panic").is_ok() {
            success += 1;
        }
    }
    assert_eq!(
        success, N,
        "不同色号并发不应被互相拒绝（父行锁只串行化、不制造假冲突），实际成功 {}",
        success
    );

    let total = product_color::Entity::find()
        .filter(product_color::Column::ProductId.eq(product_id))
        .count(&db)
        .await
        .expect("色号计数失败");
    assert_eq!(total as usize, N, "同产品下应有恰好 {} 条不同色号", N);
}
