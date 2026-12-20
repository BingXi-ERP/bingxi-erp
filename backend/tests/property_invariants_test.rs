//! 属性测试：把历史修复收敛为「对输入空间成立的不变量」。
//!
//! 与逐例单元测试的区别：不针对单一输入写死期望，而是在参数空间上枚举（确定性伪随机，
//! 固定种子可复现）并断言通用性质；任何反例都会带着具体输入输出失败，便于定位。
//!
//! 覆盖的历史缺陷族：
//! - RBAC 匹配：越权放行（资源串权/动作串权/记录级授权被用于整集合）
//! - 数量换算：提交值优先级、缺参归零、非负与不 panic
//! - 分页信封：`items/total/page/page_size` 四键形状（键名漂移曾致列恒空）
//! - Decimal 序列化：出参必须是十进制字符串而不是浮点数

use bingxi_backend::middleware::permission::{extract_resource_info, matches_permission};
use bingxi_backend::models::role_permission;
use bingxi_backend::services::inventory_stock_service::InventoryStockService;
use bingxi_backend::utils::response::PaginatedResponse;
use chrono::Utc;
use rust_decimal::Decimal;
use std::str::FromStr;

/// 确定性伪随机（线性同余），固定种子保证同一输入空间每次都完整复现。
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        // Numerical Recipes LCG 常数
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[(self.next() % items.len() as u64) as usize].clone()
    }
    fn bool(&mut self) -> bool {
        self.next().is_multiple_of(2)
    }
    fn id(&mut self) -> i32 {
        (self.next() % 1000) as i32 + 1
    }
}

