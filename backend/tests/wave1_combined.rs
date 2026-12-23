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

#[path = "contract_wave1_ap_payment_request_items_test.rs"]
mod contract_wave1_ap_payment_request_items_test;
#[path = "contract_wave1_ar_list_paginated_shape_test.rs"]
mod contract_wave1_ar_list_paginated_shape_test;
#[path = "contract_wave1_ar_payment_error_mapping_test.rs"]
mod contract_wave1_ar_payment_error_mapping_test;
#[path = "contract_wave1_crm_lead_delete_reference_test.rs"]
mod contract_wave1_crm_lead_delete_reference_test;
#[path = "contract_wave1_data_scope_idor_test.rs"]
mod contract_wave1_data_scope_idor_test;
#[path = "contract_wave1_purchase_return_dimensions_test.rs"]
mod contract_wave1_purchase_return_dimensions_test;
#[path = "contract_wave1_transfer_dims_missing_dye_lot_test.rs"]
mod contract_wave1_transfer_dims_missing_dye_lot_test;
