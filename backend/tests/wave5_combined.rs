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

#[path = "contract_wave5_authz_trace_source_test.rs"]
mod contract_wave5_authz_trace_source_test;
#[path = "contract_wave5_color_card_issue_gate_test.rs"]
mod contract_wave5_color_card_issue_gate_test;
#[path = "contract_wave5_color_card_item_gate_test.rs"]
mod contract_wave5_color_card_item_gate_test;
#[path = "contract_wave5_custom_order_status_unity_test.rs"]
mod contract_wave5_custom_order_status_unity_test;
#[path = "contract_wave5_delete_precheck_and_status_literal_lock_test.rs"]
mod contract_wave5_delete_precheck_and_status_literal_lock_test;
#[path = "contract_wave5_dye_batch_complete_actual_output_test.rs"]
mod contract_wave5_dye_batch_complete_actual_output_test;
#[path = "contract_wave5_env_tax_rates_from_config_test.rs"]
mod contract_wave5_env_tax_rates_from_config_test;
#[path = "contract_wave5_inspection_result_authority_test.rs"]
mod contract_wave5_inspection_result_authority_test;
#[path = "contract_wave5_outsource_issue_guard_test.rs"]
mod contract_wave5_outsource_issue_guard_test;
#[path = "contract_wave5_purchase_actual_delivery_writeback_test.rs"]
mod contract_wave5_purchase_actual_delivery_writeback_test;
#[path = "contract_wave5_receipt_return_three_state_test.rs"]
mod contract_wave5_receipt_return_three_state_test;
#[path = "contract_wave5_reference_precheck_and_family_test.rs"]
mod contract_wave5_reference_precheck_and_family_test;
#[path = "contract_wave5_scan_failure_codes_test.rs"]
mod contract_wave5_scan_failure_codes_test;
#[path = "contract_wave5_status_unity_ar_dashboard_test.rs"]
mod contract_wave5_status_unity_ar_dashboard_test;
#[path = "contract_wave5_trade_fields_roundtrip_test.rs"]
mod contract_wave5_trade_fields_roundtrip_test;
#[path = "contract_wave5_voucher_budget_family_test.rs"]
mod contract_wave5_voucher_budget_family_test;
