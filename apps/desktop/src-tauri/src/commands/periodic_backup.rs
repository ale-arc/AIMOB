//! Periodic backup commands (#29): what the bench shows, the preference of this machine and the
//! folder picker of the preference. The backup itself is taken at the opening, not by a command.

use super::pick_folder;
use crate::{
    diagnostics::traced,
    error::DesktopResult,
    periodic_backup::{self, PeriodicBackupPreferences, PeriodicBackupStatus},
    state::DesktopState,
};
use std::path::PathBuf;
use tauri::{AppHandle, Runtime, State};

/// Periodic backup operations underlying the thin `#[tauri::command]` boundary. The folder may be
/// on a slow drive, so both leave the async thread.
pub mod ops {
    use super::*;

    /// Preference, last periodic backup and warning of this machine.
    pub async fn get_periodic_backup(state: &DesktopState) -> DesktopResult<PeriodicBackupStatus> {
        let local = state.clone();
        state
            .run_blocking(move |_| {
                Ok::<_, crate::error::DesktopError>(periodic_backup::status(&local))
            })
            .await
    }

    /// Persists the preference of this machine; it takes effect at the next opening.
    pub async fn save_periodic_backup_preferences(
        state: &DesktopState,
        preferences: PeriodicBackupPreferences,
    ) -> DesktopResult<PeriodicBackupStatus> {
        let local = state.clone();
        state
            .run_blocking(move |_| {
                periodic_backup::save_preferences(local.data_dir(), preferences)?;
                Ok::<_, crate::error::DesktopError>(periodic_backup::status(&local))
            })
            .await
    }
}

#[tauri::command]
pub async fn get_periodic_backup(
    state: State<'_, DesktopState>,
) -> DesktopResult<PeriodicBackupStatus> {
    traced("get_periodic_backup", None, ops::get_periodic_backup(&state)).await
}

#[tauri::command]
pub async fn save_periodic_backup_preferences(
    state: State<'_, DesktopState>,
    preferences: PeriodicBackupPreferences,
) -> DesktopResult<PeriodicBackupStatus> {
    traced(
        "save_periodic_backup_preferences",
        None,
        ops::save_periodic_backup_preferences(&state, preferences),
    )
    .await
}

/// Picks (or receives) the folder of the periodic backups; `None` when the person cancels. Nothing
/// is saved until the preference is.
#[tauri::command]
pub async fn pick_periodic_backup_folder<R: Runtime>(
    app: AppHandle<R>,
    folder_path: Option<PathBuf>,
) -> DesktopResult<Option<PathBuf>> {
    traced("pick_periodic_backup_folder", None, async {
        match folder_path {
            Some(folder) => Ok(Some(folder)),
            None => pick_folder(&app, "Pasta dos backups periódicos").await,
        }
    })
    .await
}
