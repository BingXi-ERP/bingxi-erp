#[test]
fn every_test_file_is_registered_in_cargo_toml() {
    let cargo = std::fs::read_to_string("Cargo.toml").expect("read Cargo.toml");
    let mut registered = std::collections::BTreeSet::new();
    for block in cargo.split("[[test]]").skip(1) {
        let seg = block.split("\n[").next().unwrap_or("");
        let m = seg.lines().find_map(|l| {
            l.trim()
                .strip_prefix("path = \"")
                .and_then(|v| v.strip_suffix('"'))
        });
        if let Some(p) = m {
            registered.insert(
                p.replace('\\', "/")
                    .trim_start_matches("tests/")
                    .to_string(),
            );
        }
    }
    // 合并入口（wave*/suite*_combined.rs）通过 #[path] 引用原文件：被引用文件
    // 无需（也不应）重复登记 [[test]]，收集引用集做并集覆盖判定。
    let mut referenced = std::collections::BTreeSet::new();
    for t in &registered {
        let src = std::fs::read_to_string(format!("tests/{t}"))
            .unwrap_or_else(|e| panic!("read entry tests/{t}: {e}"));
        for line in src.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("#[path = \"") {
                if let Some(p) = rest.strip_suffix("\"]") {
                    referenced.insert(p.replace('\\', "/").to_string());
                }
            }
        }
    }
    let mut on_disk = std::collections::BTreeSet::new();
    for e in std::fs::read_dir("tests").expect("read tests dir") {
        let p = e.expect("dir entry").path();
        if p.extension().and_then(|x| x.to_str()) == Some("rs") {
            on_disk.insert(
                p.file_name()
                    .expect("file name")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    let covered: std::collections::BTreeSet<&String> = registered.union(&referenced).collect();
    let missing: Vec<_> = on_disk
        .iter()
        .filter(|f| !covered.contains(&f.to_string()))
        .collect();
    let ghost: Vec<_> = covered
        .iter()
        .filter(|f| !on_disk.contains(f.as_str()))
        .collect();
    assert!(
        missing.is_empty() && ghost.is_empty(),
        "tests/*.rs 与 (Cargo.toml [[test]] ∪ 入口 #[path] 引用) 不一致：未登记={missing:?} 幽灵={ghost:?}；新增测试文件必须登记 [[test]] 或并入入口，防止静默丢覆盖"
    );
}
