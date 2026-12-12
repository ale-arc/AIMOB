//! Factor library commands: listing, publishing, versioning and withdrawing factor sources.

use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::factor_sources::{
    CreateSource, NewVersion, Publication, SourceListItem, SourceRecord, Withdrawal,
};
use tauri::State;
use uuid::Uuid;

/// Factor source operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Lists the factor library and case studies.
    pub async fn list_factor_sources(state: &DesktopState) -> DesktopResult<Vec<SourceListItem>> {
        state.run_blocking(move |service| service.list_factor_sources()).await
    }

    /// Publishes a new factor source or case study at version 1.
    pub async fn create_factor_source(
        state: &DesktopState,
        input: CreateSource,
    ) -> DesktopResult<SourceRecord> {
        state.run_blocking(move |service| service.create_factor_source(input)).await
    }

    /// Publishes the next version of a factor source.
    pub async fn add_factor_source_version(
        state: &DesktopState,
        id: Uuid,
        input: NewVersion,
    ) -> DesktopResult<Publication> {
        state.run_blocking(move |service| service.add_factor_source_version(id, input)).await
    }

    /// Withdraws a factor source from new use.
    pub async fn withdraw_factor_source(
        state: &DesktopState,
        id: Uuid,
        justification: String,
    ) -> DesktopResult<Withdrawal> {
        state.run_blocking(move |service| service.withdraw_factor_source(id, &justification)).await
    }
}

#[tauri::command]
pub async fn list_factor_sources(
    state: State<'_, DesktopState>,
) -> DesktopResult<Vec<SourceListItem>> {
    traced("list_factor_sources", None, async { ops::list_factor_sources(&state).await }).await
}

#[tauri::command]
pub async fn create_factor_source(
    state: State<'_, DesktopState>,
    input: CreateSource,
) -> DesktopResult<SourceRecord> {
    traced("create_factor_source", None, async { ops::create_factor_source(&state, input).await })
        .await
}

#[tauri::command]
pub async fn add_factor_source_version(
    state: State<'_, DesktopState>,
    id: Uuid,
    input: NewVersion,
) -> DesktopResult<Publication> {
    traced("add_factor_source_version", None, async {
        ops::add_factor_source_version(&state, id, input).await
    })
    .await
}

#[tauri::command]
pub async fn withdraw_factor_source(
    state: State<'_, DesktopState>,
    id: Uuid,
    justification: String,
) -> DesktopResult<Withdrawal> {
    traced("withdraw_factor_source", None, async {
        ops::withdraw_factor_source(&state, id, justification).await
    })
    .await
}
