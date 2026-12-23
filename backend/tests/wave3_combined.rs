#![allow(
    clippy::too_many_lines,
    reason = "集成测试按场景分段，拆分会打散判据与夹具的同处可读性"
)]
#![allow(
    clippy::too_many_lines,
    reason = "静态锁按判据分段，拆分会打散禁词表与探针的同处可读性"
)]
#![allow(
    clippy::unwrap_used,
    reason = "测试夹具：播种与断言取不到真实值即应判红"
)]
#![allow(unused_imports, unused_variables)]
#![allow(clippy::duplicate_mod)]

#[path = "contract_wave3_after_sales_customer_name_test.rs"]
mod contract_wave3_after_sales_customer_name_test;
#[path = "contract_wave3_bi_profit_status_lowercase_test.rs"]
mod contract_wave3_bi_profit_status_lowercase_test;
#[path = "contract_wave3_bi_status_lowercase_test.rs"]
mod contract_wave3_bi_status_lowercase_test;
#[path = "contract_wave3_dashboard_daily_sales_status_test.rs"]
mod contract_wave3_dashboard_daily_sales_status_test;
#[path = "contract_wave3_dashboard_status_lowercase_test.rs"]
mod contract_wave3_dashboard_status_lowercase_test;
#[path = "contract_wave3_explicit_null_clear_test.rs"]
mod contract_wave3_explicit_null_clear_test;
#[path = "contract_wave3_state_gate_family_consistency_test.rs"]
mod contract_wave3_state_gate_family_consistency_test;
