//! Gravação dos laudos DOCX que saem de uma revisão selada (cenários de renda, reedição e
//! evolutivo): nome sugerido, escolha do destino e escrita atômica. O laudo é refeito byte a byte
//! a partir da revisão, então nada é registrado na base.

use super::pick_save_path;
use crate::{
    error::{DesktopError, DesktopResult},
    files::{ExportReportResult, require_non_blank_path, write_exported_docx},
    state::DesktopState,
};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime};

/// Nome sugerido do arquivo, distinto do laudo comparativo e de outra revisão do mesmo caso.
pub fn default_analysis_filename(stem: &str, appraisal_id: &str, revision: i32) -> String {
    let prefix: String = appraisal_id.trim().chars().take(8).collect();
    format!("aimob-{stem}-{prefix}-r{revision}.docx")
}

/// Operações por trás da fronteira fina de `#[tauri::command]`.
pub mod ops {
    use super::*;

    /// Grava os bytes do laudo em `destination`, de forma atômica.
    pub async fn write_analysis_docx(
        state: &DesktopState,
        destination: &Path,
        bytes: Vec<u8>,
    ) -> DesktopResult<ExportReportResult> {
        require_non_blank_path(destination, "Informe o caminho de destino para exportar o laudo.")?;
        let destination = destination.to_path_buf();
        state
            .run_blocking(move |_| {
                let written = write_exported_docx(&destination, &bytes)?;
                Ok::<_, DesktopError>(ExportReportResult {
                    exported: true,
                    path: Some(written.to_string_lossy().into_owned()),
                    sha256: aimob_core::sha256_hex(&bytes),
                    size_bytes: bytes.len(),
                })
            })
            .await
    }
}

/// Grava em `destination_path` ou, sem ele, onde a pessoa escolher; cancelar não grava nada.
pub(super) async fn export<R: Runtime>(
    app: &AppHandle<R>,
    state: &DesktopState,
    destination_path: Option<String>,
    title: &str,
    file_name: String,
    bytes: Vec<u8>,
) -> DesktopResult<ExportReportResult> {
    let destination = match destination_path {
        Some(raw_path) => Some(PathBuf::from(raw_path)),
        None => pick_save_path(app, title, file_name, "Documento Word (*.docx)", &["docx"]).await?,
    };
    let Some(destination) = destination else {
        return Ok(ExportReportResult {
            exported: false,
            path: None,
            sha256: aimob_core::sha256_hex(&bytes),
            size_bytes: bytes.len(),
        });
    };
    ops::write_analysis_docx(state, &destination, bytes).await
}
