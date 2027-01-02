//! 数据库迁移模块
//!
//! 按业务域聚合，每个域 1 个注册项（域内可含多条子迁移，台账只记域名）：
//! system → business → sales_crm → production → finance → v15 → rls_dept
//!   → rls_dept_user_sync → crm_lead_claim_record → crm_vocab_check → price_vocab_check
//!   → price_vocab_extend → price_fk → export_inspection_vocab_check → dye_recipe_reject
//!   → ddl_nullability_tighten → polymorphic_bill_id_widen → print_subsystem
//!   → company_profile → bulk_color_item_link → role_conflicts_drop_production_sod
//!   → fulfillment_source_and_po_origin → finance_resource_rename → bpm_approver_grant
//!   → system_admin_bpm_config_grant
//!   → ap_family_grant
//!   → purchase_greige_read_grant
//!   → customer_credit_name_backfill → customer_credit_remark_column
//!   → customer_credit_family_grant
//!   → system_admin_bpm_config_grant → ap_input_tax_subject
//!   → customers_nullable_columns_norm
//!   → status_vocab_check → wage_energy_vocab_check → contract_template_schema
//!   → m0104_add_document_no_partial_unique_four_tables
//!   → sales_contract_source_order
//!   → product_spec_extension_columns → product_vocab_check → product_roll_column_drop
//!   → contract_clause_snapshot_provenance → print_template_default_slot
//!   → textile_safety → purchase_inspection_result_check → export_approval_lifecycle
//!   → product_grade_vocab_check
//!   → scan_receipt_grant
//!   → piece_inventory_status_drop
//!   → piece_length_scale_widen
//!   → quotation_discount_gate
//!   → quotation_discount_config_grant
//!   → flow_card_material_input
//!   → bom_mrp_table_drop
//!   → bom_mrp_permission_withdrawal
//!   → http_idempotency_guard
//!   → wechat_mp_binding
//!   → supplier_status_default
//!   → miniapp_identity_drop
//!
//! 迁移名: m_system_domain / m_business_domain / m_sales_crm_domain /
//!         m_production_domain / m_finance_domain / m_v15_domain / m_rls_dept_domain /
//!         m_rls_dept_user_sync / m_crm_lead_claim_record / m_crm_vocab_check
//!         / m_price_vocab_check / m0080_extend_price_status_check_rejected / m_price_fk
//!         / m_export_inspection_vocab_check / m0091_widen_dye_recipe_status_for_reject
//!         / m_ddl_nullability_tighten / m_polymorphic_bill_id_widen_ar_invoice_txn / m_print_subsystem
//!         / m_company_profile
//!         / m_bulk_color_item_link
//!         / m_role_conflicts_drop_production_sod
//!         / m_fulfillment_source_and_po_origin
//!         / m_finance_resource_rename / m_bpm_approver_grant / m_system_admin_bpm_config_grant
//!         / m_ap_family_grant
//!         / m_purchase_greige_read_grant
//!         / m_customer_credit_name_backfill / m_customer_credit_remark_column
//!         / m_customer_credit_family_grant
//!         其后四枚链尾登记为 m_status_vocab_check 与 m_wage_energy_vocab_check
//!         与 m_contract_template_schema 与 m_print_template_default_slot
//!（单文件域的台账名取文件名段，故 dye_recipe_reject 域登记为
//! `m0091_widen_dye_recipe_status_for_reject`；多文件域手写 `MigrationName`，台账记域名。）
//!
//! 顺序说明：
//! 1. system: 核心表（含 customers.owner_id/suppliers.created_by 补列）
//! 2. business: 业务表（依赖 system 的基础表；含 crm_lead/crm_opportunity 建表 m0013）
//! 3. sales_crm: 销售报价（依赖 business 的 product_color_prices）
//! 4. production: 生产/质量（依赖 business 的 custom_orders/process_nodes）
//! 5. finance: 合规/RLS（依赖 system 的 customers.owner_id/suppliers.created_by）
//! 6. v15: V15 各批次扩展
//! 7. rls_dept: RLS dept 语义扩展（依赖 finance 的 5 表 RLS 策略，重写为 dept 级）
//! 7.5 rls_dept_user_sync: users 换部门 → 同事务重算 5 表冗余 department_id
//!     （依赖 rls_dept 的补列/触发器，故紧随其后；含一次性存量回填与备份表精确回退）
//! 7.6 crm_lead_claim_record: crm_lead 领取事件列 last_claimed_at/last_claimed_by
//!     （依赖 business 建的 crm_lead；补列类迁移先于 CHECK 词表迁移收尾，故置于其前）
//! 8. crm_vocab_check: CRM 状态词表 CHECK（依赖 business 建的 crm_lead/crm_opportunity，
//!    排最后确保全部建表/回填类迁移（含 m0044 fix_fk_types）先行完成）
//! 9. price_vocab_check: 价格状态词表 CHECK（依赖 business 建表与 v15 的默认值收敛与
//!    'ACTIVE' 回填；排链尾满足"补列/回填先于 CHECK"原则，全新库与存量库均不违反 CHECK）
//! 9.5 price_vocab_extend: 价格状态词表扩 rejected 后按同约束名重建 CHECK
//!    （依赖 9 刚完成的默认值收敛与回填；施加前先点名词表外存量，非 0 即中止不造值）
//! 10. price_fk: 价格两表引用列外键（依赖 system 的 products/customers/suppliers；
//!    排在全部建表/回填之后，孤儿行存在时守卫中止而非静默删数据）
//! 11. dye_recipe_reject: 染色配方拒绝通道（chk_dye_recipe_status 同约束名扩 rejected +
//!    rejected_reason 专列；必须排全链尾——生效 CHECK 以本域为准，早于 v15 执行会被
//!    v15 域尾按同名约束重建的四值窄集覆盖回旧集）
//! 12. print_subsystem: 打印子系统建表（print_templates 模板主数据 + print_tasks 任务台账
//!    + print_targets 打印目标登记；print_tasks.template_id 外键引用 print_templates，域内
//!    先建模板再建任务，print_targets 与两表无外键依赖、域内末位追加；置于链尾为新的
//!    顶层条目，域名在复用库上属 pending 必然执行，不并入既有域以免被整体跳过）
//! 13. company_profile: 公司档案单例建表（company_profile，id 恒 1 的抬头主数据，建表即
//!    播种空名行；置于链尾为新的顶层条目，复用库上也必然执行；打印 letterhead 与
//!    公司档案端点都依赖此表存在）
//! 14. bulk_color_item_link: 批色记录挂销售订单明细行（bulk_color_approval 补可空列
//!    sales_order_item_id 外键指向 sales_order_items + 检索索引；置于链尾为新的顶层条目，
//!    复用库上属 pending 必然执行，依赖 v15 建的 bulk_color_approval 与 sales_order_items）
//! 15. role_conflicts_drop_production_sod: 撤掉 finance 域种下的 2 对内置「生产↔质量」
//!    SoD 互斥默认（production_manager↔qc_manager、dyeing_master↔quality_inspector），
//!    财务钱账分管 6 对保持内置默认；必须排在 finance 域（建表并播种 8 对）之后才能删到
//!    那些行，且必须是链尾新顶层条目——并入已应用的域在复用库上因台账已记账会被整体跳过，
//!    删种动作永不执行。up 按精确三元组逐对删除并在删除前后各数一次财务 6 对在场行数
//!    （不等即 RAISE EXCEPTION，误伤不静默）；互斥机制（表 / GET /roles/conflicts 端点 /
//!    user_service 写口校验）与 role_relations 的 inherit+mutual_exclusive 全套均不触碰。
//! 16. fulfillment_source_and_po_origin: 流转链地基两列（sales_order_items 补可空
//!    fulfillment_source TEXT 带三值 CHECK chk_sales_order_item_fulfillment_source，
//!    purchase_orders 补可空 source_sales_order_id INTEGER 外键指向 sales_orders + 检索索引；
//!    置于链尾为新的顶层条目，复用库上属 pending 必然执行，依赖 system 建的两表，
//!    两列均不回填存量行）
//! 17. finance_resource_rename: 财务域权限资源键改名波的存量库通道（role_permissions.
//!    resource_type 旧 URL 段名逐对改写到随域改名的新资源名；改名前按同 (role_id, action)
//!    做唯一索引冲突预检、一对多旧段设失败可见闸门待人工裁定；置于链尾为新的顶层条目）
//! 18. bpm_approver_grant: BPM 审批岗补授的存量库通道（按 roles.code 反查 id，为
//!    sales_manager/purchase_manager/production_manager 补授与 init 矩阵同源的六枚派生键；
//!    依赖 v15 建的 uq_role_permissions_role_resource_action 唯一索引，故必须排在其后的链尾，
//!    作为新的顶层条目，复用库上也必然执行）
//! 19. system_admin_bpm_config_grant: 系统管理岗补授 BPM 流程配置读面的存量库通道
//!    （按 roles.code 反查 id，为 system_admin 补授与 init 矩阵同源的 bpm-definitions 与
//!    bpm-templates 两枚 read 键；同样依赖 m_v15_domain 的唯一索引，置于链尾为新的顶层条目）
//! 20. ap_family_grant: 应付族授权面补授的存量库通道（按 roles.code 反查 id，为
//!    finance_manager 补授审核与报表面 11 枚、为 accountant 补授制单与记账面 13 枚，全部与
//!    init 矩阵逐字符同源；同样依赖 m_v15_domain 的唯一索引，置于链尾为新的顶层条目）
//! 21. purchase_greige_read_grant: 采购两岗补授 greige-fabrics:read 的存量库通道（与
//!    init 矩阵同源；原嵌在 business 域 up 链尾，复用库上随整域跳过而永不执行，故升为
//!    链尾顶层条目；roles/role_permissions 由 system 域先建，早于本域）
//!
//! 以下三域（客户信用族抢救域）追加在既有链尾之后，均满足三件事：已注册进本链、可重放、幂等。
//! 本支不主张自身为链尾末位——合并次序以先合者为尾，后合者须把各自域重挂在本三域之上；依赖
//! domain/v15 建的 uq_role_permissions_role_resource_action 唯一索引与 system、business 建的
//! customers、role_permissions、customer_credit_ratings 表，全部早于本三域：
//! - customer_credit_name_backfill: 客户信用评级冗余列 customer_name 的存量回填通道（按
//!   customer_id 关联 customers 取真名写入，取不到真名的行保持 NULL 并点名计数；备份将被改写的
//!   行的原值以支持精确回退）。
//! - customer_credit_remark_column: 客户信用评级备注兑现为真列（customer_credit_ratings 补可空
//!   列 remark VARCHAR(500)，与请求 DTO 的字段校验同宽；加列前先查 information_schema 走已存在
//!   则跳过的幂等路径）。
//! - customer_credit_family_grant: 客户信用族动作键补授财务两岗的存量库通道（按 roles.code 反查
//!   id，为 finance_manager 补授 read 与 create 与 update 与 delete 与 release 五枚、为
//!   accountant 补授 read 与 create 与 update 三枚，与 init 矩阵同源；ON CONFLICT 用真实唯一索引
//!   列集合保证幂等，逐键打印实写行数与跳过成因，同键显式拒绝行只点名不覆盖；down 只按三元组配对
//!   回收 allowed=true 的授权行，不抹人工显式拒绝行，也不碰 crm_manager 名下的通配授权行）。
//! 22. customers_nullable_columns_norm: customers 的 status/payment_terms 两列归一——
//!    system/finance 域当年以「可空、无默认」加列，而模型 `customer.rs` 声明非 Option，
//!    NULL 行整行解码失败；按既有同族收敛惯例（UPDATE 清 NULL → SET DEFAULT → SET NOT NULL，
//!    见 batch_no 与 owner_id/m0070）回填成文缺省（status 'active'，payment_terms 30，
//!    词表与默认值证据全量写在域文件头），置于链尾为新的顶层条目（并域会被台账跳过），
//!    依赖 system 建的两列，down 恢复可空无默认（数据无损论证见域文件头）
//! 23. status_vocab_check 与 wage_energy_vocab_check: 状态与取值域词表的 DB CHECK 收口两支
//! 24. contract_template_schema: 合同模板体系数据地基——contract_templates 模板主表（版本与
//!    同一类别同一立场只允许一版启用的部分唯一 ACTIVE 门）、clause_library 条款库（一枚条款码
//!    一枚可复用正文）、contract_template_clauses 模板条款项（条款库引用与模板内正文二选一，
//!    带顺序与必填标记与条件出条款标记与逐条法务复核位）、contract_clauses 签约条款快照
//!    （存固化当时的正文原文与模板版本号，模板改版不回溯改写已签合同），并给
//!    sales_contracts 与 purchase_contracts 补齐条款与签署与印花税与内外销与含税列，
//!    新增列一律可空且无默认，历史合同保持空值即「模板前签约，条款未固化」判据；
//!    域内全部形态为先探测后约束的失败可见写法，绝不 UPDATE 或 DELETE 业务数据。
//!    置于链尾为新的顶层条目（并入已应用的域会被台账整体跳过，四张表与补列全部缺席），
//!    依赖 system 与 business 与 v15 建好的两张合同主表，全部早于本域
//! 25. m0104_add_document_no_partial_unique_four_tables: 单据号四列活跃行部分唯一索引
//!    （production_recipe.recipe_no / production_recipe_addition.addition_no /
//!    process_wage_rate.rate_no / wage_record.record_no，形态照 m0068 部分唯一 +
//!    fail-visible 存量重复探测，谓词与读路径判重同源 is_deleted = false）——服务侧
//!    取号改「与插入同一事务」形态的 DB 先决约束，先补约束再收临界区；四表均由 v15 域
//!    建表（四表表定义见 v15 域），置于链尾为新的顶层条目：链尾晚于 v15 执行，
//!    表必然已存在、无跨域尾调问题，复用库上也必然执行（并入已应用域会被台账整体跳过）
//! 26. product_spec_extension_columns: 产品主档规格扩展列。products 加
//!    width_needle_included_cm 与 weight_tolerance 与 spandex_percent 与 usage 与
//!    safety_category，product_colors 加 color_fastness_grade，全部可空无默认。独立顶层域
//!    是因为并入 business 域会在复用库被台账整体跳过、补列全部缺席；两张表由 business 域
//!    先建，置于链尾必然晚于建表
//! 27. product_vocab_check: 上述扩展列的取值词表收口域，晚于加列域，形如先加列、再点名、
//!    再收约束；全部先探测后约束的失败可见写法，域内绝不 UPDATE 或 DELETE 业务数据
//! 28. product_roll_column_drop: 产品每卷米数列的探测式下线域，晚于代码面摘除读写
//!    （先改代码，再收列形态）；脏值存在时 RAISE EXCEPTION 点名中止不洗数据，
//!    down 只回空壳不回填历史值
//! 29. sales_contract_source_order: 销售合同与合同明细的两列溯源与四列行级金额与色号扩展
//!    （source_order_id 与 source_order_item_id 外键随源单删除置空，折扣率与折扣额与税率与
//!    税额四列和行级色号列，两表各一条检索索引）；新增列一律可空无默认，历史合同保持空值
//!    即「非订单转来」的判据，域内绝不 UPDATE 或 DELETE 业务数据；置于链尾为新的顶层条目，
//!    依赖 system 与 business 与 v15 建好的合同两表与销售订单两表，台账名取域名
//!    m_sales_contract_source_order
//! 30. contract_clause_snapshot_provenance: 合同条款快照来源指针独立域——给 contract_clauses
//!    追加一列可空无默认的 template_clause_id INTEGER，记录固化当时引用的模板条款项行主键，
//!    供详情腿单义回查必填标记；up 与 down 互逆（加一列撤一列），绝不 UPDATE、不回填、
//!    不建外键、不建索引，历史快照行留空即「无溯源指针」，读侧对空指针走 (模板, 条款码)
//!    唯一行回落，多义如实给空值不伪造。为什么另立独立域已在复用测试库上入账，
//!    域内新增子迁移在复用库上永不重放，只有让新域名处于 pending 才能被 migrate run 拾起；
//!    挂在链尾 contract_template_schema 之后，只依赖该域建的快照表
//! 31. print_template_default_slot: 打印模板默认位库侧唯一门——给 print_templates 按
//!    单据类型 doc_type 建"启用且默认至多一行"的部分唯一索引
//!    uq_print_template_active_default，索引谓词 WHERE is_default AND status='active'
//!    与出件解析 load_active_default_template 的三条件过滤逐字符同源（键 doc_type
//!    即解析查找键，写入侧建/改/设默认三处竞位清理同口径）；建索引前只读探测存量
//!    违例，命中即 RAISE EXCEPTION 点名中止，不 UPDATE 不 DELETE 洗数据，人工口径
//!    与解析同源保留每 doc_type id 最小一行；同支更正 is_default 列注释，如实描述
//!    互斥域是 doc_type 而非 module。置于链尾为新的顶层条目（并入已应用的
//!    print_subsystem 域会被台账跳过，索引与注释永不落地），依赖 print_subsystem 的
//!    m0098 建表，早于本域执行，down 撤索引并还原建表注释原文
//! 32. textile_safety: 纺织品安全合规域三支同域迁移（m0110 建八张表、m0111 取值列词表
//!    CHECK 收口、m0112 GB 18401 与 GB 31701 限值矩阵与出口市场要求播种，建表、CHECK、
//!    播种次序固定于域 mod.rs）。新建顶层域，与既有七张检验表零交集，送检单仅以
//!    product_id 外键只读关联 system 建的 products；置于链尾为新的顶层条目，复用库上
//!    属 pending 必然执行
//! 33. purchase_inspection_result_check: purchase_inspection.inspection_result 值域收口
//!    两支同域迁移（m0113a 严格只读逐值点名先于 m0113b 守卫施加 CHECK，口径照
//!    wage_energy_vocab_check 的 m0102 与 m0103 两段式），权威词表 models::status::
//!    purchase_inventory::purchase_inspection_result，NULL 为完成质检前合法初值，
//!    守卫拒绝不在迁移里 UPDATE 洗数据；置于链尾为新的顶层条目，晚于 business 建列
//! 34. export_approval_lifecycle: 导出审批令牌生命周期改造域（m0105）——给
//!    export_approval_request 幂等加 token_hash/token_fingerprint/token_viewed/retry_count/
//!    last_attempt_at/max_retries/token_consumed/token_consumed_at/bpm_instance_id 九列 +
//!    bpm_instance_id 外键指向 bpm_process_instance(ON DELETE SET NULL) + token_hash 部分唯一
//!    索引；status CHECK 以同约束名扩 consumed、exhausted 两终态。本域只改 schema，
//!    code=export_approval 的流程定义行不在迁移里登记，改由 services/bpm_definition_seed.rs 的
//!    出厂种子在初始化链路与启动链路写入 bpm_process_definition，因审批人锚点必须是已存在的
//!    admin 启用用户，而迁移执行时该用户尚未创建。迁移内绝不 UPDATE/DELETE 历史明文令牌，
//!    老行按 token_expires_at 自然过期、校验侧对 token_hash IS NULL 回退明文比对。依赖 system
//!    建的 bpm_process_instance 与 finance 建并 v15 扩展的
//!    export_approval_request 全部早于本域；置于全链尾为新的顶层条目，复用库上必然执行。
//! 35. scan_receipt_grant: 仓储两岗补授扫码入库细键的存量库通道（m0121）——按 roles.code
//!    反查 id，为 warehouse_keeper 与 warehouse_manager 幂等补授 scan-receipt:create，与
//!    init_service_ops/permission.rs 的矩阵授予面、init_service.rs::PERMISSION_RESOURCES 的
//!    资源名登记三通道逐字符同源（该细键由 `POST /api/v1/erp/scanner/scan-receipt` 的模块前缀
//!    下第四段派生，matches_permission 精确匹配，任何既有 inventory/pieces 授权都不覆盖它，
//!    缺授权行即除通配超管外全员 403）。只授 create，不授永不命中的 read/update/delete；
//!    NOT EXISTS 守卫使重跑等价，命中 0 角色以 NOTICE 点名不静默通过，down 只回收本域
//!    角色码的该行。依赖 system 建的 roles 与 role_permissions 早于本域；新建顶层域而不
//!    并入已应用域（复用库上整域跳过会让补授永不执行），置于链尾必然执行。
//! 36. piece_inventory_status_drop: 库存匹冗余库存状态列的探测式下线域（m0127），同 28 的
//!    先后口径；该列是真相列 status 的照抄副本且全仓零读取方，探测到非空且与 status 不等的
//!    行即 RAISE EXCEPTION 点名中止，不 UPDATE 不 DELETE，down 只回空壳不回填
//! 37. piece_length_scale_widen: 库存匹米数列扩位域（m0128）——inventory_piece.length 建表为
//!    DECIMAL(12,2)，production 域以 `ADD COLUMN IF NOT EXISTS "length" DECIMAL(18,4)` 意图对齐
//!    计量口径但对已存在列恒为 no-op，从未生效；收回确认把 return_quantity（DECIMAL(14,4)）
//!    原值写入本列，两位列库侧把 190.475 舍成 190.48，与收回单收回数量逐分对不平。本域把列型
//!    真正扩到 DECIMAL(18,4)（无损不改存量值），两腿出参同为四位小数；已是 ≥4 位或列不存在时
//!    NOTICE 跳过可重跑，down 探测小数位多于两位的行命中即 RAISE EXCEPTION 不截断，域内绝不
//!    UPDATE/DELETE。置于链尾为新的顶层条目（并入已应用域会被台账整体跳过、扩位永不执行），
//!    依赖 business 建表与 production 补列早于本域
//! 38. quotation_discount_gate: 报价超折扣审批门数据地基域（m0129）——单行阈值配置表
//!    quotation_discount_approval_configs（id 恒 1 + CHECK，建表即播种默认阈值，
//!    ON CONFLICT DO NOTHING 使重跑只补行缺席、绝不把已配置值打回默认）与
//!    sales_quotations.submitted_by 可空列（自审拦截的唯一可靠判据，域内不回填历史行、
//!    绝不 UPDATE 造值）。依赖 sales_crm 建的 sales_quotations 与 system 建的 users，
//!    置于链尾为新的顶层条目，复用库上也必然执行；down 撤本域新建的表与列，不触碰业务数据
//! 39. quotation_discount_config_grant: 报价超折扣阈值配置面 quotation-discount-config 的
//!    存量库补授通道（m0134）——读面四岗（sales_rep / sales_manager / gm / system_admin）补
//!    read、写面两岗（gm / system_admin）补 update，与 init 矩阵授予面、
//!    init_service.rs::PERMISSION_RESOURCES 的资源名登记、utils/path_utils.rs 的
//!    ("quotations","discount-config") 消歧映射四通道逐字符同源（该键由
//!    GET|PUT /api/v1/erp/quotations/discount-config 的模块前缀下第四段派生后消歧而得）。
//!    按 roles.code 反查 id、NOT EXISTS 幂等、命中 0 角色以 NOTICE 点名不静默通过，
//!    down 只按本域角色码与键配对回收；新建顶层域而不并入已应用域（复用库上整域跳过会让
//!    补授永不执行），置于链尾必然执行且晚于承载它的 quotation_discount_gate
//! 40. logistics_waybill_order_fk_drop: 运单多态订单列遗留单表外键下线域——
//!    logistics_waybills.order_id 由 order_type 决定指向哪张单据表（sales_order/purchase_order/
//!    transfer_order），建表域挂的 fk_logistics_waybills_order 只指 sales_orders，关联采购单
//!    写入采购单主键即被外键拒绝。多态列无法用单表外键表达，参照完整性由建单与关联两条
//!    写入路径在事务内回查保证，本域探测式 DROP 该外键并补多态语义列注释；down 先探测
//!    order_id 不在 sales_orders 的行，命中即 RAISE EXCEPTION 中止后才恢复外键。置于链尾
//!    为新的顶层条目（并入已应用域会被台账整体跳过、DROP 永不执行），依赖 business 建表
//!    与 v15 加 order_type 列早于本域
//! 41. m0126_add_audit_terminal_context_columns: 审计日志定位维度域（m0126）——给 audit_logs
//!    补终端类型 操作页面 单据编号 变更原因 风险标记与操作人角色码六个可空列及按单号与角色码
//!    的追溯索引，写入单点落库、读取侧列表详情导出出参补维并加等值筛选；探测式幂等加列（列已在
//!    即 NOTICE 跳过可重跑），down 只回空壳不回填。置于链尾为新的顶层条目（并入已应用域会被台账
//!    整体跳过、补列永不执行），依赖 system 与 business 建 audit_logs 早于本域
//! 42. flow_card_material_input: 流转卡投纱明细建表域（m0131）——新建 flow_card_materials
//!    一张表（所属流转卡外键随卡删除级联、仓库与纱线产品两处外键被引用时拒绝删除、投入数量
//!    DECIMAL(14,4) 带非负 CHECK 且不设默认值、计量单位受控 kg 与 m 两值、批次与色号与等级
//!    非空且缸号可空，四维与 inventory_stock 同构以便按批次精确命中库存行）加 flow_card_id
//!    与 (warehouse_id, material_id) 两条检索索引；只建表不动任何既有表，不回填不 UPDATE
//!    不 DELETE。纱的编号不落副本，读侧按 material_id 回 products.code。本表是生产订单完工
//!    扣料的新数据来源（取代 boms/bom_items 的单耗展开）。置于链尾为新的顶层条目（并入已
//!    应用域会被台账整体跳过、建表永不执行），依赖 v15 建的 production_flow_card 与 system
//!    建的 products 早于本域
//! 43. bom_mrp_table_drop: BOM 与 MRP 表下线域（m0132）——按 bom_items→boms→mrp_results 逐表
//!    `DROP TABLE IF EXISTS`（三表入向外键实测仅 fk_bom_items_bom 一处，先删引用方再删被引用方，
//!    无需也不许 CASCADE，以免静默带走将来新增的引用者）。纱批事实的承载位置是 flow_card_materials，
//!    完工扣料已按投纱逐行扣减、不再依赖 BOM 多级展开；缺料预警两表保留、不在本域。down 只回
//!    空表结构不回历史行，属刻意接受的不对称（回退仅紧急恢复 schema 形状，真实数据由 runbook 备份处置）。
//!    置于链尾为新的顶层条目（并入 business 建表域会被台账整体跳过、DROP 永不执行），三表建表早于本域
//! 44. bom_mrp_permission_withdrawal: BOM 与 MRP 撤权域（m0133）——按 resource_type IN ('boms','mrp')
//!    删除 role_permissions 全岗位的这两枚键历史授权（不按角色硬编码单行，覆盖 init 矩阵与 m0092
//!    及界面自配的全部来源），命中行数以 RAISE NOTICE 外显不静默。这是 BOM/MRP 授权面的存量库通道；
//!    同批第二写点——初始化矩阵 init_service_ops/permission.rs 的 ("boms","read") 与 ("mrp","*") 两枚
//!    授予项与 init_service.rs 资源名登记的摘除——由并发的代码面实例负责，两处须同源，由主编排确认
//!    （否则复用库删了行、新装库矩阵又种回）。mrp-history 是另一枚独立键、属缺省占位路由族、不删。
//!    down 只回基线持有人 production_manager 的两枚键（ON CONFLICT 命中真实唯一索引列集合，重复回退
//!    等价），属不完全可逆。置于链尾为新的顶层条目，依赖 system 建表与 v15 建的权限唯一索引早于本域
//! 45. sample_dispatch: 调样单实体数据地基域（m0142）——新建 sample_dispatch_orders 主表
//!    （document_no 唯一索引兜底取号并发，格式 {前缀}{YYMM}-{3位流水} 样例 BX-DY2607-1356；
//!    customer_id 外键指 customers；opening_balance/total_amount/total_collections/closing_balance
//!    四账务列与 ar_reconciliations 同语义位，开单时由调用方写入）与 sample_dispatch_items 明细表
//!    （缸号/色号/成分/米数/单价/金额直接落列，成分免 product JOIN）。只新增两表，不改既有表、
//!    不回填。置于链尾为新的顶层条目（并入 business 建表域会被台账整体跳过、建表永不执行），
//!    customers 与 products 建表早于本域
//! 46. supplier_status_default: 供应商启用状态两列归一域——把 suppliers.status/is_enabled
//!    的存量 NULL 行回填为成文缺省（'active' / true，取值词表见 domain/master_data），
//!    并把两列落 DEFAULT，防后续直接 INSERT 再造 NULL。归一依据与幂等论证见域文件头；
//!    置于链尾为新的顶层条目（并入 suppliers 所在 finance 域会被台账整体跳过、永不执行）
//! 47. miniapp_identity_drop: 小程序身份绑定表下线域——删除 miniapp_identity 表
//!    （2026-12-24 用户裁定：项目不需要微信小程序，只保留手机端与 Web 端；小程序登录
//!    handler、微信接口服务与身份实体模型已一并删除）。down 按建表域同构 DDL 重建该表；
//!    置于链尾为新的顶层条目（并入 miniapp_identity 建表域会被台账整体跳过、永不执行）
//! 48. role_permission_scope_c4: C4 权限越权收口域（m0152）——撤回 hr 的 users:read/roles:read
//!    与 operator 的 users:create/users:update/notifications:create 历史授权行，并把 operator 的
//!    oa-announcements 通配行收为显式 read 键；与初始化矩阵 init_service_ops/permission.rs 的同批
//!    摘除同源（新装库走种子、存量库走本域）。置于链尾为新的顶层条目（role_permission_matrix 等
//!    既有撤权/补授域在复用库已记账，并入会被台账整体跳过、撤权永不执行）
//! 49. hr_compliance_grant: 人事合规页授权补齐域（m0154）——为 hr 与 gm 两岗位补
//!    labor-contracts/social-insurance/occupational-health 三资源 read 授权行。C4 收口（m0152）
//!    撤走 hr 的 users:read 后，/wage 三页签原门控键对 hr 不再命中，hr 反而进不了自己的人事
//!    合规页；同批页签门控已改模块键、初始化矩阵已补入两岗位六行只读授予，本域把存量库缺的
//!    授权行补齐（新装库走种子、存量库走本域）。置于链尾为新的顶层条目（role_permissions 所在
//!    system 域与 role_permission_scope_c4 域在复用库已记账，并入会被台账整体跳过、补授永不执行）
//! 50. bad_debt_grant: 坏账核销审批授权补齐域（m0155）——为 finance 与 gm 两岗位补
//!    bad-debts approve/reject 授权行。核销自审拦截改为按权限键判定后，初始化种子同步
//!    补入两岗位四行授予，但种子只在新装初始化时落库，存量库 system 域早已记账、升级不
//!    重放，财务/总经理拿不到审批键，二级审批链在存量库上断在终点（无人可审）。本域把存量
//!    库缺的授权行补齐（新装库走种子、存量库走本域）。置于链尾为新的顶层条目（role_permissions
//!    所在 system 域与 hr_compliance_grant 域在复用库已记账，并入会被台账整体跳过、补授永不执行）
//! 51. user_console_grant: 用户管理控制台授权补齐域（m0156）——为 gm 补
//!    company-profile:read 授权行。/users 五页签原全借 users:read，入口并集亦取该键：
//!    gm 可见 company 页签却无 company-profile:read 数据权，形成半开与权限提示叠加；
//!    operator 保留 users:read/departments:read 供辅助查询却整页可见。同批已将入口门
//!    解耦为 roles:read、五页签改模块键、初始化矩阵补 gm 公司档案只读授权，本域把存量
//!    库缺的授权行补齐（新装库走种子、存量库走本域）。置于链尾为新的顶层条目（system 域
//!    与既有授权域在复用库已记账，并入会被台账整体跳过、补授永不执行）。
//! 52. role_grants_403: 岗位本职 403 授权补齐域（m0157）——为 gm 补 login-logs/alerts/
//!    locked-accounts/stats 只读，cashier 补 subjects:read，finance 补 finance-cash-flow:read
//!    与 finance-income-statement:read，quality_safety 补 quality-8d-reports:read 与
//!    export-approvals:read。15 角色真实登录暴露的本职 403 与本域种子同源（新装库走种子、
//!    存量库走本域）；置于链尾为新的顶层条目（role_permissions 所在 system 域与 m0156 等
//!    既有授权域在复用库已记账，并入会被台账整体跳过、补授永不执行）。

