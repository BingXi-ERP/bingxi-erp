#![allow(dead_code)]
//! 生产状态常量分组
//!
//!  D10-3b 拆分：从 models/status.rs 抽取的生产/排程/MRP/流转卡状态常量子模块组。
//! 包含：production(顶层常量)/scheduling/process_node/mrp/work_center/flow_card/step_record
//!
//! 注意：生产订单状态常量直接定义在文件顶层（非内部子模块），因为调用方引用路径为
//! `crate::status::production::PRODUCTION_*`，本文件即 `status::production` 模块。
//!
//! A.18.1 状态大小写规范（历史包袱治理）：
//! - 生产订单/MRP/排程/工作中心：大写值（SCHEDULED/IN_PROGRESS/PLANNED），与 DB CHECK 约束一致
//! - 流转卡/工序记录：小写值（pending/scheduled/dyeing），与 DB CHECK 约束一致
//! - 不统一为单一大小写：改 DB 数据+CHECK 约束+前端风险高；各实体只保留与 DB CHECK 逐字符一致的一套常量
//! - 新增代码必须用本模块常量，禁止字面量（A.19 逐步替换存量字面量）
/// 草稿：生产订单已创建但尚未提交审批。
pub const PRODUCTION_DRAFT: &str = "DRAFT";

/// 已审批：生产订单审批通过，可排产。
pub const PRODUCTION_APPROVED: &str = "APPROVED";

/// 已排产：草稿审批通过后排入生产计划
pub const PRODUCTION_SCHEDULED: &str = "SCHEDULED";

/// 生产中：实际开始投料生产
pub const PRODUCTION_IN_PROGRESS: &str = "IN_PROGRESS";

/// 待审批：提交审批流程，等待审批结果
pub const PRODUCTION_PENDING_APPROVAL: &str = "PENDING_APPROVAL";

/// 已拒绝：审批未通过，可退回草稿重新编辑
pub const PRODUCTION_REJECTED: &str = "REJECTED";

/// 已完成：生产订单已完工并回写实际数量。
pub const PRODUCTION_COMPLETED: &str = "COMPLETED";

/// 已取消：生产订单取消，不进入产能趋势。
pub const PRODUCTION_CANCELLED: &str = "CANCELLED";

/// 排程结果状态（scheduling_result.status，大写值）
///   真实接入：scheduling_query.rs 中排程结果状态字符串字面量统一引用此模块（规则 0）
pub mod scheduling {
    /// 草稿：排程结果初始状态，可确认
    pub const DRAFT: &str = "DRAFT";

    /// 已确认：排程结果已确认，已应用到生产订单
    pub const CONFIRMED: &str = "CONFIRMED";
}

/// 定制订单流程节点状态（process_nodes.status，小写值）
///   真实接入：custom_order_state_service.rs 中节点状态字符串字面量统一引用此模块（规则 0）
///
/// 取值与建表约束 `chk_node_status`（production/m0044:164-166）逐字符一致：
/// pending / in_progress / completed / blocked。
/// 注意：`pending` 历史上被 custom_order CRUD 服务跨表借用
/// `status::custom_order::PENDING` 写入本表；该悬空引用已改由本模块提供权威
/// （custom_orders.status 的词表里不存在 pending）。
pub mod process_node {
    /// 待开始：节点尚未启动（建表默认值）
    pub const PENDING: &str = "pending";

    /// 进行中：节点正在执行
    pub const IN_PROGRESS: &str = "in_progress";

    /// 已完成：节点执行完毕
    pub const COMPLETED: &str = "completed";

    /// 已阻塞：节点被阻塞（advance_node block 动作写入）
    pub const BLOCKED: &str = "blocked";
}

/// 工作中心状态（work_center.status 大写复用 active_status）+ 产能负载项状态（capacity_load_item.status 大写），  真实接入
pub mod work_center {
    /// 空闲：产能负载项空闲
    pub const LOAD_IDLE: &str = "IDLE";

    /// 过载：产能负载项过载
    pub const LOAD_OVERLOADED: &str = "OVERLOADED";
}

/// 流转卡状态（production_flow_card.status 小写， ，状态机 pending→scheduled→preparing→dyeing→dyed→inspecting→completed→shipped/terminated）
pub mod flow_card {
    /// 待排缸：流转卡已生成，等待排缸
    pub const PENDING: &str = "pending";

