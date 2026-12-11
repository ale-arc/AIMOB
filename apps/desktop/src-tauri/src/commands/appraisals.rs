//! Appraisal case commands: listing, loading, revisions, history and deletion.

use super::{parse_uuid, validate_revision};
use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::income_capitalization::Valuation as IncomeCapitalization;
use aimob_core::income_dcf::Valuation as IncomeDcf;
use aimob_core::income_schedule::Projection as IncomeSchedule;
use aimob_core::involutive::Valuation as Involutive;
use aimob_core::{
    Appraisal, AppraisalDeletionImpact, AppraisalHistoryItem, AppraisalListItem, domain::Document,
};
use tauri::State;

/// Appraisal operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Lists appraisals saved in the local SQLite database.
    pub async fn list_appraisals(state: &DesktopState) -> DesktopResult<Vec<AppraisalListItem>> {
        state.run_blocking(|service| service.list_appraisals()).await
    }

    /// Loads an appraisal by UUID and verifies its document hash.
    pub async fn get_appraisal(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Appraisal> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.get_appraisal(id)).await
    }

    /// Creates a new appraisal case at revision 1.
    pub async fn create_appraisal(
        state: &DesktopState,
        document: Document,
    ) -> DesktopResult<Appraisal> {
        state.run_blocking(move |service| service.create_appraisal(document)).await
    }

    /// Saves a new immutable revision of an appraisal enforcing optimistic concurrency.
    pub async fn update_appraisal(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
        document: Document,
        justification: &str,
    ) -> DesktopResult<Appraisal> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        let reason = justification.to_string();
        state
            .run_blocking(move |service| service.update_appraisal(id, revision, document, &reason))
            .await
    }

    /// Counts the records a deletion would remove in cascade, without deleting anything.
    pub async fn appraisal_deletion_impact(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<AppraisalDeletionImpact> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.appraisal_deletion_impact(id)).await
    }

    /// Deletes a local appraisal and its cascaded records.
    pub async fn delete_appraisal(state: &DesktopState, appraisal_id: &str) -> DesktopResult<()> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.delete_appraisal(id)).await
    }

    /// Lists all sealed revisions of an appraisal ordered newest-first.
    pub async fn list_appraisal_history(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<AppraisalHistoryItem>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_appraisal_history(id)).await
    }

    /// Projects the income schedule of an exact sealed revision; nothing is stored.
    pub async fn income_schedule(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<IncomeSchedule> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.income_schedule(id, revision)).await
    }

    /// Capitalizes the stabilized income of an exact sealed revision; nothing is stored.
    pub async fn income_capitalization(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<IncomeCapitalization> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.income_capitalization(id, revision)).await
    }

    /// Discounts the income schedule and residual of an exact sealed revision; nothing is stored.
    pub async fn income_dcf(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<IncomeDcf> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.income_dcf(id, revision)).await
    }

    /// Solves the involutive land value of an exact sealed revision; nothing is stored.
    pub async fn involutive(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<Involutive> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.involutive(id, revision)).await
    }
}

#[tauri::command]
pub async fn list_appraisals(
    state: State<'_, DesktopState>,
) -> DesktopResult<Vec<AppraisalListItem>> {
    traced("list_appraisals", None, async { ops::list_appraisals(&state).await }).await
}

#[tauri::command]
pub async fn get_appraisal(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Appraisal> {
    traced("get_appraisal", Some(&appraisal_id), async {
        ops::get_appraisal(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn create_appraisal(
    state: State<'_, DesktopState>,
    document: Document,
) -> DesktopResult<Appraisal> {
    traced("create_appraisal", None, async { ops::create_appraisal(&state, document).await }).await
}

#[tauri::command]
pub async fn update_appraisal(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
    document: Document,
    justification: String,
) -> DesktopResult<Appraisal> {
    traced("update_appraisal", Some(&appraisal_id), async {
        ops::update_appraisal(&state, &appraisal_id, expected_revision, document, &justification)
            .await
    })
    .await
}

#[tauri::command]
pub async fn appraisal_deletion_impact(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<AppraisalDeletionImpact> {
    traced("appraisal_deletion_impact", Some(&appraisal_id), async {
        ops::appraisal_deletion_impact(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn delete_appraisal(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<()> {
    traced("delete_appraisal", Some(&appraisal_id), async {
        ops::delete_appraisal(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn list_appraisal_history(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<AppraisalHistoryItem>> {
    traced("list_appraisal_history", Some(&appraisal_id), async {
        ops::list_appraisal_history(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn income_schedule(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<IncomeSchedule> {
    traced("income_schedule", Some(&appraisal_id), async {
        ops::income_schedule(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn income_capitalization(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<IncomeCapitalization> {
    traced("income_capitalization", Some(&appraisal_id), async {
        ops::income_capitalization(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn income_dcf(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<IncomeDcf> {
    traced("income_dcf", Some(&appraisal_id), async {
        ops::income_dcf(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn involutive(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<Involutive> {
    traced("involutive", Some(&appraisal_id), async {
        ops::involutive(&state, &appraisal_id, revision).await
    })
    .await
}
