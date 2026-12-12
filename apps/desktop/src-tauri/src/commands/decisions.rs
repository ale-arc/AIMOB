//! Value adoption decision commands, including the read-only adoption basis.

use super::parse_uuid;
use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::{
    Decision, DecisionInput, SealedListItem, adoption::AdoptionView, conclusion::ConclusionState,
};
use tauri::State;

/// Decision operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Lists value adoption decisions for an appraisal after verifying their SHA-256 seals.
    pub async fn list_decisions(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<SealedListItem<Decision>>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_decisions(id)).await
    }

    /// Reads the adoption basis of an execution for one subject; it never records a decision.
    pub async fn adoption_basis(
        state: &DesktopState,
        appraisal_id: &str,
        execution_id: &str,
        subject_id: &str,
    ) -> DesktopResult<AdoptionView> {
        let appraisal = parse_uuid(appraisal_id, "avaliação")?;
        let execution = parse_uuid(execution_id, "execução")?;
        let subject = parse_uuid(subject_id, "avaliando")?;
        state
            .run_blocking(move |service| service.adoption_basis(appraisal, execution, subject))
            .await
    }

    /// Reads the conclusion state: what can be adopted and under which bound judgment.
    pub async fn conclusion_state(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<ConclusionState> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.conclusion_state(id)).await
    }

    /// Records an immutable professional value adoption decision over a frozen calculation.
    pub async fn record_decision(
        state: &DesktopState,
        appraisal_id: &str,
        input: DecisionInput,
    ) -> DesktopResult<Decision> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.record_decision(id, input)).await
    }
}

#[tauri::command]
pub async fn list_decisions(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<SealedListItem<Decision>>> {
    traced("list_decisions", Some(&appraisal_id), async {
        ops::list_decisions(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn adoption_basis(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    execution_id: String,
    subject_id: String,
) -> DesktopResult<AdoptionView> {
    traced("adoption_basis", Some(&appraisal_id), async {
        ops::adoption_basis(&state, &appraisal_id, &execution_id, &subject_id).await
    })
    .await
}

#[tauri::command]
pub async fn conclusion_state(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<ConclusionState> {
    traced("conclusion_state", Some(&appraisal_id), async {
        ops::conclusion_state(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn record_decision(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    input: DecisionInput,
) -> DesktopResult<Decision> {
    traced("record_decision", Some(&appraisal_id), async {
        ops::record_decision(&state, &appraisal_id, input).await
    })
    .await
}
