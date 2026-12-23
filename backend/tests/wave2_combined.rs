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

#[path = "contract_wave2_after_sales_create_test.rs"]
mod contract_wave2_after_sales_create_test;
#[path = "contract_wave2_contract_no_and_remark_test.rs"]
mod contract_wave2_contract_no_and_remark_test;
#[path = "contract_wave2_document_no_parity_test.rs"]
mod contract_wave2_document_no_parity_test;
#[path = "contract_wave2_dye_number_generation_test.rs"]
mod contract_wave2_dye_number_generation_test;
#[path = "contract_wave2_explicit_null_clear_test.rs"]
mod contract_wave2_explicit_null_clear_test;
#[path = "contract_wave2_incoterms_refund_scope_test.rs"]
mod contract_wave2_incoterms_refund_scope_test;
#[path = "contract_wave2_po_item_update_fields_test.rs"]
mod contract_wave2_po_item_update_fields_test;
#[path = "contract_wave2_prod_quality_outsourcing_dye_test.rs"]
mod contract_wave2_prod_quality_outsourcing_dye_test;
#[path = "contract_wave2_production_progress_gate_test.rs"]
mod contract_wave2_production_progress_gate_test;
#[path = "contract_wave2_qualification_expiry_gate_test.rs"]
mod contract_wave2_qualification_expiry_gate_test;
#[path = "contract_wave2_quality_issue_path_authority_test.rs"]
mod contract_wave2_quality_issue_path_authority_test;
#[path = "contract_wave2_reservation_error_mapping_test.rs"]
mod contract_wave2_reservation_error_mapping_test;
#[path = "contract_wave2_stock_direct_create_fabric_trace_test.rs"]
mod contract_wave2_stock_direct_create_fabric_trace_test;
#[path = "contract_wave2_stock_version_roundtrip_test.rs"]
mod contract_wave2_stock_version_roundtrip_test;
#[path = "contract_wave2_supplier_qualification_attachment_test.rs"]
mod contract_wave2_supplier_qualification_attachment_test;
