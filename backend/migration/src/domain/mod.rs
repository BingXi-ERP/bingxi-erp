//! 迁移域分组
//!
//! 按业务域组织，每个域 1 个聚合迁移文件：
//! - system: 核心表（用户/角色/部门/产品/供应商/客户/库存/财务基础）+ 修复
//! - business: 业务表（生产/采购/库存扩展/销售/财务扩展/BPM/通知/报表）
//! - sales_crm: 销售报价/CRM/色价
//! - production: 生产/质量/委外/事件/failover
//! - finance: 合规/权限/RLS/色卡/坏账/8D
//! - v15: V15 各期扩展（core 与 extensions 与 final 等合并）
//! - rls_dept: RLS dept 数据范围语义扩展（5 表冗余 department_id + 触发器 + 策略重写）
//! - crm_lead_claim_record: crm_lead 领取事件列（last_claimed_at/by，公海保护期与每日计数的唯一可靠判据）
//! - crm_vocab_check: CRM 状态词表 DB CHECK 约束（crm_lead/crm_opportunity，依赖 business 建表）
//! - price_vocab_check: 价格状态词表 DB CHECK 约束（sales_prices/purchase_prices，依赖 business
//!   建表与 v15 的默认值收敛/'ACTIVE' 回填）
//! - price_fk: 价格两表引用列外键（依赖 system 的 products/customers/suppliers 建表；有孤儿行
//!   时守卫 RAISE EXCEPTION 中止，不在迁移内洗数据）
//! - export_inspection_vocab_check: 出口商检结论词表 DB CHECK 约束（export_inspection.result，
//!   依赖 `migration/src/domain/v15/` 建表，排链尾满足"建表先于 CHECK"原则，全新库与存量库均不违反 CHECK）
//! - ddl_nullability_tighten: 模型非 Option 而列可空的落差收紧（订单金额/色号、标志与主数据
//!   状态、权重与出站开关三组，注册全链尾，角色/建表域均早于它）
//! - dye_recipe_reject: 染色配方拒绝通道（chk_dye_recipe_status 同约束名扩 rejected +
//!   rejected_reason 专列，必须排全链尾：v15 域尾重建四值 CHECK，早于它执行会被覆盖回窄集）
//! - polymorphic_bill_id_widen: 把八列多态单据 ID（各表 `source_bill_id` / `business_id`，
//!   模型均为 i64）从 INTEGER 统一放宽为 BIGINT，使按 i64 绑定时与列宽一致；置于链尾为新的
//!   顶层条目，复用库上也必然执行，幂等可重放
//! - print_subsystem: 打印子系统建表（print_templates 模板主数据 + print_tasks 任务台账，
//!   任务表外键引用模板表；置于链尾为新的顶层条目，复用库上也必然执行）
//! - company_profile: 公司档案单例表（company_profile，id 恒 1 的抬头主数据，建表即播种；
//!   置于链尾为新的顶层条目，复用库上也必然执行）
//! - bulk_color_item_link: 批色记录挂销售订单明细行（bulk_color_approval 补可空列
//!   sales_order_item_id 外键 + 检索索引；置于链尾为新的顶层条目，复用库上也必然执行）
//! - role_conflicts_drop_production_sod: 撤掉 role_conflicts 里 2 对内置「生产↔质量」SoD
//!   默认（一人多岗为纺织厂常态），财务钱账分管 6 对保持内置默认；按精确三元组删除并
//!   在删除前后各做一次财务 6 对在场自检；置于链尾为新的顶层条目，复用库上也必然执行
//!   （并入已应用的 finance 域会在复用库上被整体跳过，删种永不生效）
//! - fulfillment_source_and_po_origin: 流转链地基两列（sales_order_items 补可空链来源列
//!   fulfillment_source 带三值 CHECK + purchase_orders 补可空转采来源销售订单列
//!   source_sales_order_id 外键与检索索引；置于链尾为新的顶层条目，复用库上也必然执行）
//! - finance_resource_rename: 财务域权限资源键改名波（role_permissions.resource_type 旧 URL 段名
//!   逐对改写到随域改名新资源名，唯一索引冲突预检 + 一对多按裸值无法判域的失败可见闸门；
//!   置于链尾为新的顶层条目，复用库上也必然执行）
//! - bpm_approver_grant: BPM 审批岗补授（sales_manager / purchase_manager / production_manager
//!   各六枚派生键）的存量库通道——按 roles.code 反查 id、ON CONFLICT 用真实唯一索引的列集合
//!   保证幂等，逐键打印实写行数与跳过成因，同键显式拒绝行只点名不覆盖；置于链尾为新的顶层
//!   条目，复用库上也必然执行
//! - system_admin_bpm_config_grant: 系统管理岗补授 BPM 流程配置读面（bpm-definitions 与
//!   bpm-templates 各一枚 read 键）的存量库通道——同一套按码反查、幂等补授与逐键打印口径；
//!   置于链尾为新的顶层条目，复用库上也必然执行
//! - ap_family_grant: 应付族授权面补授（finance_manager 的审核与报表面 11 枚、accountant 的
//!   制单与记账面 13 枚）的存量库通道——同一套按码反查、幂等补授与逐键打印口径，回退按
//!   角色码与键的三元组配对收窄；置于链尾为新的顶层条目，复用库上也必然执行
//! - purchase_greige_read_grant: 采购两岗补授 greige-fabrics 只读键的存量库通道——原嵌在
//!   business 域 up 链尾，复用库上被整域跳过，升为顶层条目后必然执行；回退只按本域角色码
//!   回收该键，不动 m0097 授给生产与仓储岗的同名键
//! - customer_credit_name_backfill: 客户信用评级冗余列 customer_name 的存量回填通道——按
//!   customer_id 关联 customers 取真名写入，取不到真名的行保持 NULL 并点名计数（拒绝造名）；
//!   备份将被改写的行 的原值以支持精确回退；置于链尾为新的顶层条目，复用库上也必然执行
//! - customer_credit_remark_column: 客户信用评级备注兑现为真列（customer_credit_ratings 补
//!   可空列 remark VARCHAR(500)，宽度与请求 DTO 的字段校验同值）；加列前先查
//!   information_schema 走已存在则跳过的幂等路径并打印两条路径；置于链尾为新的顶层条目，
//!   复用库上也必然执行
//! - customer_credit_family_grant: 客户信用族动作键补授财务两岗（finance_manager 五枚
//!   read、create、update、delete、release，accountant 三枚 read、create、update）的存量库
//!   通道——同一套按 roles.code 反查 id、ON CONFLICT 用真实唯一索引列集合保证幂等、逐键打印
//!   实写行数与跳过成因、同键显式拒绝行只点名不覆盖；down 按三元组配对且只删 allowed=true 行；
//!   依赖 domain/v15 建的 uq_role_permissions_role_resource_action 唯一索引，置于链尾为新的
//!   顶层条目，复用库上也必然执行
//! - customers_nullable_columns_norm: customers 的 status/payment_terms 两列可空无默认 →
//!   回填成文缺省（'active' / 30）+ SET DEFAULT + SET NOT NULL，与模型非 Option 对齐；
//!   置于链尾为新的顶层条目，复用库上也必然执行（并入已应用的 system 域会被台账跳过）
//! - contract_template_schema: 合同模板体系数据地基域。四张新表加两侧合同主表补列，
//!   一支域文件一份词表常量，条款正文不在本域写入。contract_templates 承载模板版本与
//!   「同一类别同一立场只允许一版启用」的部分唯一 ACTIVE 门；clause_library 是一枚条款码
//!   一枚可复用正文的条款库；contract_template_clauses 是模板下的条款项，条款库引用与
//!   模板内正文二选一，带顺序、必填标记、条件出条款标记与逐条法务复核位；contract_clauses
//!   是签约时固化的条款快照，存固化当时的正文原文、标题、顺序、来源模板与模板版本号，
//!   模板改版不回溯改写已固化行（合同实例只存 template_id 不足以回答当时签的是哪一版哪一条）。
//!   两侧合同主表补出的条款、签署、印花税、内外销与含税列一律可空且不带默认，历史合同保持
//!   空值即「模板前签约，条款未固化」的判据，域内绝不 UPDATE 或 DELETE 业务数据。
//!   置于链尾为新的顶层条目，复用库上属 pending 必然执行；并入已应用的域会被台账整体跳过，
//!   四张表与补列全部缺席。台账名取域名 m_contract_template_schema
//! - m0104_add_document_no_partial_unique_four_tables: 单据号四列（production_recipe.recipe_no /
//!   production_recipe_addition.addition_no / process_wage_rate.rate_no / wage_record.record_no）
//!   补活跃行部分唯一索引（谓词与读路径判重同源 is_deleted = false），先于服务侧取号-插入
//!   同事务改造的 DB 先决约束；存量重复 fail-visible 中止不洗数据，down 显式 DROP INDEX；
//!   四表均由 v15 域建表，置于链尾为新的顶层条目（链尾执行时表必然已存在，无跨域尾调问题；
//!   并入已应用域会被台账整体跳过，复用库永不生效），复用库上也必然执行

