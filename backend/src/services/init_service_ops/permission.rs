//! 角色权限矩阵与互斥规则子模块（init_service_ops/permission）
//!
//! 从原 `init_service.rs` 迁移 1 个方法：
//! - create_default_role_permissions：为全部角色创建 role_permission 权限矩阵（覆盖 60+ 资源 × 11 操作码）
//!
//! 授权落库口径（E6 根修，本模块唯一判据）：矩阵的幂等按**角色 × (resource,action)
//! 逐条对账**，不再用"role_permissions 表整体有行就跳过"；三类缺口一律 fail-visible 点名报错，
//! 不许静默 skip 后返回成功——① 资源码不在 `PERMISSION_RESOURCES` 注册表（授予也是死码）、
//! ② 角色码在 roles 表解析不到（上游建角色链断）、③ 写后"应写 vs 实写"对账不足。
//! 授权语义（哪个角色该有哪些资源码）是本模块定义表的唯一职责：改授予面 = 改本表，
//! 且新角色码必须同步在 `role.rs::create_default_roles` 在册、新资源码必须已在
//! `PERMISSION_RESOURCES` 登记，闸门①②会对违约直接判红。
//!
//! E6 的因果分工（避免下个改动把根因认错）：CI 里业务授权没落库的**直接**原因是
//! `init_service_ops/role.rs::create_default_roles` 旧写法"admin 已存在即整体早退"，
//! 矩阵 37 个角色码里只有 2 个能在 roles 表解析到；本模块的 `count>0` 整体跳过守卫是
//! **第二道**会吞授权的雷（存量库或已被迁移/e2e 授过部分码时重放 init 必然吞掉首建），
//! 两道都已闭合，行为级证据见 `tests/services_init_role_permission_matrix_test.rs`
//! （①②③ 各钉一条：真库回读授权行确实存在、重放逐条等价、缺角色时点名判红且零写入）。
use std::collections::{HashMap, HashSet};

use crate::models::{role, role_permission};
use crate::services::init_service::{InitError, InitService, PERMISSION_RESOURCES};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, Set,
};
use tracing::warn;

// ===== 类型别名（避免 clippy `type_complexity` 警告：嵌套引用切片类型过深）=====
//
// 前三个别名 `pub` 的必要性：`find_unregistered_matrix_resources` 是注册表 fail-visible
// 闸门，除生产链内部调用外还要能被集成测试用"未登记资源码"直接驱动负向断言
// （tests/services_init_role_permission_matrix_test.rs）。闸门只有一道实现，
// 测试喂的是同一道闸门的入参形态，不存在第二套判定。

/// 资源-操作对（如 ("users", "read")）
pub type PermPair = (&'static str, &'static str);

/// 角色权限定义组：角色代码 + 该角色的资源操作列表
pub type RoleResourceGroup = (&'static str, &'static [PermPair]);

/// 单个域的角色权限定义切片（多个角色权限组）
pub type RoleResourceSlice = &'static [RoleResourceGroup];

/// 全部域的角色权限定义分组列表（仅本模块内部聚合用，不进公开签名）
type RoleResourceGroups = Vec<RoleResourceSlice>;

/// 应用外壳权限码：每个角色都必须具备的两项。
///
/// - `dashboard:read`：登录后落地页就是 `/dashboard`（路由 `/` 重定向到它），
///   卡片数据由 handler 按角色数据范围（new_with_data_scope）过滤，
///   财务卡片仅财务角色可见，因此读权限不会放大可见数据。
/// - `notifications:read`：主框架铃铛对全部认证用户拉取自身未读数，
///   handler 只按 `auth.user_id` 取该用户自己的通知行。
///
/// 缺码的角色登录后会被路由守卫送到 /403，或每次进主页都在控制台抛 403。
// 通知软删是所有者对自身收件箱的操作，归属校验在服务层（非本人拒），
// 故按应用外壳码逐角色必授；此前该动作键不在任何角色分组里，删除端点对非超管恒拒。
const SHELL_PERMISSIONS: &[PermPair] = &[
    ("dashboard", "read"),
    ("notifications", "read"),
    ("notifications", "delete"),
];

/// 库里"已经算授权到位"的 role_permission 索引（按角色归组的 (resource,action) 集合）。
///
/// 判据必须是**角色级 + allowed=true**，不是"同键有行就算"：
/// - 记录级行（`resource_id = Some(..)`）按 `matches_permission`
///   （`middleware/permission.rs`：`(Some(_), None) => false`）不能放行整集合请求。
///   若拿它顶替角色级授权，矩阵会跳过写入、生产工单列表 403 依旧，而 init 报"成功"——
///   这正是"半截授权被当成已授权"的形态之一，故记录级行两侧都不计入。
/// - `allowed = false` 是显式拒绝型权限（`role_permission_service.rs` 口径：
///   "allowed=false 的拒绝型权限不构成冲突"），矩阵不得覆盖它（覆盖＝放大授权面，
///   属授权语义变更，不在本修范围），但必须点名留痕，不得静默当成已授权。
struct ExistingRoleGrants {
    /// 角色级、allowed=true：矩阵幂等跳过的依据
    granted: HashMap<i32, HashSet<(String, String)>>,
    /// 角色级、allowed=false：矩阵不覆盖，逐条点名留痕
    denied: HashMap<i32, HashSet<(String, String)>>,
}

