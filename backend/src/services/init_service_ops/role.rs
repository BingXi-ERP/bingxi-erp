//! 默认角色创建子模块（init_service_ops/role）
//!
//! 从原 `init_service.rs` 迁移的角色创建方法：
//! - create_default_roles / find_existing_admin_role / create_admin_role / batch_insert_roles
//! - build_operator_role / build_business_roles / build_role_active_model
//!
//! 内置角色是权限模板的快速套用面，按业务域粗合并到 15 个：管理员、总经理、财务、出纳、
//! 人事、采购、销售管理、销售执行、生产、操作员、仓储、物流、质量安全、审计分析、客户外部。
//! 合并只收敛角色定义与授权矩阵，账号实际权限、审计与行级约束仍以账号自身授权为准。
use crate::models::role;
use crate::services::init_service::{InitError, InitService};
use crate::utils::admin_checker::ADMIN_ROLE_CODE;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};

impl InitService {
    pub(crate) async fn create_default_roles(&self) -> Result<role::Model, InitError> {
        //  v6 P0-1 修复：使用 ADMIN_ROLE_CODE 常量替代硬编码 "admin"，
        // 与 admin_checker.rs 保持单一真相源，避免角色编码变更时多处不同步。
        let admin_role = match self.find_existing_admin_role().await? {
            Some(existing) => existing,
            None => self.create_admin_role().await?,
        };

        // 无条件补建全部内置角色：写入侧已按 code 做 ON CONFLICT DO NOTHING（同 code 天然
        // 幂等，可重入），并且失败不再只 warn —— 建不出角色 = 授权链断，必须红。
        let mut all_new_roles = vec![Self::build_operator_role()];
        all_new_roles.extend(Self::build_business_roles());
        self.batch_insert_roles(all_new_roles).await?;

        Ok(admin_role)
    }

    async fn find_existing_admin_role(&self) -> Result<Option<role::Model>, InitError> {
        role::Entity::find()
            .filter(role::Column::Code.eq(ADMIN_ROLE_CODE))
            .one(self.db.as_ref())
            .await
            .map_err(|e| {
                let err_msg = format!("{}", e);
                if err_msg.contains("does not exist") || err_msg.contains("relation") {
                    InitError::DatabaseError("数据库表不存在，需要先初始化数据库".to_string())
                } else {
                    InitError::DatabaseError(format!("查询角色失败: {}", e))
                }
            })
    }

    async fn create_admin_role(&self) -> Result<role::Model, InitError> {
        let admin_role = role::ActiveModel {
            id: Default::default(),
            name: Set("管理员".to_string()),
            code: Set(ADMIN_ROLE_CODE.to_string()),
            description: Set(Some("系统管理员".to_string())),
            permissions: Set(Some("[\"*\"]".to_string())),
            is_system: Set(true),
            // V15 ：admin 角色数据范围为 all（全部数据）
            data_scope: Set("all".to_string()),
            created_at: Set(chrono::Utc::now()),
            updated_at: Set(chrono::Utc::now()),
        };
        admin_role
            .insert(self.db.as_ref())
            .await
            .map_err(|e| InitError::DatabaseError(format!("创建管理员角色失败: {}", e)))
    }

    /// 批量补建默认角色。
    ///
    /// 幂等与 fail-visible 口径：按 `code` 走 `ON CONFLICT DO NOTHING`（重复 init 不报错、
    /// 不产生第二行），但**写失败必须上抛**——角色建不出，`permission.rs` 的矩阵就没有落点，
    /// 旧写法 `warn!("批量创建角色失败…可能部分已存在")` 后照常返回成功，正是
    /// "看起来跑过了其实没写"的静默形态（CI E6 上游断链的放大器）。
    async fn batch_insert_roles(&self, roles: Vec<role::ActiveModel>) -> Result<(), InitError> {
        role::Entity::insert_many(roles)
            .on_conflict(
                sea_orm::sea_query::OnConflict::column(role::Column::Code)
                    .do_nothing()
                    .to_owned(),
            )
            .exec(self.db.as_ref())
            .await
            .map(|_| ())
            .map_err(|e| {
                InitError::DatabaseError(format!(
                    "批量创建默认角色失败，角色权限矩阵将无落点: {}",
                    e
                ))
            })
    }

    fn build_operator_role() -> role::ActiveModel {
        role::ActiveModel {
            id: Default::default(),
            name: Set("操作员".to_string()),
            code: Set("operator".to_string()),
            description: Set(Some("操作员".to_string())),
            permissions: Set(Some(
                "[\"product:view\", \"inventory:view\", \"sales:view\"]".to_string(),
            )),
            is_system: Set(true),
            // V15 ：operator 角色数据范围为 self（仅本人数据）
            data_scope: Set("self".to_string()),
            created_at: Set(chrono::Utc::now()),
            updated_at: Set(chrono::Utc::now()),
        }
    }

