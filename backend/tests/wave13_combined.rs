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

#[path = "contract_wave13_dept_scope_member_set_test.rs"]
mod contract_wave13_dept_scope_member_set_test;
#[path = "contract_wave13_flow_gates_batch_test.rs"]
mod contract_wave13_flow_gates_batch_test;
#[path = "contract_wave13_list_scope_pushdown_test.rs"]
mod contract_wave13_list_scope_pushdown_test;
#[path = "contract_wave13_quotation_guide_price_preview_test.rs"]
mod contract_wave13_quotation_guide_price_preview_test;
