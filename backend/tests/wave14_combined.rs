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

#[path = "contract_wave14_customer360_address_mask_test.rs"]
mod contract_wave14_customer360_address_mask_test;
#[path = "contract_wave14_customer_merge_unique_test.rs"]
mod contract_wave14_customer_merge_unique_test;
#[path = "contract_wave14_d6_second_level_approval_test.rs"]
mod contract_wave14_d6_second_level_approval_test;
#[path = "contract_wave14_dashboard_sales_stats_scope_test.rs"]
mod contract_wave14_dashboard_sales_stats_scope_test;
#[path = "contract_wave14_dye_recipe_reject_shape_test.rs"]
mod contract_wave14_dye_recipe_reject_shape_test;
#[path = "contract_wave14_report_template_gate_test.rs"]
mod contract_wave14_report_template_gate_test;
