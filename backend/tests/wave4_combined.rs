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

#[path = "contract_wave4_ar_report_truth_test.rs"]
mod contract_wave4_ar_report_truth_test;
#[path = "contract_wave4_ar_unverified_filter_test.rs"]
mod contract_wave4_ar_unverified_filter_test;
#[path = "contract_wave4_document_no_unique_test.rs"]
mod contract_wave4_document_no_unique_test;
#[path = "contract_wave4_dye_batch_no_fake_defaults_test.rs"]
mod contract_wave4_dye_batch_no_fake_defaults_test;
#[path = "contract_wave4_internal_flatten_g1_test.rs"]
mod contract_wave4_internal_flatten_g1_test;
#[path = "contract_wave4_internal_flatten_g2_test.rs"]
mod contract_wave4_internal_flatten_g2_test;
#[path = "contract_wave4_internal_flatten_g5_test.rs"]
mod contract_wave4_internal_flatten_g5_test;
#[path = "contract_wave4_internal_flatten_g6_test.rs"]
mod contract_wave4_internal_flatten_g6_test;
#[path = "contract_wave4_purchase_delivery_status_test.rs"]
mod contract_wave4_purchase_delivery_status_test;
#[path = "contract_wave4_sales_order_error_and_date_test.rs"]
mod contract_wave4_sales_order_error_and_date_test;
#[path = "contract_wave4_trace_and_envelope_test.rs"]
mod contract_wave4_trace_and_envelope_test;