//! - sales_contract_source_order: 销售合同与合同明细补 source_order_id 与
//!   source_order_item_id 两条溯源列（外键随源单删除置空），明细行另补折扣率与折扣额与税率
//!   与税额四列和行级色号列，两表各补一条检索索引；新增列一律可空且不带默认，历史合同保持
//!   空值即「非订单转来」的判据，域内绝不 UPDATE 或 DELETE 业务数据。置于链尾为新的顶层
//!   条目，台账名取域名 m_sales_contract_source_order
//! - contract_clause_snapshot_provenance: 合同条款快照来源指针独立域。给 contract_clauses 追加
//!   一列可空无默认的 template_clause_id INTEGER，记录固化当时引用的模板条款项行主键，
//!   供详情腿单义回查必填标记。为什么另立独立域 该列本可塞进 contract_template_schema 域尾，
//!   但后者已在复用测试库上入账，域内新增子迁移在复用库上永不重放，只有让本域名处于 pending
//!   才能被 migrate run 拾起。up 与 down 互逆（加一列撤一列），绝不 UPDATE、不回填、不建外键、
//!   不建索引，历史快照行留空即「无溯源指针」，读侧对空指针走 (模板, 条款码) 唯一行回落，
//!   多义如实给空值不伪造。台账名取域名 m_contract_clause_snapshot_provenance，
//!   挂在链尾 contract_template_schema 之后
//! - print_template_default_slot: 打印模板默认位库侧唯一门域。给 print_templates 按单据
//!   类型 doc_type 建"启用且默认至多一行"的部分唯一索引 uq_print_template_active_default，
//!   谓词三条件与出件解析过滤逐字符同源；存量违例只读探测 fail-visible 中止，不 UPDATE
//!   不 DELETE 洗数据；并更正 is_default 列注释，如实描述互斥域是 doc_type 而非 module。
//!   置于链尾为新的顶层条目，复用库上属 pending 必然执行；并入已应用的 print_subsystem 域
//!   会被台账整体跳过，索引与注释更正永不落地。台账名取域名 m_print_template_default_slot
//! - textile_safety: 纺织品安全合规域三支同域迁移（m0110 建八张表、m0111 词表 CHECK 收口、
//!   m0112 GB 18401 与 GB 31701 限值矩阵与出口要求播种）；新建顶层域，与既有七张检验表零
//!   交集，仅外键只读关联 products（依赖 system 建表，置于链尾为新的顶层条目）
//! - purchase_inspection_result_check: purchase_inspection.inspection_result 值域收口两支
//!   同域迁移（m0113a 严格只读逐值点名、m0113b 守卫后施加 CHECK），词表权威在
//!   models::status::purchase_inventory::purchase_inspection_result；置于链尾为新的顶层条目
//! - export_approval_lifecycle: 导出审批令牌生命周期改造域（export_approval_request 补
//!   BPM 关联/令牌哈希化/重试窗口列 + status CHECK 扩 consumed、exhausted；本域只改
//!   schema，export_approval 流程定义行由 services/bpm_definition_seed.rs 出厂种子登记；
//!   依赖 system 建的 bpm_process_instance、v15 建的 export_approval_request 与
//!   download_token 等既有列，故必须排全链尾为新的顶层条目，复用库上也必然执行）
//! - wechat_mp_binding: 用户与微信公众号 openid 绑定关系表（user_wechat_mp_binding，user_id
//!   外键引用 system 域建的 users 并级联回收、openid 具名唯一索引固化一个 openid 只绑一个用户；
//!   域内不播种数据行，users 的初始用户由 init 写入且晚于 migrate；置于链尾为新的顶层条目，
//!   复用库上也必然执行）

