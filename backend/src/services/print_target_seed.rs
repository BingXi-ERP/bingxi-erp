//! 内置默认打印目标种子落库
//!
//! 打印受理链路（[`crate::handlers::print_task_handler::create_print_task`]）在未显式指定
//! `target_name` 时回落到适用模板的 `default_target_name`，再以该符号编码经
//! [`crate::handlers::print_task_handler::find_enabled_target`] 解析「存在且启用」的
//! `print_targets` 行；目标缺失或禁用即 fail-visible 400（「打印目标未配置或未启用」），
//! 表现为业务单据的打印按钮受理后无可用打印目标、任务无法派发。
//!
//! 本模块在应用启动阶段（迁移完成、开始对外服务之前）以 `INSERT ... ON CONFLICT
//! (target_code) DO NOTHING` 幂等写入一个「系统默认打印机」目标（`kind=system_command`，
//! 命令模板调用系统默认打印队列），确保渲染与派发链路在首个打印请求前即有一个启用目标可命中。
//! 与内置打印模板种子同口径：仅补缺失行、绝不覆盖用户既有目标行（用户自建/编辑的打印机配置
//! 永不受影响）；目标符号编码 `system_default_printer` 固定，用户需要换默认打印机时经管理界面
//! 显式编辑或新建，不在本种子内抢占。
//!
//! 字段口径（与 `print_targets` 建表迁移 `m0100_create_print_targets` 及
//! [`crate::handlers::print_target_handler::validate_and_normalize`] 逐条一致，不臆造内容）：
//! - `kind` 取状态词表 [`crate::models::status::print::print_target_kind::SYSTEM_COMMAND`]；
//! - `command_template` 为 `system_command` 种类的必需连接字段（CHECK 约束
//!   `chk_print_targets_kind_required` 要求非池行携带），占位符 `{file}` / `{copies}` /
//!   `{printer}` 由派发层 [`crate::services::print_dispatch::transports::system_command`]
//!   替换；`lp -n {copies} {file}` 走系统默认打印队列，不绑定任何具体设备地址字面量；
//! - `is_pool=false`、`pool_members` 落建表列默认空数组、`default_copies=1`、`enabled=true`，
//!   与实体侧非 Option 字段及列默认一致。

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use tracing::{info, warn};

use crate::models::status::print::print_target_kind;
use crate::utils::error::AppError;

/// 系统默认打印机目标的固定符号编码（模板 `default_target_name` 经它引用，任务经它解析）。
pub const SYSTEM_DEFAULT_PRINTER_TARGET_CODE: &str = "system_default_printer";

/// 种子创建时间快照（系统目标非某个真实用户所建，以启动时刻落库，展示用）。
const BUILTIN_SEED_CREATED_BY: i32 = 0;
const BUILTIN_SEED_CREATED_BY_NAME: &str = "系统内置";

/// 幂等落库系统默认打印机目标：`ON CONFLICT (target_code) DO NOTHING`，只补不覆盖。
///
/// 单条插入失败（数据库错误）立即上抛 [`AppError`]，由启动阶段判定为致命初始化失败（打印子系统
/// 无启用目标即不可派发）；不吞异常、不静默跳过。返回成功写入（实际新插入）的条数供日志留痕。
pub async fn seed_builtin_print_targets(db: &DatabaseConnection) -> Result<(), AppError> {
    let sql = "INSERT INTO print_targets \
               (target_code, display_name, kind, command_template, is_pool, pool_members, default_copies, enabled, created_by, created_by_name) \
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
               ON CONFLICT (target_code) DO NOTHING";

    let values = vec![
        sea_orm::Value::from(SYSTEM_DEFAULT_PRINTER_TARGET_CODE.to_string()),
        sea_orm::Value::from("系统默认打印机".to_string()),
        sea_orm::Value::from(print_target_kind::SYSTEM_COMMAND.to_string()),
        sea_orm::Value::from("lp -n {copies} {file}".to_string()),
        sea_orm::Value::from(false),
        sea_orm::Value::Json(Some(Box::new(serde_json::json!([])))),
        sea_orm::Value::from(1i16),
        sea_orm::Value::from(true),
        sea_orm::Value::from(BUILTIN_SEED_CREATED_BY),
        sea_orm::Value::from(BUILTIN_SEED_CREATED_BY_NAME.to_string()),
    ];
    let stmt = Statement::from_sql_and_values(DbBackend::Postgres, sql, values);
    let result = db.execute_raw(stmt).await.map_err(|e| {
        AppError::database(format!(
            "种子系统默认打印目标失败（{SYSTEM_DEFAULT_PRINTER_TARGET_CODE}）: {e}"
        ))
    })?;

    let inserted = result.rows_affected();
    info!(
        target_code = SYSTEM_DEFAULT_PRINTER_TARGET_CODE,
        inserted, "系统默认打印目标种子完成（幂等：仅补 target_code 缺失者，已存在者不覆盖）"
    );
    if inserted == 0 {
        warn!(
            target_code = SYSTEM_DEFAULT_PRINTER_TARGET_CODE,
            "系统默认打印目标因 target_code 已存在而跳过插入（保留用户既有行，未覆盖）"
        );
    }
    Ok(())
}