    /// 已排缸：已分配缸位，可变更/合缸/终止
    pub const SCHEDULED: &str = "scheduled";

    /// 备布中：从坯布仓库领坯备布，坯布自动出库
    pub const PREPARING: &str = "preparing";

    /// 染色中：进缸染色，采集生产进度
    pub const DYEING: &str = "dyeing";

    /// 已出缸：染色完成出缸，待验布
    pub const DYED: &str = "dyed";

    /// 验布中：验布打卷，质检分级
    pub const INSPECTING: &str = "inspecting";

    /// 已完成：验布入库完成
    pub const COMPLETED: &str = "completed";

    /// 已发货：成品已发货
    pub const SHIPPED: &str = "shipped";

    /// 已终止：异常终止（合缸/缸变更/取消）
    pub const TERMINATED: &str = "terminated";
}

/// 工序流转记录状态（process_step_record.status 小写， ，状态机 pending→in_progress→completed/abnormal/rework）
pub mod step_record {
    /// 待开始：工序待扫码开始
    pub const PENDING: &str = "pending";

    /// 进行中：工序已扫码开始，未扫码结束
    pub const IN_PROGRESS: &str = "in_progress";

    /// 已完成：工序已扫码结束，产量已确认
    pub const COMPLETED: &str = "completed";

    /// 异常：工序出现异常，需开工序质量反馈单
    pub const ABNORMAL: &str = "abnormal";

    /// 回修：回修工序，关联原工序记录
    pub const REWORK: &str = "rework";
}

/// 外发工序分段状态（生产订单外发场景，17 态）。
///
/// 与生产订单 status 的大写下划线词表口径一致（production_orders.status 为
/// VARCHAR(20) NOT NULL，无 CHECK 约束），状态值全部不超过 20 字符。
/// 按外发流程流转：待发坯 → 已发坯 → 织造中 → 待染色 → 染色中 → 染色完成 →
/// 待定型 → 定型中 → 定型完成 → 待验布 → 验布中 → 验布完成 → 待入库 →
/// 已入库 → 已完成；已暂停、已取消为任意环节的中断态，允许跳步与回退留痕。
///
/// 本模块只固化词表（单一事实来源）；落库写入仍由生产订单与委外单的状态机服务控制，
/// 不新增列、不改已应用迁移。前端状态标签、颜色映射与词表顺序均取自本模块口径。
pub mod outsourcing_stage {
    /// 待发坯：外发订单已创建，尚未向加工商发坯
    pub const PENDING_ISSUE: &str = "PENDING_ISSUE";

    /// 已发坯：坯布已发出给加工商
    pub const ISSUED: &str = "ISSUED";

    /// 织造中：外发织造正在执行
    pub const WEAVING: &str = "WEAVING";

    /// 待染色：织造完成待外发染色
    pub const PENDING_DYEING: &str = "PENDING_DYEING";

    /// 染色中：外发染色正在执行
    pub const DYEING: &str = "DYEING";

    /// 染色完成：外发染色结束待定型
    pub const DYEING_DONE: &str = "DYEING_DONE";

    /// 待定型：染色完成待外发定型
    pub const PENDING_SETTING: &str = "PENDING_SETTING";

    /// 定型中：外发定型正在执行
    pub const SETTING: &str = "SETTING";

    /// 定型完成：外发定型结束待验布
    pub const SETTING_DONE: &str = "SETTING_DONE";

    /// 待验布：定型完成待外发验布
    pub const PENDING_INSPECTION: &str = "PENDING_INSPECTION";

    /// 验布中：外发验布正在执行
    pub const INSPECTING: &str = "INSPECTING";

    /// 验布完成：外发验布结束待入库
    pub const INSPECTION_DONE: &str = "INSPECTION_DONE";

    /// 待入库：验布完成待成品入库
    pub const PENDING_WAREHOUSE: &str = "PENDING_WAREHOUSE";

    /// 已入库：成品已入库
    pub const WAREHOUSED: &str = "WAREHOUSED";

    /// 已完成：外发全流程完成
    pub const COMPLETED: &str = "COMPLETED";

    /// 已暂停：外发流程被暂停，可从暂停点继续
    pub const PAUSED: &str = "PAUSED";

    /// 已取消：外发流程取消
    pub const CANCELLED: &str = "CANCELLED";
}
