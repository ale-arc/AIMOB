//! Cenários de renda e involutivo (R5): a análise selada de uma revisão e o laudo DOCX dela.
//! Nada é gravado: a revisão selada é a identidade, e o DOCX é refeito byte a byte a partir dela.

use super::{analysis_docx, parse_uuid, validate_revision};
use crate::{
    diagnostics::traced, error::DesktopResult, files::ExportReportResult, state::DesktopState,
};
use aimob_core::income_scenarios::ScenarioReport;
use tauri::{AppHandle, Runtime, State};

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
        let bytes = ops::income_scenarios_docx(&state, &appraisal_id, revision).await?;
        analysis_docx::export(
            &app,
            &state,
            destination_path,
            "Salvar laudo de cenários de renda (DOCX)",
            analysis_docx::default_analysis_filename("cenarios-renda", &appraisal_id, revision),
            bytes,
        )
        .await
    })
    .await
}
