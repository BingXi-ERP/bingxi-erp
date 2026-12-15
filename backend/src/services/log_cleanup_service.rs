//! 日志文件保留期清理服务：按 90 天保留期自动清理滚动日志文件。
//!
//! V15 P1 20.8-B 修复：原系统使用 tracing_appender 按日滚动生成日志文件
//! （bingxi_backend.log.YYYY-MM-DD、audit/*.log.YYYY-MM-DD 等），但缺乏自动
//! 清理机制，长期运行后磁盘被占满导致服务崩溃。本服务每天扫描日志目录，
//! 删除修改时间超过 retention_days 的文件，确保磁盘可控。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures::FutureExt;
use std::panic::AssertUnwindSafe;
use tokio::time::{Interval, interval};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// 默认日志保留天数（V15 P1 20.8-B 要求 90 天）
pub const DEFAULT_LOG_RETENTION_DAYS: i32 = 90;

/// 运行日志总量上限（1 GiB）：仅约束 log_dir 根目录的 bingxi_backend.log* / error.log*，
/// 不碰 audit/ security/ performance/ 审计目录。超限按 mtime 从旧到新删，审计日志不受限。
pub const RUNTIME_LOG_MAX_BYTES: u64 = 1024 * 1024 * 1024;

/// 日志清理服务：按 retention_days 删过期文件，并把根目录运行日志压到 1 GiB 以内。
pub struct LogCleanupService {
    log_dir: PathBuf,
    retention_days: i32,
    runtime_log_max_bytes: u64,
}

impl LogCleanupService {
    pub fn new(log_dir: impl Into<PathBuf>, retention_days: i32) -> Self {
        Self::with_runtime_limit(log_dir, retention_days, RUNTIME_LOG_MAX_BYTES)
    }

    /// 显式指定运行日志上限（测试用小值，生产用 new 的 1 GiB）。
    pub fn with_runtime_limit(
        log_dir: impl Into<PathBuf>,
        retention_days: i32,
        runtime_log_max_bytes: u64,
    ) -> Self {
        let retention_days = if retention_days > 0 {
            retention_days
        } else {
            warn!(
                retention_days,
                "LogCleanupService retention_days 非正数，回退为默认 90 天"
            );
            DEFAULT_LOG_RETENTION_DAYS
        };
        Self {
            log_dir: log_dir.into(),
            retention_days,
            runtime_log_max_bytes,
        }
    }

    /// 启动后台定期清理任务（每天执行一次，panic 隔离确保循环不退出）。
    /// V15 P2 B05-P2-5：接受 CancellationToken，shutdown 时 cancel() 通知循环优雅退出。
    /// 返回 JoinHandle 供 graceful shutdown 管理。
    pub fn start_cleanup_task(
        self: Arc<Self>,
        cancel_token: CancellationToken,
    ) -> tokio::task::JoinHandle<()> {
        let service = self.clone();
        let handle = tokio::spawn(async move {
            // 启动后立即执行一次清理，避免长期未清理的日志在首次启动后仍占用磁盘
            service.clone().run_once_with_panic_isolation().await;
            let mut tick: Interval = interval(Duration::from_secs(24 * 60 * 60));
            loop {
                tokio::select! {
                    _ = tick.tick() => {
                        service.clone().run_once_with_panic_isolation().await;
                    }
                    _ = cancel_token.cancelled() => {
                        info!("日志清理任务收到取消信号，优雅退出");
                        break;
                    }
                }
            }
        });
        info!(
            log_dir = %self.log_dir.display(),
            retention_days = self.retention_days,
            "日志清理后台任务已启动（每日扫描，保留 {} 天）",
            self.retention_days
        );
        handle
    }