pub use sea_orm_migration::prelude::*;

pub mod domain;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(domain::system::Migration),
            Box::new(domain::business::Migration),
            Box::new(domain::sales_crm::Migration),
            Box::new(domain::production::Migration),
            Box::new(domain::finance::Migration),
            Box::new(domain::v15::Migration),
            Box::new(domain::rls_dept::Migration),
            Box::new(domain::rls_dept_user_sync::Migration),
            Box::new(domain::rls_mode::Migration),
            Box::new(domain::crm_lead_claim_record::Migration),
            Box::new(domain::crm_vocab_check::Migration),
            Box::new(domain::price_vocab_check::Migration),
            Box::new(domain::price_vocab_extend::Migration),
            Box::new(domain::price_fk::Migration),
            Box::new(domain::export_inspection_vocab_check::Migration),
            Box::new(domain::dye_recipe_reject::Migration),
            Box::new(domain::ddl_nullability_tighten::Migration),
            Box::new(domain::polymorphic_bill_id_widen::Migration),
            Box::new(domain::print_subsystem::Migration),
            Box::new(domain::company_profile::Migration),
            Box::new(domain::bulk_color_item_link::Migration),
            Box::new(domain::role_conflicts_drop_production_sod::Migration),
            Box::new(domain::fulfillment_source_and_po_origin::Migration),
            Box::new(domain::finance_resource_rename::Migration),
            Box::new(domain::bpm_approver_grant::Migration),
            Box::new(domain::system_admin_bpm_config_grant::Migration),
            Box::new(domain::ap_input_tax_subject::Migration),
            Box::new(domain::ap_family_grant::Migration),
            Box::new(domain::purchase_greige_read_grant::Migration),
            Box::new(domain::role_alias_withdrawal::Migration),
            Box::new(domain::customer_credit_name_backfill::Migration),
            Box::new(domain::customer_credit_remark_column::Migration),
            Box::new(domain::customer_credit_family_grant::Migration),
            Box::new(domain::customers_nullable_columns_norm::Migration),
            Box::new(domain::status_vocab_check::Migration),
            Box::new(domain::wage_energy_vocab_check::Migration),
            Box::new(domain::contract_template_schema::Migration),
            Box::new(domain::m0104_add_document_no_partial_unique_four_tables::Migration),
            Box::new(domain::sales_contract_source_order::Migration),
            // 产品主档规格扩展列，链尾独立域（products 与 product_colors 由 business 域先建）
            Box::new(domain::product_spec_extension_columns::Migration),
            // 产品主档规格扩展列取值域收口，晚于加列域（先加列，再点名，再收口）
            Box::new(domain::product_vocab_check::Migration),
            // 产品每卷米数列探测式下线，晚于代码面摘除读写（先改代码，再收列形态）
            Box::new(domain::product_roll_column_drop::Migration),
            // 合同条款快照来源指针，链尾独立域，只依赖 contract_template_schema 建的快照表
            Box::new(domain::contract_clause_snapshot_provenance::Migration),
            Box::new(domain::print_template_default_slot::Migration),
            Box::new(domain::textile_safety::Migration),
            Box::new(domain::purchase_inspection_result_check::Migration),
            Box::new(domain::export_approval_lifecycle::Migration),
            // 产品等级取值域收口，链尾独立域（先点名后收口，晚于 system 与 v15 两域的历史加列语句）
            Box::new(domain::product_grade_vocab_check::Migration),
            // 仓储两岗补授扫码入库细键，链尾独立域（roles 与 role_permissions 由 system 域先建）
            Box::new(domain::scan_receipt_grant::Migration),
            // 审计日志表只追加约束，链尾独立域（两张表由 system 域先建，晚于它们的本域必然执行）
            Box::new(domain::audit_append_only_guard::Migration),
            // 库存匹冗余库存状态列探测式下线，同上一条口径：本支已摘除该列全部读写与实体字段
            Box::new(domain::piece_inventory_status_drop::Migration),
            // 库存匹米数列扩位到 DECIMAL(18,4)，链尾独立域（建表与加列均早于本域，复用库上必然执行）
            Box::new(domain::piece_length_scale_widen::Migration),
            // 报价超折扣审批门数据地基：单行阈值配置表（建表即播种）+ 报价主表提交人列。
            // 独立顶层域（并入已应用域会在复用库被整域跳过，建表与加列永不落地）
            Box::new(domain::quotation_discount_gate::Migration),
            // 报价超折扣阈值配置面的存量库补授通道（读面四岗、写面两岗），晚于上一域
            Box::new(domain::quotation_discount_config_grant::Migration),
            // 运单 order_id 多态列的遗留单表外键下线，链尾独立域（建表与加列均早于本域，复用库上必然执行）
            Box::new(domain::logistics_waybill_order_fk_drop::Migration),
            // 审计定位列（终端类型 操作页面 单据编号 变更原因 风险标记）与追溯索引，链尾独立域
            Box::new(domain::m0126_add_audit_terminal_context_columns::Migration),
            // 流转卡投纱明细建表，链尾独立域（production_flow_card 与 products 建表均早于本域）
            Box::new(domain::flow_card_material_input::Migration),
            // BOM/MRP 表下线，链尾独立域（三表由 business 域先建；DROP 次序 bom_items→boms→mrp_results，不用 CASCADE）
            Box::new(domain::bom_mrp_table_drop::Migration),
            // BOM/MRP 撤权，链尾独立域（boms/mrp 两枚资源的全岗位授权撤回；与 init 矩阵同源摘除待主编排对齐）
            Box::new(domain::bom_mrp_permission_withdrawal::Migration),
            // HTTP 请求级幂等去重表：链尾独立域，存量复用库上属 pending 必然执行。
            Box::new(domain::http_idempotency_guard::Migration),
            // 用户与公众号 openid 绑定关系表，链尾独立域（users 由 system 域 m0001 先建）
            Box::new(domain::wechat_mp_binding::Migration),
            // 公众号通知失败重试队列表，链尾独立域（无外键依赖,通知腿旁路数据地基）
            Box::new(domain::wechat_mp_notification_outbox::Migration),
            Box::new(domain::delivery_signoff::Migration),
            Box::new(domain::business_mode_unique::Migration),
            // like 模糊过滤高频列补 pg_trgm GIN 索引，链尾独立域（存量复用库上属 pending 必然执行）
            Box::new(domain::like_acceleration::Migration),
            // 凭证来源单据对账索引（source_type + source_bill_id），链尾独立域
            Box::new(domain::voucher_source_index::Migration),
            // 周期任务执行历史表，链尾独立域（存量复用库上属 pending 必然执行）
            Box::new(domain::scheduler_observability::Migration),
            // 调样单两表建表域（sample_dispatch_orders/sample_dispatch_items），链尾独立域
            // （存量复用库上属 pending 必然执行；并入 business 域会被台账整体跳过、建表永不执行）
            Box::new(domain::sample_dispatch::Migration),
            Box::new(domain::business::m0098_payment_channel_configs::Migration),
            // 批色库存联动失败持久化待补标记两列，链尾独立域（存量复用库上属 pending 必然执行）
            Box::new(domain::bulk_color_stock_sync_pending::Migration),
            // 批色 ΔE 判定等级两列（high_light_sensitive / delta_e_result），链尾独立域
            // （存量复用库上属 pending 必然执行；bulk_color_approval 建表早于本域）
            Box::new(domain::bulk_color_delta_e_level::Migration),
            // 验布修边实测两列，链尾独立域（存量复用库上属 pending 必然执行）
            Box::new(domain::fabric_inspection_edge_trim::Migration),
            // 质量标准允差来源/检测方法与三项允差列，链尾独立域（存量复用库上属 pending 必然执行）
            Box::new(domain::quality_standard_tolerance::Migration),
            // 客户门户绑定列（users.customer_id），链尾独立域（存量复用库上属 pending 必然执行）
            Box::new(domain::customer_portal_binding::Migration),
            // BI 利润字段读权限存量补授，链尾独立域（field_permissions 与 roles 均早于本域）
            Box::new(domain::bi_profit_field_grant::Migration),
            // 可配置单据号规则与追加版本快照，链尾独立域（复用库上属 pending 必然执行）
            Box::new(domain::system_number_rules::Migration),
            // 微信小程序身份绑定表，链尾独立域（users 由 system 域先建）
            Box::new(domain::miniapp_identity::Migration),
            // TOCTOU 生产域状态列词表 CHECK 收口，链尾独立域（三表由 v15 域先建）
            Box::new(domain::toctou_vocab_check::Migration),
            // 内置角色精简（41→29）：12 个细分执行岗用户/授权并入正主后删角色行，
            // 链尾独立域（roles/users/user_role/role_permissions 由 system 域先建）
            Box::new(domain::role_consolidation::Migration),
            // 财务域凭证建审分离：accountant 持建改删提交、finance_manager 持 review/post/unpost。
            // 链尾独立域（与 role_consolidation 分开，避免角色收窄在复用库上被整体跳过）
            Box::new(domain::finance_voucher_sod::Migration),
            // 人事域职责分离：hr_manager 收窄为只读监督+工资审批、执行归 hr_specialist。
            // 链尾独立域（与 role_consolidation 分开，避免角色收窄在复用库上被整体跳过）
            Box::new(domain::hr_roles_sod::Migration),
            // operator 职责面收窄：回收 reports:read（否则经财务粗域展开仍可进财务壳页）。
            // 链尾独立域，避免收权在复用库上被整体跳过
            Box::new(domain::operator_scope_narrow::Migration),
            // 已取消应付发票存量 unpaid_amount 清零（BUG-008），链尾独立域
            // （ap_invoice 由 business 域先建；并入已应用域在复用库上会被整体跳过）
            Box::new(domain::ap_cancelled_unpaid_reset::Migration),
            // 业务追溯链按业务单号检索索引（五单号五选一正反查），链尾独立域
            Box::new(domain::business_trace_bill_index::Migration),
            // 业务追溯链补 When/Why/How 内容维度列
            Box::new(domain::business_trace_five_dim_ext::Migration),
            // 供应商启用状态两列归一（NULL 回填 + 成文缺省落 DEFAULT）
            Box::new(domain::supplier_status_default::Migration),
            // 小程序身份绑定表下线（产品下线：只保留手机端与 Web 端）
            Box::new(domain::miniapp_identity_drop::Migration),
            // 生产订单提交人列：自审拦截依据（存量按 created_by 回填）
            Box::new(domain::production_submitted_by::Migration),
            Box::new(domain::sales_delivery_currency::Migration),
            // BPM 首节点岗位或签存量同步：销售/生产流程定义首节点改岗位或签
            Box::new(domain::bpm_assignee_sync::Migration),
            Box::new(domain::ar_invoice_currency::Migration),
            // 八角色权限矩阵存量对齐：补差集授权键、收 production-orders 通配
            Box::new(domain::role_permission_matrix::Migration),
            Box::new(domain::voucher_currency::Migration),
            // 库存批次只读补授（存量库通道）
            Box::new(domain::readonly_batches_grant::Migration),
            Box::new(domain::dashboard_notifications_grant::Migration),
            Box::new(domain::sales_order_currency::Migration),
            // 供应商编码 9 位化（SUP+6位流水，存量重写+规则注册）
            Box::new(domain::supplier_code_nine_digit::Migration),
            // 客户类型八类词表替换+编码 9 位化（存量重写+规则注册）
            Box::new(domain::customer_type_eight_class::Migration),
            // 报价明细重量计价（实际称重 + 计价重量快照两列）
            Box::new(domain::quotation_weight_pricing::Migration),
            // 销售订单明细重量计价（计价重量快照列）
            Box::new(domain::sales_order_item_weight_pricing::Migration),
            Box::new(domain::payment_methods_admin::Migration),
            // 计量单位全局字典（七种种子 + 后台增删改停/排序/默认）
            Box::new(domain::units_admin::Migration),
            // 邮件模板内置默认种子（按 template_type 五类各预置一条，幂等）
            Box::new(domain::email_templates_default_seed::Migration),
            // 采购合同产品明细（重量计价快照）
            Box::new(domain::purchase_contract_items::Migration),
            // 内置纺织常用质量标准种子（幂等，按 standard_code 判重）
            Box::new(domain::quality_standards_seed::Migration),
            // 客户信用额度财务审批请求表
            Box::new(domain::customer_credit_approval::Migration),
            // 客户预收款入账表
            Box::new(domain::customer_prepayments::Migration),
            // C4 权限越权收口：hr/operator 两岗位超额授权撤回（存量库通道，与初始化矩阵收紧同源）
            Box::new(domain::role_permission_scope_c4::Migration),
            // 不合格品台账补缸号列并回填
            Box::new(domain::unqualified_dye_lot::Migration),
            // 人事合规页授权补齐：hr/gm 补 labor-contracts/social-insurance/occupational-health 只读
            Box::new(domain::hr_compliance_grant::Migration),
            // 坏账核销审批授权补齐：finance/gm 补 bad-debts approve/reject（存量库通道，与种子同源）
            Box::new(domain::bad_debt_grant::Migration),
            // 用户管理控制台授权补齐：gm 补 company-profile:read（存量库通道，与种子同源）
            Box::new(domain::user_console_grant::Migration),
            // 岗位本职 403 授权补齐：gm 安全日志/统计、cashier 科目树、finance 财务总览卡、
            // quality_safety 8D/导出审批只读（存量库通道，与种子同源）
            Box::new(domain::role_grants_403::Migration),
        ]
    }
}
