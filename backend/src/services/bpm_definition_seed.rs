//! 出厂内置 BPM 审批流程定义种子落库
//!
//! 报价/销售/采购/生产/导出审批的提交审批链路都以 `start_process(process_key=...)` 查找
//! ACTIVE 流程定义为前置门（五个提交审批入口各自以固定编码发起，且都是
//! fail-closed：查不到定义即拒绝提交并回滚业务状态）。系统出厂时该表为空，五个提交审批入口
//! 必然失败——本模块把「出厂即可用」的流程定义以幂等方式补种到位。
//!
//! 幂等口径与内置打印模板种子一致：`INSERT ... ON CONFLICT (code) DO NOTHING`，仅补缺失编码，
//! **绝不覆盖**既有行（用户在流程定义页对节点/审批人的任何调整永不受启动重跑影响）。
//! 唯一例外：销售订单/生产订单首节点出厂初始形态是绑定单个 admin 用户的单人审批，与岗位审批
//! 口径冲突；启动/初始化时若发现存量首节点仍是该旧单人形态，则更新为对应岗位（sales_manager /
//! production_manager）全部启用用户的或签配置。已是或签新配置的定义不再重写。
//!
//! 节点图形态按定义自带形态判别构造，与业务发起侧同源：常规审批链为单节点人工审批
//! （`start_event → user_task → end_event` 三节点两条边）；导出审批链为按风险等级分叉的
//! 两级图（`l1_approve` 之后低风险直达 `end`，非低风险经 `l2_approve` 再到 `end`）。
//! 销售订单/生产订单首节点以 `assignee_ids` + 顶层 `node_modes.approve_task="orsign"` 配成
//! 或签：审批引擎原生按或签为每位处理人各建一枚 `bpm_task`。其余流程沿用指定具体用户的单人配置。
//!
//! 审批人锚点（不硬编码任何用户）：单人流程取「admin 角色下 ID 最小的启用用户」——admin 角色编码取
//! 初始化链路定义的真实角色码（utils::admin_checker::ADMIN_ROLE_CODE），与权限域同源；
//! 销售/生产或签流程在种子执行时动态查对应岗位角色的启用用户 ID 列表，用户增减后重启/初始化
//! 会按当前启用用户刷新（已更新为或签的定义不再重写）。
//! 角色或启用用户不存在时（系统尚未完成初始化）记 warn 并跳过：这是部署时序前提而非缺陷静默，
//! 完成初始化后（初始化链路内会当场补种一次）或服务重启后启动链会自动补齐，全程显式日志。

use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use tracing::{info, warn};

use crate::models::{bpm_process_definition, role, user};
use crate::utils::admin_checker::ADMIN_ROLE_CODE;
use crate::utils::error::AppError;

/// 流程定义「激活」状态取值：与发起审批时的定义查找过滤值逐字符相同（大写 ACTIVE），
/// 单一词表形态沿用建表默认值 DRAFT / 查找值 ACTIVE 的既有约定，不另立第二套状态常量。
const DEFINITION_STATUS_ACTIVE: &str = "ACTIVE";

/// 销售订单审批首节点对应的岗位角色编码：种子按该角色全部启用用户生成或签处理人。
const SALES_MANAGER_ROLE_CODE: &str = "sales_manager";

/// 生产订单审批首节点对应的岗位角色编码：种子按该角色全部启用用户生成或签处理人。
const PRODUCTION_MANAGER_ROLE_CODE: &str = "production_manager";

/// 内置定义的节点图形态判别：出厂清单里不同流程的图构造不同，落库时按各自形态构造，
/// 避免把两级审批链降级成单节点而使二级审批腿消失。
#[derive(Clone, Copy)]
enum BuiltinApprovalGraph {
    /// 单节点人工审批：start_event → user_task → end_event
    SingleNode,
    /// 按风险等级分叉的两级审批：一级通过后低风险直达结束，非低风险进入二级审批
    ExportRiskTiered,
}

/// 出厂内置审批流程定义清单（编码必须与提交审批链路发起侧的 process_key 逐字符相同）。
struct BuiltinApprovalDefinition {
    code: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    graph: BuiltinApprovalGraph,
    /// 首节点或签岗位角色编码：销售/生产订单审批指向对应岗位角色；None 表示沿用单人 admin 锚点。
    target_role_code: Option<&'static str>,
}