pub mod system;
pub mod system_number_rules;
pub mod business;
pub mod sales_crm;
pub mod production;
pub mod finance;
pub mod v15;
pub mod rls_dept;
pub mod rls_dept_user_sync;
pub mod rls_mode;
pub mod crm_lead_claim_record;
pub mod crm_vocab_check;
pub mod price_vocab_check;
pub mod price_vocab_extend;
pub mod price_fk;
pub mod export_inspection_vocab_check;
pub mod dye_recipe_reject;
pub mod ddl_nullability_tighten;
pub mod polymorphic_bill_id_widen;
pub mod print_subsystem;
pub mod company_profile;
pub mod bulk_color_item_link;
pub mod role_conflicts_drop_production_sod;
pub mod fulfillment_source_and_po_origin;
pub mod finance_resource_rename;
pub mod bpm_approver_grant;
pub mod system_admin_bpm_config_grant;
pub mod ap_input_tax_subject;
pub mod ap_family_grant;
pub mod purchase_greige_read_grant;
pub mod role_alias_withdrawal;
pub mod role_consolidation;
pub mod customer_credit_name_backfill;
pub mod customer_credit_remark_column;
pub mod customer_credit_family_grant;
pub mod customers_nullable_columns_norm;
pub mod status_vocab_check;
pub mod wage_energy_vocab_check;
pub mod contract_template_schema;
pub mod m0104_add_document_no_partial_unique_four_tables;
pub mod sales_contract_source_order;
// 产品主档规格扩展列。独立顶层域，理由见域头（并入 business 域会在复用库被整体跳过）。
pub mod product_spec_extension_columns;
// 产品主档规格扩展列的词表收口域，晚于上一域（先加列，再点名，再收口）。
pub mod product_vocab_check;
// 产品每卷米数列探测式下线域，晚于代码面下线（先改代码摘除读写，再收列形态）。
pub mod product_roll_column_drop;
// 合同条款快照来源指针域。独立顶层域，理由见域头（域内新增子迁移在复用库永不重放）。
pub mod contract_clause_snapshot_provenance;
pub mod print_template_default_slot;
pub mod textile_safety;
pub mod purchase_inspection_result_check;
pub mod export_approval_lifecycle;
// 产品等级列的词表收口域。独立顶层域，理由见域头（并入已应用域会被台账整体跳过）。
pub mod product_grade_vocab_check;
// 仓储两岗补授扫码入库细键的存量库通道。独立顶层域，理由与 purchase_greige_read_grant 一致
// （并入已应用域会在复用库被整体跳过，补授永不执行）。
pub mod scan_receipt_grant;
// HTTP 请求级幂等去重域：建 http_request_dedupe 表，链尾独立域（不给 user_id 加外键，
// users 表不由迁移创建；独立域才能在复用库上落到 pending 段必然执行）。
// （并入已应用域会在复用库被整体跳过，建门语句永不执行）。
pub mod audit_append_only_guard;
// 库存匹冗余库存状态列探测式下线域，同上一条口径：晚于代码面摘除读写，先改代码再收列形态。
pub mod piece_inventory_status_drop;
// 库存批次只读补授域（存量库通道），链尾独立域
pub mod readonly_batches_grant;
pub mod dashboard_notifications_grant;
pub mod sales_order_currency;
// 库存匹米数列扩位域：把 length 列型对齐收回数量的计量口径，链尾独立域（建表与加列均早于本域）。
pub mod piece_length_scale_widen;
// 报价超折扣审批门数据地基域（单行阈值配置表 + 报价主表提交人列）。独立顶层域，理由见域头
// （并入已应用域会在复用库被整体跳过，建表与加列永不落地）。
pub mod quotation_discount_gate;
// 报价超折扣阈值配置面补授键的存量库通道。独立顶层域，与 scan_receipt_grant 同口径；
// 必须晚于 quotation_discount_gate（补授的判权键对应那两个读写端点所在的配置面）。
pub mod quotation_discount_config_grant;
// 运单多态订单列遗留单表外键下线域：order_id 指向哪张表由 order_type 决定，只指 sales_orders
// 的旧外键拒绝采购单关联写入；链尾独立域（并入已应用域会被台账整体跳过，DROP 永不执行）。
pub mod logistics_waybill_order_fk_drop;
// 审计日志补定位列（终端类型 操作页面 单据编号 变更原因 风险标记）与追溯索引，链尾独立域
pub mod m0126_add_audit_terminal_context_columns;
// 流转卡投纱明细建表域：为完工扣料换源提供落库表，链尾独立域（production_flow_card 与 products 建表均早于本域）。
pub mod flow_card_material_input;
// BOM/MRP 表下线域：DROP boms/bom_items/mrp_results 三表，链尾独立域（三表由 business 域先建；
// 并入已应用域会被台账整体跳过、DROP 永不执行）。
pub mod bom_mrp_table_drop;
// BOM/MRP 撤权域：撤销 boms 与 mrp 两枚资源的全岗位历史授权，链尾独立域（与初始化矩阵的
// 同源摘除为跨写点依赖；roles 与 role_permissions 及权限唯一索引均早于本域）。
pub mod bom_mrp_permission_withdrawal;
// HTTP 请求级幂等去重域：建 http_request_dedupe 表，链尾独立域（不给 user_id 加外键，
// users 表不由迁移创建；独立域才能在复用库上落到 pending 段必然执行）。
pub mod http_idempotency_guard;
// 用户与公众号 openid 绑定关系表。独立顶层域，理由见域头（并入已应用域会在复用库被整体跳过）。
pub mod wechat_mp_binding;
// 公众号通知失败重试队列表。独立顶层域,理由同绑定域（并入已应用域会在复用库被整体跳过）。
pub mod wechat_mp_notification_outbox;
pub mod delivery_signoff;
// 业务模式 mode_code 唯一约束顶层域（存量库加索引，防并发重复）
pub mod business_mode_unique;
// 列表模糊查询加速域：like 过滤高频列补 pg_trgm GIN 索引，链尾独立域（并入已应用域会被台账整体跳过）。
pub mod like_acceleration;
// 凭证来源单据对账索引域：vouchers(source_type, source_bill_id) 复合索引，链尾独立域。
pub mod voucher_source_index;
pub mod business_trace_bill_index;
pub mod business_trace_five_dim_ext;
// 周期任务执行可观测域：scheduler_job_runs 执行历史表，链尾独立域（并入已应用域会被台账整体跳过）。
pub mod scheduler_observability;
// 小程序客户门户绑定域：users.customer_id 归属列，链尾独立域（并入已应用域会被台账整体跳过）。
pub mod customer_portal_binding;
// 批色库存联动失败持久化待补标记域：bulk_color_approval 补两列布尔标记，链尾独立域（存量复用库上属 pending 必然执行）。
pub mod bulk_color_stock_sync_pending;
// 调样单实体数据地基域：sample_dispatch_orders/sample_dispatch_items 两表，链尾独立域
// （并入已应用域会被台账整体跳过，建表永不执行）。
pub mod sample_dispatch;
// 批色 ΔE 判定等级域：bulk_color_approval 补 high_light_sensitive 与 delta_e_result 两列，
// 链尾独立域（存量复用库上属 pending 必然执行）。
pub mod bulk_color_delta_e_level;
// 验布修边实测列域：fabric_inspection_record 补 edge_trim_length/edge_trim_weight，链尾独立域。
pub mod fabric_inspection_edge_trim;
// 质量标准允差配置域：quality_standards 补允差来源/检测方法与三项允差列，链尾独立域
// （存量复用库上属 pending 必然执行）。
pub mod quality_standard_tolerance;
// BI 利润字段读权限存量补授域：成本、利润、毛利率仅主管、财务与数据分析岗默认可读。
pub mod bi_profit_field_grant;
// 微信小程序身份绑定表。独立顶层域，复用库上也会执行。
pub mod miniapp_identity;
// 小程序身份绑定表下线域（产品下线：只保留手机端与 Web 端）。链尾独立域：
// 并入 miniapp_identity 所在域在复用库上会因台账已记账被整体跳过。
pub mod miniapp_identity_drop;
// TOCTOU 生产域状态列词表 CHECK 收口（dye_batch_rework/chemical_requisition/outsourcing_order）。
pub mod toctou_vocab_check;
// 财务域凭证建审分离（会计制单、财务经理复核记账）。链尾独立域，避免角色收窄在复用库上被整体跳过。
pub mod finance_voucher_sod;
// 人事域职责分离（hr_manager 只读监督+工资审批，执行建改删归 hr_specialist）。链尾独立域，
// 与 role_consolidation 分开：角色收窄必须在新顶层域，否则在复用库上因台账已记账被整体跳过。
pub mod hr_roles_sod;
// operator 职责面收窄（回收 reports:read，避免经财务粗域展开打开财务壳页）。链尾独立域，
// 与其它收窄域分开：并入已应用域在复用库上会被整体跳过。
pub mod operator_scope_narrow;
// 已取消应付发票存量 unpaid_amount 清零（BUG-008）。链尾独立域：并入 ap_invoice 所在
// business 域在复用库上会因台账已记账被整体跳过。
pub mod ap_cancelled_unpaid_reset;
// 供应商启用状态两列归一（NULL 回填 + 成文缺省落 DEFAULT）。链尾独立域：并入 suppliers
// 所在 finance 域在复用库上会因台账已记账被整体跳过。
pub mod supplier_status_default;
// 生产订单提交人列域（自审拦截），链尾独立域
pub mod production_submitted_by;
pub mod sales_delivery_currency;
// BPM 首节点岗位或签存量同步（销售/生产流程定义），链尾独立域
pub mod bpm_assignee_sync;
pub mod ar_invoice_currency;
// 八角色权限矩阵存量库对齐（补差集键、收 production-orders 通配），链尾独立域
pub mod role_permission_matrix;
pub mod voucher_currency;
// 供应商编码 9 位化（SUP+6位流水，存量重写+规则注册），链尾独立域：suppliers 所在
// finance 域在复用库上已记账，并入会被整体跳过。
pub mod supplier_code_nine_digit;
// 客户类型八类词表替换+编码 9 位化（存量重写+CHECK 替换+规则注册），链尾独立域：
// customers 所在 business 域在复用库上已记账，并入会被整体跳过。
pub mod customer_type_eight_class;
// 报价明细重量计价（实际称重 + 计价重量快照两列），链尾独立域
pub mod quotation_weight_pricing;
// 销售订单明细重量计价（计价重量快照列），链尾独立域
pub mod sales_order_item_weight_pricing;
pub mod payment_methods_admin;
pub mod units_admin;
pub mod email_templates_default_seed;
// 采购合同产品明细（重量计价快照），链尾独立域
pub mod purchase_contract_items;
// 内置纺织常用质量标准种子（美标四分/十分制、针织外观与内在、机织外观、色牢度）
pub mod quality_standards_seed;
// 客户信用额度财务审批请求表
pub mod customer_credit_approval;
// 客户预收款入账表
pub mod customer_prepayments;
// C4 权限越权收口（hr/operator 超额授权撤回），链尾独立域：
// role_permissions 所在 system 域与 role_permission_matrix 域在复用库上已记账，并入会被整体跳过。
pub mod role_permission_scope_c4;
// 不合格品台账补缸号列并回填
pub mod unqualified_dye_lot;
// 人事合规页授权补齐（hr/gm 三模块只读），链尾独立域
pub mod hr_compliance_grant;
// 坏账核销审批授权补齐（finance/gm 审批/驳回），链尾独立域
pub mod bad_debt_grant;
// 用户管理控制台授权补齐（gm 公司档案只读），链尾独立域
pub mod user_console_grant;
// 岗位本职 403 授权补齐（gm 安全日志/统计、cashier 科目树、finance 财务总览卡、
// quality_safety 8D/导出审批只读），链尾独立域
pub mod role_grants_403;