    /// 执行一次清理并隔离 panic，确保循环任务不会因单次 panic 退出。
    async fn run_once_with_panic_isolation(self: Arc<Self>) {
        let result = AssertUnwindSafe(async {
            match self.cleanup_once().await {
                Ok(deleted) => {
                    if deleted > 0 {
                        info!(deleted, "日志清理完成（已删除 {} 个过期文件）", deleted);
                    }
                }
                Err(e) => warn!(error = %e, "日志清理失败"),
            }
        })
        .catch_unwind()
        .await;
        if let Err(payload) = result {
            let msg = payload
                .downcast_ref::<String>()
                .map(|s| s.as_str())
                .or_else(|| payload.downcast_ref::<&'static str>().copied())
                .unwrap_or("<非字符串 panic payload>");
            warn!(
                panic = %msg,
                "⚠ 日志清理 spawn 任务内 panic 已被隔离，清理循环继续运行"
            );
        }
    }

    /// 执行一次清理：递归扫描 log_dir，删除修改时间超过 retention_days 的文件。
    /// 返回已删除文件数。
    pub async fn cleanup_once(&self) -> Result<usize, std::io::Error> {
        if !self.log_dir.exists() {
            info!(
                log_dir = %self.log_dir.display(),
                "日志目录不存在，跳过清理"
            );
            return Ok(0);
        }
        let retention = Duration::from_secs(60 * 60 * 24 * self.retention_days as u64);
        let cutoff = SystemTime::now()
            .checked_sub(retention)
            .unwrap_or(SystemTime::UNIX_EPOCH);
        // blocking 线程执行：① 按保留天数删过期文件（含审计子目录）；
        // ② 根目录运行日志按 1 GiB 上限从旧到新删。
        let log_dir = self.log_dir.clone();
        let max_bytes = self.runtime_log_max_bytes;
        tokio::task::spawn_blocking(move || {
            let mut deleted = Self::cleanup_dir_recursive(&log_dir, cutoff)?;
            deleted += Self::enforce_runtime_log_size_limit(&log_dir, max_bytes);
            Ok(deleted)
        })
        .await
        .map_err(std::io::Error::other)?
    }

    /// 运行日志总量超限：只统计根目录 bingxi_backend.log* / error.log*（审计目录不碰），
    /// 按 mtime 升序删除直到总量 ≤ max_bytes。返回删除数。
    pub fn enforce_runtime_log_size_limit(log_dir: &Path, max_bytes: u64) -> usize {
        let entries = match std::fs::read_dir(log_dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return 0,
            Err(e) => {
                warn!(error = %e, "读取日志目录失败，跳过大小上限清理");
                return 0;
            }
        };
        let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = match path.file_name().and_then(|n| n.to_str()) {
                Some(n) => n,
                None => continue,
            };
            // 只管根目录运行日志，审计/性能/安全子目录与其他文件不碰
            if !name.starts_with("bingxi_backend.log") && !name.starts_with("error.log") {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) if m.is_file() => m,
                _ => continue,
            };
            files.push((
                path,
                meta.len(),
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            ));
        }
        let mut total: u64 = files.iter().map(|(_, size, _)| *size).sum();
        if total <= max_bytes {
            return 0;
        }
        files.sort_by_key(|(_, _, mtime)| *mtime);
        let mut deleted = 0;
        for (path, size, _) in files {
            if total <= max_bytes {
                break;
            }
            if let Err(e) = std::fs::remove_file(&path) {
                warn!(error = %e, path = %path.display(), "删除超限运行日志失败");
            } else {
                total = total.saturating_sub(size);
                deleted += 1;
            }
        }
        if deleted > 0 {
            info!(
                deleted,
                limit_bytes = max_bytes,
                "运行日志超上限，已从旧到新清理"
            );
        }
        deleted
    }

    /// 递归清理目录下所有修改时间早于 cutoff 的文件（保留子目录结构）。
    pub fn cleanup_dir_recursive(dir: &Path, cutoff: SystemTime) -> std::io::Result<usize> {
        let mut deleted: usize = 0;
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    warn!(error = %e, "读取目录条目失败，跳过");
                    continue;
                }
            };
            let path = entry.path();
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    warn!(error = %e, path = %path.display(), "读取文件元数据失败，跳过");
                    continue;
                }
            };
            if meta.is_dir() {
                // 递归清理子目录（audit/ security/ performance/）
                match Self::cleanup_dir_recursive(&path, cutoff) {
                    Ok(n) => deleted += n,
                    Err(e) => warn!(error = %e, path = %path.display(), "递归清理子目录失败"),
                }
            } else if meta.is_file() && Self::should_delete(&meta, cutoff) {
                if let Err(e) = std::fs::remove_file(&path) {
                    warn!(error = %e, path = %path.display(), "删除过期日志文件失败");
                } else {
                    deleted += 1;
                }
            }
        }
        Ok(deleted)
    }

    /// 判定文件是否应被删除：修改时间早于 cutoff 即视为过期
    /// tracing_appender 滚动文件名形如 `bingxi_backend.log.2024-01-01`，；修改时间是当日写入完成时间，比文件名日期更准确（避免时区漂移）。
    fn should_delete(meta: &std::fs::Metadata, cutoff: SystemTime) -> bool {
        match meta.modified() {
            Ok(mtime) => mtime < cutoff,
            Err(_) => false, // 无法获取 mtime 时不删除，避免误删活跃文件
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn runtime_log_size_limit_deletes_until_under_limit_and_spares_audit_dir() {
        let root = std::env::temp_dir().join(format!(
            "bingxi-log-size-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let audit = root.join("audit");
        std::fs::create_dir_all(&audit).unwrap();
        // 两个运行日志各 600 字节，上限 800 → 须删 1 个才降到 600 ≤ 800
        std::fs::write(root.join("bingxi_backend.log.old"), vec![b'x'; 600]).unwrap();
        std::fs::write(root.join("error.log.new"), vec![b'y'; 600]).unwrap();
        // 审计文件不在统计范围，即使 > 上限也不应被删
        let audit_file = audit.join("business_audit.log");
        std::fs::write(&audit_file, vec![b'z'; 5000]).unwrap();

        let deleted = LogCleanupService::enforce_runtime_log_size_limit(&root, 800);
        assert_eq!(deleted, 1, "超限应删 1 个运行日志");
        let total: u64 = ["bingxi_backend.log.old", "error.log.new"]
            .iter()
            .filter_map(|n| std::fs::metadata(root.join(n)).ok())
            .map(|m| m.len())
            .sum();
        assert!(total <= 800, "清理后运行日志总量应 ≤ 上限，实得 {total}");
        assert!(audit_file.exists(), "审计目录文件不受运行日志上限影响");

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn runtime_log_size_limit_noop_when_under_limit() {
        let root = std::env::temp_dir().join(format!(
            "bingxi-log-under-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let log = root.join("bingxi_backend.log");
        std::fs::write(&log, vec![b'x'; 100]).unwrap();
        let deleted = LogCleanupService::enforce_runtime_log_size_limit(&root, 1024);
        assert_eq!(deleted, 0, "未超限不应删除");
        assert!(log.exists(), "未超限运行日志应保留");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
