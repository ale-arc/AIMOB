//! Report PDF commands (#746, ADR 0050): PDF/A-2b rendering of a verified report, listing and
//! system opening.

use super::{open_with_system, parse_uuid};
use crate::{
    diagnostics::traced,
    error::DesktopResult,
    files::{OpenedFile, default_report_filename, materialize_preview_file},
    state::DesktopState,
};
use aimob_core::report_pdf::{PDF_EXTENSION, PDF_MEDIA_TYPE, ReportPdf};
use std::path::Path;
use tauri::{AppHandle, Runtime, State};

/// Report PDF operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Renders the verified report's PDF/A-2b into a stored, linked PDF off the async thread.
    pub async fn generate_report_pdf(
        state: &DesktopState,
        report_id: &str,
    ) -> DesktopResult<ReportPdf> {
        let id = parse_uuid(report_id, "laudo")?;
        state.run_blocking(move |service| service.generate_report_pdf(id)).await
    }

    /// Lists the PDFs of a report after verifying its seal.
    pub async fn list_report_pdfs(
        state: &DesktopState,
        report_id: &str,
    ) -> DesktopResult<Vec<ReportPdf>> {
        let id = parse_uuid(report_id, "laudo")?;
        state.run_blocking(move |service| service.list_report_pdfs(id)).await
    }

    /// Reads and verifies a report PDF and stages it in the preview cache for system opening.
    pub async fn prepare_open_report_pdf(
        state: &DesktopState,
        report_pdf_id: &str,
    ) -> DesktopResult<OpenedFile> {
        let id = parse_uuid(report_pdf_id, "PDF do laudo")?;
        let preview_root = state.preview_dir();
        state
            .run_blocking(move |service| {
                let (pdf, bytes) = service.read_report_pdf(id)?;
                let docx_name = default_report_filename(pdf.report_id);
                let file_name = Path::new(&docx_name).with_extension(PDF_EXTENSION);
                materialize_preview_file(
                    &preview_root,
                    "reports",
                    &pdf.artifact.sha256,
                    &file_name.to_string_lossy(),
                    PDF_MEDIA_TYPE,
                    &bytes,
                )
            })
            .await
    }
}

#[tauri::command]
pub async fn generate_report_pdf(
    state: State<'_, DesktopState>,
    report_id: String,
) -> DesktopResult<ReportPdf> {
    traced("generate_report_pdf", None, async {
        ops::generate_report_pdf(&state, &report_id).await
    })
    .await
}

#[tauri::command]
pub async fn list_report_pdfs(
    state: State<'_, DesktopState>,
    report_id: String,
) -> DesktopResult<Vec<ReportPdf>> {
    traced("list_report_pdfs", None, async { ops::list_report_pdfs(&state, &report_id).await })
        .await
}

#[tauri::command]
pub async fn open_report_pdf<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    report_pdf_id: String,
) -> DesktopResult<OpenedFile> {
    traced("open_report_pdf", None, async {
        let opened = ops::prepare_open_report_pdf(&state, &report_pdf_id).await?;
        open_with_system(&app, &opened.path, "o PDF do laudo")?;
        Ok(opened)
    })
    .await
}
