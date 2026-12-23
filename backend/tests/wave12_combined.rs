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

#[path = "contract_wave12_bca_flow_gates_test.rs"]
mod contract_wave12_bca_flow_gates_test;
#[path = "contract_wave12_boms_read_production_role_test.rs"]
mod contract_wave12_boms_read_production_role_test;
#[path = "contract_wave12_bulk_color_and_ar_owner_scope_test.rs"]
mod contract_wave12_bulk_color_and_ar_owner_scope_test;
#[path = "contract_wave12_crm_child_resource_owner_scope_test.rs"]
mod contract_wave12_crm_child_resource_owner_scope_test;
#[path = "contract_wave12_custom_order_owner_scope_test.rs"]
mod contract_wave12_custom_order_owner_scope_test;
#[path = "contract_wave12_custom_order_process_gates_test.rs"]
mod contract_wave12_custom_order_process_gates_test;
#[path = "contract_wave12_greige_recipe_gates_test.rs"]
mod contract_wave12_greige_recipe_gates_test;
#[path = "contract_wave12_lab_dip_and_share_owner_scope_test.rs"]
mod contract_wave12_lab_dip_and_share_owner_scope_test;
#[path = "contract_wave12_member_scope_single_row_gates_test.rs"]
mod contract_wave12_member_scope_single_row_gates_test;
#[path = "contract_wave12_opportunity_competitor_owner_scope_test.rs"]
mod contract_wave12_opportunity_competitor_owner_scope_test;
#[path = "contract_wave12_purchase_receipt_action_keys_test.rs"]
mod contract_wave12_purchase_receipt_action_keys_test;
#[path = "contract_wave12_purchase_receipt_confirm_gate_live_test.rs"]
mod contract_wave12_purchase_receipt_confirm_gate_live_test;
#[path = "contract_wave12_quotation_owner_scope_test.rs"]
mod contract_wave12_quotation_owner_scope_test;
#[path = "contract_wave12_sales_purchase_child_lines_owner_scope_test.rs"]
mod contract_wave12_sales_purchase_child_lines_owner_scope_test;
#[path = "contract_wave12_voucher_period_truth_gates_test.rs"]
mod contract_wave12_voucher_period_truth_gates_test;
