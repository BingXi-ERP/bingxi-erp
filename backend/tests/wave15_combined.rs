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

#[path = "contract_wave15_ap_delete_cascade_ar_remark_columns_test.rs"]
mod contract_wave15_ap_delete_cascade_ar_remark_columns_test;
#[path = "contract_wave15_crm_opportunity_won_amount_migration_test.rs"]
mod contract_wave15_crm_opportunity_won_amount_migration_test;
#[path = "contract_wave15_crm_rfm_segments_batch_test.rs"]
mod contract_wave15_crm_rfm_segments_batch_test;
#[path = "contract_wave15_fixed_asset_update_persistence_test.rs"]
mod contract_wave15_fixed_asset_update_persistence_test;
#[path = "contract_wave15_inspection_order_id_derivation_test.rs"]
mod contract_wave15_inspection_order_id_derivation_test;
#[path = "contract_wave15_route_whitelist_full_coverage_test.rs"]
mod contract_wave15_route_whitelist_full_coverage_test;
#[path = "contract_wave15_sku_mapping_import_key_test.rs"]
mod contract_wave15_sku_mapping_import_key_test;
