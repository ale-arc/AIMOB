//! Sample import commands: CSV preview/confirmation, XLSX and `.xls` workbook reading and
//! memorized mappings.

use super::{parse_uuid, validate_revision};
use crate::{
    diagnostics::traced,
    error::{DesktopError, DesktopResult},
    state::DesktopState,
};
use aimob_core::{
    Appraisal,
    import_mappings::MappingProfile,
    sample_import::{Decision as ImportDecision, ImportInput, Preview},
    workbook::{self, Workbook},
};
use tauri::State;

/// Sample import operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Previews a CSV sample import without persisting changes.
    pub async fn preview_sample_import(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
        input: &ImportInput,
        decisions: &[ImportDecision],
        justification: &str,
    ) -> DesktopResult<Preview> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        let input = input.clone();
        let decisions = decisions.to_vec();
        let reason = justification.to_string();
        state
            .run_blocking(move |service| {
                service.preview_sample_import(id, revision, &input, &decisions, &reason)
            })
            .await
    }

    /// Confirms a hashed CSV sample import proposal and persists a new revision.
    pub async fn confirm_sample_import(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
        input: &ImportInput,
        preview_hash: &str,
        decisions: &[ImportDecision],
        justification: &str,
    ) -> DesktopResult<Appraisal> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        let hash = preview_hash.trim().to_string();
        if hash.is_empty() {
            return Err(DesktopError::invalid(
                "Informe o hash da prévia para confirmar a importação.",
            ));
        }
        let input = input.clone();
        let decisions = decisions.to_vec();
        let reason = justification.to_string();
        state
            .run_blocking(move |service| {
                service.confirm_sample_import(id, revision, &input, &hash, &decisions, &reason)
            })
            .await
    }

    /// Reads every sheet of an XLSX or binary `.xls` (BIFF8) workbook for the import, without
    /// saving anything.
    pub async fn read_workbook(state: &DesktopState, bytes: Vec<u8>) -> DesktopResult<Workbook> {
        state.run_blocking(move |_| workbook::read_workbook(&bytes)).await
    }

    /// Finds the mapping memorized for the headers of the chosen sheet.
    pub async fn find_import_mapping(
        state: &DesktopState,
        headers: Vec<String>,
    ) -> DesktopResult<Option<MappingProfile>> {
        state.run_blocking(move |service| service.find_import_mapping(&headers)).await
    }

    /// Deletes a memorized mapping at the appraiser's request.
    pub async fn delete_import_mapping(
        state: &DesktopState,
        signature: String,
    ) -> DesktopResult<()> {
        state.run_blocking(move |service| service.delete_import_mapping(&signature)).await
    }
}

#[tauri::command]
pub async fn preview_sample_import(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
    input: ImportInput,
    decisions: Vec<ImportDecision>,
    justification: String,
) -> DesktopResult<Preview> {
    traced("preview_sample_import", Some(&appraisal_id), async {
        ops::preview_sample_import(
            &state,
            &appraisal_id,
            expected_revision,
            &input,
            &decisions,
            &justification,
        )
        .await
    })
    .await
}

#[tauri::command]
pub async fn confirm_sample_import(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
    input: ImportInput,
    preview_hash: String,
    decisions: Vec<ImportDecision>,
    justification: String,
) -> DesktopResult<Appraisal> {
    traced("confirm_sample_import", Some(&appraisal_id), async {
        ops::confirm_sample_import(
            &state,
            &appraisal_id,
            expected_revision,
            &input,
            &preview_hash,
            &decisions,
            &justification,
        )
        .await
    })
    .await
}

#[tauri::command]
pub async fn read_workbook(
    state: State<'_, DesktopState>,
    bytes: Vec<u8>,
) -> DesktopResult<Workbook> {
    traced("read_workbook", None, async { ops::read_workbook(&state, bytes).await }).await
}

#[tauri::command]
pub async fn find_import_mapping(
    state: State<'_, DesktopState>,
    headers: Vec<String>,
) -> DesktopResult<Option<MappingProfile>> {
    traced("find_import_mapping", None, async { ops::find_import_mapping(&state, headers).await })
        .await
}

#[tauri::command]
pub async fn delete_import_mapping(
    state: State<'_, DesktopState>,
    signature: String,
) -> DesktopResult<()> {
    traced("delete_import_mapping", None, async {
        ops::delete_import_mapping(&state, signature).await
    })
    .await
}
