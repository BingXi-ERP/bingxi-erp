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
    let missing: Vec<_> = on_disk.difference(&registered).collect();
    let ghost: Vec<_> = registered.difference(&on_disk).collect();
    assert!(
        missing.is_empty() && ghost.is_empty(),
        "tests/*.rs 与 Cargo.toml [[test]] 清单不一致：未登记={missing:?} 幽灵={ghost:?}；新增测试文件必须登记，防止静默丢覆盖"
    );
}
