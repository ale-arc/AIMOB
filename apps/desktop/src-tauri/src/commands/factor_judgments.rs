//! Individual factor sample acts (F4): professional declaration, confirmation and listing.

use super::parse_uuid;
use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::factor_sample_judgments::{Fact, Outcome, ProfessionalDeclaration};
use serde_json::Value;
use tauri::State;

/// F4 operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Sealed declaration of the local professional that new acts must reference.
    pub async fn factor_professional_declaration(
        state: &DesktopState,
    ) -> DesktopResult<ProfessionalDeclaration> {
        state.run_blocking(move |service| service.factor_professional_declaration()).await
    }

    /// Confirms one F4 command: its acts, receipt and appraisal revision are atomic.
    pub async fn confirm_factor_sample_judgments(
        state: &DesktopState,
        appraisal_id: &str,
        command: Value,
    ) -> DesktopResult<Outcome> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state
            .run_blocking(move |service| service.confirm_factor_sample_judgments(id, command))
            .await
    }

    /// Lists the sealed F4 acts of an appraisal.
    pub async fn list_factor_sample_acts(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<Fact>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_factor_sample_acts(id)).await
    }
}

#[tauri::command]
pub async fn factor_professional_declaration(
    state: State<'_, DesktopState>,
) -> DesktopResult<ProfessionalDeclaration> {
    traced("factor_professional_declaration", None, async {
        ops::factor_professional_declaration(&state).await
    })
    .await
}

#[tauri::command]
pub async fn confirm_factor_sample_judgments(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    command: Value,
) -> DesktopResult<Outcome> {
    traced("confirm_factor_sample_judgments", Some(&appraisal_id), async {
        ops::confirm_factor_sample_judgments(&state, &appraisal_id, command).await
    })
    .await
}

#[tauri::command]
pub async fn list_factor_sample_acts(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<Fact>> {
    traced("list_factor_sample_acts", Some(&appraisal_id), async {
        ops::list_factor_sample_acts(&state, &appraisal_id).await
    })
    .await
}
