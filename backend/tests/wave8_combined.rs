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

#[path = "contract_wave8_admin_role_id_drift_test.rs"]
mod contract_wave8_admin_role_id_drift_test;
#[path = "contract_wave8_admin_role_literal_single_source_test.rs"]
mod contract_wave8_admin_role_literal_single_source_test;
#[path = "contract_wave8_crm_360_pii_scope_test.rs"]
mod contract_wave8_crm_360_pii_scope_test;
#[path = "contract_wave8_crm_read_gate_bypass_test.rs"]
mod contract_wave8_crm_read_gate_bypass_test;
#[path = "contract_wave8_customer_type_domain_live_lock_test.rs"]
mod contract_wave8_customer_type_domain_live_lock_test;
#[path = "contract_wave8_customer_type_validator_parity_test.rs"]
mod contract_wave8_customer_type_validator_parity_test;
#[path = "contract_wave8_extractor_rejection_envelope_test.rs"]
mod contract_wave8_extractor_rejection_envelope_test;
#[path = "contract_wave8_large_customer_credit_predicate_test.rs"]
mod contract_wave8_large_customer_credit_predicate_test;
#[path = "contract_wave8_max_http_body_bytes_single_source_test.rs"]
mod contract_wave8_max_http_body_bytes_single_source_test;
#[path = "contract_wave8_piece_label_code128_test.rs"]
mod contract_wave8_piece_label_code128_test;
#[path = "contract_wave8_piece_measured_check_test.rs"]
mod contract_wave8_piece_measured_check_test;
#[path = "contract_wave8_price_approve_gate_test.rs"]
mod contract_wave8_price_approve_gate_test;
#[path = "contract_wave8_price_effective_window_test.rs"]
mod contract_wave8_price_effective_window_test;
#[path = "contract_wave8_price_level_expiry_test.rs"]
mod contract_wave8_price_level_expiry_test;
#[path = "contract_wave8_price_ref_existence_test.rs"]
mod contract_wave8_price_ref_existence_test;
#[path = "contract_wave8_price_status_parity_test.rs"]
mod contract_wave8_price_status_parity_test;
#[path = "contract_wave8_transfer_status_write_gate_test.rs"]
mod contract_wave8_transfer_status_write_gate_test;
#[path = "contract_wave8_warehouse_delete_reference_test.rs"]
mod contract_wave8_warehouse_delete_reference_test;