/// (角色码, 资源码, 操作码) 三元组，仅用于缺口点名
type PermTriple = (&'static str, &'static str, &'static str);

/// 一轮授权建立的差集计划（应写集合 + 待点名缺口）。
struct PermissionWritePlan {
    /// 待写模型（库里缺失的角色级授权）
    to_insert: Vec<role_permission::ActiveModel>,
    /// 本次授权涉及的角色 ID（写后对账按这批角色计数）
    pending_role_ids: Vec<i32>,
    /// 应写条数（= to_insert 长度，另存一份供对账与日志）
    expected_total: usize,
    /// 在 roles 表解析不到的角色码（闸门②点名对象）
    missing_role_codes: Vec<&'static str>,
    /// 矩阵想授、库里却是同键显式拒绝行的组合
    explicit_denied_kept: Vec<PermTriple>,
}

/// 未登记资源码的点名结果：(资源码, 引用它的角色码列表)
pub type UnregisteredResource = (String, Vec<String>);

/// 找出矩阵定义里未登记在 `PERMISSION_RESOURCES` 中的资源码（闸门①的判据）。
///
/// 纯函数、不碰库，返回 `Vec<(资源码, 引用它的角色码列表)>`，空集即全部合法。
/// 生产闸门 `InitService::assert_matrix_resources_registered` 与集成测试共用这同一份
/// 判据（不造第二套判定）：测试可直接喂未登记资源码驱动负向断言，只判返回集合、不判文案。
/// 写成模块级自由函数而非 `InitService` 的关联函数：它不属于任何实例，也不建实例。
pub fn find_unregistered_matrix_resources(
    groups: &[RoleResourceSlice],
) -> Vec<UnregisteredResource> {
    let registry: HashSet<&str> = PERMISSION_RESOURCES.iter().copied().collect();
    let mut unknown: Vec<UnregisteredResource> = Vec::new();
    for definition in groups {
        for (role_code, resources) in *definition {
            for (resource, _action) in *resources {
                if registry.contains(resource) {
                    continue;
                }
                match unknown.iter_mut().find(|(res, _)| res == resource) {
                    Some((_, roles)) => {
                        if !roles.contains(&role_code.to_string()) {
                            roles.push(role_code.to_string());
                        }
                    }
                    None => unknown.push((resource.to_string(), vec![role_code.to_string()])),
                }
            }
        }
    }
    unknown
}

impl InitService {
    /// 创建全部角色的 role_permission 权限矩阵（V15 /S04/S20，覆盖 60+ 资源 × 11 操作码）。
    ///
    /// 幂等与可观测性口径（根修，见本模块顶部说明）
    /// - 幂等**按角色逐条 (resource,action) 对账**：库里已有的角色级授权跳过（可重入、不重复插），
    ///   库里缺失的组合补齐。旧的全表 `count>0 即整体跳过` 会把"迁移/e2e 半截补建的少量授权行"
    ///   误当成全矩阵已落地，从而吞掉 production-orders 等业务授权的首建（本条是 E6 的第二道雷，
    ///   直接原因见模块头"E6 的因果分工"），予以废除。
    /// - fail-visible 三道闸门，任一不过一律点名报错，禁止静默 skip 后返回成功：
    ///   ① 矩阵引用的资源码必须已登记在 `PERMISSION_RESOURCES`（未登记=写进库也永不生效的死码授权）；
    ///   ② 角色码必须在 roles 表解析得到（解析不到=上游建角色链断，该角色授权一条都写不进）；
    ///   ③ 写后按"应写 vs 实写"对账，实写 < 应写即落库缺口。
    /// - 同键显式拒绝行不被覆盖，但逐条点名留痕。
    ///
    /// 可见性 `pub`：生产路径仍只由 `initialize` 链内部调用；放开是为了让集成测试能在
    /// 真库上行为级驱动"授权到底有没有落库"（tests/services_init_role_permission_matrix_test.rs），
    /// 而不是让测试另造一套等价实现来"自证"。
    pub async fn create_default_role_permissions(&self) -> Result<(), InitError> {
        let db = self.db.as_ref();
        let now = chrono::Utc::now();

        // 闸门①：纯静态校验，放在任何写之前——资源码没登记就别写，写了也是死码。
        Self::assert_matrix_resources_registered()?;

        // 一次性拉取现有授权并按 role_id 归组，避免逐角色 N+1。
        let existing = Self::load_existing_permissions(db).await?;

        // 逐角色解析、diff 出库里缺失的授权；缺口只收集不静默丢弃。
        let PermissionWritePlan {
            to_insert,
            pending_role_ids,
            expected_total,
            missing_role_codes,
            explicit_denied_kept,
        } = Self::collect_missing_permission_writes(db, &existing, now).await?;

        // 闸门②：任一角色码在 roles 表解析不到 = 授权建立上游断链，必须红。
        if !missing_role_codes.is_empty() {
            return Err(InitError::DatabaseError(format!(
                "角色权限矩阵建立不完整：{} 个角色码在 roles 表解析不到、其授权一条都未写入：{:?}",
                missing_role_codes.len(),
                missing_role_codes
            )));
        }

        // 显式拒绝保持不覆盖（不改授权语义），但必须点名——否则就是"半截授权被当成已授权"。
        if !explicit_denied_kept.is_empty() {
            let samples: Vec<String> = explicit_denied_kept
                .iter()
                .take(10)
                .map(|(r, res, act)| format!("{}:{}.{}", r, res, act))
                .collect();
            warn!(
                "角色权限矩阵存在同键显式拒绝行（allowed=false），按最小惊讶原则不覆盖、本批未补写授权：{} 条，样例 {:?}",
                explicit_denied_kept.len(),
                samples
            );
        }

        let mut written = 0usize;
        if !to_insert.is_empty() {
            written = Self::persist_and_reconcile(db, to_insert, pending_role_ids, expected_total)
                .await?;
        }

        tracing::info!(
            "角色权限矩阵建立完成：应写 {} 条、实写 {} 条（库里已授权的角色级组合按条幂等跳过，同键显式拒绝 {} 条保持不覆盖）",
            expected_total,
            written,
            explicit_denied_kept.len()
        );
        Ok(())
    }

    pub async fn create_default_bi_profit_field_permissions(&self) -> Result<(), InitError> {
        self.db
            .as_ref()
            .execute_unprepared(
                r#"
INSERT INTO field_permissions
    (role_id, resource_type, field_name, can_read, can_write, mask_strategy, is_enabled)
SELECT r.id, 'bi-analysis', f.field_name, TRUE, FALSE, 'NONE', TRUE
FROM roles r
CROSS JOIN (
    VALUES ('total_cost'), ('total_profit'), ('gross_margin')
) AS f(field_name)
WHERE r.code IN ('gm', 'sales_manager', 'finance', 'auditor')
  AND NOT EXISTS (
      SELECT 1 FROM field_permissions fp
       WHERE fp.role_id = r.id
         AND fp.resource_type = 'bi-analysis'
         AND fp.field_name = f.field_name
  );
"#,
            )
            .await
            .map_err(|e| InitError::DatabaseError(format!("BI 利润字段默认授权建立失败: {e}")))?;
        Ok(())
    }

    /// 闸门①：矩阵（含应用外壳码）引用的资源码必须已在 `PERMISSION_RESOURCES` 登记。
    ///
    /// 为什么算缺口而不是"多余授权"：运行时权限键由 URL 段推导并与注册表同源
    /// （`middleware/permission.rs::validate_route_whitelist` + `utils/path_utils.rs`），
    /// 没登记的资源段一律被判"未知的资源路径"403 ⇒ 该授权行写进 `role_permissions`
    /// 也永不命中，属于"看起来授权过、其实那条授权是死码"的静默缺陷，与授权没落库同罪。
    fn assert_matrix_resources_registered() -> Result<(), InitError> {
        let mut groups = Self::all_role_permission_definition_groups();
        // 应用外壳码同样是矩阵写入的一部分，一并纳入闸门校验（标一个可读的来源标签，
        // 便于缺口点名时直接看出是外壳码没登记，而不是某个业务角色的码表写错）
        groups.push(&[("ALL·应用外壳码", SHELL_PERMISSIONS)]);
        let unknown = find_unregistered_matrix_resources(&groups);
        if unknown.is_empty() {
            return Ok(());
        }
        Err(InitError::DatabaseError(format!(
            "角色权限矩阵存在未登记的资源码 {} 个（授予后运行期永不命中，等于没授权）：{}",
            unknown.len(),
            unknown
                .iter()
                .map(|(res, roles)| format!("{}(被引用角色 {:?})", res, roles))
                .collect::<Vec<String>>()
                .join("、")
        )))
    }

    /// 拉取现有全部 role_permission 行，按 role_id 归组为 (resource_type, action) 集合。
    /// 供逐条幂等 diff 使用，单次查询避免 N+1。判据见 [`ExistingRoleGrants`]。
    async fn load_existing_permissions(
        db: &DatabaseConnection,
    ) -> Result<ExistingRoleGrants, InitError> {
        let rows = role_permission::Entity::find().all(db).await.map_err(|e| {
            InitError::DatabaseError(format!("查询现有角色权限失败，无法对账: {}", e))
        })?;
        let mut granted: HashMap<i32, HashSet<(String, String)>> = HashMap::new();
        let mut denied: HashMap<i32, HashSet<(String, String)>> = HashMap::new();
        for row in rows {
            // 记录级授权与矩阵的角色级授权不是同一维度：既不顶替、也不算拒绝
            if row.resource_id.is_some() {
                continue;
            }
            let bucket = if row.allowed {
                &mut granted
            } else {
                &mut denied
            };
            bucket
                .entry(row.role_id)
                .or_default()
                .insert((row.resource_type, row.action));
        }
        Ok(ExistingRoleGrants { granted, denied })
    }

    /// 汇总全部域的角色权限定义分组（管理/高管/销售/采购/库存/生产/质量/财务/CRM物流HR/其他）。
    ///
    /// 可见性 `pub` 的必要性：approve/reject 成对性锁（tests/contract_wave11_approve_reject_pairing_test.rs）
    /// 要判的就是**这一份**定义表；放开入口让测试直接驱动生产同一份数据，
    /// 不在 tests/ 侧另抄一份矩阵副本造成第二套判定（同 `find_unregistered_matrix_resources` 的口径）。
    pub fn all_role_permission_definition_groups() -> RoleResourceGroups {
        vec![
            Self::management_role_resources(),
            Self::executive_role_resources(),
            Self::sales_role_resources(),
            Self::purchase_role_resources(),
            Self::inventory_role_resources(),
            Self::production_core_role_resources(),
            Self::quality_role_resources(),
            Self::finance_role_resources(),
            Self::crm_logistics_hr_role_resources(),
            Self::misc_role_resources(),
        ]
    }

    /// 遍历全部域的角色权限定义，逐角色解析并 diff 出"库里缺失"的授权待写集合。
    ///
    /// 角色解析不到者不静默丢弃，而是记入 `missing_role_codes` 交调用方判红；库里已存在的
    /// **角色级 allowed=true** (resource,action) 逐条跳过，已完整授权的角色自然 0 补写
    /// （可重入），半截授权的角色只补齐缺失项（不吞首建）；同键显式拒绝行记入
    /// `explicit_denied_kept` 点名留痕、不覆盖。
    async fn collect_missing_permission_writes(
        db: &DatabaseConnection,
        existing: &ExistingRoleGrants,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<PermissionWritePlan, InitError> {
        let mut to_insert: Vec<role_permission::ActiveModel> = Vec::new();
        let mut pending_role_ids: Vec<i32> = Vec::new();
        let mut missing_role_codes: Vec<&'static str> = Vec::new();
        let mut explicit_denied_kept: Vec<PermTriple> = Vec::new();
        let mut expected_total: usize = 0;

        for definitions in Self::all_role_permission_definition_groups() {
            for (role_code, resources) in definitions {
                // 应用外壳码：每个角色都必须具备 dashboard/notifications，缺则登录后停在 /403。
                let mut effective: Vec<PermPair> = resources.to_vec();
                for shell in SHELL_PERMISSIONS {
                    if !effective.contains(shell) {
                        effective.push(*shell);
                    }
                }

                let role_model = role::Entity::find()
                    .filter(role::Column::Code.eq(*role_code))
                    .one(db)
                    .await
                    .map_err(|e| {
                        InitError::DatabaseError(format!("查询 {} 角色失败: {}", role_code, e))
                    })?;

                // 角色解析不到：旧写法 `if let Some(r) {..}` 无 else 分支，会静默跳过、
                // 一条不写也不报错（本仓硬教训：init 找不到 code 只 warn+skip =
                // "看起来跑过了其实没写"）。这里点名收集，交由调用方 fail-visible 判红。
                let Some(role) = role_model else {
                    missing_role_codes.push(*role_code);
                    continue;
                };

                // 逐条 diff：仅保留库里缺失"角色级 allowed=true"的 (resource,action) 组合。
                let granted = existing.granted.get(&role.id);
                let denied = existing.denied.get(&role.id);
                let mut missing_perms: Vec<PermPair> = Vec::new();
                for (res, act) in effective {
                    let key = (res.to_string(), act.to_string());
                    if granted.is_some_and(|set| set.contains(&key)) {
                        continue;
                    }
                    if denied.is_some_and(|set| set.contains(&key)) {
                        // 库里是同键显式拒绝：覆盖它会放大授权面（语义变更，本修不做），
                        // 但绝不静默——点名交给调用方留痕。
                        explicit_denied_kept.push((*role_code, res, act));
                        continue;
                    }
                    missing_perms.push((res, act));
                }

                if missing_perms.is_empty() {
                    // 该角色已按矩阵完整授权（可重入分支），跳过。
                    continue;
                }

                expected_total += missing_perms.len();
                pending_role_ids.push(role.id);
                to_insert.extend(Self::make_permission_models(role.id, &missing_perms, now));
            }
        }

        Ok(PermissionWritePlan {
            to_insert,
            pending_role_ids,
            expected_total,
            missing_role_codes,
            explicit_denied_kept,
        })
    }

    /// 落库并做"应写 vs 实写"对账：写失败或实写条数不足应写条数，一律点名判红。
    ///
    /// 返回**实写条数**给调用方留痕，避免日志把"应写"当"已写"播报。
    async fn persist_and_reconcile(
        db: &DatabaseConnection,
        to_insert: Vec<role_permission::ActiveModel>,
        pending_role_ids: Vec<i32>,
        expected_total: usize,
    ) -> Result<usize, InitError> {
        // 写前基线：这些待补角色当前已有行数（写后精确算实写条数用）。
        let before = role_permission::Entity::find()
            .filter(role_permission::Column::RoleId.is_in(pending_role_ids.clone()))
            .count(db)
            .await
            .map_err(|e| InitError::DatabaseError(format!("写前统计角色权限基线失败: {}", e)))?;

        // 落库失败直接上抛（写不进 = 授权没落库 = 必须红），不再只 warn 后假绿。
        role_permission::Entity::insert_many(to_insert)
            .exec(db)
            .await
            .map_err(|e| {
                InitError::DatabaseError(format!(
                    "批量写入角色权限失败（本轮应写 {} 条）: {}",
                    expected_total, e
                ))
            })?;

        // 对账：写后总行数 - 写前基线 = 实写；不足应写即有行未真正落库（约束/触发器/静默丢行），
        // 缺口显式化并判红。
        let after = role_permission::Entity::find()
            .filter(role_permission::Column::RoleId.is_in(pending_role_ids))
            .count(db)
            .await
            .map_err(|e| InitError::DatabaseError(format!("写后角色权限对账计数失败: {}", e)))?;
        let written = after.saturating_sub(before);
        if written < expected_total as u64 {
            return Err(InitError::DatabaseError(format!(
                "角色权限落库对账缺口：应写 {} 条，实写 {} 条（差额 {} 条未落库）",
                expected_total,
                written,
                expected_total as u64 - written
            )));
        }
        Ok(written as usize)
    }

    /// 为指定角色按 resource×action 列表生成权限 ActiveModel（全部 allowed=true）。
    fn make_permission_models(
        role_id: i32,
        resources: &[(&str, &str)],
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<role_permission::ActiveModel> {
        resources
            .iter()
            .map(|(resource, action)| role_permission::ActiveModel {
                id: Default::default(),
                role_id: Set(role_id),
                resource_type: Set(resource.to_string()),
                resource_id: Set(None),
                action: Set(action.to_string()),
                allowed: Set(true),
                permission_code: Set(None),
                created_at: Set(now),
                updated_at: Set(now),
            })
            .collect()
    }

    // ===== 角色权限数据定义（按域分组，每组 ≤50 行）=====

    /// 管理域角色权限定义（管理员 admin / 操作员 operator）。
    fn management_role_resources() -> RoleResourceSlice {
        &[
            // admin：系统管理员，合并原系统管理员与运维的系统管理面。
            (
                "admin",
                &[
                    ("payment-channels", "read"),
                    ("payment-channels", "update"),
                    ("payment-methods", "read"),
                    ("payment-methods", "create"),
                    ("payment-methods", "update"),
                    ("units", "read"),
                    ("units", "create"),
                    ("units", "update"),
                    ("units", "delete"),
                    ("quotation-discount-config", "read"),
                    ("quotation-discount-config", "update"),
                    ("labor-contracts", "read"),
                    ("social-insurance", "read"),
                    ("occupational-health", "read"),
                    ("users", "*"),
                    ("roles", "*"),
                    ("departments", "*"),
                    ("permissions", "*"),
                    ("field-permissions", "*"),
                    ("system-config", "*"),
                    ("number-rules", "read"),
                    ("number-rules", "update"),
                    ("audit-logs", "*"),
                    ("slow-queries", "*"),
                    ("print-templates", "*"),
                    ("print-tasks", "read"),
                    ("print-tasks", "create"),
                    ("print-targets", "*"),
                    ("company-profile", "read"),
                    ("company-profile", "update"),
                    ("data-import", "*"),
                    ("permission-audits", "*"),
                    ("business-trace", "read"),
                    ("bpm-definitions", "read"),
                    ("bpm-templates", "read"),
                    ("system-update-update", "create"),
                    ("system-update-check", "read"),
                    ("system-update-rollback", "create"),
                    ("system-update-upload", "create"),
                    ("system-update-version", "read"),
                    ("system-update-update-status", "read"),
                    ("system-update-local-update", "create"),
                    ("system-update-local-check", "read"),
                    ("system-update-local-releases", "read"),
                    ("system-update-current-version", "read"),
                    ("system-update-tasks", "read"),
                    ("system-update-tasks", "cancel"),
                    ("system-update-backups", "read"),
                    ("system-update-backups", "create"),
                    ("system-update-versions", "read"),
                    ("system-update-versions", "create"),
                    ("scheduler", "read"),
                    ("scheduler", "create"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                ],
            ),
            // operator：操作员，全业务域只读自助查询岗（合并原行政助理的人事侧只读面），
            // data_scope=self 已隔离数据范围。
            (
                "operator",
                &[
                    ("products", "read"),
                    ("orders", "read"),
                    ("customers", "read"),
                    ("suppliers", "read"),
                    ("inventory", "read"),
                    ("purchase-orders", "read"),
                    ("production-orders", "read"),
                    ("dye-batches", "read"),
                    ("quality-inspections", "read"),
                    ("users", "read"),
                    ("departments", "read"),
                    ("oa-announcements", "read"),
                    ("notifications", "read"),
                ],
            ),
        ]
    }

    /// 高管域角色权限定义（总经理 gm，合并原副总经理与部门经理的全域只读监督与导出申请面）。
    fn executive_role_resources() -> RoleResourceSlice {
        &[(
            "gm",
            &[
                // 超折扣阈值与 50 万以上报价审批：总经理既读政策参数，也承担报价最终审批链。
                ("quotation-discount-config", "read"),
                ("quotation-discount-config", "update"),
                ("quotations", "read"),
                ("quotations", "approve"),
                ("quotations", "reject"),
                // 坏账核销二级审批链终点：总经理持核销审批/驳回键，可审批本人提交的核销申请
                // （创建与审批动作分离口径，与报价审批同形）。
                ("bad-debts", "approve"),
                ("bad-debts", "reject"),
                ("period-report-snapshots", "read"),
                ("industry-benchmarks", "read"),
                ("users", "read"),
                ("roles", "read"),
                ("departments", "read"),
                // 用户管理控制台 company 页签数据源 `/company-profile/full` 派生键；
                // 缺此键时 gm 可见页签却 403，形成半开并叠加权限提示。
                ("company-profile", "read"),
                ("products", "read"),
                ("orders", "read"),
                ("customers", "read"),
                ("customers", "export"),
                ("products", "export"),
                ("reports", "read"),
                ("reports", "export"),
                ("suppliers", "read"),
                ("inventory", "read"),
                ("stock-alerts", "read"),
                ("purchase-orders", "read"),
                ("production-orders", "read"),
                ("dye-batches", "read"),
                ("dye-recipes", "read"),
                ("quality-inspections", "read"),
                ("fabric-inspections", "read"),
                ("vouchers", "read"),
                ("budgets", "read"),
                ("cost-collections", "read"),
                ("crm-leads", "read"),
                ("crm-opportunities", "read"),
                ("logistics", "read"),
                ("employees", "read"),
                ("wages", "read"),
                ("bi-analysis", "read"),
                ("page-view", "read"),
                ("dashboard", "read"),
                ("ai-forecast", "read"),
                ("ai-inventory-opt", "read"),
                ("ai-anomaly", "read"),
                ("ai-recommendation", "read"),
                ("ai-recipe-opt", "read"),
                ("ai-quality-pred", "read"),
                ("ai-process-opt", "read"),
                ("ai-summary", "read"),
                ("export-approvals", "create"),
                ("export-approvals", "read"),
                ("customer-prepayments", "*"),
                // 总经理安全日志与统计读面：/login-logs、/alerts、/locked-accounts、/stats
                // 在 /api/v1/erp 根级 merge，路径段即注册资源名，GET 派生 read。
                ("login-logs", "read"),
                ("alerts", "read"),
                ("locked-accounts", "read"),
                ("stats", "read"),
            ],
        )]
    }

    /// 销售域角色权限定义（销售管理 sales_manager / 销售执行 sales_rep）。
    fn sales_role_resources() -> RoleResourceSlice {
        &[
            // sales_manager：销售管理，合并原销售总监与 CRM 经理，承担销售审批与 CRM 监督面。
            (
                "sales_manager",
                &[
                    ("orders", "read"),
                    ("orders", "approve"),
                    ("orders", "reject"),
                    ("fabric-orders", "read"),
                    ("fabric-orders", "approve"),
                    ("fabric-orders", "reject"),
                    ("sales-contracts", "read"),
                    ("sales-contracts", "approve"),
                    ("sales-contracts", "reject"),
                    ("sales-prices", "read"),
                    ("sales-prices", "approve"),
                    ("sales-prices", "reject"),
                    ("sales-returns", "read"),
                    ("sales-returns", "approve"),
                    ("sales-returns", "reject"),
                    ("quotations", "read"),
                    ("quotations", "approve"),
                    ("quotations", "reject"),
                    ("quotation-discount-config", "read"),
                    ("custom-orders", "read"),
                    ("color-cards", "read"),
                    ("statistics", "read"),
                    ("bulk-color-approvals", "read"),
                    ("color-prices", "read"),
                    ("customers", "read"),
                    ("customer-credits", "read"),
                    ("customer-credits", "create"),
                    ("customer-credits", "update"),
                    ("customer-credits", "delete"),
                    ("customer-credits", "release"),
                    ("textile-export-requirements", "read"),
                    ("reports", "read"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                    ("sales-analysis", "read"),
                    ("crm-leads", "read"),
                    ("crm-opportunities", "read"),
                    ("crm-customers", "read"),
                    ("five-dimension", "*"),
                    ("bpm-tasks", "read"),
                    ("bpm-tasks", "approve"),
                    ("bpm-approvals", "create"),
                    ("bpm-instances", "read"),
                    ("bpm-business-relation", "read"),
                    ("bpm-visualization", "read"),
                    ("transfer-approvals", "read"),
                    ("transfer-approvals", "managerapprove"),
                    ("transfer-approvals", "directorapprove"),
                    ("contract-templates", "read"),
                    ("contract-templates", "approve"),
                    ("stock", "read"),
                    ("quality-inspections", "read"),
                    ("logistics", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            // sales_rep：销售执行，合并原 CRM 专员，承担销售建单与客户跟进执行面。
            (
                "sales_rep",
                &[
                    ("orders", "read"),
                    ("orders", "create"),
                    ("orders", "update"),
                    ("orders", "submit"),
                    ("orders", "cancel"),
                    ("orders", "delete"),
                    ("fabric-orders", "read"),
                    ("fabric-orders", "create"),
                    ("custom-orders", "read"),
                    ("custom-orders", "create"),
                    ("custom-orders", "update"),
                    ("custom-orders", "delete"),
                    ("quotations", "read"),
                    ("quotations", "create"),
                    ("quotation-discount-config", "read"),
                    ("quotations", "update"),
                    ("quotations", "submit"),
                    ("quotations", "cancel"),
                    ("sales-contracts", "read"),
                    ("sales-contracts", "create"),
                    ("customers", "read"),
                    ("customers", "create"),
                    ("customers", "update"),
                    ("customers", "delete"),
                    ("customers", "reveal"),
                    ("sales-returns", "read"),
                    ("sales-returns", "create"),
                    ("color-cards", "read"),
                    ("statistics", "read"),
                    ("sales-prices", "read"),
                    ("pieces", "read"),
                    ("export-inspections", "read"),
                    ("textile-export-requirements", "read"),
                    ("transfer-approvals", "read"),
                    ("transfer-approvals", "create"),
                    ("crm-leads", "read"),
                    ("crm-leads", "create"),
                    ("crm-leads", "update"),
                    ("crm-opportunities", "read"),
                    ("crm-opportunities", "create"),
                    ("crm-opportunities", "update"),
                    ("crm-opportunities", "delete"),
                    ("crm-customers", "read"),
                    ("crm-customers", "create"),
                    // 角色合并按域并集补齐：旧 sales_rep / crm_rep 持有的执行面键（合并提交漏授）。
                    ("batches", "read"),
                    ("crm-leads", "delete"),
                    ("dashboard", "read"),
                    ("logistics", "read"),
                    ("products", "read"),
                    ("quality-inspections", "read"),
                    ("sales-analysis", "read"),
                    ("stock", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
        ]
    }

    /// 采购域角色权限定义（采购 purchase，合并原采购经理与采购员的建审执行面）。
    fn purchase_role_resources() -> RoleResourceSlice {
        &[(
            "purchase",
            &[
                ("supplier-qualifications", "read"),
                ("supplier-qualifications", "create"),
                ("purchase-orders", "read"),
                ("purchase-orders", "create"),
                ("purchase-orders", "update"),
                ("purchase-orders", "approve"),
                ("purchase-orders", "reject"),
                ("purchase-receipts", "read"),
                ("purchase-receipts", "create"),
                ("purchase-receipts", "confirm"),
                ("purchase-receipts", "concession"),
                ("purchase-returns", "read"),
                ("purchase-returns", "approve"),
                ("purchase-returns", "reject"),
                ("purchase-contracts", "read"),
                ("purchase-contracts", "approve"),
                ("purchase-contracts", "reject"),
                ("purchase-prices", "read"),
                ("purchase-prices", "approve"),
                ("purchase-prices", "reject"),
                ("purchase-prices", "*"),
                ("suppliers", "read"),
                ("supplier-evaluations", "read"),
                ("supplier-evaluations", "create"),
                ("inventory", "read"),
                ("greige-fabrics", "read"),
                ("sku-mappings", "read"),
                ("sku-mappings", "create"),
                ("sku-mappings", "update"),
                ("sku-mappings", "import"),
                ("sku-mappings", "*"),
                ("supplier-products", "read"),
                ("supplier-products", "create"),
                ("supplier-products", "update"),
                ("supplier-product-colors", "read"),
                ("supplier-product-colors", "create"),
                ("supplier-product-colors", "update"),
                ("products", "read"),
                ("product-categories", "read"),
                // 角色合并按域并集补齐：旧 purchase_clerk / purchase_manager 持有的键（合并提交漏授）。
                ("suppliers", "create"),
                ("suppliers", "update"),
                ("warehouses", "read"),
                ("stock", "read"),
                ("batches", "read"),
                ("reports", "read"),
                ("ap-invoices", "read"),
                ("ap-payments", "read"),
                ("ap-verifications", "read"),
                ("ap-reconciliations", "read"),
                ("ap-aging", "read"),
                ("ap-daily", "read"),
                ("ap-monthly", "read"),
                ("ap-statistics", "read"),
                ("bpm-approvals", "create"),
                ("bpm-business-relation", "read"),
                ("bpm-instances", "read"),
                ("bpm-tasks", "read"),
                ("bpm-tasks", "approve"),
                ("bpm-visualization", "read"),
                ("contract-templates", "read"),
                ("contract-templates", "approve"),
                ("dashboard", "read"),
                ("notifications", "read"),
                ("notifications", "delete"),
            ],
        )]
    }

    /// 库存仓储域角色权限定义（仓储 warehouse，合并原库存经理与仓管的审批与执行面）。
    fn inventory_role_resources() -> RoleResourceSlice {
        &[(
            "warehouse",
            &[
                ("inventory", "read"),
                ("inventory", "create"),
                ("inventory", "update"),
                ("stock", "read"),
                ("stock", "create"),
                ("stock", "update"),
                ("stock", "delete"),
                ("pieces", "read"),
                ("pieces", "print"),
                ("piece-split", "read"),
                ("piece-split", "create"),
                ("transfers", "read"),
                ("transfers", "create"),
                ("transfers", "update"),
                ("transfers", "delete"),
                ("transfers", "approve"),
                ("adjustments", "read"),
                ("adjustments", "create"),
                ("adjustments", "update"),
                ("adjustments", "delete"),
                ("adjustments", "approve"),
                ("adjustments", "reject"),
                ("reservations", "read"),
                ("reservations", "create"),
                ("reservations", "delete"),
                ("counts", "read"),
                ("counts", "create"),
                ("counts", "update"),
                ("counts", "delete"),
                ("counts", "submit"),
                ("counts", "approve"),
                ("counts", "reject"),
                ("batches", "read"),
                ("batches", "create"),
                ("batches", "update"),
                ("batches", "delete"),
                ("scan-receipt", "create"),
                ("products", "read"),
                ("warehouses", "read"),
                ("reports", "read"),
                ("orders", "read"),
                ("custom-orders", "read"),
                ("greige-fabrics", "read"),
                ("greige-fabrics", "create"),
                ("suppliers", "read"),
                ("logistics", "read"),
                ("quality-inspections", "read"),
                ("dashboard", "read"),
                ("notifications", "read"),
                ("notifications", "delete"),
            ],
        )]
    }

    /// 生产核心域角色权限定义（生产 production，合并原生产经理与染色主管的审批与执行面）。
    fn production_core_role_resources() -> RoleResourceSlice {
        &[(
            "production",
            &[
                ("dye-batches", "*"),
                ("dye-recipes", "read"),
                ("dye-recipes", "create"),
                ("dye-recipes", "update"),
                ("dye-recipes", "approve"),
                ("dye-recipes", "reject"),
                ("dye-batch-lifecycle-logs", "*"),
                ("dye-batch-state-rules", "read"),
                ("dye-batch-reworks", "read"),
                ("dye-batch-reworks", "create"),
                ("dye-batch-reworks", "update"),
                ("dye-batch-reworks", "delete"),
                ("dye-batch-reworks", "approve"),
                ("dye-batch-operations", "*"),
                ("dye-batch-operations", "create"),
                ("greige-fabrics", "read"),
                ("greige-fabrics", "create"),
                ("greige-fabrics", "update"),
                ("greige-fabrics", "delete"),
                ("suppliers", "read"),
                ("pieces", "read"),
                ("lab-dip", "read"),
                ("lab-dip", "create"),
                ("lab-dip", "*"),
                ("production-recipes", "read"),
                ("production-recipes", "approve"),
                ("process-routes", "*"),
                ("flow-cards", "*"),
                ("flow-cards", "read"),
                ("flow-cards", "update"),
                ("outsourcing-orders", "*"),
                ("outsourcing-receipts", "*"),
                ("outsourcing-vouchers", "read"),
                ("business-modes", "read"),
                ("capacity", "*"),
                ("scheduling", "*"),
                ("material-shortage", "read"),
                ("bpm-tasks", "read"),
                ("bpm-tasks", "approve"),
                ("bpm-approvals", "create"),
                ("bpm-instances", "read"),
                ("bpm-business-relation", "read"),
                ("bpm-visualization", "read"),
                ("chemical-categories", "*"),
                ("chemical-lots", "*"),
                ("chemical-requisitions", "*"),
                ("chemicals", "*"),
                ("chemicals", "read"),
                ("energy-consumptions", "read"),
                ("energy-meters", "read"),
                ("inventory", "read"),
                ("products", "read"),
                ("products", "create"),
                ("products", "update"),
                ("purchase-orders", "read"),
                ("purchase-receipts", "read"),
                ("stock", "read"),
                ("production-orders", "read"),
                ("production-orders", "create"),
                ("production-orders", "update"),
                ("production-orders", "delete"),
                ("production-orders", "submit"),
                ("production-orders", "approve"),
                ("quality-inspections", "read"),
                ("fabric-inspections", "read"),
                ("batches", "read"),
                ("color-cards", "*"),
                ("color-prices", "*"),
                ("reports", "read"),
                ("statistics", "read"),
                ("dashboard", "read"),
                ("notifications", "read"),
                // 角色合并按域并集补齐：旧 production_manager 持有的通知删除键（合并提交漏授）。
                ("notifications", "delete"),
            ],
        )]
    }

    /// 质量安全域角色权限定义（质量安全 quality_safety，合并原质检经理、检验员与安全员）。
    fn quality_role_resources() -> RoleResourceSlice {
        &[(
            "quality_safety",
            &[
                ("supplier-qualifications", "read"),
                ("quality-inspections", "read"),
                ("quality-inspections", "*"),
                ("quality-issues", "read"),
                ("quality-issues", "create"),
                ("quality-issues", "*"),
                ("quality-standards", "*"),
                ("purchase-receipts", "concession"),
                ("purchase-receipts", "rejudge"),
                ("dye-batches", "read"),
                ("fabric-inspections", "read"),
                ("fabric-inspections", "create"),
                ("fabric-inspections", "*"),
                ("fabric-defects", "read"),
                ("fabric-defects", "*"),
                ("pieces", "read"),
                ("pieces", "print"),
                ("textile-submissions", "read"),
                ("textile-submissions", "create"),
                ("textile-submissions", "update"),
                ("textile-submissions", "*"),
                ("textile-reports", "read"),
                ("textile-reports", "create"),
                ("textile-reports", "update"),
                ("textile-reports", "*"),
                ("textile-test-items", "read"),
                ("textile-test-items", "*"),
                ("textile-limit-rules", "read"),
                ("textile-limit-rules", "*"),
                ("textile-export-requirements", "read"),
                ("textile-export-requirements", "*"),
                ("products", "read"),
                ("production-orders", "read"),
                ("stock", "read"),
                ("safety-records", "*"),
                ("environmental-records", "*"),
                ("chemicals", "read"),
                ("chemical-lots", "read"),
                ("reports", "read"),
                ("audit-logs", "read"),
                ("business-trace", "read"),
                ("bpm-tasks", "read"),
                ("batches", "read"),
                ("dashboard", "read"),
                ("notifications", "read"),
                ("notifications", "delete"),
                // 质量安全本职 8D 报告与导出审批读面：/quality-8d-reports 在模块前缀下
                // 无子资源，派生键即 quality-8d-reports:read；/export-approvals 为根级
                // 直接资源，派生键 export-approvals:read。仅补只读，不扩审批权。
                ("quality-8d-reports", "read"),
                ("export-approvals", "read"),
            ],
        )]
    }

    /// 财务域角色权限定义（财务 finance / 出纳 cashier）。
    fn finance_role_resources() -> RoleResourceSlice {
        &[
            // finance：财务，合并原财务经理与会计的复核记账与制单面。
            (
                "finance",
                &[
                    ("period-report-snapshots", "read"),
                    ("period-report-snapshots", "create"),
                    ("aging-alert-rules", "*"),
                    ("finance-alerts", "*"),
                    ("aging-grades", "*"),
                    ("asset-categories", "*"),
                    ("industry-benchmarks", "read"),
                    ("vouchers", "read"),
                    ("vouchers", "create"),
                    ("vouchers", "update"),
                    ("vouchers", "delete"),
                    ("vouchers", "submit"),
                    ("vouchers", "review"),
                    ("vouchers", "post"),
                    ("vouchers", "unpost"),
                    ("vouchers", "print"),
                    ("vouchers", "export"),
                    ("subjects", "*"),
                    ("fixed-assets", "*"),
                    ("budgets", "*"),
                    ("cost-collections", "*"),
                    ("financial-analysis", "*"),
                    ("fund-management", "*"),
                    ("currencies", "*"),
                    ("exchange-rates", "*"),
                    ("ar-reconciliations", "*"),
                    ("ap-invoices", "read"),
                    ("ap-invoices", "create"),
                    ("ap-invoices", "update"),
                    ("ap-invoices", "approve"),
                    ("ap-payments", "read"),
                    ("ap-verifications", "read"),
                    ("ap-verifications", "create"),
                    ("ap-verifications", "cancel"),
                    ("ap-payment-requests", "read"),
                    ("ap-payment-requests", "create"),
                    ("ap-payment-requests", "update"),
                    ("ap-payment-requests", "submit"),
                    ("ap-reconciliations", "read"),
                    ("ap-reconciliations", "confirm"),
                    ("ap-reconciliations", "create"),
                    ("ap-aging", "read"),
                    ("ap-daily", "read"),
                    ("ap-monthly", "read"),
                    ("ap-statistics", "read"),
                    ("accounting-periods", "*"),
                    ("wages", "read"),
                    ("reports", "read"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                    ("customer-credits", "read"),
                    ("customer-credits", "create"),
                    ("customer-credits", "update"),
                    ("customer-credits", "delete"),
                    ("customer-credits", "release"),
                    ("customer-credits", "approve"),
                    ("customer-credits", "reject"),
                    // 坏账核销二级审批链：财务岗持一级/二级两枚审批动作键，持有者可审批
                    // 本人提交的核销申请（创建与审批动作分离口径，与全站审批权限口径一致）。
                    ("bad-debts", "approve"),
                    ("bad-debts", "reject"),
                    ("customer-prepayments", "read"),
                    ("customer-prepayments", "create"),
                    ("customer-prepayments", "update"),
                    ("ar-invoices", "read"),
                    ("ar-payments", "read"),
                    ("ar-verifications", "read"),
                    ("ar-collections", "read"),
                    ("ar-aging", "read"),
                    ("ar-daily", "read"),
                    ("ar-monthly", "read"),
                    ("ar-statistics", "read"),
                    // 财务总览现金流量与利润/成本卡（OverviewTab.vue）门控键，
                    // 与报表下发页签同源，仅补 read 不扩写面。
                    ("finance-cash-flow", "read"),
                    ("finance-income-statement", "read"),
                    ("customers", "read"),
                    ("suppliers", "read"),
                    ("orders", "read"),
                    ("purchase-orders", "read"),
                    ("stock", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    // 角色合并按域并集补齐：旧 accountant 持有的跨域只读键（合并提交漏授）。
                    ("dye-batches", "read"),
                    ("energy-allocations", "read"),
                    ("greige-fabrics", "read"),
                    ("outsourcing-orders", "read"),
                    ("outsourcing-receipts", "read"),
                    ("production-orders", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            (
                "cashier",
                &[
                    ("fund-management", "read"),
                    ("fund-management", "create"),
                    ("vouchers", "read"),
                    ("vouchers", "create"),
                    // 制单时读取会计科目树（GET /subjects/tree 派生 subjects:read），
                    // 仅补只读键，不授予科目增删改。
                    ("subjects", "read"),
                ],
            ),
        ]
    }

    /// 物流与人力资源域角色权限定义（物流 logistics / 人事 hr）。
    fn crm_logistics_hr_role_resources() -> RoleResourceSlice {
        &[
            (
                "logistics",
                &[
                    ("logistics", "*"),
                    ("logistics", "read"),
                    ("logistics", "create"),
                    ("logistics", "update"),
                    ("ship-orders", "*"),
                    ("ship-orders", "read"),
                    ("orders", "read"),
                    ("inventory", "read"),
                    ("incoterms", "read"),
                    ("incoterms", "create"),
                    ("export-inspections", "read"),
                    ("export-inspections", "print"),
                    ("export-inspections", "create"),
                    ("export-inspections", "update"),
                    ("reports", "read"),
                    ("stock", "read"),
                    ("warehouses", "read"),
                    ("bpm-tasks", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            // hr：人事，合并原人事经理与人事专员的审批与执行面。
            (
                "hr",
                &[
                    ("employees", "read"),
                    ("employees", "create"),
                    ("employees", "update"),
                    ("departments", "read"),
                    ("departments", "create"),
                    ("departments", "update"),
                    ("departments", "delete"),
                    ("wages", "read"),
                    ("wages", "print"),
                    ("wages", "create"),
                    ("wage-rates", "read"),
                    ("wage-rates", "create"),
                    ("wage-rates", "update"),
                    ("wage-rates", "delete"),
                    ("wage-records", "read"),
                    ("wage-records", "create"),
                    ("wage-records", "update"),
                    ("wage-records", "delete"),
                    ("wage-records", "confirm"),
                    ("wage-records", "pay"),
                    ("wage-records", "cancel"),
                    ("wage-records", "export"),
                    ("labor-contracts", "read"),
                    ("social-insurance", "read"),
                    ("occupational-health", "read"),
                    ("reports", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
        ]
    }

    /// 审计与客户门户角色权限定义（审计分析 auditor / 客户外部 customer）。
    fn misc_role_resources() -> RoleResourceSlice {
        &[
            // 客户门户外部账号：门户 GET 已由精确认证豁免放行，服务层按角色码 + 绑定双门；
            // 此处业务分组只保留黑名单对照码。
            (
                "customer",
                &[
                    ("customer-portal", "read"),
                    ("stock", "export"),
                    ("pieces", "print"),
                ],
            ),
            // auditor：审计分析，合并原数据分析岗，只读审计与报表观察面，零写码。
            // 角色码被 utils/admin_checker.rs::AUDITOR_ROLE_CODE 与审计日志查询深度防御硬引用。
            (
                "auditor",
                &[
                    ("permission-audits", "read"),
                    ("audit-logs", "read"),
                    ("reports", "read"),
                    ("slow-queries", "read"),
                    ("contract-templates", "read"),
                    ("export-approvals", "read"),
                    ("period-report-snapshots", "read"),
                    ("industry-benchmarks", "read"),
                    ("reports", "*"),
                    ("bi-analysis", "*"),
                    ("dashboard", "*"),
                    ("sales-analysis", "*"),
                    ("five-dimension", "read"),
                    ("orders", "read"),
                    ("customers", "read"),
                    ("inventory", "read"),
                    ("vouchers", "read"),
                ],
            ),
        ]
    }
}
