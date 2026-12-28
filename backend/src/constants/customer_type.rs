//! `customers.customer_type` 唯一词表模块（纺织行业八类）
//!
//! 本模块是 **customers 表 customer_type 列**允许值集合在源码中的唯一出现点；
//! 各写入口一律引此处，不得再抄内联白名单。
//!
//! ## 本列承载的语义：客户类型（纺织行业分类）
//!
//! `ALLOWED` 八值一律是**客户类型** token（测试方 2026-12-28 拍板，旧五渠道词表
//! retail/wholesale/distributor/manufacturer/other 作废），写入方与读取方按
//! 「客户是哪类纺织下游企业」理解：服装厂 / 外贸公司 / 二批商 / 品牌商 /
//! 家纺厂 / 设计师品牌 / 零售散客 / 其他。
//!
//! ⚠️ `vip` / `normal` 是**分层**（tier）词，不属本列值域，一律被 `check`/`validate`
//! 拒绝。本仓**没有**客户分层列可作载体：`chk_tier_customer_level` 挂在
//! `color_price_tiers`（定价阶梯表）上，约束的是价格阶梯的 `customer_level`，
//! 不是 `customers` 行的分层，不能拿来承接 `vip`/`normal`。
//!
//! ⚠️ DB 侧对本列的 CHECK 约束名为 `chk_customers_customer_type`（与本 `ALLOWED`
//! 逐值同源，由 `m_customer_type_eight_class` 迁移替换为八值并 `SET NOT NULL
//! DEFAULT 'oth'`）。迁移侧与本模块必须同一集合，任何一侧单独增删值都算契约漂移。
//!
//! ## 缺省值：一律 `oth`
//!
//! 类型未知不猜具体行业：调用方没给类型时写 `OTH`（语义=类型未知），而不是
//! `RET`（那是替业务方做了一个可能为假的断言）。线索转化入口的"来源=线索"
//! 这一事实由 `customers.source` 列承载（`services/crm/lead.rs` 写 `source='lead'`），
//! 不靠 `customer_type` 里的自建 token 表达。
//!
//! 区分"缺省补值"与"显式业务值"：只有 **请求未提供该字段时代码自行补出的值**才算缺省，
//! 受本条约束（现仅 `validate(None)` 一条路径 + 线索转化 service 层缺省分支）；
//! 业务语境本身确定的值属于显式写值，不受缺省口径影响——
//! 例：客户导入入口写 `RET`（导入模板承载的就是零售散客，业务口径明确）。
//!
//! ## 编码前缀联动
//!
//! 客户编码 = 类型前缀（3 位大写，见 `code_prefix`）+ 6 位流水共 9 位
//! （测试方 2026-12-28 口径）。取号入口按本模块映射选前缀规则键，手工录入强制
//! 9 位格式且前缀必须与类型一致（`customer_ops/crud.rs` 手工分支）。
//!
//! ## 与其它同名取值集合的关系
//!
//! ⚠️ 与 `crm_pool_handler` 公海规则的 `customer_type`（`all/wholesale/retail/vip`）
//! 是**两回事**：后者是 pool 规则表的"规则作用域"取值，不是 customers 行的类型值，
//! 不得并入本词表（该处已留注释点名；该作用域运行时只有 `all` 被消费，
//! per-type 为死分支，维度重设计另立功能波）。
//!
//! ⚠️ 与 CLV 分层的 segment 词表（`services/crm/cust.rs` 的
//! champion/loyal/potential/at_risk/lost，`models/customer_lifetime_value.rs`）
//! 也是**两回事**：`potential` 属分层侧 token，禁止出现在本列（含其大写形式
//! `"POTENTIAL"`）——把分层词写进类型列就是混维撞名，读取侧按类型精确匹配必然永不命中。

/// 服装厂 token——`ALLOWED` 成员之一，编码前缀 GAR。
pub const GAR: &str = "gar";

/// 外贸公司 token——`ALLOWED` 成员之一，编码前缀 TRD。
pub const TRD: &str = "trd";

/// 二批商 token——`ALLOWED` 成员之一，编码前缀 MID；统一承接贸易商/中间商/二批商
/// （测试方 2026-12-28 补充：避免混淆，开发侧命名「二批商」）。
pub const MID: &str = "mid";

/// 品牌商 token——`ALLOWED` 成员之一，编码前缀 BRD。
pub const BRD: &str = "brd";

/// 家纺厂 token——`ALLOWED` 成员之一，编码前缀 HOM。
pub const HOM: &str = "hom";

