//! Improvement cost commands: reproduction (C1) and reedition (C2) of a sealed revision, and the
//! source import preview.

use super::{parse_uuid, validate_revision};
use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::cost_composition::Reproduction;
use aimob_core::cost_depreciation::Reedition;
use aimob_core::cost_import::{ImportPreview, ImportRequest};
use tauri::State;

/// Cost operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Composes the improvement reproduction cost of an exact sealed revision; nothing is stored.
    pub async fn cost_reproduction(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<Reproduction> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.cost_reproduction(id, revision)).await
    }

    /// Deducts the improvement depreciation of an exact sealed revision and composes the reedition
    /// cost; nothing is stored.
    pub async fn cost_reedition(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
    ) -> DesktopResult<Reedition> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        state.run_blocking(move |service| service.cost_reedition(id, revision)).await
    }

    /// Previews the rows a mapped worksheet would put in a cost source; no case is changed.
    pub async fn preview_cost_source_import(
        state: &DesktopState,
        request: ImportRequest,
    ) -> DesktopResult<ImportPreview> {
        state.run_blocking(move |_| aimob_core::cost_import::preview(&request)).await
    }
}

#[tauri::command]
pub async fn cost_reproduction(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<Reproduction> {
    traced("cost_reproduction", Some(&appraisal_id), async {
        ops::cost_reproduction(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn cost_reedition(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
) -> DesktopResult<Reedition> {
    traced("cost_reedition", Some(&appraisal_id), async {
        ops::cost_reedition(&state, &appraisal_id, revision).await
    })
    .await
}

#[tauri::command]
pub async fn preview_cost_source_import(
    state: State<'_, DesktopState>,
    request: ImportRequest,
) -> DesktopResult<ImportPreview> {
    traced("preview_cost_source_import", None, async {
        ops::preview_cost_source_import(&state, request).await
    })
    .await
}
