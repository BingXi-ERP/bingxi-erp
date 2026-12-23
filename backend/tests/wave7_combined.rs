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

#[path = "contract_wave7_aftersales_status_check_parity_test.rs"]
mod contract_wave7_aftersales_status_check_parity_test;
#[path = "contract_wave7_ar_ap_settlement_writeback_test.rs"]
mod contract_wave7_ar_ap_settlement_writeback_test;
#[path = "contract_wave7_chemical_partial_unique_index_test.rs"]
mod contract_wave7_chemical_partial_unique_index_test;
#[path = "contract_wave7_code_race_second_family_test.rs"]
mod contract_wave7_code_race_second_family_test;
#[path = "contract_wave7_code_uniqueness_test.rs"]
mod contract_wave7_code_uniqueness_test;
#[path = "contract_wave7_column_shape_lock_test.rs"]
mod contract_wave7_column_shape_lock_test;
#[path = "contract_wave7_crm_customer_write_scope_and_share_channel_test.rs"]
mod contract_wave7_crm_customer_write_scope_and_share_channel_test;
#[path = "contract_wave7_crm_opp_amount_scope_test.rs"]
mod contract_wave7_crm_opp_amount_scope_test;
#[path = "contract_wave7_crm_read_vs_write_gate_test.rs"]
mod contract_wave7_crm_read_vs_write_gate_test;
#[path = "contract_wave7_extractor_rejection_envelope_test.rs"]
mod contract_wave7_extractor_rejection_envelope_test;
#[path = "contract_wave7_greige_suppliers_grant_test.rs"]
mod contract_wave7_greige_suppliers_grant_test;
#[path = "contract_wave7_outsourcing_receipt_measured_test.rs"]
mod contract_wave7_outsourcing_receipt_measured_test;
#[path = "contract_wave7_piece_label_test.rs"]
mod contract_wave7_piece_label_test;
#[path = "contract_wave7_piece_permission_grant_test.rs"]
mod contract_wave7_piece_permission_grant_test;
#[path = "contract_wave7_product_category_grant_test.rs"]
mod contract_wave7_product_category_grant_test;
#[path = "contract_wave7_purchase_greige_read_grant_test.rs"]
mod contract_wave7_purchase_greige_read_grant_test;
#[path = "contract_wave7_scrap_approval_and_privacy_mount_test.rs"]
mod contract_wave7_scrap_approval_and_privacy_mount_test;
