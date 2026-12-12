//! Método evolutivo (C3) de uma revisão selada: a análise dos cenários, o laudo DOCX dela, a
//! memória DOCX do custo de reedição (C2) e as decisões que servem de terreno interno. Nada é
//! gravado na base: a revisão selada é a identidade, e os laudos são refeitos a partir dela.

use super::{analysis_docx, parse_uuid, validate_revision};
use crate::{
    diagnostics::traced, error::DesktopResult, files::ExportReportResult, state::DesktopState,
};
use aimob_core::cost_evolutive::{AdoptedDecision, EvolutiveReport};
use tauri::{AppHandle, Runtime, State};

/// Operações por trás da fronteira fina de `#[tauri::command]`.
pub mod ops {
    use super::*;

    /// Calcula os cenários do evolutivo de uma revisão selada e avalia a escolha.
    pub async fn cost_evolutive(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<EvolutiveReport> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.cost_evolutive(id, revision)).await
    }

    /// Bytes do laudo do evolutivo de uma revisão selada.
    pub async fn cost_evolutive_docx(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<Vec<u8>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.cost_evolutive_docx(id, revision)).await
    }

    /// Bytes da memória de custo de reedição de uma revisão selada.
    pub async fn cost_reedition_docx(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<Vec<u8>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.cost_reedition_docx(id, revision)).await
    }

    /// Decisões adotadas de todas as avaliações locais que podem ser o terreno de um evolutivo.
    pub async fn list_land_decisions(state: &DesktopState) -> DesktopResult<Vec<AdoptedDecision>> {
        state.run_blocking(|service| service.land_decisions()).await
    }
}

#[tauri::command]
pub async fn cost_evolutive(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<EvolutiveReport> {
    traced("cost_evolutive", Some(&appraisal_id), async {
        ops::cost_evolutive(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn list_land_decisions(
    state: State<'_, DesktopState>,
) -> DesktopResult<Vec<AdoptedDecision>> {
    traced("list_land_decisions", None, async { ops::list_land_decisions(&state).await }).await
}

#[tauri::command]
pub async fn export_cost_evolutive_docx<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
    destination_path: Option<String>,
) -> DesktopResult<ExportReportResult> {
    traced("export_cost_evolutive_docx", Some(&appraisal_id), async {
        let bytes = ops::cost_evolutive_docx(&state, &appraisal_id, revision).await?;
        analysis_docx::export(
            &app,
            &state,
            destination_path,
            "Salvar laudo do método evolutivo (DOCX)",
            analysis_docx::default_analysis_filename("evolutivo", &appraisal_id, revision),
            bytes,
        )
        .await
    })
    .await
}

#[tauri::command]
pub async fn export_cost_reedition_docx<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
    destination_path: Option<String>,
) -> DesktopResult<ExportReportResult> {
    traced("export_cost_reedition_docx", Some(&appraisal_id), async {
        let bytes = ops::cost_reedition_docx(&state, &appraisal_id, revision).await?;
        analysis_docx::export(
            &app,
            &state,
            destination_path,
            "Salvar memória de custo de reedição (DOCX)",
            analysis_docx::default_analysis_filename("reedicao", &appraisal_id, revision),
            bytes,
        )
        .await
    })
    .await
}
