//! Local evaluator/office profile commands.

use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::{LocalProfile, LocalProfileInput};
use tauri::State;

/// Profile operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Returns the local evaluator/office profile.
    pub async fn get_local_profile(state: &DesktopState) -> DesktopResult<LocalProfile> {
        state.run_blocking(|service| service.get_local_profile()).await
    }

    /// Validates and persists the local evaluator/office profile.
    pub async fn save_local_profile(
        state: &DesktopState,
        input: LocalProfileInput,
    ) -> DesktopResult<LocalProfile> {
        state.run_blocking(move |service| service.save_local_profile(input)).await
    }
}

#[tauri::command]
pub async fn get_local_profile(state: State<'_, DesktopState>) -> DesktopResult<LocalProfile> {
    traced("get_local_profile", None, async { ops::get_local_profile(&state).await }).await
}

#[tauri::command]
pub async fn save_local_profile(
    state: State<'_, DesktopState>,
    input: LocalProfileInput,
) -> DesktopResult<LocalProfile> {
    traced("save_local_profile", None, async { ops::save_local_profile(&state, input).await }).await
}
