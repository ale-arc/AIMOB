//! Report commands: readiness, DOCX generation, verified export and system opening.

use super::{VerifiedReportDocx, open_with_system, parse_uuid, pick_save_path};
use crate::{
    diagnostics::traced,
    error::{DesktopError, DesktopResult},
    files::{
        ExportReportResult, OpenedFile, default_report_filename, materialize_preview_file,
        require_non_blank_path, write_exported_docx,
    },
    state::DesktopState,
};
use aimob_core::{
    Report, SealedListItem,
    report_requirements::{Readiness, ReportModality},
    reports::DOCX_MEDIA_TYPE,
};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime, State};

/// Report operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Lists generated DOCX reports for an appraisal, the divergent ones as integrity incidents.
    pub async fn list_reports(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<SealedListItem<Report>>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_reports(id)).await
    }

    /// Lists the required items of a report modality for a decision, derived from the profile.
    pub async fn report_readiness(
        state: &DesktopState,
        appraisal_id: &str,
        decision_id: &str,
        report_kind: ReportModality,
    ) -> DesktopResult<Readiness> {
        let appraisal_uuid = parse_uuid(appraisal_id, "avaliação")?;
        let decision_uuid = parse_uuid(decision_id, "decisão")?;
        state
            .run_blocking(move |service| {
                service.report_readiness(appraisal_uuid, decision_uuid, report_kind)
            })
            .await
    }

    /// Generates and persists an immutable native DOCX report off the UI thread via `spawn_blocking`.
    pub async fn generate_report_docx(
        state: &DesktopState,
        appraisal_id: &str,
        decision_id: &str,
        report_kind: ReportModality,
    ) -> DesktopResult<Report> {
        let appraisal_uuid = parse_uuid(appraisal_id, "avaliação")?;
        let decision_uuid = parse_uuid(decision_id, "decisão")?;
        state
            .run_blocking(move |service| {
                service.generate_report_docx(appraisal_uuid, decision_uuid, report_kind)
            })
            .await
    }

    /// Reads a ready report DOCX and verifies its assembly hash, SHA-256 artifact, and OPC invariants.
    pub async fn read_verified_report_docx(
        state: &DesktopState,
        report_id: &str,
    ) -> DesktopResult<VerifiedReportDocx> {
        let id = parse_uuid(report_id, "laudo")?;
        state
            .run_blocking(move |service| {
                let (report, bytes) = service.read_report_docx(id)?;
                let sha256 = report
                    .artifact
                    .as_ref()
                    .ok_or_else(|| {
                        DesktopError::integrity("Laudo pronto sem artefato DOCX registrado.")
                    })?
                    .sha256
                    .clone();
                Ok::<_, DesktopError>(VerifiedReportDocx { report, sha256, bytes })
            })
            .await
    }

    /// Atomically writes already-verified DOCX bytes to `destination` off the async thread.
    pub async fn write_verified_report_docx(
        state: &DesktopState,
        destination: PathBuf,
        sha256: String,
        bytes: Vec<u8>,
    ) -> DesktopResult<ExportReportResult> {
        state
            .run_blocking(move |_| {
                let written = write_exported_docx(&destination, &bytes)?;
                Ok::<_, DesktopError>(ExportReportResult {
                    exported: true,
                    path: Some(written.to_string_lossy().into_owned()),
                    sha256,
                    size_bytes: bytes.len(),
                })
            })
            .await
    }

    /// Reads, verifies, and atomically exports a generated report DOCX to `destination`.
    pub async fn export_report_docx_to_path(
        state: &DesktopState,
        report_id: &str,
        destination: &Path,
    ) -> DesktopResult<ExportReportResult> {
        require_non_blank_path(destination, "Informe o caminho de destino para exportar o laudo.")?;
        let verified = read_verified_report_docx(state, report_id).await?;
        write_verified_report_docx(
            state,
            destination.to_path_buf(),
            verified.sha256,
            verified.bytes,
        )
        .await
    }

    /// Reads, verifies, and stages a report DOCX in the preview cache for system opening.
    pub async fn prepare_open_report_docx(
        state: &DesktopState,
        report_id: &str,
    ) -> DesktopResult<OpenedFile> {
        let preview_root = state.preview_dir();
        let verified = read_verified_report_docx(state, report_id).await?;
        let file_name = default_report_filename(verified.report.id);
        state
            .run_blocking(move |_| {
                materialize_preview_file(
                    &preview_root,
                    "reports",
                    &verified.sha256,
                    &file_name,
                    DOCX_MEDIA_TYPE,
                    &verified.bytes,
                )
            })
            .await
    }
}

#[tauri::command]
pub async fn list_reports(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<SealedListItem<Report>>> {
    traced("list_reports", Some(&appraisal_id), async {
        ops::list_reports(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn report_readiness(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    decision_id: String,
    report_kind: ReportModality,
) -> DesktopResult<Readiness> {
    traced("report_readiness", Some(&appraisal_id), async {
        ops::report_readiness(&state, &appraisal_id, &decision_id, report_kind).await
    })
    .await
}

#[tauri::command]
pub async fn generate_report_docx(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    decision_id: String,
    report_kind: ReportModality,
) -> DesktopResult<Report> {
    traced("generate_report_docx", Some(&appraisal_id), async {
        ops::generate_report_docx(&state, &appraisal_id, &decision_id, report_kind).await
    })
    .await
}

#[tauri::command]
pub async fn export_report_docx<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    report_id: String,
    destination_path: Option<String>,
) -> DesktopResult<ExportReportResult> {
    traced("export_report_docx", None, async {
        if let Some(raw_path) = destination_path {
            return ops::export_report_docx_to_path(&state, &report_id, Path::new(&raw_path)).await;
        }
        let verified = ops::read_verified_report_docx(&state, &report_id).await?;
        let picked = pick_save_path(
            &app,
            "Salvar laudo técnico (DOCX)",
            default_report_filename(verified.report.id),
            "Documento Word (*.docx)",
            &["docx"],
        )
        .await?;
        let Some(destination) = picked else {
            return Ok(ExportReportResult {
                exported: false,
                path: None,
                sha256: verified.sha256,
                size_bytes: verified.bytes.len(),
            });
        };
        ops::write_verified_report_docx(&state, destination, verified.sha256, verified.bytes).await
    })
    .await
}

#[tauri::command]
pub async fn open_report_docx<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    report_id: String,
) -> DesktopResult<OpenedFile> {
    traced("open_report_docx", None, async {
        let opened = ops::prepare_open_report_docx(&state, &report_id).await?;
        open_with_system(&app, &opened.path, "o laudo")?;
        Ok(opened)
    })
    .await
}