/// 设计师品牌 token——`ALLOWED` 成员之一，编码前缀 DES。
pub const DES: &str = "des";

/// 零售散客 token——`ALLOWED` 成员之一，编码前缀 RET；客户导入入口
/// （`services/import_export_ops/import.rs`）按导入模板语境写本常量，
/// 大小写必须与读侧的小写精确匹配一致（`services/customer_ops/query.rs`）。
/// **不是缺省值**：缺省见 `OTH`。
pub const RET: &str = "ret";

/// "其它/类型未知"token——`ALLOWED` 成员之一，同时是**全仓唯一的缺省写值**：
/// - `validate(None)`（标准创建入口未提供 `customer_type` 时的补值路径）；
/// - 线索转化 service 层缺省分支（`services/crm/lead.rs` `build_customer_active`）；
/// - DB 列的 `NOT NULL DEFAULT`（迁移侧 `SET NOT NULL DEFAULT 'oth'`，与本常量同源）。
///
/// 选型依据：缺省要表达"类型未知"，不能猜成任何具体行业——把未知当已知写死会污染
/// 类型维度的全部下游筛选与统计。
pub const OTH: &str = "oth";

/// customers.customer_type 当前允许值集合（类型维度唯一出现点，与 DB 侧
/// `chk_customers_customer_type` 逐值同源；不增不减，分层词 `vip`/`normal` 永不并入）。
pub const ALLOWED: &[&str] = &[GAR, TRD, MID, BRD, HOM, DES, RET, OTH];

/// 类型 token → 客户编码 3 位大写前缀（`{前缀}{6位流水}` 共 9 位）。
/// 非 `ALLOWED` 成员返回 `None`，由调用方显式处理（词表校验先行，正常链路不可达）。
pub fn code_prefix(raw: &str) -> Option<&'static str> {
    match raw {
        GAR => Some("GAR"),
        TRD => Some("TRD"),
        MID => Some("MID"),
        BRD => Some("BRD"),
        HOM => Some("HOM"),
        DES => Some("DES"),
        RET => Some("RET"),
        OTH => Some("OTH"),
        _ => None,
    }
}

/// 核心成员判定：行为 = 重构前 `customer_handler.rs` 内联校验器的逐字符等价搬运——
/// **不 trim、不做大小写归一**，精确匹配 `ALLOWED`；拒绝时规则 code 仍为
/// `invalid_customer_type`（该 code 经 `readable_validation_errors` 无 message 分支
/// 出参形如 `customer_type: invalid_customer_type`，族别 VALIDATION_ERROR / 400）。
///
/// 供标准入口 `#[validate(custom(function = validate_customer_type))]` 通道复用。
pub fn check(raw: &str) -> Result<(), validator::ValidationError> {
    if ALLOWED.contains(&raw) {
        Ok(())
    } else {
        Err(validator::ValidationError::new("invalid_customer_type"))
    }
}

/// 非 validator 通道写入口的统一校验函数（增强 PUT、线索转化、标准创建入口的
/// 缺省归一均经此），行为与标准入口逐值等价：
/// - `None` → `Ok(OTH)`：**缺省补值唯一路径**，语义=类型未知（不猜具体行业）；
///   **更新类入口的"缺省=不改列"语义由调用方以 `Option` 承载**（调用方仅在 `Some`
///   时校验并回传，None 原样透传，不得把缺失静默写成 any 具体类型）；
/// - `Some(v)` 命中 `ALLOWED` → `Ok(v)`：**原文返回**，不 trim、不归一大小写；
/// - `Some(v)` 未命中 → `Err`：拒绝族别与文案与标准入口**同一构造函数**产生——
///   构造 `validator::ValidationErrors`（字段名 `customer_type`、code
///   `invalid_customer_type`）返回；调用方通过既有 `From<validator::ValidationErrors>
///   for AppError` 转换，出参信封仍为 400 + `VALIDATION_ERROR`，message
///   `customer_type: invalid_customer_type`。非法值一律显式拒绝，不静默兜底。
pub fn validate(raw: Option<&str>) -> Result<String, validator::ValidationErrors> {
    match raw {
        None => Ok(OTH.to_string()),
        Some(v) => match check(v) {
            Ok(()) => Ok(v.to_string()),
            Err(e) => {
                let mut errors = validator::ValidationErrors::new();
                errors.add("customer_type", e);
                Err(errors)
            }
        },
    }
}