/// 五个提交审批入口对应的出厂流程定义：编码来源为业务发起侧
/// （报价单提交、销售订单提交、采购订单提交、生产订单提交、导出审批申请提交
/// 各自的 start_process 调用），名称/分类与既有测试种子与业务标题口径一致。
const BUILTIN_APPROVAL_DEFINITIONS: &[BuiltinApprovalDefinition] = &[
    BuiltinApprovalDefinition {
        code: "quotation_approval",
        name: "报价单审批流程",
        category: "sales",
        description: "出厂内置：报价单提交后的单节点人工审批链路，审批人默认绑定 admin 角色首个启用用户，可在流程定义页调整",
        graph: BuiltinApprovalGraph::SingleNode,
        target_role_code: None,
    },
    BuiltinApprovalDefinition {
        code: "sales_order_approval",
        name: "销售订单审批流程",
        category: "sales",
        description: "出厂内置：销售订单提交后的单节点或签审批链路，审批人取 sales_manager 岗位全部启用用户，可在流程定义页调整",
        graph: BuiltinApprovalGraph::SingleNode,
        target_role_code: Some(SALES_MANAGER_ROLE_CODE),
    },
    BuiltinApprovalDefinition {
        code: "purchase_order_approval",
        name: "采购订单审批流程",
        category: "purchase",
        description: "出厂内置：采购订单提交后的单节点人工审批链路，审批人默认绑定 admin 角色首个启用用户，可在流程定义页调整",
        graph: BuiltinApprovalGraph::SingleNode,
        target_role_code: None,
    },
    BuiltinApprovalDefinition {
        code: "production_order_approval",
        name: "生产订单审批流程",
        category: "production",
        description: "出厂内置：生产订单提交后的单节点或签审批链路，审批人取 production_manager 岗位全部启用用户，可在流程定义页调整",
        graph: BuiltinApprovalGraph::SingleNode,
        target_role_code: Some(PRODUCTION_MANAGER_ROLE_CODE),
    },
    BuiltinApprovalDefinition {
        code: "export_approval",
        name: "导出审批流程",
        category: "system",
        description: "出厂内置：导出审批提交后按风险等级走一级或二级的审批链路，审批人默认绑定 admin 角色首个启用用户，可在流程定义页调整",
        graph: BuiltinApprovalGraph::ExportRiskTiered,
        target_role_code: None,
    },
];

/// 构建单节点人工审批的流程配置（nodes/edges 唯一生成出口，保证种子形态一致）。
///
/// 入参 `assignee_user_id` 为审批任务绑定的具体用户 ID（users.id 正整数）；
/// 传给审批引擎的节点解析函数（resolve_first_task_node / resolve_node_assignee）消费。
fn build_single_node_approval_config(assignee_user_id: i32) -> serde_json::Value {
    serde_json::json!({
        "nodes": [
            { "id": "start", "name": "提交审批", "type": "start_event" },
            {
                "id": "approve_task",
                "name": "人工审批",
                "type": "user_task",
                "assignee_type": "user",
                "assignee_value": assignee_user_id,
            },
            { "id": "end", "name": "完成", "type": "end_event" },
        ],
        "edges": [
            { "source": "start", "target": "approve_task" },
            { "source": "approve_task", "target": "end" },
        ],
    })
}

/// 构建单节点或签审批流程配置：首节点以 `assignee_ids` 配全部岗位启用用户，
/// 顶层 `node_modes.approve_task="orsign"` 让引擎为每位处理人各建一枚待办。
///
/// 入参 `assignee_user_ids` 为岗位角色启用用户 ID 列表（至少一人，调用方保证）；
/// `assignee_value` 保留首个处理人，兼容按单人字段回读的历史形状。
fn build_single_node_orsign_config(assignee_user_ids: &[i32]) -> serde_json::Value {
    let assignee_value = assignee_user_ids.first().copied().unwrap_or_default();
    let assignee_ids: Vec<i32> = assignee_user_ids.to_vec();
    serde_json::json!({
        "nodes": [
            { "id": "start", "name": "提交审批", "type": "start_event" },
            {
                "id": "approve_task",
                "name": "人工审批",
                "type": "user_task",
                "assignee_type": "user",
                "assignee_value": assignee_value,
                "assignee_ids": assignee_ids,
            },
            { "id": "end", "name": "完成", "type": "end_event" },
        ],
        "edges": [
            { "source": "start", "target": "approve_task" },
            { "source": "approve_task", "target": "end" },
        ],
        "node_modes": { "approve_task": "orsign" },
    })
}

