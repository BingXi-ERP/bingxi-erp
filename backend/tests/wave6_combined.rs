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

#[path = "contract_wave6_account_subject_direction_test.rs"]
mod contract_wave6_account_subject_direction_test;
#[path = "contract_wave6_ap_payment_request_fx_rate_test.rs"]
mod contract_wave6_ap_payment_request_fx_rate_test;
#[path = "contract_wave6_ap_status_literal_parity_test.rs"]
mod contract_wave6_ap_status_literal_parity_test;
#[path = "contract_wave6_crm_customer_read_exits_mask_test.rs"]
mod contract_wave6_crm_customer_read_exits_mask_test;
#[path = "contract_wave6_crm_customer_write_response_mask_test.rs"]
mod contract_wave6_crm_customer_write_response_mask_test;
#[path = "contract_wave6_crm_dup_detect_scope_test.rs"]
mod contract_wave6_crm_dup_detect_scope_test;
#[path = "contract_wave6_crm_lead_export_scope_test.rs"]
mod contract_wave6_crm_lead_export_scope_test;
#[path = "contract_wave6_crm_lead_mask_test.rs"]
mod contract_wave6_crm_lead_mask_test;
#[path = "contract_wave6_crm_lead_pii_convergence_test.rs"]
mod contract_wave6_crm_lead_pii_convergence_test;
#[path = "contract_wave6_crm_merge_owner_scope_test.rs"]
mod contract_wave6_crm_merge_owner_scope_test;
#[path = "contract_wave6_crm_opp_export_scope_test.rs"]
mod contract_wave6_crm_opp_export_scope_test;
#[path = "contract_wave6_crm_pool_mask_test.rs"]
mod contract_wave6_crm_pool_mask_test;
#[path = "contract_wave6_crm_pool_owner_test.rs"]
mod contract_wave6_crm_pool_owner_test;
#[path = "contract_wave6_crm_transfer_approval_to_user_name_test.rs"]
mod contract_wave6_crm_transfer_approval_to_user_name_test;
#[path = "contract_wave6_crm_write_response_mask_test.rs"]
mod contract_wave6_crm_write_response_mask_test;
#[path = "contract_wave6_fabric_order_contact_mask_test.rs"]
mod contract_wave6_fabric_order_contact_mask_test;
#[path = "contract_wave6_inspection_rejudge_override_test.rs"]
mod contract_wave6_inspection_rejudge_override_test;
#[path = "contract_wave6_production_order_no_guard_test.rs"]
mod contract_wave6_production_order_no_guard_test;
#[path = "contract_wave6_receipt_gate_test.rs"]
mod contract_wave6_receipt_gate_test;
#[path = "contract_wave6_receipt_list_filter_test.rs"]
mod contract_wave6_receipt_list_filter_test;
#[path = "contract_wave6_shipment_bi_ap_fixes_test.rs"]
mod contract_wave6_shipment_bi_ap_fixes_test;
