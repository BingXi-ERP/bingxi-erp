use axum::http::header;
use bingxi_backend::utils::xlsx_export::*;

#[test]
fn test_xlsx_gj_jbbg() {
    let table = XlsxTable {
        sheet_name: "测试".to_string(),
        headers: vec!["编号".to_string(), "名称".to_string()],
        rows: vec![
            vec!["001".to_string(), "测试项目1".to_string()],
            vec!["002".to_string(), "测试项目2".to_string()],
        ],
    };
    let result = build_xlsx(&table);
    assert!(result.is_ok());
    let bytes = result.unwrap();
    // xlsx 文件最小大小约 4KB（zip 压缩格式）
    assert!(bytes.len() > 4000, "xlsx 文件大小异常: {}", bytes.len());
    // xlsx 文件以 PK 开头（zip 格式）
    assert_eq!(&bytes[0..2], b"PK", "xlsx 文件应以 PK 开头（zip 格式）");
}

#[test]
fn test_xlsx_gj_ksj() {
    let table = XlsxTable {
        sheet_name: "空表".to_string(),
        headers: vec!["列1".to_string()],
        rows: vec![],
    };
    let result = build_xlsx(&table);
    assert!(result.is_ok());
}

#[test]
fn test_xlsx_xy_zqd_content_type() {
    let response = xlsx_response(vec![1, 2, 3], "test");
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(
        content_type,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    );
}

#[test]
fn test_xlsx_xy_zqd_content_disposition() {
    let response = xlsx_response(vec![1, 2, 3], "crm_leads_export");
    let disposition = response
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(disposition.contains("crm_leads_export.xlsx"));
    assert!(disposition.contains("attachment"));
}

/// V15 ：WatermarkConfig::render 全字段填充应输出 4 段
#[test]
fn test_watermark_render_qzd() {
    let wm = WatermarkConfig {
        operator: Some("admin".to_string()),
        ip_address: Some("127.0.0.1".to_string()),
        exported_at: Some("2026-07-17T10:00:00Z".to_string()),
        extra: Some("客户列表导出".to_string()),
    };
    let rendered = wm.render().expect("应输出水印文本");
    assert!(rendered.contains("操作员:admin"));
    assert!(rendered.contains("导出IP:127.0.0.1"));
    assert!(rendered.contains("导出时间:2026-07-17T10:00:00Z"));
    assert!(rendered.contains("客户列表导出"));
}

/// V15 ：WatermarkConfig::render 全字段为 None 应返回 None
#[test]
fn test_watermark_render_qk() {
    let wm = WatermarkConfig::default();
    assert!(wm.render().is_none());
}

/// V15 ：带水印 xlsx 构建应成功且文件大小合理
#[test]
fn test_xlsx_dsy_gj() {
    let table = XlsxTable {
        sheet_name: "客户列表".to_string(),
        headers: vec!["编码".to_string(), "名称".to_string()],
        rows: vec![
            vec!["C001".to_string(), "客户A".to_string()],
            vec!["C002".to_string(), "客户B".to_string()],
        ],
    };
    let wm = WatermarkConfig {
        operator: Some("admin".to_string()),
        ip_address: Some("10.0.0.1".to_string()),
        exported_at: Some("2026-07-17T10:00:00Z".to_string()),
        extra: Some("合规导出".to_string()),
    };
    let result = build_xlsx_with_watermark(&table, &wm);
    assert!(result.is_ok());
    let bytes = result.unwrap();
    // xlsx 文件最小约 4KB（带水印应略大）
    assert!(
        bytes.len() > 4000,
        "xlsx 带水印文件大小异常: {}",
        bytes.len()
    );
    assert_eq!(&bytes[0..2], b"PK");
}

/// V15 ：水印为空时退化为 build_xlsx 行为（向后兼容）
#[test]
fn test_xlsx_dsy_ksyyth() {
    let table = XlsxTable {
        sheet_name: "测试".to_string(),
        headers: vec!["列1".to_string()],
        rows: vec![vec!["v1".to_string()]],
    };
    let wm = WatermarkConfig::default();
    let with_wm = build_xlsx_with_watermark(&table, &wm).expect("应成功");
    let without_wm = build_xlsx(&table).expect("应成功");
    // 退化路径应与 build_xlsx 内容完全一致；zip 条目时间戳随构建时刻变化，
    // 故按条目名+解压内容比对，而非比对原始字节流
    assert_eq!(zip_entries(&with_wm), zip_entries(&without_wm));
}

/// 解包 xlsx（zip）为「条目名 → 解压后字节」的有序映射，忽略 zip 时间戳差异
fn zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("xlsx 应为合法 zip 容器");
    let mut entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).expect("xlsx zip 条目可读");
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut buf).expect("xlsx zip 条目可解压");
        entries.push((file.name().expect("xlsx zip 条目名可读").to_string(), buf));
    }
    // rust_xlsxwriter 写 zip 的条目顺序非契约（同一工作簿两次保存顺序可不同），
    // 按条目名排序后比较，验证的是同名条目内容一致而非容器内排列顺序。
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}