/// 构建按风险等级分叉的两级审批流程图（导出审批出厂形态，节点/边与发起侧条件求值口径同源）。
///
/// 入参 `assignee_user_id` 为两级审批任务绑定的具体用户 ID（users.id 正整数）；
/// 传给审批引擎的节点解析与边条件求值函数（resolve_node_assignee / evaluate_bpm_condition）
/// 消费，条件变量 `risk_level` 由导出审批发起侧经 variables 传入实例。
fn build_export_risk_tiered_approval_config(assignee_user_id: i32) -> serde_json::Value {
    serde_json::json!({
        "nodes": [
            { "id": "start", "name": "提交审批", "type": "start_event" },
            {
                "id": "l1_approve",
                "name": "一级审批",
                "type": "user_task",
                "assignee_type": "user",
                "assignee_value": assignee_user_id,
            },
            {
                "id": "l2_approve",
                "name": "二级审批",
                "type": "user_task",
                "assignee_type": "user",
                "assignee_value": assignee_user_id,
            },
            { "id": "end", "name": "完成", "type": "end_event" },
        ],
        "edges": [
            { "source": "start", "target": "l1_approve" },
            {
                "source": "l1_approve",
                "target": "end",
                "condition": "${risk_level} == 'low'",
            },
            {
                "source": "l1_approve",
                "target": "l2_approve",
                "condition": "${risk_level} != 'low'",
            },
            { "source": "l2_approve", "target": "end" },
        ],
    })
}

/// 按定义的图形态判别构造流程配置（nodes/edges 唯一生成出口，保证种子形态一致）。
///
/// 入参为出厂条目的图形态标记、处理人 ID 列表与是否或签；单节点或签走岗位多处理人配置，
/// 其余形态/单人流程取列表首项绑定具体审批人。构造结果写入 bpm_process_definition.config。
fn build_approval_config(
    graph: BuiltinApprovalGraph,
    assignee_user_ids: &[i32],
    orsign: bool,
) -> serde_json::Value {
    let assignee_user_id = assignee_user_ids.first().copied().unwrap_or_default();
    match graph {
        BuiltinApprovalGraph::SingleNode if orsign => {
            build_single_node_orsign_config(assignee_user_ids)
        }
        BuiltinApprovalGraph::SingleNode => build_single_node_approval_config(assignee_user_id),
        BuiltinApprovalGraph::ExportRiskTiered => {
            build_export_risk_tiered_approval_config(assignee_user_id)
        }
    }
}

/// 解析出厂审批人锚点：admin 角色（角色码与权限域同源）下 ID 最小的启用用户。
///
/// 返回 `Ok(None)` 表示角色或用户尚不存在（系统未完成初始化），调用方必须显式记日志跳过，
/// 禁止伪造审批人或静默插占位行。数据库错误原样上抛。
async fn resolve_default_approver(
    db: &DatabaseConnection,
) -> Result<Option<user::Model>, AppError> {
    let Some(admin_role) = role::Entity::find()
        .filter(role::Column::Code.eq(ADMIN_ROLE_CODE))
        .one(db)
        .await?
    else {
        return Ok(None);
    };
    let approver = user::Entity::find()
        .filter(user::Column::RoleId.eq(admin_role.id))
        .filter(user::Column::IsActive.eq(true))
        .order_by_asc(user::Column::Id)
        .limit(1)
        .one(db)
        .await?;
    Ok(approver)
}