    fn build_business_roles() -> Vec<role::ActiveModel> {
        // V15 ：补齐业务角色（仅创建角色记录，权限在 create_default_role_permissions 中配置）
        // 覆盖面料行业 ERP 全业务场景：管理/销售/采购/库存/生产/质量/财务/CRM/物流/人力/安全/IT
        // V15 ：每个角色配置 data_scope（all/dept/self）
        // 元组第四项为 data_scope：all（管理层）/ dept（经理）/ self（执行角色）
        let now = chrono::Utc::now();
        let mut roles = Self::build_front_business_roles(now);
        roles.extend(Self::build_back_business_roles(now));
        roles
    }

    fn build_front_business_roles(now: chrono::DateTime<chrono::Utc>) -> Vec<role::ActiveModel> {
        // 角色码必须与 init_service_ops/permission.rs 的矩阵分组同码：只在这里播种、
        // 矩阵里没有分组，该角色就是零授权面——超管旁路只认 code == admin，is_system 不授予
        // 任何权限，连 dashboard/notifications 这两枚应用外壳码也只随分组下发，
        // 被指派该角色的用户登录即停在 /403。
        let tuples: &[(&str, &str, &str, &str)] = &[
            // 管理层 → all
            ("总经理", "gm", "全公司最高管理权限", "all"),
            // 销售域
            ("销售管理", "sales_manager", "销售业务管理与审批", "dept"),
            ("销售执行", "sales_rep", "销售订单录入与客户跟进", "self"),
            // 小程序客户门户外部账号：与 Web 共用账号权限体系，门户读面按
            // role.code == "customer" 硬门 + users.customer_id 显式绑定双重判定。
            ("客户外部账号", "customer", "小程序客户门户只读账号", "self"),
            // 采购域
            ("采购", "purchase", "采购业务管理与执行", "dept"),
            // 库存仓储域
            ("仓储", "warehouse", "库存管理与仓库收发", "dept"),
            // 生产域（面料行业深化）
            ("生产", "production", "生产计划与染色执行", "dept"),
        ];
        tuples
            .iter()
            .map(|(name, code, desc, scope)| {
                Self::build_role_active_model(name, code, desc, scope, now)
            })
            .collect()
    }

    fn build_back_business_roles(now: chrono::DateTime<chrono::Utc>) -> Vec<role::ActiveModel> {
        let tuples: &[(&str, &str, &str, &str)] = &[
            // 质量安全域
            (
                "质量安全",
                "quality_safety",
                "质量体系管理与安全环保合规",
                "dept",
            ),
            // 财务域
            ("财务", "finance", "财务管理与凭证处理", "dept"),
            ("出纳", "cashier", "资金收付与银行对账", "self"),
            // 物流域
            ("物流", "logistics", "运单管理与物流跟踪", "self"),
            // 人力资源域
            ("人事", "hr", "员工管理与考勤工资", "dept"),
            // 审计岗位：permission.rs 矩阵已给 ("auditor", 只读审计面) 分组，角色必须
            // 同码在册，否则闸门②（角色码解析不到）点名判红；且
            // utils/admin_checker.rs::AUDITOR_ROLE_CODE 与 handlers/audit_log_handler.rs
            // 的运行期深度防御按该 code 判定，它不能只是 e2e 补建 fixture。
            // data_scope=all：审计/报表为跨域只读观察面（授权侧零写码），
            // 与同区管理员的 all 口径一致，不按 self 过滤即无法履行全量审计职责；
            // 审计端点另有 handler 层 admin/auditor 角色门。
            ("审计分析", "auditor", "审计与数据分析只读查询", "all"),
        ];
        tuples
            .iter()
            .map(|(name, code, desc, scope)| {
                Self::build_role_active_model(name, code, desc, scope, now)
            })
            .collect()
    }

    fn build_role_active_model(
        name: &str,
        code: &str,
        desc: &str,
        scope: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> role::ActiveModel {
        role::ActiveModel {
            id: Default::default(),
            name: Set(name.to_string()),
            code: Set(code.to_string()),
            description: Set(Some(desc.to_string())),
            permissions: Set(None),
            is_system: Set(true),
            // V15 ：配置数据范围（all/dept/self）
            data_scope: Set(scope.to_string()),
            created_at: Set(now),
            updated_at: Set(now),
        }
    }
}