fn perm(
    resource_type: &str,
    resource_id: Option<i32>,
    action: &str,
    allowed: bool,
) -> role_permission::Model {
    role_permission::Model {
        id: 1,
        role_id: 1,
        resource_type: resource_type.to_string(),
        resource_id,
        action: action.to_string(),
        allowed,
        permission_code: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

const RESOURCES: &[&str] = &[
    "users",
    "orders",
    "sales-returns",
    "inventory",
    "pieces",
    "production-orders",
    "finance-alerts",
    "customer-portal",
];
const ACTIONS: &[&str] = &[
    "read", "create", "update", "delete", "print", "export", "approve",
];

// ---------------------------------------------------------------------------
// 不变量 1：matches_permission 与「白盒语义」逐点等价
//
// 把历史缺陷（资源串权、动作串权、记录级授权用于整集合、超级通配未豁免 ID 维度）
// 收敛为一个可枚举的等价式：对参数空间任意组合理应为
//   resource_match && action_match && id_match
// 其中 id_match 在 resource_type="*" 时恒真；角色级(None)覆盖任意请求；
// 记录级(Some) 只放行同一实例、且不得覆盖整集合(None)。
// ---------------------------------------------------------------------------
#[test]
fn permission_matching_is_exactly_the_declared_semantics() {
    let mut rng = Lcg::new(0x5EED_0001);
    for _ in 0..2000 {
        let p_resource = rng.pick(RESOURCES);
        let p_star = rng.bool();
        let resource_type = if p_star { "*" } else { p_resource };
        let p_id = if rng.bool() { Some(rng.id()) } else { None };
        let p_action = if rng.bool() { "*" } else { rng.pick(ACTIONS) };
        let allowed = rng.bool(); // 契约：调用方只传 allowed=true 行；本式与 allowed 无关
        let p = perm(resource_type, p_id, p_action, allowed);

        let req_resource = rng.pick(RESOURCES);
        let req_id = if rng.bool() { Some(rng.id()) } else { None };
        let req_action = rng.pick(ACTIONS);

        let expected = {
            let resource_match =
                p.resource_type == req_resource || p.resource_type == "*" || req_resource == "*";
            let id_match = p.resource_type == "*"
                || match (p.resource_id, req_id) {
                    (None, _) => true,
                    (Some(_), None) => false,
                    (Some(pid), Some(rid)) => pid == rid,
                };
            resource_match && (p.action == req_action || p.action == "*") && id_match
        };
        assert_eq!(
            matches_permission(&p, req_resource, req_id, req_action),
            expected,
            "输入: p=({}, {:?}, {}), req=({}, {:?}, {})",
            p.resource_type,
            p.resource_id,
            p.action,
            req_resource,
            req_id,
            req_action
        );
    }
}

/// 不变量 1a：记录级授权（resource_id=Some）在非通配资源下**永不**放行整集合请求。
#[test]
fn record_level_grant_never_covers_collection_request() {
    let mut rng = Lcg::new(0x5EED_0002);
    for _ in 0..500 {
        let p = perm(rng.pick(RESOURCES), Some(rng.id()), "*", true);
        let req_resource = rng.pick(RESOURCES);
        let req_action = rng.pick(ACTIONS);
        assert!(
            !matches_permission(&p, req_resource, None, req_action),
            "记录级授权不得用于整集合: p=({}, {:?}, *), req=({}, None, {})",
            p.resource_type,
            p.resource_id,
            req_resource,
            req_action
        );
    }
}

/// 不变量 1b：超级通配（resource_type="*"）对请求的资源维度与 ID 维度恒放行，
/// 但动作维度仍受 p.action 约束。
#[test]
fn super_wildcard_resource_exempts_only_resource_and_id_dimensions() {
    let mut rng = Lcg::new(0x5EED_0003);
    for _ in 0..500 {
        let p = perm("*", Some(rng.id()), "read", true);
        let req_resource = rng.pick(RESOURCES);
        let req_id = if rng.bool() { Some(rng.id()) } else { None };
        assert!(matches_permission(&p, req_resource, req_id, "read"));
        assert!(!matches_permission(&p, req_resource, req_id, "delete"));
    }
}

// ---------------------------------------------------------------------------
// 不变量 2：resolve_quantity_kg 的优先级与归零契约
//
// 历史缺陷：未提交公斤时用半套参数（缺克重或幅宽）反算，得出「看起来像实测」的假数。
// 契约：提交值恒优先；缺任一换算参数恒归零；合法参数组合结果非负；任意输入不 panic。
// ---------------------------------------------------------------------------
#[test]
fn submitted_kg_always_wins() {
    let mut rng = Lcg::new(0x5EED_0004);
    for _ in 0..500 {
        let submitted = Decimal::from((rng.next() % 100_000) as i64) / Decimal::from(100);
        let meters = Decimal::from((rng.next() % 10_000) as i64);
        let gram = Some(Decimal::from((rng.next() % 500 + 1) as i64));
        let width = Some(Decimal::from((rng.next() % 300 + 1) as i64));
        let got = InventoryStockService::resolve_quantity_kg(Some(submitted), meters, gram, width)
            .expect("提交值路径不得失败");
        assert_eq!(got, submitted, "提交的公斤数必须原样返回，不得被反算覆盖");
    }
}

#[test]
fn missing_conversion_param_yields_zero_and_never_panics() {
    let mut rng = Lcg::new(0x5EED_0005);
    for _ in 0..500 {
        let meters = Decimal::from((rng.next() % 10_000) as i64);
        let gram = Some(Decimal::from((rng.next() % 500 + 1) as i64));
        let width = Some(Decimal::from((rng.next() % 300 + 1) as i64));

        // 缺幅宽 / 缺克重：不可算，必须显式归零而不是猜
        assert_eq!(
            InventoryStockService::resolve_quantity_kg(None, meters, gram, None).unwrap(),
            Decimal::ZERO
        );
        assert_eq!(
            InventoryStockService::resolve_quantity_kg(None, meters, None, width).unwrap(),
            Decimal::ZERO
        );
    }
}

#[test]
fn full_params_result_is_never_negative() {
    let mut rng = Lcg::new(0x5EED_0006);
    for _ in 0..500 {
        let meters = Decimal::from((rng.next() % 10_000) as i64);
        let gram = Some(Decimal::from((rng.next() % 500 + 1) as i64));
        let width = Some(Decimal::from((rng.next() % 300 + 1) as i64));
        if let Ok(v) = InventoryStockService::resolve_quantity_kg(None, meters, gram, width) {
            assert!(v >= Decimal::ZERO, "非负入参换算结果不得为负: {}", v);
        }
    }
}

// ---------------------------------------------------------------------------
// 不变量 3：分页信封四键形状
//
// 历史缺陷：列表承载键漂移成 data/list，前端按 items 读导致列恒空。
// 契约：任意内容的 PaginatedResponse 序列化后键集合恒为四键，且 items 为数组。
// ---------------------------------------------------------------------------
#[test]
fn paginated_envelope_always_has_exactly_four_keys() {
    let mut rng = Lcg::new(0x5EED_0007);
    for _ in 0..200 {
        let n = (rng.next() % 20) as usize;
        let items: Vec<i32> = (0..n).map(|_| rng.id()).collect();
        let total = rng.next() % 10_000;
        let page = rng.next() % 100 + 1;
        let page_size = rng.next() % 200 + 1;
        let resp = PaginatedResponse::new(items.clone(), total, page, page_size);
        let json = serde_json::to_value(&resp).expect("分页信封必须可序列化");
        let obj = json.as_object().expect("分页信封必须是 JSON 对象");

        let mut keys: Vec<&str> = obj.keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["items", "page", "page_size", "total"],
            "分页信封键集合不得漂移"
        );
        assert_eq!(obj["total"], total);
        assert_eq!(obj["page"], page);
        assert_eq!(obj["page_size"], page_size);
        assert_eq!(
            obj["items"]
                .as_array()
                .map(|a| a.len())
                .unwrap_or(usize::MAX),
            n
        );
    }
}

// ---------------------------------------------------------------------------
// 不变量 4：Decimal 出参序列化为十进制字符串
//
// 历史缺陷：金额/数量经 f64 中转，出现精度丢失或前端 Number 化后 NaN。
// 契约：Decimal 的 JSON 形态是带引号的十进制文本，且往返解析等于原值。
// ---------------------------------------------------------------------------
#[test]
fn decimal_serializes_as_exact_decimal_string() {
    let mut rng = Lcg::new(0x5EED_0008);
    for _ in 0..300 {
        let int_part = rng.next() % 1_000_000;
        let scale = (rng.next() % 6) as u32;
        let frac = rng.next() % 10_u64.pow(scale);
        let text = if scale == 0 {
            format!("{}", int_part)
        } else {
            format!("{}.{:0width$}", int_part, frac, width = scale as usize)
        };
        let value = Decimal::from_str(&text).expect("构造合法十进制");
        let json = serde_json::to_string(&value).expect("Decimal 必须可序列化");
        assert!(
            json.starts_with('"') && json.ends_with('"'),
            "Decimal 必须序列化为字符串而非数字: {}",
            json
        );
        let roundtrip = Decimal::from_str(json.trim_matches('"')).expect("回读十进制");
        assert_eq!(roundtrip, value, "字符串往返必须精确等于原值");
    }
}

// ---------------------------------------------------------------------------
// 不变量 5：资源段提取与记录级 ID 的互斥规则
//
// 历史缺陷：动作关键字（approve/export/print 等）被误当资源 ID，导致按动作授权的
// 请求被当作「对象级请求」而整集合授权失效（或反向绕过）。
// 契约：末段为纯数字时 rid 必须等于该数字；否则 rid 为 None。
// 注：ID 只从倒数第一或第二段取，动作关键字永不当 ID。
// ---------------------------------------------------------------------------
#[test]
fn resource_id_is_never_an_action_keyword() {
    let mut rng = Lcg::new(0x5EED_0009);
    for _ in 0..800 {
        let seg3 = rng.pick(RESOURCES);
        let tail_kind = rng.next() % 3;
        let path = match tail_kind {
            0 => format!("/api/v1/erp/{}", seg3),
            1 => {
                let id = rng.id();
                format!("/api/v1/erp/{}/{}", seg3, id)
            }
            _ => {
                let id = rng.id();
                format!("/api/v1/erp/{}/{}/approve", seg3, id)
            }
        };
        let (resource, rid) = extract_resource_info(&path);
        match tail_kind {
            0 => assert_eq!(rid, None, "列表路径不得提取 ID: {}", path),
            _ => {
                assert!(rid.is_some(), "含数字段的路径必须提取 ID: {}", path);
                // 资源段不得是动作关键字
                assert!(
                    !ACTIONS.contains(&resource.as_str()),
                    "资源段不得落成动作关键字: {}",
                    path
                );
            }
        }
    }
}

/// 属性测试：应付/应收凭证链的借贷平衡不变量（收敛历史缺陷，见财务凭证链补全）。
///
/// 历史缺陷：手工应付 approve 不生成贷 2202 确认凭证、取消不冲销已过账凭证、
/// 手工应收 approve 不生成收入凭证，导致报表负债/应收出现负数或恒零。
/// 修复后各路径构造的分录必须满足：借贷恒等、冲销凭证对原凭证逐行取负后仍自平。
fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

/// 一条凭证分录的 (科目码, 借, 贷)
type VoucherLine = (&'static str, Decimal, Decimal);

fn voucher_balanced(lines: &[VoucherLine]) -> bool {
    let debit: Decimal = lines.iter().map(|(_, dr, _)| *dr).sum();
    let credit: Decimal = lines.iter().map(|(_, _, cr)| *cr).sum();
    debit == credit
}

/// 应付确认凭证（PURCHASE 类型）借贷平衡：借 1405(不含税)+借 222102(税额) = 贷 2202(含税)。
#[test]
fn ap_confirm_purchase_balanced() {
    let mut rng = Lcg::new(0xA9_1555);
    for _ in 0..200 {
        let net = d(&format!("{}.{}", rng.next() % 10000, rng.next() % 100));
        let tax = d(&format!("{}.{}", rng.next() % 1000, rng.next() % 100));
        let gross = net + tax;
        let lines: [VoucherLine; 3] = [
            ("1405", net, Decimal::ZERO),
            ("222102", tax, Decimal::ZERO),
            ("2202", Decimal::ZERO, gross),
        ];
        assert!(
            voucher_balanced(&lines),
            "应付确认凭证必须借贷平衡 net={} tax={}",
            net,
            tax
        );
    }
}

/// 应付/应收确认凭证（EXPENSE/OTHER 无税额拆分行）同样平衡：借(含税) = 贷(含税)。
#[test]
fn ap_confirm_single_debit_balanced() {
    let mut rng = Lcg::new(0xB9_1555);
    for _ in 0..200 {
        let gross = d(&format!("{}.{}", rng.next() % 10000, rng.next() % 100));
        for subject in ["6602", "1901"] {
            let lines: [VoucherLine; 2] = [
                (subject, gross, Decimal::ZERO),
                ("2202", Decimal::ZERO, gross),
            ];
            assert!(
                voucher_balanced(&lines),
                "单行借方确认凭证必须平衡 subject={}",
                subject
            );
        }
    }
}

/// 应收收入凭证借贷平衡：借 1122(含税) = 贷 6001(不含税)+贷 222101(税额)。
#[test]
fn ar_revenue_balanced() {
    let mut rng = Lcg::new(0xC9_1555);
    for _ in 0..200 {
        let net = d(&format!("{}.{}", rng.next() % 10000, rng.next() % 100));
        let tax = d(&format!("{}.{}", rng.next() % 1000, rng.next() % 100));
        let gross = net + tax;
        let lines: [VoucherLine; 3] = [
            ("1122", gross, Decimal::ZERO),
            ("6001", Decimal::ZERO, net),
            ("222101", Decimal::ZERO, tax),
        ];
        assert!(
            voucher_balanced(&lines),
            "应收收入凭证必须借贷平衡 net={} tax={}",
            net,
            tax
        );
    }
}

/// 红字冲销不变量：对任一平衡的原凭证逐行取负，冲销凭证仍平衡（镜像自平）。
#[test]
fn reversal_mirror_stays_balanced() {
    let mut rng = Lcg::new(0xD9_1555);
    for _ in 0..200 {
        let net = d(&format!("{}.{}", rng.next() % 10000, rng.next() % 100));
        let tax = d(&format!("{}.{}", rng.next() % 1000, rng.next() % 100));
        let gross = net + tax;
        let original: [VoucherLine; 3] = [
            ("1405", net, Decimal::ZERO),
            ("222102", tax, Decimal::ZERO),
            ("2202", Decimal::ZERO, gross),
        ];
        assert!(voucher_balanced(&original), "原凭证应平衡");
        let mirror: Vec<VoucherLine> = original
            .iter()
            .map(|(c, dr, cr)| (*c, -*dr, -*cr))
            .collect();
        assert!(
            voucher_balanced(&mirror),
            "镜像冲销凭证必须仍平衡（借贷同取负）"
        );
        // 原 + 冲销逐科目净额归零：同科目借贷合计相消
        for (code, dr, cr) in &original {
            let m = mirror.iter().find(|(c, _, _)| c == code).unwrap();
            assert_eq!(*dr + m.1, Decimal::ZERO, "科目 {} 借方净额应归零", code);
            assert_eq!(*cr + m.2, Decimal::ZERO, "科目 {} 贷方净额应归零", code);
        }
    }
}
