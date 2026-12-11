//! 报表导出器服务（report/exp）
//!
//! 包含报表的成品文档导出：
//! - `export_report`   统一导出入口（xlsx / docx）
//! - `export_excel`   Excel 导出（xlsx）
//! - `export_docx`    Word 导出（docx）
//! - 公开：`*_bytes` 版本（无文件元信息，纯字节流）
//!
//! 拆分自原 `report_engine_service.rs` 的"报表导出"段。
use chrono::Utc;
use tracing::info;

use crate::utils::error::AppError;

use super::{DocxExportResult, ExcelExportResult, ExportFormat, ReportData, ReportEngineService};

impl ReportEngineService {
    /// 统一报表导出入口
    pub async fn export_report(
        &self,
        data: &ReportData,
        format: &str,
        template_name: &str,
    ) -> Result<Vec<u8>, AppError> {
        let export_format: ExportFormat = format
            .parse()
            .map_err(|e: String| AppError::bad_request(e))?;

        match export_format {
            ExportFormat::Excel => {
                let result = self.export_excel(data, template_name).await?;
                Ok(result.content)
            }
            ExportFormat::Docx => {
                let result = self.export_docx(data, template_name).await?;
                Ok(result.content)
            }
        }
    }

    /// 导出 Excel
    pub async fn export_excel(
        &self,
        data: &ReportData,
        template_name: &str,
    ) -> Result<ExcelExportResult, AppError> {
        // 走 build_xlsx → utils::xlsx_export（与全仓其它 xlsx 导出同一实现）
        let buffer = self.build_xlsx(data, template_name)?;
        let now = Utc::now().format("%Y%m%d_%H%M%S").to_string();

        info!(
            "Excel 导出成功: template={}, rows={}, size={}",
            template_name,
            data.total_rows,
            buffer.len()
        );

        Ok(ExcelExportResult {
            file_name: format!("{}_{}.xlsx", template_name, now),
            file_size: buffer.len() as u64,
            sheet_count: 1,
            row_count: data.total_rows,
            content: buffer,
        })
    }

    /// 构建 XLSX 文件：复用 utils::xlsx_export::build_xlsx（原为手拼 ZIP + OOXML，
    /// 已随本方法一并摘除）。单元格取值规则与原实现逐字保持一致：
    /// String 取原值、Number 取字面量、其余取 to_string 并去外层引号、缺失取空串。
    fn build_xlsx(&self, data: &ReportData, template_name: &str) -> Result<Vec<u8>, AppError> {
        let headers: Vec<String> = data.columns.iter().map(|c| c.label.clone()).collect();
        let rows: Vec<Vec<String>> = data
            .rows
            .iter()
            .map(|row| {
                data.columns
                    .iter()
                    .map(|column| {
                        row.get(&column.key)
                            .map(|v| match v {
                                serde_json::Value::String(s) => s.clone(),
                                serde_json::Value::Number(n) => n.to_string(),
                                _ => v.to_string().trim_matches('"').to_string(),
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect();

        // 工作表名沿用 template_name；Excel 限 31 字符，超长截断（原手拼不校验会产出损坏文件）。
        let sheet_name: String = template_name.chars().take(31).collect();
        let table = crate::utils::xlsx_export::XlsxTable {
            sheet_name,
            headers,
            rows,
        };
        crate::utils::xlsx_export::build_xlsx(&table)
    }

    // 公开字节流版本（无元信息，便于 API 直接返回）
    // ==================================================

    /// 导出 Word 文档（docx）
    pub async fn export_docx(
        &self,
        data: &ReportData,
        template_name: &str,
    ) -> Result<DocxExportResult, AppError> {
        let headers: Vec<String> = data.columns.iter().map(|c| c.label.clone()).collect();
        let rows: Vec<Vec<String>> = data
            .rows
            .iter()
            .map(|row| {
                data.columns
                    .iter()
                    .map(|c| {
                        row.get(&c.key)
                            .map(|v| match v {
                                serde_json::Value::String(s) => s.clone(),
                                serde_json::Value::Null => String::new(),
                                other => other.to_string(),
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect();
        let summary = data.summary.as_ref().map(|s| {
            s.as_object()
                .map(|obj| {
                    obj.iter()
                        .map(|(k, v)| {
                            let value = match v {
                                serde_json::Value::String(str) => str.clone(),
                                serde_json::Value::Null => String::new(),
                                other => other.to_string(),
                            };
                            (k.clone(), value)
                        })
                        .collect()
                })
                .unwrap_or_default()
        });
        let export_data = crate::services::export_service::ExportData {
            title: template_name.to_string(),
            headers,
            rows,
            summary,
        };
        let buffer = crate::services::export_service::ExportService::export_docx(&export_data)?;
        let now = Utc::now().format("%Y%m%d_%H%M%S").to_string();
        info!(
            "Word 导出成功: template={}, rows={}, size={}",
            template_name,
            data.total_rows,
            buffer.len()
        );
        Ok(DocxExportResult {
            file_name: format!("{}_{}.docx", template_name, now),
            file_size: buffer.len() as u64,
            content: buffer,
        })
    }
}