/// 解析出厂流程首节点处理人：岗位或签取该角色全部启用用户 ID，单人流程取 admin 首个启用用户。
///
/// 返回空列表表示角色/用户不存在或该岗位暂无启用用户，调用方必须显式记日志跳过对应定义，
/// 禁止塞空数组或伪造处理人。数据库错误原样上抛。
async fn resolve_builtin_assignee_user_ids(
    db: &DatabaseConnection,
    target_role_code: Option<&str>,
) -> Result<Vec<i32>, AppError> {
    match target_role_code {
        Some(role_code) => {
            let Some(target_role) = role::Entity::find()
                .filter(role::Column::Code.eq(role_code))
                .one(db)
                .await?
            else {
                return Ok(Vec::new());
            };
            let users = user::Entity::find()
                .filter(user::Column::RoleId.eq(target_role.id))
                .filter(user::Column::IsActive.eq(true))
                .order_by_asc(user::Column::Id)
                .all(db)
                .await?;
            Ok(users.into_iter().map(|user| user.id).collect())
        }
        None => Ok(resolve_default_approver(db)
            .await?
            .map(|approver| vec![approver.id])
            .unwrap_or_default()),
    }
}

/// 判断存量定义首节点是否仍是需要同步的旧单人形态。
///
/// 旧形态 = 首节点无 `assignee_ids` 且顶层未把该节点配为 `orsign`；已是或签（或用户在流程
/// 定义页调整过处理人集合）的定义不重写，避免启动重跑覆盖人工配置。
fn needs_first_node_assignee_sync(
    existing_config: Option<&serde_json::Value>,
    node_id: &str,
) -> bool {
    let Some(config) = existing_config else {
        return false;
    };
    let Some(node) = config
        .get("nodes")
        .and_then(|nodes| nodes.as_array())
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|node| node.get("id").and_then(|id| id.as_str()) == Some(node_id))
        })
    else {
        return false;
    };
    if node
        .get("assignee_ids")
        .and_then(|value| value.as_array())
        .is_some()
    {
        return false;
    }
    match config
        .get("node_modes")
        .and_then(|modes| modes.get(node_id))
        .and_then(|mode| mode.as_str())
    {
        Some("orsign") | Some("countersign") => false,
        _ => true,
    }
}

