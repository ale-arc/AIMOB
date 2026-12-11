//! Diagnostic export: local logs, versions and record counts the user chooses to send.

use super::pick_save_path;
use crate::{
    diagnostics::{collect_log_files, traced},
    error::{DesktopError, DesktopResult},
    files::{ExportDiagnosticResult, require_non_blank_path},
    state::DesktopState,
};
use aimob_core::{
    diagnostics::{DiagnosticInput, default_diagnostic_filename},
    version::APP_VERSION,
};
use std::path::Path;
use tauri::{AppHandle, Runtime, State};

/// Diagnostic operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Writes the diagnostic ZIP (logs + versions + counts, never `aimob.db` or blobs) to `destination`.
    pub async fn export_diagnostic_to_path(
        state: &DesktopState,
        destination: &Path,
    ) -> DesktopResult<ExportDiagnosticResult> {
        require_non_blank_path(
            destination,
            "Informe o caminho de destino para exportar o diagnóstico.",
        )?;
        if destination.is_dir() {
            return Err(DesktopError::invalid(
                "O destino selecionado é uma pasta; informe um arquivo .zip.",
            ));
        }
        let dest = destination.to_path_buf();
        let logs_dir = state.logs_dir();
        state
            .run_blocking(move |service| {
                let input = DiagnosticInput {
                    app_version: APP_VERSION.to_string(),
                    logs: collect_log_files(&logs_dir),
                };
                let summary = service.export_diagnostic(input, &dest)?;
                Ok::<_, DesktopError>(ExportDiagnosticResult {
                    exported: true,
                    path: Some(summary.path.to_string_lossy().into_owned()),
                    size_bytes: summary.size_bytes,
                    manifest: Some(summary.manifest),
                })
            })
            .await
    }
}

/// Asks where to save (or receives the path) and writes the diagnostic package there.
#[tauri::command]
pub async fn export_diagnostic<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    destination_path: Option<String>,
) -> DesktopResult<ExportDiagnosticResult> {
    traced("export_diagnostic", None, async {
        if let Some(raw_path) = destination_path {
            return ops::export_diagnostic_to_path(&state, Path::new(&raw_path)).await;
        }
        let picked = pick_save_path(
            &app,
            "Exportar diagnóstico (ZIP)",
            default_diagnostic_filename(),
            "Pacote de diagnóstico AIMOB (*.zip)",
            &["zip"],
        )
        .await?;
        let Some(destination) = picked else {
            return Ok(ExportDiagnosticResult {
                exported: false,
                path: None,
                size_bytes: 0,
                manifest: None,
            });
        };
        ops::export_diagnostic_to_path(&state, &destination).await
    })
    .await
}
