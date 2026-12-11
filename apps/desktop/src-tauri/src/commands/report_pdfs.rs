//! Report PDF commands (#746): converter availability, PDF derivation from the verified DOCX,
//! listing and system opening.

use super::{open_with_system, parse_uuid};
use crate::{
    diagnostics::traced,
    error::DesktopResult,
    files::{OpenedFile, default_report_filename, materialize_preview_file},
    state::DesktopState,
};
use aimob_core::report_pdf::{
    self, ConverterAvailability, ConverterKind, PDF_EXTENSION, PDF_MEDIA_TYPE, ReportPdf,
};
use std::path::Path;
use tauri::{AppHandle, Runtime, State};

/// Report PDF operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Detects the installed converters, off the async thread (detection runs processes).
    pub async fn report_pdf_converters(
        state: &DesktopState,
    ) -> DesktopResult<ConverterAvailability> {
        let detector = state.converter_detector();
        state
            .run_blocking(move |_| {
                Ok::<_, aimob_core::CoreError>(ConverterAvailability::from_converters(
                    &detector.detect(),
                ))
            })
            .await
    }

    /// Converts the verified report DOCX into a stored, linked PDF off the async thread; the
    /// converter process is bounded by its own time limit.
    pub async fn generate_report_pdf(
        state: &DesktopState,
        report_id: &str,
        converter: Option<ConverterKind>,
    ) -> DesktopResult<ReportPdf> {
        let id = parse_uuid(report_id, "laudo")?;
        let detector = state.converter_detector();
        state
            .run_blocking(move |service| {
                let chosen = report_pdf::choose(detector.detect(), converter)?;
                service.generate_report_pdf(id, chosen.as_ref())
            })
            .await
    }

    /// Lists the PDFs derived from a report after verifying its seal.
    pub async fn list_report_pdfs(
        state: &DesktopState,
        report_id: &str,
    ) -> DesktopResult<Vec<ReportPdf>> {
        let id = parse_uuid(report_id, "laudo")?;
        state.run_blocking(move |service| service.list_report_pdfs(id)).await
    }

    /// Reads and verifies a derived PDF and stages it in the preview cache for system opening.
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
pub async fn report_pdf_converters(
    state: State<'_, DesktopState>,
) -> DesktopResult<ConverterAvailability> {
    traced("report_pdf_converters", None, async { ops::report_pdf_converters(&state).await }).await
}

#[tauri::command]
pub async fn generate_report_pdf(
    state: State<'_, DesktopState>,
    report_id: String,
    converter: Option<ConverterKind>,
) -> DesktopResult<ReportPdf> {
    traced("generate_report_pdf", None, async {
        ops::generate_report_pdf(&state, &report_id, converter).await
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
