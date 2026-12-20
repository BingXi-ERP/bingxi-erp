//! 属性测试：迁移名唯一性与规范性不变量。
//!
//! 历史缺陷：两个新迁移在 mod.rs 里用 `#[derive(DeriveMigrationName)]`，
//! 派生出的迁移名都是 `"mod"`，第二条执行撞 `seaql_migrations_pkey`（Key
//! (version)=(mod) already exists），导致 E2E/角色矩阵/联动矩阵全分片红。
//!
//! 本锁扫描全部迁移源文件，断言：
//! - 每个实现 MigrationName 的迁移名非空、非 "mod"（mod.rs 文件名派生陷阱）；
//! - 全仓迁移名两两唯一；
//! - 注册表（lib.rs 的 migration list）引用的域模块文件都真实存在。

use std::collections::BTreeSet;
use std::path::Path;

fn migration_src_root() -> std::path::PathBuf {
    // Cargo.toml 位于 backend/migration/，测试工作目录即 crate 根
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("domain")
}

/// 扫描全部 .rs 文件，提取所有 `fn name(&self) -> &'static str { "..." }` 的迁移名
fn extract_migration_names() -> Vec<(String, String)> {
    let mut names = Vec::new();
    let root = migration_src_root();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).expect("读迁移目录失败");
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let content = std::fs::read_to_string(&path).expect("读迁移文件失败");
                // 抓取 impl MigrationName 块内的 fn name 返回字符串字面量
                let mut in_name_impl = false;
                for line in content.lines() {
                    let t = line.trim();
                    if t.contains("impl MigrationName for Migration") {
                        in_name_impl = true;
                    }
                    if in_name_impl && t.starts_with("}") {
                        in_name_impl = false;
                    }
                    if in_name_impl {
                        if let Some(rest) = t.strip_prefix("fn name(&self) -> &'static str {") {
                            let rest = rest.trim_start_matches(|c: char| c == '"');
                            let name = rest.split('"').next().unwrap_or("");
                            if !name.is_empty() {
                                names.push((name.to_string(), path.display().to_string()));
                            }
                        }
                    }
                }
            }
        }
    }
    names
}

#[test]
fn migration_names_are_unique_and_not_defaulted() {
    let names = extract_migration_names();
    assert!(
        names.len() > 100,
        "扫描到的迁移名数量异常（{}），目录扫描或提取失效，本锁已在空转",
        names.len()
    );

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut dupes: Vec<&str> = Vec::new();
    for (name, file) in &names {
        assert!(
            name != "mod" && name != "Migration" && !name.is_empty(),
            "迁移名非法（\"{name}\"，来自 {file}）：mod.rs 里 \
             #[derive(DeriveMigrationName)] 会派生出 \"mod\" 撞唯一键，\
             必须手写 impl MigrationName 返回唯一名"
        );
        if !seen.insert(name.as_str()) {
            dupes.push(name.as_str());
        }
    }
    assert!(
        dupes.is_empty(),
        "迁移名两两重复：{dupes:?}——seaql_migrations 表有 (version) 唯一约束，\
         重名迁移执行时直接 23505"
    );
}

#[test]
fn registered_domain_modules_exist() {
    let lib = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("lib.rs"),
    )
    .expect("读 lib.rs 失败");
    let mut checked = 0;
    for line in lib.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Box::new(domain::") {
            let module = rest.trim_end_matches("::Migration),");
            if module.is_empty() {
                continue;
            }
            checked += 1;
            let mod_path = migration_src_root().join(module).join("mod.rs");
            let file_path = migration_src_root().join(format!("{module}.rs"));
            assert!(
                mod_path.exists() || file_path.exists(),
                "lib.rs 注册的迁移域 {module} 在 domain/ 下无实现文件"
            );
        }
    }
    assert!(
        checked > 50,
        "lib.rs 里解析到的注册迁移数异常（{checked}），解析失效本锁已在空转"
    );
}
