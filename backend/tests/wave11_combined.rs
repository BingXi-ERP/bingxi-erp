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

#[path = "contract_wave11_approve_reject_pairing_test.rs"]
mod contract_wave11_approve_reject_pairing_test;
#[path = "contract_wave11_ar_verification_consistency_test.rs"]
mod contract_wave11_ar_verification_consistency_test;
#[path = "contract_wave11_audit_identity_from_session_test.rs"]
mod contract_wave11_audit_identity_from_session_test;
#[path = "contract_wave11_bpm_task_writeback_case_test.rs"]
mod contract_wave11_bpm_task_writeback_case_test;
#[path = "contract_wave11_code128_dependency_guard_test.rs"]
mod contract_wave11_code128_dependency_guard_test;
#[path = "contract_wave11_concession_receiving_flow_test.rs"]
mod contract_wave11_concession_receiving_flow_test;
#[path = "contract_wave11_contract_quotation_approval_test.rs"]
mod contract_wave11_contract_quotation_approval_test;
#[path = "contract_wave11_created_by_from_session_batch1_test.rs"]
mod contract_wave11_created_by_from_session_batch1_test;
#[path = "contract_wave11_created_by_from_session_batch2_test.rs"]
mod contract_wave11_created_by_from_session_batch2_test;
#[path = "contract_wave11_created_by_from_session_batch3a_test.rs"]
mod contract_wave11_created_by_from_session_batch3a_test;
#[path = "contract_wave11_created_by_from_session_batch3b_test.rs"]
mod contract_wave11_created_by_from_session_batch3b_test;
#[path = "contract_wave11_created_by_from_session_batch4_test.rs"]
mod contract_wave11_created_by_from_session_batch4_test;
#[path = "contract_wave11_created_by_from_session_batch5_test.rs"]
mod contract_wave11_created_by_from_session_batch5_test;
#[path = "contract_wave11_created_by_from_session_batch6_test.rs"]
mod contract_wave11_created_by_from_session_batch6_test;
#[path = "contract_wave11_crud_macro_typed_output_test.rs"]
mod contract_wave11_crud_macro_typed_output_test;
#[path = "contract_wave11_customer_credit_constraint_test.rs"]
mod contract_wave11_customer_credit_constraint_test;
#[path = "contract_wave11_customer_tier_check_test.rs"]
mod contract_wave11_customer_tier_check_test;
#[path = "contract_wave11_customer_type_check_test.rs"]
mod contract_wave11_customer_type_check_test;
#[path = "contract_wave11_defect_row_process_action_test.rs"]
mod contract_wave11_defect_row_process_action_test;
#[path = "contract_wave11_enum_vocabulary_outcome_test.rs"]
mod contract_wave11_enum_vocabulary_outcome_test;
#[path = "contract_wave11_export_inspection_permission_test.rs"]
mod contract_wave11_export_inspection_permission_test;
#[path = "contract_wave11_export_inspection_result_check_test.rs"]
mod contract_wave11_export_inspection_result_check_test;
#[path = "contract_wave11_inspection_stats_test.rs"]
mod contract_wave11_inspection_stats_test;
#[path = "contract_wave11_major_customer_second_level_reachable_test.rs"]
mod contract_wave11_major_customer_second_level_reachable_test;
#[path = "contract_wave11_optional_json_body_test.rs"]
mod contract_wave11_optional_json_body_test;
#[path = "contract_wave11_order_return_approval_test.rs"]
mod contract_wave11_order_return_approval_test;
#[path = "contract_wave11_pagination_one_based_test.rs"]
mod contract_wave11_pagination_one_based_test;
#[path = "contract_wave11_pii_reveal_test.rs"]
mod contract_wave11_pii_reveal_test;
#[path = "contract_wave11_po_so_reason_readback_test.rs"]
mod contract_wave11_po_so_reason_readback_test;
#[path = "contract_wave11_price_reject_test.rs"]
mod contract_wave11_price_reject_test;
#[path = "contract_wave11_quotation_reason_readback_test.rs"]
mod contract_wave11_quotation_reason_readback_test;
#[path = "contract_wave11_rbac_key_derivation_test.rs"]
mod contract_wave11_rbac_key_derivation_test;
#[path = "contract_wave11_rfm_score_shape_test.rs"]
mod contract_wave11_rfm_score_shape_test;
#[path = "contract_wave11_role_code_parser_shape_lock_test.rs"]
mod contract_wave11_role_code_parser_shape_lock_test;
#[path = "contract_wave11_sales_analysis_period_contract_test.rs"]
mod contract_wave11_sales_analysis_period_contract_test;
#[path = "contract_wave11_sku_mapping_import_file_test.rs"]
mod contract_wave11_sku_mapping_import_file_test;
#[path = "contract_wave11_so_approve_reason_atomicity_test.rs"]
mod contract_wave11_so_approve_reason_atomicity_test;