/// 幂等落库出厂内置审批流程定义：按 `code` 唯一约束 ON CONFLICT DO NOTHING，只补不覆盖。
///
/// 销售订单/生产订单首节点出厂初始形态是绑定单个 admin 用户的旧单人审批，本函数在启动/初始化
/// 时将存量该形态更新为对应岗位全部启用用户的或签配置；已是或签新配置的定义不重写。其余流程
/// 只补缺失编码，既有定义与用户在流程定义页的调整不覆盖。
///
/// 成功路径打印总数/实写/同步/跳过与所绑定的处理人；写库失败上抛 [`AppError`]（不吞错），
/// 由启动链决定降级口径。调用方：完整模式启动链（service_bootstrap）与系统初始化完成处
/// （init 初始化链路），两处同函数保证 fresh 部署与存量部署都真实收敛。
pub async fn seed_builtin_bpm_definitions(db: &DatabaseConnection) -> Result<(), AppError> {
    let now = chrono::Utc::now();
    let total = BUILTIN_APPROVAL_DEFINITIONS.len();
    let codes: Vec<String> = BUILTIN_APPROVAL_DEFINITIONS
        .iter()
        .map(|def| def.code.to_string())
        .collect();

    // 逐条解析处理人：岗位或签取当前启用用户集合，单人流程取 admin 首个启用用户。
    let mut definitions: Vec<(&BuiltinApprovalDefinition, Vec<i32>)> = Vec::with_capacity(total);
    for def in BUILTIN_APPROVAL_DEFINITIONS {
        let assignee_user_ids = resolve_builtin_assignee_user_ids(db, def.target_role_code).await?;
        if assignee_user_ids.is_empty() {
            let role_code = def.target_role_code.unwrap_or(ADMIN_ROLE_CODE);
            warn!(
                process_key = %def.code,
                role_code,
                "BPM 出厂流程定义种子跳过：审批人角色或其启用用户尚不存在（系统未完成初始化或岗位未配人），\
                 初始化完成时将当场重试，或于下次服务启动自动补齐"
            );
            continue;
        }
        definitions.push((def, assignee_user_ids));
    }

    // 先查已在册定义，只为缺失者构造插入行——实写数与跳过数必须是查出来的事实，
    // 不能取自写库返回值（sea-orm 的 InsertManyResult 不携带受影响行数，拿它计数会得到错数）。
    let existing: std::collections::HashMap<String, bpm_process_definition::Model> =
        bpm_process_definition::Entity::find()
            .filter(bpm_process_definition::Column::Code.is_in(codes.clone()))
            .all(db)
            .await?
            .into_iter()
            .map(|row| (row.code.clone(), row))
            .collect();

    let missing: Vec<(&BuiltinApprovalDefinition, Vec<i32>)> = definitions
        .iter()
        .filter(|(def, _)| !existing.contains_key(def.code))
        .cloned()
        .collect();

    let models: Vec<bpm_process_definition::ActiveModel> = missing
        .iter()
        .map(
            |(def, assignee_user_ids)| bpm_process_definition::ActiveModel {
                id: Default::default(),
                name: Set(def.name.to_string()),
                code: Set(def.code.to_string()),
                description: Set(Some(def.description.to_string())),
                category: Set(Some(def.category.to_string())),
                version: Set(Some("v1".to_string())),
                config: Set(Some(build_approval_config(
                    def.graph,
                    assignee_user_ids,
                    def.target_role_code.is_some(),
                ))),
                status: Set(DEFINITION_STATUS_ACTIVE.to_string()),
                created_at: Set(now),
                updated_at: Set(now),
            },
        )
        .collect();
    let to_write = models.len();
    if !models.is_empty() {
        bpm_process_definition::Entity::insert_many(models)
            .on_conflict(
                sea_orm::sea_query::OnConflict::column(bpm_process_definition::Column::Code)
                    .do_nothing()
                    .to_owned(),
            )
            .exec(db)
            .await
            .map_err(|e| AppError::database(format!("BPM 出厂审批流程定义种子写库失败: {e}")))?;
    }

    // 存量首节点同步：仅销售/生产订单且仍是旧单人形态的定义更新为当前岗位或签配置。
    let mut synced = 0usize;
    for (def, assignee_user_ids) in definitions.iter() {
        let Some(row) = existing.get(def.code) else {
            continue;
        };
        let Some(target_role_code) = def.target_role_code else {
            continue;
        };
        if !needs_first_node_assignee_sync(row.config.as_ref(), "approve_task") {
            continue;
        }
        let new_config = build_approval_config(def.graph, assignee_user_ids, true);
        let mut active: bpm_process_definition::ActiveModel = row.clone().into();
        active.config = Set(Some(new_config.clone()));
        active.updated_at = Set(now);
        active.update(db).await?;
        synced += 1;
        info!(
            process_key = %def.code,
            role_code = target_role_code,
            assignee_count = assignee_user_ids.len(),
            "BPM 出厂流程定义种子已把存量旧单人首节点同步为岗位或签配置"
        );
    }

    // 写后复核 已配置处理人的出厂清单编码都必须真实在册。ON CONFLICT DO NOTHING 在并发下可能一行也没写进去，
    // 也可能别的进程刚插好——两种都算达成，所以复核按集合而不是按自写计数判。
    let expected_codes: Vec<String> = definitions
        .iter()
        .map(|(def, _)| def.code.to_string())
        .collect();
    let after: Vec<String> = bpm_process_definition::Entity::find()
        .filter(bpm_process_definition::Column::Code.is_in(expected_codes))
        .all(db)
        .await?
        .into_iter()
        .map(|row| row.code)
        .collect();
    let still_missing: Vec<&str> = definitions
        .iter()
        .map(|(def, _)| def.code)
        .filter(|code| !after.iter().any(|row| row.as_str() == *code))
        .collect();
    if !still_missing.is_empty() {
        return Err(AppError::database(format!(
            "BPM 出厂审批流程定义种子复核未通过，仍缺编码 {:?}",
            still_missing
        )));
    }

    info!(
        total,
        inserted = to_write,
        synced,
        skipped = existing.len().saturating_sub(synced),
        "BPM 出厂审批流程定义种子完成（幂等：仅补 code 缺失者；销售/生产存量旧单人首节点同步为岗位或签）"
    );
    if !existing.is_empty() {
        info!(
            skipped = existing.len(),
            codes = ?existing.keys().collect::<Vec<_>>(),
            "部分出厂流程定义因同编码已存在而跳过插入（保留既有定义与用户调整，未覆盖）"
        );
    }
    Ok(())
}
