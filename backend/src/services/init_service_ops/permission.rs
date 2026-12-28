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
WHERE r.code IN ('gm', 'deputy_gm', 'manager', 'sales_manager', 'sales_director',
                 'finance_manager', 'accountant', 'data_analyst')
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

    /// 管理域角色权限定义（manager 部门经理跨域只读监督 + 导出审批申请人 / operator 全业务域只读）。
    fn management_role_resources() -> RoleResourceSlice {
        &[
            // manager：部门经理，跨业务域只读监督 + 导出审批申请人（39b 导出链的申请侧）。
            // 职责分离重构裁定：不持任何业务资源的 create/update/delete 执行权（执行归各域
            // sales_rep/purchase_clerk/crm_rep 等建单岗），也不持 approve（审批归各域 *_manager
            // 专职岗），四枚 * 通配已按域下放——经理岗只保留"看得全 + 申请导出"两件事。
            (
                "manager",
                &[
                    ("users", "read"),
                    ("roles", "read"),
                    ("departments", "read"),
                    ("products", "read"),
                    ("orders", "read"),
                    // 客户/产品/报表导出：经理是敏感导出审批链的申请人本人（39b/39d/15-05b），
                    // 消费 customers:export / products:export / reports:export 必须 RBAC 放行；
                    // 建改删仍归各域执行岗，此处只补导出这一枚读侧动作。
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
                    ("quality-inspections", "read"),
                    ("vouchers", "read"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                    ("dashboard", "read"),
                    ("export-approvals", "create"),
                    ("export-approvals", "read"),
                ],
            ),
            // operator：操作员，全业务域只读（自助查询岗，data_scope=self 已隔离数据范围）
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
                    // 不授 reports:read：reports 在 COARSE_DOMAIN_RESOURCES.finance 展开集内，
                    // 只持这一枚键就会打开整个财务域壳页（第三方工单 BUG-012/013 实测：
                    // 操作员可见全部 9 个一级菜单、可直达 /finance）。本岗定位是业务域只读，
                    // 报表引擎不在其业务面内；销售/采购/生产/质检四域仍各持本域读键。
                ],
            ),
        ]
    }

    /// 高管域角色权限定义（gm 总经理 / deputy_gm 副总经理，全资源 read + AI 域只读）。
    fn executive_role_resources() -> RoleResourceSlice {
        // V15 ：AI 域只读权限（管理层可查看所有 AI 分析结果）
        &[
            (
                "gm",
                &[
                    // 超折扣审批阈值：总经理既是审批链上的读取方（要知道多少折扣要经审批），
                    // 也是政策参数的写入方之一（阈值决定"多少折扣必须经主管审批"，属管理侧
                    // 政策参数）。两枚键与 m0134 存量库补授的角色集逐字符同源。
                    ("quotation-discount-config", "read"),
                    ("quotation-discount-config", "update"),
                    // 经营分析入口要读期末报表快照与行业基准对标；`/period-report-snapshots`、
                    // `/industry-benchmarks` 的 seg3 即资源码，只授 read，写面归财务责任岗。
                    ("period-report-snapshots", "read"),
                    ("industry-benchmarks", "read"),
                    ("users", "read"),
                    ("roles", "read"),
                    ("departments", "read"),
                    ("products", "read"),
                    ("orders", "read"),
                    ("customers", "read"),
                    ("suppliers", "read"),
                    ("inventory", "read"),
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
                    ("reports", "read"),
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
                ],
            ),
            (
                "deputy_gm",
                &[
                    // 同 gm：经营分析入口读期末报表快照与行业基准对标，均只读。
                    ("period-report-snapshots", "read"),
                    ("industry-benchmarks", "read"),
                    ("users", "read"),
                    ("roles", "read"),
                    ("departments", "read"),
                    ("products", "read"),
                    ("orders", "read"),
                    ("customers", "read"),
                    ("suppliers", "read"),
                    ("inventory", "read"),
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
                    ("reports", "read"),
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
                ],
            ),
        ]
    }

    /// 销售域角色权限定义（V15 P1-14.3-D：sales_manager 仅审批不创建 / sales_rep 仅创建不审批）。
    fn sales_role_resources() -> RoleResourceSlice {
        &[
            // V15 P1-14.3-D：sales_manager 拆分 create 与 approve（SoD 职责分离）
            // 原为 ("orders", "*") 含 create+approve，现改为显式列出审批操作，移除 create
            (
                "sales_manager",
                &[
                    ("orders", "read"),
                    // 职责分离：订单改单/删除归 sales_rep（建单执行岗），本岗只审不建。
                    ("orders", "approve"),
                    ("orders", "reject"),
                    ("fabric-orders", "read"),
                    ("fabric-orders", "approve"),
                    ("fabric-orders", "reject"),
                    // 拒绝键与审批键成对授予同一批角色：/reject 端点与 /approve 端点
                    // 一一对应，缺一侧即前端按钮可达而 RBAC 恒 403（或反向授权悬空）；
                    // 成对性由 tests/contract_wave11_approve_reject_pairing_test.rs 双向钉。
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
                    // 超折扣审批阈值只读：审批人必须看得到"多少折扣要经我批"这条规则值，
                    // 但写权不给执行审批的岗（放宽约束自己的门等于自签扩权）。
                    ("quotation-discount-config", "read"),
                    // 定制订单：建单/改单归 sales_rep，本岗只读监督（无 approve 端点，
                    // 审批语义由 bpm-tasks 承载）。
                    ("custom-orders", "read"),
                    // 色卡读面：写权（建卡/改价）归 dyeing_master，销售主管只读。
                    ("color-cards", "read"),
                    // 色卡日统计读面（GET /color-cards/statistics/daily）与色卡读面同批授予。
                    ("statistics", "read"),
                    // 大货批色单读面：批色审批由主管岗推进，读权限与色卡读面同归销售主管；
                    // 只给 read，降等与发送客户等写面仍不在本岗授权内。
                    ("bulk-color-approvals", "read"),
                    ("color-prices", "read"),
                    // 客户主数据：写权归 crm_rep/sales_rep，本岗只读监督（无自建自改）。
                    ("customers", "read"),
                    ("customer-credits", "read"),
                    // 纺织品安全合规域：报价与订单侧只读出口市场要求登记面
                    // （裁定六面之一"能被报价与订单侧读到"；送检与报告明细不给销售）
                    ("textile-export-requirements", "read"),
                    ("reports", "read"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                    ("sales-analysis", "read"),
                    // BPM 审批面：键由 `/api/v1/erp/bpm/{第四段}` 经消歧派生。审批提交端点是
                    // POST /bpm/tasks/approve（末段 approve 属路径动作关键字）；审批中心执行入口是
                    // POST /bpm/approval/execute，execute 不是关键字，故该面只有 create 形态键。
                    // 不授 bpm-tasks:create（转办与催办）、不授 bpm-process:create（发起由业务单据
                    // 提交端点在服务层内部调用）、不授定义/版本/模板/监控面（流程配置权等于给自己
                    // 开审批权，与本仓 create 与 approve 拆岗口径冲突）。
                    ("bpm-tasks", "read"),
                    ("bpm-tasks", "approve"),
                    ("bpm-approvals", "create"),
                    ("bpm-instances", "read"),
                    ("bpm-business-relation", "read"),
                    ("bpm-visualization", "read"),
                    // 客户转移审批经理腿（POST /crm/transfer-approvals/{id}/manager-approve
                    // 的运行时动作码 managerapprove，URL 末段经理审批的合规形态，经
                    // PATH_ACTION_SEGMENT_MAP 显式映射派生）。只授读与经理审批动作、**不授**
                    // create：建单归 sales_rep、审批归本岗，"能建单的人不能自批"与
                    // orders/quotations 的建审分离同口径（SoD）。拒绝分支与通过共用本腿
                    // （请求体 approved 布尔），无独立 reject 端点，故无 reject 成对行。
                    ("transfer-approvals", "read"),
                    ("transfer-approvals", "managerapprove"),
                    // 合同模板（销售侧合同）：法务复核后启用，经理岗只读与复核启用面。
                    // update（模板维护/改条款正文）归 system_admin，本岗不持改权。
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
            (
                "sales_rep",
                &[
                    ("orders", "read"),
                    ("orders", "create"),
                    ("orders", "update"),
                    // 销售订单流转：提交、撤销、删除都是建单人推进自身草稿的动作，
                    // 四个端点（POST /{id}/submit、POST /{id}/cancel、DELETE /{id}、
                    // PUT /{id}）在 handler 内先经 assert_order_ownership 证归属
                    // 再触达 service，故本岗只授 RBAC 键，行级越权由归属门兜底；
                    // 审批通过/拒绝仍归 sales_manager（SoD 建审分离，与 quotations 同口径）。
                    ("orders", "submit"),
                    ("orders", "cancel"),
                    ("orders", "delete"),
                    ("fabric-orders", "read"),
                    ("fabric-orders", "create"),
                    // 定制订单建改删：建单执行归本岗（原误挂在 sales_manager 通配下，
                    // 职责分离收窄后落点归执行岗；改单/删除经归属门兜底，无 approve 端点）。
                    ("custom-orders", "read"),
                    ("custom-orders", "create"),
                    ("custom-orders", "update"),
                    ("custom-orders", "delete"),
                    ("quotations", "read"),
                    ("quotations", "create"),
                    // 超折扣审批阈值只读：建单岗要在提交前看到本行折扣是否已超阈（阈值是
                    // 提交被强制进审批流的规则值），写权归管理侧政策岗，不给建单岗。
                    ("quotation-discount-config", "read"),
                    // 报价单流转：改单、提交、撤销都是建单人推进自身草稿的动作，
                    // 三个端点（PUT /quotations/{id}、POST /{id}/submit、POST /{id}/cancel）
                    // 在 handler 内先经 get_by_id_scoped 证归属再触达 service，
                    // 故本岗只授 RBAC 键，行级越权由归属门兜底；审批通过/拒绝仍归 sales_manager。
                    ("quotations", "update"),
                    ("quotations", "submit"),
                    ("quotations", "cancel"),
                    // 销售合同建单与订单转合同：本岗负责起草合同（手工建单 POST
                    // /sales/sales-contracts 与销售订单转合同 POST /sales/sales-contracts/
                    // from-order/{id} 运行期同派生为 sales-contracts:create；转合同预填读口
                    // GET /sales/sales-contracts/preview-from-order/{id} 派生 sales-contracts:read）。
                    // 审批通过/拒绝仍归 sales_manager（SoD 建审分离，与 quotations 同口径），
                    // 本岗不授 approve/reject，成对性锁见 tests/contract_wave11_approve_reject_pairing_test.rs。
                    ("sales-contracts", "read"),
                    ("sales-contracts", "create"),
                    ("customers", "read"),
                    ("customers", "create"),
                    // PII 按需揭示（POST /crm/customers/{id}/pii/reveal 的运行时键，
                    // 与 m0086 存量补授/e2e SEED 三通道同口径；每次揭示强制留痕）
                    ("customers", "reveal"),
                    ("sales-returns", "read"),
                    ("sales-returns", "create"),
                    ("color-cards", "read"),
                    ("statistics", "read"),
                    ("sales-prices", "read"),
                    // 发货对话框第四维匹号候选来自 GET /inventory/pieces（只读，不授打印）
                    ("pieces", "read"),
                    // 出口商检：销售代表可读自己出口订单对应的商检单与结论（只读，
                    // 建单/登记结果属报关岗，不越界授予）。
                    ("export-inspections", "read"),
                    // 纺织品安全合规域：报价前核对目标市场加验口径，只读登记面。
                    ("textile-export-requirements", "read"),
                    // 客户转移审批建单面：本岗发起转移申请（POST /crm/transfer-approvals
                    // 派生 create 键）并回读自己提交的单（read 键，行级可见面仍由数据范围
                    // 按申请人下推）。**不授** managerapprove/directorapprove 两枚审批键
                    // ——能建单的人不能自批（SoD，与本域 orders/quotations 建审分离同口径）。
                    ("transfer-approvals", "read"),
                    ("transfer-approvals", "create"),
                    ("crm-leads", "create"),
                    ("crm-leads", "delete"),
                    ("crm-leads", "read"),
                    ("crm-leads", "update"),
                    ("products", "read"),
                    ("stock", "read"),
                    ("quality-inspections", "read"),
                    ("logistics", "read"),
                    ("sales-analysis", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            // 销售总监：大客户转单二级审批的终审腿（POST /crm/transfer-approvals/{id}/
            // director-approve 的运行时动作码 directorapprove，URL 末段总监审批的合规形态，
            // 经 PATH_ACTION_SEGMENT_MAP 显式映射派生、与经理腿彼此独立）。
            // 只授读与总监审批动作、不授 create 与 managerapprove——总监不建单、不代经理批，
            // 三级动作各归各岗（建单 sales_rep、经理腿 sales_manager、总监腿本岗）。
            // 角色码必须同步在 role.rs::build_front_business_roles 在册，否则闸门②点名判红。
            (
                "sales_director",
                &[
                    ("transfer-approvals", "read"),
                    ("transfer-approvals", "directorapprove"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                ],
            ),
        ]
    }

    /// 采购域角色权限定义（V15 P1-14.3-D：purchase_manager 仅审批不创建 / purchase_clerk 仅创建不审批）。
    fn purchase_role_resources() -> RoleResourceSlice {
        &[
            // V15 P1-14.3-D：purchase_manager 拆分 create 与 approve（SoD 职责分离）
            // 原为 ("purchase-orders", "*") 含 create+approve，现改为显式列出审批操作，移除 create
            (
                "purchase_manager",
                &[
                    // 供应商资质到期扫描 `POST /supplier-qualifications/scan-expiry-warnings`：
                    // 末段不在动作关键字表，按方法派生为 create，故采购主管需 read+create 双键。
                    ("supplier-qualifications", "read"),
                    ("supplier-qualifications", "create"),
                    ("purchase-orders", "read"),
                    // 职责分离：订单改删归 purchase_clerk（建单执行岗），本岗只审不建不改。
                    ("purchase-orders", "approve"),
                    ("purchase-orders", "reject"),
                    ("purchase-receipts", "read"),
                    // 收货确认的真实端点是 POST /receipts/{id}/confirm，`confirm` 在动作关键字表内
                    // ⇒ 运行期键为 purchase-receipts:confirm；原先的 approve 行没有对应端点，
                    // 属悬空授权（点了也只会 403），改按真实键授予。
                    ("purchase-receipts", "confirm"),
                    // 让步接收＝对不合格品的放行决定，由采购经理与质量经理共签；
                    // 不授建单收货的采购员与仓管（职责分离，键语义见迁移
                    // business/m0090_grant_purchase_receipt_concession_rejudge.rs）
                    ("purchase-receipts", "concession"),
                    ("purchase-returns", "read"),
                    ("purchase-returns", "approve"),
                    ("purchase-returns", "reject"),
                    // 拒绝键与审批键成对授予同一批角色（同 sales 域口径，
                    // 成对性锁见 tests/contract_wave11_approve_reject_pairing_test.rs）
                    ("purchase-contracts", "read"),
                    ("purchase-contracts", "approve"),
                    ("purchase-contracts", "reject"),
                    ("purchase-prices", "read"),
                    ("purchase-prices", "approve"),
                    ("purchase-prices", "reject"),
                    ("sku-mappings", "read"),
                    // 对照表的改删导入归 purchase_clerk（执行岗），本岗只读监督。
                    // 供应商商品/色号目录：写权归 purchase_clerk，本岗只读；保密口径不变
                    // （销售角色一律不授）。
                    ("supplier-products", "read"),
                    ("supplier-product-colors", "read"),
                    // 供应商档案与评价：建改归 purchase_clerk，本岗只读监督（原 * 通配含建改）。
                    ("suppliers", "read"),
                    ("supplier-evaluations", "read"),
                    ("inventory", "read"),
                    // 坯布采购与到货核对需读坯布档案；只授读，建档与改删仍归生产与仓储岗
                    ("greige-fabrics", "read"),
                    // 对照表/转采购需读我方产品目录（我方内部主数据，非供应商保密信息）
                    ("products", "read"),
                    // 产品分类树（同为我方内部主数据；对照表维护页挂载即拉
                    // GET /product-categories/tree，缺码该页对采购岗恒 403 —— CI
                    // 矩阵 purchaser 真缺口，裁定 R-6：补真实种子而非前端降级隐藏）
                    ("product-categories", "read"),
                    ("reports", "read"),
                    // BPM 审批面，键派生判据同 sales_manager 分组。
                    ("bpm-tasks", "read"),
                    ("bpm-tasks", "approve"),
                    ("bpm-approvals", "create"),
                    ("bpm-instances", "read"),
                    ("bpm-business-relation", "read"),
                    ("bpm-visualization", "read"),
                    // 采购侧合同模板：法务复核后启用，经理岗只读与复核启用面；
                    // 模板维护（update）归 system_admin，本岗不持改权。
                    ("contract-templates", "read"),
                    ("contract-templates", "approve"),
                ],
            ),
            (
                "purchase_clerk",
                &[
                    ("purchase-orders", "read"),
                    ("purchase-orders", "create"),
                    ("purchase-orders", "update"),
                    ("purchase-receipts", "read"),
                    ("purchase-receipts", "create"),
                    // 建单与确认收货同线（与采购经理一致按真实键 confirm 授予）；
                    // 让步与改判仍不授本岗——见 quality 域的 concession/rejudge 分配。
                    ("purchase-receipts", "confirm"),
                    ("suppliers", "read"),
                    ("inventory", "read"),
                    // 坯布采购与到货核对需读坯布档案；只授读，建档与改删仍归生产与仓储岗
                    ("greige-fabrics", "read"),
                    ("purchase-prices", "read"),
                    ("sku-mappings", "read"),
                    ("sku-mappings", "create"),
                    ("sku-mappings", "update"),
                    // 批量导入是对照表的成批建单通路，与建单同授予本岗
                    ("sku-mappings", "import"),
                    // 供应商商品/色号目录（采购员可建可改，对照表父级数据维护主力；保密域不授销售）
                    ("supplier-products", "read"),
                    ("supplier-products", "create"),
                    ("supplier-products", "update"),
                    ("supplier-product-colors", "read"),
                    ("supplier-product-colors", "create"),
                    ("supplier-product-colors", "update"),
                    // 对照表/转采购需读我方产品目录（我方内部主数据，非供应商保密信息）
                    ("products", "read"),
                    // 产品分类树：同 purchase_manager 口径（R-6）
                    ("product-categories", "read"),
                    ("purchase-contracts", "read"),
                    ("purchase-prices", "*"),
                    ("sku-mappings", "*"),
                    ("supplier-evaluations", "create"),
                    ("supplier-evaluations", "read"),
                    ("supplier-qualifications", "read"),
                    ("suppliers", "create"),
                    ("suppliers", "update"),
                    ("warehouses", "read"),
                    ("stock", "read"),
                    ("ap-invoices", "read"),
                    ("ap-payments", "read"),
                    ("ap-verifications", "read"),
                    ("ap-reconciliations", "read"),
                    ("ap-aging", "read"),
                    ("ap-daily", "read"),
                    ("ap-monthly", "read"),
                    ("ap-statistics", "read"),
                    ("bpm-tasks", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
        ]
    }

    /// 库存仓储域角色权限定义（inventory_manager 库存经理 / warehouse_keeper 仓管员 /
    /// warehouse_manager 仓库经理）。
    fn inventory_role_resources() -> RoleResourceSlice {
        &[
            (
                "inventory_manager",
                &[
                    // 职责分离：库存经理只审批 + 只读监督，建/改/删执行权归仓管 warehouse_keeper
                    // （与销售/采购域同构：经理审批、执行岗建单）。通配收窄为 read；
                    // transfers/adjustments/counts 的 approve/reject 是本岗审批本职，保留。
                    ("inventory", "read"),
                    ("stock", "read"),
                    // 匹号领域（GET /inventory/pieces）与成品布入库标签
                    // （GET /inventory/pieces/{id}/print）。键名 `pieces:read` / `pieces:print`
                    // 由 URL 段推导（middleware/permission.rs::extract_resource_info 对模块前缀
                    // inventory 取 segment4），与 `inventory:*` 不同源、不被其覆盖；
                    // 缺码则非 admin 的库存经理整页 403（本波 匹号选择器、 标签即此形态）。
                    // 存量库由迁移 m0069 同口径补授，e2e 侧由 global-setup 的
                    // SEED_ROLE_EXTRA_PERMISSIONS 同口径补授，三处清单一致性由
                    // tests/contract_wave7_piece_permission_grant_test.rs 双向钉。
                    ("pieces", "read"),
                    ("pieces", "print"),
                    ("piece-split", "read"),
                    ("transfers", "read"),
                    // 调拨只有 /approve 端点（无 /reject），不授 reject 防悬空授权。
                    ("transfers", "approve"),
                    ("adjustments", "read"),
                    ("adjustments", "approve"),
                    ("adjustments", "reject"),
                    ("reservations", "read"),
                    ("counts", "read"),
                    ("counts", "approve"),
                    ("counts", "reject"),
                    ("batches", "read"),
                    // stock-alerts:* 原为悬空键（/inventory/stock/alerts 派生 stock:read，
                    // 无独立 stock-alerts 资源），职责分离收窄时删除死授权。
                    ("products", "read"),
                    ("warehouses", "read"),
                    ("reports", "read"),
                    // 坯布建档：本岗继承 warehouse_manager（已并入本岗）的 read+create，
                    // 供应商下拉只需读。
                    ("greige-fabrics", "read"),
                    ("greige-fabrics", "create"),
                    ("suppliers", "read"),
                ],
            ),
            (
                "warehouse_keeper",
                &[
                    ("inventory", "read"),
                    ("inventory", "create"),
                    ("inventory", "update"),
                    ("stock", "read"),
                    ("stock", "create"),
                    ("stock", "update"),
                    ("stock", "delete"),
                    // 仓管收发发货需按四维选匹（/inventory/pieces）并打印成品布入库标签
                    ("pieces", "read"),
                    ("pieces", "print"),
                    // 职责分离：库存经理收窄为审批+只读后，调拨/盘点/调整/批次/预留/
                    // 拆匹的建改删执行权归仓管（与销售/采购执行岗同构）。
                    // approve/reject 不授本岗——审批归 inventory_manager。
                    ("transfers", "read"),
                    ("transfers", "create"),
                    ("transfers", "update"),
                    ("transfers", "delete"),
                    ("counts", "read"),
                    ("counts", "create"),
                    ("counts", "update"),
                    ("counts", "delete"),
                    ("counts", "submit"),
                    ("adjustments", "read"),
                    ("adjustments", "create"),
                    ("adjustments", "update"),
                    ("adjustments", "delete"),
                    ("batches", "read"),
                    ("batches", "create"),
                    ("batches", "update"),
                    ("batches", "delete"),
                    ("reservations", "read"),
                    ("reservations", "create"),
                    ("reservations", "delete"),
                    ("piece-split", "create"),
                    // 逐匹扫码入库（`POST /scanner/scan-receipt`）：仓管是收货现场持扫码枪的
                    // 执行人，缺这一枚细键则扫码入库对仓管一律 403。`scanner` 是模块前缀，
                    // 资源段取其下第四段 scan-receipt（utils/path_utils.rs），运行时键
                    // `scan-receipt:create` 不被 inventory:* 与 pieces:* 覆盖（精确匹配）。
                    // 只授 create（写面就是这一件事），不授 read/update/delete——该端点只有
                    // POST 一面，多授的动作是永不命中的死码授权。
                    ("scan-receipt", "create"),
                    ("products", "read"),
                    ("warehouses", "read"),
                    // 发货必须读已批销售订单与本厂定制单：`/sales/orders` 派生键是默认分支的
                    // `orders`（非 `sales`），`/custom-orders` 派生 `custom-orders`；两枚都只授
                    // read，写面仍由销售/定制域岗位持有。行级仍受各自 data_scope 过滤，
                    // 授 read 不等于可见他人行。
                    ("orders", "read"),
                    ("custom-orders", "read"),
                    // 仓管代做坯布建档需新建坯布行并读供应商下拉（建档表单里供应商字段
                    // 可选），只授读与建，不授改删
                    ("greige-fabrics", "read"),
                    ("greige-fabrics", "create"),
                    ("suppliers", "read"),
                    ("logistics", "read"),
                    ("quality-inspections", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
        ]
    }

    /// 生产核心域角色权限定义（production_manager / dyeing_master / finishing_master / lab_technician）。
    fn production_core_role_resources() -> RoleResourceSlice {
        &[
            (
                "production_manager",
                &[
                    ("dye-batches", "*"),
                    // 建审分离：dye-recipes/dye-batch-reworks/production-recipes 的建改删
                    // 执行归染色主管 dyeing_master（已持对应通配），生产经理只审批 + 只读。
                    ("dye-recipes", "read"),
                    ("dye-recipes", "approve"),
                    ("dye-recipes", "reject"),
                    ("dye-batch-lifecycle-logs", "*"),
                    ("dye-batch-state-rules", "read"),
                    ("dye-batch-reworks", "read"),
                    ("dye-batch-reworks", "approve"),
                    ("dye-batch-operations", "*"),
                    ("greige-fabrics", "read"),
                    // 生产经理是坯布建档岗，需直接新建坯布行并读供应商下拉作来源候选
                    // （建档表单里供应商字段可选，缺供应商读权时下拉整列被拒）；
                    // 建档行的改与撤同属建档岗本职（原 greige_manager 的通配收窄为显式键，
                    // 删除端点存在，delete 必须落在一个岗位，否则端点对非超管不可达）。
                    ("greige-fabrics", "create"),
                    ("greige-fabrics", "update"),
                    ("greige-fabrics", "delete"),
                    ("suppliers", "read"),
                    // 生产侧按匹跟踪（委外发料/收回、流转卡报工）需读匹号领域行
                    ("pieces", "read"),
                    // 化验室打样：经理审阅与对色登记/复样开卡（读 + 建），
                    // 打样执行面同由执行岗持有。
                    ("lab-dip", "read"),
                    ("lab-dip", "create"),
                    ("production-recipes", "read"),
                    ("production-recipes", "approve"),
                    ("process-routes", "*"),
                    ("flow-cards", "*"),
                    ("outsourcing-orders", "*"),
                    ("outsourcing-receipts", "*"),
                    ("business-modes", "read"),
                    ("capacity", "*"),
                    ("scheduling", "*"),
                    ("material-shortage", "read"),
                    // BPM 审批面，键派生判据同 sales_manager 分组。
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
                    ("energy-consumptions", "read"),
                    ("energy-meters", "read"),
                    // 坯布建档沿用本岗原有最小面 read+create（greige_manager 的
                    // greige-fabrics:* 随角色合并带入，按最小授权口径不保留通配）。
                    ("inventory", "read"),
                    ("outsourcing-vouchers", "read"),
                    // 产品主数据建档维护：原由部门经理的 products:* 覆盖，经理收窄为
                    // 只读监督后落到本岗（生产建档岗，坯布/产品档案同源维护）。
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
                    ("quality-inspections", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            (
                "dyeing_master",
                &[
                    // 染缸批次页的坯布下拉读 greige_fabric（GET /production/greige-fabrics），
                    // 缺 read 键时该请求 403、前端吞错后下拉静默为空，批次建不出来。
                    ("greige-fabrics", "read"),
                    ("dye-batches", "*"),
                    ("dye-batch-lifecycle-logs", "read"),
                    ("dye-batch-operations", "*"),
                    // 验收返工单：染色主管执行建改删，approve 归生产经理（建审分离）
                    ("dye-batch-reworks", "read"),
                    ("dye-batch-reworks", "create"),
                    ("dye-batch-reworks", "update"),
                    ("dye-batch-reworks", "delete"),
                    ("dye-recipes", "read"),
                    ("dye-recipes", "create"),
                    ("production-recipes", "read"),
                    ("chemicals", "read"),
                    ("chemical-lots", "read"),
                    ("flow-cards", "read"),
                    ("flow-cards", "update"),
                    ("color-cards", "*"),
                    ("color-prices", "*"),
                    ("color-prices", "read"),
                    ("dye-batch-operations", "create"),
                    ("dye-batches", "read"),
                    ("dye-batches", "update"),
                    // 建审分离：染色主管只建改、不审批（dye-recipes/production-recipes 的
                    // approve 归生产经理），删通配中的 approve 与重复键。
                    ("dye-recipes", "update"),
                    ("fabric-inspections", "read"),
                    ("lab-dip", "*"),
                    ("production-orders", "create"),
                    ("production-orders", "read"),
                    ("production-orders", "update"),
                    ("reports", "read"),
                    ("statistics", "read"),
                ],
            ),
        ]
    }

    /// 生产扩展域角色权限定义（dye_recipe_master / greige_manager / chemical_manager / maintenance_supervisor）。
    /// 质量域角色权限定义（qc_manager 质量经理 / quality_inspector 质检员 / fabric_inspector 面料检验员）。
    fn quality_role_resources() -> RoleResourceSlice {
        &[
            (
                "qc_manager",
                &[
                    // 职责分离：具体检验执行（建改删）归 quality_inspector 检验员，
                    // 本岗（质量经理）只读监督 + 让步/改判审批；不持自建自改权。
                    ("quality-inspections", "read"),
                    ("fabric-inspections", "read"),
                    ("fabric-defects", "read"),
                    // 质量体系主数据（问题/标准/纺织品安全判定表）维护权归本岗，
                    // 检验员无落点，保留完整面。
                    ("quality-issues", "*"),
                    ("quality-standards", "*"),
                    // 质量经理既可放行让步，也可推翻既有质检结论（两枚键同授本岗，
                    // 但都不授采购员——避免"自判自放"）
                    ("purchase-receipts", "concession"),
                    ("purchase-receipts", "rejudge"),
                    ("dye-batches", "read"),
                    ("production-orders", "read"),
                    ("reports", "read"),
                    ("business-trace", "read"),
                    // 纺织品安全合规域：质量经理持有判定表维护权（限值矩阵可维护是裁定
                    // 硬要求）与送检、报告、主数据、出口要求全集；写口审计靠会话注入。
                    ("textile-submissions", "*"),
                    ("textile-reports", "*"),
                    ("textile-test-items", "*"),
                    ("textile-limit-rules", "*"),
                    ("textile-export-requirements", "*"),
                ],
            ),
            (
                "quality_inspector",
                &[
                    // 质检需读供应商资质判定来料是否属已核准供方，只读。
                    ("supplier-qualifications", "read"),
                    ("quality-inspections", "*"),
                    ("quality-issues", "read"),
                    ("quality-issues", "create"),
                    // 复检改判由质检执行：不授任何采购岗，避免采购自判自改
                    ("purchase-receipts", "rejudge"),
                    ("dye-batches", "read"),
                    ("fabric-inspections", "read"),
                    ("fabric-inspections", "create"),
                    // 验布打卷产出成品布 → 标签面板读匹行并可打印
                    ("pieces", "read"),
                    ("pieces", "print"),
                    // 纺织品安全合规域：质检员执行送检与报告登记与童装核查录入与判定，
                    // 但判定表与项目主数据的维护权不授（改限值不能经手执行人，qc_manager 独持）；
                    // 出口要求只读（对单时核对客户加验口径）。
                    ("textile-submissions", "read"),
                    ("textile-submissions", "create"),
                    ("textile-submissions", "update"),
                    ("textile-reports", "read"),
                    ("textile-reports", "create"),
                    ("textile-reports", "update"),
                    ("textile-test-items", "read"),
                    ("textile-limit-rules", "read"),
                    ("textile-export-requirements", "read"),
                    ("fabric-defects", "*"),
                    ("fabric-inspections", "*"),
                    ("products", "read"),
                    ("quality-standards", "read"),
                    ("production-orders", "read"),
                    ("stock", "read"),
                    ("bpm-tasks", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
        ]
    }

    /// 财务域角色权限定义（finance_manager / accountant / cashier / cost_accountant）。
    fn finance_role_resources() -> RoleResourceSlice {
        &[
            (
                "finance_manager",
                &[
                    // 财务侧配置主数据责任岗：期末快照可读可生成，账龄预警规则/档位/资产类别
                    // 全权（这些段的 CRUD 由 seg3 直接派生），行业基准仅读作对标取数。
                    ("period-report-snapshots", "read"),
                    ("period-report-snapshots", "create"),
                    ("aging-alert-rules", "*"),
                    // 财务预警台账与手工触发扫描同属财务岗职责，此前整段资源名在矩阵里无一行授权，
                    // 除超管外任何岗位都碰不到，触发口等于不可委派。
                    ("finance-alerts", "*"),
                    ("aging-grades", "*"),
                    ("asset-categories", "*"),
                    ("industry-benchmarks", "read"),
                    // 财务经理复核记账岗：复核(review)、记账(post)、反记账(unpost) + 只读；
                    // 凭证建单/改单/删/提交归 accountant（建审分离，派生键见 middleware
                    // PATH_ACTION_KEYWORDS）。print/export 随读授予（展示面）。
                    ("vouchers", "read"),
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
                    // ===== 应付族 AP 审核与报表面 =====
                    // 业务面只授“读加审核动作”，制单面（建单、改单、提交、核销）留在
                    // accountant 分组。role_conflicts 内置默认把 accountant 与 finance_manager
                    // 设为“财务制单与审核互斥”，两岗各持半程才成立。审核动作只取真实派生键，
                    // ap-invoices 的 approve 由 AP 前缀下 invoices 段的 approve 末段派生
                    // （末段命中 PATH_ACTION_KEYWORDS），ap-reconciliations 的 confirm 由
                    // reconciliations 段的 confirm 末段派生，它是 PENDING 转 CONFIRMED 并生成
                    // 对账确认凭证，属确认面而非制单面。
                    // ap-payment-requests 刻意只授读，该资源的 approve 与 reject 端点都在册，
                    // 但请款服务的 check_approval_permission 另按角色表 code 字面值（admin 与
                    // manager）分级硬门，本岗码不在其列，矩阵授审核键也放行不了，入口判责留在
                    // 真正的责任模块，不靠扩授权掩盖。
                    // ap-payments 同样刻意只授读，付款执行面（建单、改单、确认）本轮未定岗
                    // （出纳按口径不持任何 AP 族键），不擅自改挂到管理岗。
                    ("ap-invoices", "read"),
                    ("ap-invoices", "approve"),
                    ("ap-payments", "read"),
                    ("ap-verifications", "read"),
                    ("ap-payment-requests", "read"),
                    ("ap-reconciliations", "read"),
                    ("ap-reconciliations", "confirm"),
                    // 账龄与报表面四枚只授读：四本账只有 AP 前缀下 reports 段的 aging、daily、
                    // monthly、statistics 四条 GET 端点在册，seg3 为 ap 且 reports 是其嵌套
                    // 子模块，资源名落在 seg5 并经 RESOURCE_NAME_MAP 消歧为本表四个权威名，
                    // 可派生动作仅 read 一种。
                    // 同族 ar-reconciliations 用通配是因为它具备真实的增删改面（GET、POST、PUT、
                    // DELETE 端点齐全），报表四本没有写端点，给通配只会造出看着全权、实则只有读
                    // 的悬空授权，故按“只授可被真实派生的键”逐枚写 read。
                    ("ap-aging", "read"),
                    ("ap-daily", "read"),
                    ("ap-monthly", "read"),
                    ("ap-statistics", "read"),
                    ("accounting-periods", "*"),
                    ("wages", "read"),
                    ("reports", "read"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                    // 客户信用面（资源段 customer-credits 由 /api/v1/erp/crm/customer-credits
                    // 的第四段派生，已在 init_service.rs 的 PERMISSION_RESOURCES 在册）：
                    // 授信、调整、占用释放与停用都归财务审核处置岗，故五枚动作全授。
                    // 评级设置/占用/调整/停用/评估这些 POST 端点的末段（rating/occupy/adjust/
                    // deactivate/evaluate）都不在路径动作关键字表内，一律按方法派生成 create，
                    // 因此 create 与 release 必须同岗，只给 release 会出现能释放不能占用的半截授权。
                    // print 不授：客户信用打印在前端零调用方，授了等于给无人使用的口子扩面。
                    // 键集与存量库通道 migration/src/domain/customer_credit_family_grant 逐字符
                    // 同源，一致性由 tests/contract_customer_credit_family_grant_channels_test.rs
                    // 双向钉住。
                    ("customer-credits", "read"),
                    ("customer-credits", "create"),
                    ("customer-credits", "update"),
                    ("customer-credits", "delete"),
                    ("customer-credits", "release"),
                    ("ar-invoices", "read"),
                    ("ar-payments", "read"),
                    ("ar-verifications", "read"),
                    ("ar-collections", "read"),
                    ("ar-aging", "read"),
                    ("ar-daily", "read"),
                    ("ar-monthly", "read"),
                    ("ar-statistics", "read"),
                    ("customers", "read"),
                    ("suppliers", "read"),
                    ("orders", "read"),
                    ("purchase-orders", "read"),
                    ("stock", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            (
                "accountant",
                &[
                    // 记账岗只读财务配置主数据（快照/账龄规则档位/资产类别/行业基准），
                    // 编辑权仍由 finance_manager 持有。
                    ("period-report-snapshots", "read"),
                    ("aging-alert-rules", "read"),
                    ("aging-grades", "read"),
                    ("asset-categories", "read"),
                    ("industry-benchmarks", "read"),
                    // 会计制单岗：凭证建单/改单/删草稿 + 提交；复核(review)、记账(post)、
                    // 反记账(unpost) 归 finance_manager（建审分离，派生键见 middleware
                    // PATH_ACTION_KEYWORDS 的 review/post/unpost）。print/export 属展示面随读授予。
                    ("vouchers", "read"),
                    ("vouchers", "create"),
                    ("vouchers", "update"),
                    ("vouchers", "delete"),
                    ("vouchers", "submit"),
                    ("vouchers", "print"),
                    ("vouchers", "export"),
                    ("subjects", "read"),
                    ("fixed-assets", "read"),
                    ("fixed-assets", "create"),
                    ("currencies", "read"),
                    ("exchange-rates", "read"),
                    ("ar-reconciliations", "read"),
                    ("ar-reconciliations", "create"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                    // ===== 应付族（AP）·制单与记账面 =====
                    // 口径为“会计有 AP 读，出纳不要”，故五枚业务面全给读，报表四本不给本岗
                    // （ap-aging、ap-daily、ap-monthly、ap-statistics 归 finance_manager）。
                    // 写面按“没有该写就没有对应记账职责的合法入口”逐条判定，一律不放大。
                    // ap-invoices 的建单是手工录入应付单的唯一入口（应付单服务的
                    // create_manual），同键还捆绑 auto-generate 那条 POST（从收货单自动生成
                    // 应付单），两者末段都不是动作关键字，派生不出第二个键。
                    // ap-invoices 的改单必需，自动生成的应付单落 DRAFT 状态，而应付单服务
                    // update 的状态门只放 DRAFT 通过，不给改单则本岗无法修正金额、发票日期与
                    // 付款条件，只能退回超管代改。不给删单（草稿可用改单修正，删单属管理面，
                    // 同族 ar-reconciliations 本岗也只有读与建单），不给审核（与 finance_manager
                    // 制单审核互斥），不给导出与打印（展示面，非记账必需）。
                    // ap-verifications 的建单是核销本身（manual_verify 与 auto_verify 两条 POST
                    // 均派生建单键），它写核销单并回写应付单余额，属记账职责。撤核必需，错核
                    // 只能靠 restore_invoices_on_cancel 回滚余额，不给则错核永久污染应付余额，
                    // 且应用内无任何更正入口。
                    // ap-payment-requests 的建单与改单是请款单制单。提交必需，submit 末段派生
                    // 同名动作键，不提交则单据永远停在草稿、付款流程无入口，而提交是制单岗
                    // 动作而非审核动作。不给审核与拒绝（审核面，且该资源审核另受 service 层
                    // 角色码硬门，见上），不给删单与打印。
                    // ap-reconciliations 的建单是生成对账单与自动对账（generate_reconciliation
                    // 与 auto_reconcile_all 两条 POST 均派生建单键），与本岗既有的
                    // ar-reconciliations 读与建单同族同权，对账本就是本岗职责原文所列。
                    // 已知捆绑，dispute 末段不在 PATH_ACTION_KEYWORDS 内，同样派生建单键，
                    // 故授建单即同时放出差异标记面，拆开需先改中间件动作词表，本轮不靠少授掩盖。
                    // ap-payments 只授读，付款执行面不属制单岗，判责见 finance_manager 分组。
                    ("ap-invoices", "read"),
                    ("ap-invoices", "create"),
                    ("ap-invoices", "update"),
                    ("ap-payments", "read"),
                    ("ap-verifications", "read"),
                    ("ap-verifications", "create"),
                    ("ap-verifications", "cancel"),
                    ("ap-payment-requests", "read"),
                    ("ap-payment-requests", "create"),
                    ("ap-payment-requests", "update"),
                    ("ap-payment-requests", "submit"),
                    ("ap-reconciliations", "read"),
                    ("ap-reconciliations", "create"),
                    // 客户信用面：记账岗可查看信用评级、建评级、改额度与账期。停用（delete）
                    // 与额度释放（release）属审核处置面，按内置的财务制单与审核互斥留在
                    // finance_manager，本岗不授；print 同理不授（前端零调用方）。键集与存量库
                    // 通道 migration/src/domain/customer_credit_family_grant 逐字符同源。
                    ("customer-credits", "read"),
                    ("customer-credits", "create"),
                    ("customer-credits", "update"),
                    ("cost-collections", "*"),
                    ("dye-batches", "read"),
                    ("energy-allocations", "read"),
                    ("greige-fabrics", "read"),
                    ("outsourcing-orders", "read"),
                    ("outsourcing-receipts", "read"),
                    ("production-orders", "read"),
                    // vouchers 由上方 ("vouchers","*") 覆盖，合并成本会计时不再重复登记
                    // create/read——同 (role,resource,action) 重复落行会撞
                    // uq_role_permissions_role_resource_action，新装库 Setup 初始化直接失败。
                    ("wages", "read"),
                ],
            ),
            (
                "cashier",
                &[
                    ("fund-management", "read"),
                    ("fund-management", "create"),
                    ("vouchers", "read"),
                    ("vouchers", "create"),
                ],
            ),
        ]
    }

    /// CRM/物流/人力资源域角色权限定义（crm_manager / crm_rep / logistics_coordinator / customs_specialist / hr_manager / hr_specialist）。
    fn crm_logistics_hr_role_resources() -> RoleResourceSlice {
        &[
            (
                "crm_manager",
                &[
                    // 职责分离：线索/商机/客户档案的建改删执行归 crm_rep，
                    // 本岗（经理）只读监督；customer-credits/five-dimension/sales-analysis
                    // 无专员执行岗落点且授信有三通道锁，经理岗保留完整面。
                    ("crm-leads", "read"),
                    ("crm-opportunities", "read"),
                    ("crm-customers", "read"),
                    ("customers", "read"),
                    ("customer-credits", "*"),
                    ("five-dimension", "*"),
                    ("sales-analysis", "*"),
                    ("reports", "read"),
                    ("bi-analysis", "read"),
                    ("page-view", "read"),
                ],
            ),
            (
                "crm_rep",
                &[
                    ("crm-leads", "read"),
                    ("crm-leads", "create"),
                    ("crm-leads", "update"),
                    ("crm-opportunities", "read"),
                    ("crm-opportunities", "create"),
                    ("crm-opportunities", "update"),
                    ("crm-opportunities", "delete"),
                    ("crm-customers", "read"),
                    ("crm-customers", "create"),
                    ("customers", "read"),
                    ("customers", "create"),
                    ("customers", "update"),
                    ("customers", "delete"),
                    // PII 按需揭示（POST /crm/customers/{id}/pii/reveal 的运行时键，
                    // 与 sales_rep/m0086/e2e SEED 三通道同口径；每次揭示强制留痕）
                    ("customers", "reveal"),
                ],
            ),
            // 客户服务：线索域四动作（read/create/update/delete），与
            // frontend/e2e/global-setup.ts SEED_ROLE_EXTRA_PERMISSIONS.customer_service
            // 的动作集逐码对齐（资源名取注册表/前端常量 `permissions.ts` 的规范码
            // crm-leads，e2e extras 用的是 /crm/leads 消歧前的运行时段 leads，
            // 两码同源一名之差，见本分组下方运行时资源段备注）。
            // 角色本体已由 role.rs 播种但矩阵此前无分组 ⇒ 角色级授权零行 ⇒ 登录后
            // 路由守卫送 /403；本分组同时让其经 SHELL_PERMISSIONS 拿到
            // dashboard/notifications 读，落地页恢复。
            // 刻意**不**附带 customers/crm-customers/商机等别岗码：data-scope-isolation
            // 用例的 403 必须来自行级归属校验（check_resource_owner，文案层判"无权限"），
            // 越界扩权会把拒绝来源层上移到 RBAC，破坏该安全断言的层级判据。
            // 运行时键同源：`/crm/leads` 的 URL 段派生已由
            // utils/path_utils.rs::resolve_module_prefixed_resource 消歧到本规范码
            // ("crm","leads") → crm-leads，与注册表登记名一致，故本授权行在 RBAC 匹配层
            // 真实命中（crm_manager/crm_rep 的同域既有码同时被复活）。
            (
                "logistics_coordinator",
                &[
                    ("logistics", "*"),
                    ("ship-orders", "*"),
                    ("orders", "read"),
                    ("inventory", "read"),
                    ("incoterms", "read"),
                    // 出口商检：物流协同跟踪出货需读商检单并打印报关随附单据（不建单、不改判结论）。
                    ("export-inspections", "read"),
                    ("export-inspections", "print"),
                    ("reports", "read"),
                    ("export-inspections", "create"),
                    ("export-inspections", "update"),
                    ("incoterms", "create"),
                    ("logistics", "create"),
                    ("logistics", "read"),
                    ("logistics", "update"),
                    ("ship-orders", "read"),
                    ("stock", "read"),
                    ("warehouses", "read"),
                    ("bpm-tasks", "read"),
                    ("batches", "read"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                    ("notifications", "delete"),
                ],
            ),
            (
                "hr_manager",
                &[
                    // 人事域职责分离：hr_manager 只读监督 + 工资审批（confirm/pay），
                    // 员工/部门/工价/工资记录的建改删执行归 hr_specialist。
                    // employees 当前无已注册端点（只读监督面预留读权，端点落地前无实际可达路径）。
                    ("employees", "read"),
                    ("departments", "read"),
                    ("wages", "read"),
                    ("wages", "print"),
                    ("wage-rates", "read"),
                    ("wage-records", "read"),
                    ("wage-records", "confirm"),
                    ("wage-records", "pay"),
                    ("wage-records", "export"),
                    ("users", "read"),
                    ("roles", "read"),
                    ("reports", "read"),
                ],
            ),
            (
                "hr_specialist",
                &[
                    // 人事执行岗：员工/部门/工价/工资记录的建改删（含工价启停、工资计算/撤销），
                    // 审批（confirm/pay）归 hr_manager，执行岗不自审。
                    // 动作键口径：activate/disable/calculate 不在 PATH_ACTION_KEYWORDS，POST 派生
                    // create，由各资源 create 键覆盖；cancel 在关键字表，须显式授。
                    ("employees", "read"),
                    ("employees", "create"),
                    ("employees", "update"),
                    ("departments", "read"),
                    ("departments", "create"),
                    ("departments", "update"),
                    ("departments", "delete"),
                    ("wages", "read"),
                    ("wages", "create"),
                    ("wage-rates", "read"),
                    ("wage-rates", "create"),
                    ("wage-rates", "update"),
                    ("wage-rates", "delete"),
                    ("wage-records", "read"),
                    ("wage-records", "create"),
                    ("wage-records", "update"),
                    ("wage-records", "delete"),
                    ("wage-records", "cancel"),
                    ("users", "read"),
                ],
            ),
        ]
    }

    /// 其他域角色权限定义（safety_officer 安全员 / system_admin 系统管理员 / data_analyst 数据分析师 / admin_assistant 行政助理）。
    fn misc_role_resources() -> RoleResourceSlice {
        &[
            // 客户门户外部账号：门户 GET 已由精确认证豁免放行，服务层按角色码 + 绑定双门；
            // 此处业务分组只保留黑名单对照码，让 33b 的“持码仍 403”前提不依赖 E2E 临时补授。
            (
                "customer",
                &[
                    ("customer-portal", "read"),
                    ("stock", "export"),
                    ("pieces", "print"),
                ],
            ),
            (
                "safety_officer",
                &[
                    ("safety-records", "*"),
                    ("environmental-records", "*"),
                    ("chemicals", "read"),
                    ("chemical-lots", "read"),
                    ("reports", "read"),
                    ("audit-logs", "read"),
                ],
            ),
            // 审计员：只读审计面，写法对齐上列 safety_officer 的只读审计授权
            // （audit-logs/reports 仅 read，零写码，最小授权）。
            // 该角色码被 utils/admin_checker.rs::AUDITOR_ROLE_CODE 与
            // handlers/audit_log_handler.rs（审计日志查询 admin/auditor 双角色深度
            // 防御）硬引用，必须是 roles 表在册岗位（由 role.rs 同码播种）而非
            // e2e 补建 fixture；缺册时闸门②点名判红，不会静默。
            // /audit-logs 的资源段是 seg3 直接资源（audit-logs 自身即注册码），
            // 本授权行运行期可命中，与 audit_log_handler 的角色深度防御双层一致。
            (
                "auditor",
                &[
                    // 权限审计页 `GET /permission-audits`：seg3 派生 permission-audits，
                    // 审计岗需只读。
                    ("permission-audits", "read"),
                    ("audit-logs", "read"),
                    ("reports", "read"),
                    // 这两页的路由 meta 就是 `audit-logs:read`（auditor 已持），页面进得去而
                    // API 派生键各自独立——缺下面两行会稳定 403，构成"入口可达、内容死态"。
                    // slow-queries 是直接资源：`/slow-queries` 与 `/slow-queries/stats` 均派生到
                    // 注册名 slow-queries，故授 slow-queries:read 即同时覆盖列表面与统计面。
                    ("export-approvals", "read"),
                    ("slow-queries", "read"),
                    // 合同模板法务复核面：审计/合规岗只读查看模板与条款正文
                    ("contract-templates", "read"),
                ],
            ),
            (
                "admin",
                &[("payment-channels", "read"), ("payment-channels", "update")],
            ),
            (
                "system_admin",
                &[
                    // 超折扣审批阈值配置面：系统管理岗负责政策参数的落地维护，读写两枚键
                    // 与 m0134 存量库补授的角色集逐字符同源（update 只给 gm 与本岗）。
                    ("quotation-discount-config", "read"),
                    ("quotation-discount-config", "update"),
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
                    // 打印任务提交/查询：系统管理岗需要发起打印并回查任务终态。按最小授权
                    // 只授 read + create（无 update/delete）；业务岗不授（用户裁定，不自签扩权）。
                    ("print-tasks", "read"),
                    ("print-tasks", "create"),
                    // 打印目标管理（配置打印机/打印机池）：与 print-templates 同族的系统配置面，
                    // 由系统管理岗全权维护；业务岗不授。派发改为真设备后，无目标配置则打印不可达，
                    // 故该写面对 system_admin 必备。
                    ("print-targets", "*"),
                    // 公司档案（单例抬头主数据）：全量读 `GET /company-profile/full` 派生
                    // company-profile:read，全量替换 `PUT /company-profile/full` 派生
                    // company-profile:update。本波只授 system_admin（最小权限）；含敏感工商/
                    // 税务/银行列与 logo 写面，是否再授财务/审计属后续待裁，不在本波自签扩权。
                    // 公开投影 `GET /company-profile` 走 AUTH_ONLY 豁免、不需要权限码，不在授权面。
                    ("company-profile", "read"),
                    ("company-profile", "update"),
                    ("data-import", "*"),
                    ("permission-audits", "*"),
                    ("business-trace", "read"),
                    // BPM 流程定义与流程模板的读面。两页路由门控分别是 bpm-definitions:read
                    // 与 bpm-templates:read，键由 `/api/v1/erp/bpm` 的第四段经消歧派生，两枚
                    // 资源名都已登记在 utils/path_utils.rs 的映射与 init_service.rs 的
                    // PERMISSION_RESOURCES，此处只授已可派生的在册键。系统管理岗负责流程配置，
                    // 缺键时两个入口对其隐去；审批执行面（bpm-tasks 与 bpm-approvals）刻意不授，
                    // 保持"配置流程的人不是执行审批的人"这一拆岗口径。
                    ("bpm-definitions", "read"),
                    ("bpm-templates", "read"),
                ],
            ),
            // 系统运维岗：系统更新整段高危敏感面（二进制替换、版本回滚、上传安装）。
            // 授予与 utils/path_utils.rs 消歧、init_service.rs 注册逐字符一致的全部读写键
            // （读取面用 read，写入面按派生规则用 create 与 tasks 的 cancel），
            // 并补齐应用外壳 dashboard、notifications 读码（该岗登录后需进主框架）。
            // 角色 code ops 由 role.rs 同码播种，深度防御判定见 utils/admin_checker.rs
            // 与 handlers/system_update_handler.rs，与 admin 一样可执行系统更新写操作。
            (
                "ops",
                &[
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
                    // 周期任务可观测面（/scheduler/jobs 清单、执行历史、手动触发）：
                    // 与系统更新整段同属运维面，scheduler:create 覆盖 POST trigger 腿。
                    ("scheduler", "read"),
                    ("scheduler", "create"),
                    ("dashboard", "read"),
                    ("notifications", "read"),
                ],
            ),
            (
                "data_analyst",
                &[
                    // 数据分析岗读期末报表快照与行业基准作建模对标取数，均只读。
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
            (
                "admin_assistant",
                &[
                    ("users", "read"),
                    ("users", "create"),
                    ("users", "update"),
                    ("departments", "read"),
                    ("oa-announcements", "*"),
                    ("notifications", "read"),
                    ("notifications", "create"),
                ],
            ),
        ]
    }
}
