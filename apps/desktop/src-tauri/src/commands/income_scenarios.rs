//! Cenários de renda e involutivo (R5): a análise selada de uma revisão e o laudo DOCX dela.
//! Nada é gravado: a revisão selada é a identidade, e o DOCX é refeito byte a byte a partir dela.

use super::{parse_uuid, pick_save_path, validate_revision};
use crate::{
    diagnostics::traced,
    error::DesktopResult,
    files::{ExportReportResult, require_non_blank_path, write_exported_docx},
    state::DesktopState,
};
use aimob_core::income_scenarios::ScenarioReport;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime, State};
use uuid::Uuid;

/// Nome sugerido do laudo de cenários exportado, distinto do laudo comparativo.
pub fn default_income_scenarios_filename(appraisal_id: Uuid, revision: i32) -> String {
    let prefix: String = appraisal_id.to_string().chars().take(8).collect();
    format!("aimob-cenarios-renda-{prefix}-r{revision}.docx")
}

/// Operações por trás da fronteira fina de `#[tauri::command]`.
pub mod ops {
    use super::*;

    /// Compara os cenários de uma revisão selada e avalia a escolha; nada é gravado.
    pub async fn income_scenarios(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<ScenarioReport> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.income_scenarios(id, revision)).await
    }

    /// Bytes do laudo de cenários de uma revisão selada.
    pub async fn income_scenarios_docx(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<Vec<u8>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.income_scenarios_docx(id, revision)).await
    }

    /// Grava os bytes do laudo em `destination`, de forma atômica.
    pub async fn write_income_scenarios_docx(
        state: &DesktopState,
        destination: PathBuf,
        bytes: Vec<u8>,
    ) -> DesktopResult<ExportReportResult> {
        state
            .run_blocking(move |_| {
                let written = write_exported_docx(&destination, &bytes)?;
                Ok::<_, crate::error::DesktopError>(ExportReportResult {
                    exported: true,
                    path: Some(written.to_string_lossy().into_owned()),
                    sha256: aimob_core::sha256_hex(&bytes),
                    size_bytes: bytes.len(),
                })
            })
            .await
    }

    /// Compõe e exporta o laudo de cenários para `destination`.
    pub async fn export_income_scenarios_docx_to_path(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
        destination: &Path,
    ) -> DesktopResult<ExportReportResult> {
        require_non_blank_path(
            destination,
            "Informe o caminho de destino para exportar o laudo de cenários.",
        )?;
        let bytes = income_scenarios_docx(state, appraisal_id, revision).await?;
        write_income_scenarios_docx(state, destination.to_path_buf(), bytes).await
    }
}

#[tauri::command]
pub async fn income_scenarios(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<ScenarioReport> {
    traced("income_scenarios", Some(&appraisal_id), async {
        ops::income_scenarios(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn export_income_scenarios_docx<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
    destination_path: Option<String>,
) -> DesktopResult<ExportReportResult> {
    traced("export_income_scenarios_docx", Some(&appraisal_id), async {
        if let Some(raw_path) = destination_path {
            return ops::export_income_scenarios_docx_to_path(
                &state,
                &appraisal_id,
                revision,
                Path::new(&raw_path),
            )
            .await;
        }
        let bytes = ops::income_scenarios_docx(&state, &appraisal_id, revision).await?;
        let id = parse_uuid(&appraisal_id, "avaliação")?;
        let picked = pick_save_path(
            &app,
            "Salvar laudo de cenários de renda (DOCX)",
            default_income_scenarios_filename(id, revision),
            "Documento Word (*.docx)",
            &["docx"],
        )
        .await?;
        let Some(destination) = picked else {
            return Ok(ExportReportResult {
                exported: false,
                path: None,
                sha256: aimob_core::sha256_hex(&bytes),
                size_bytes: bytes.len(),
            });
        };
        ops::write_income_scenarios_docx(&state, destination, bytes).await
    })
    .await
}
