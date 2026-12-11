//! Update commands (#745): look at the update channel, install the update the user confirmed after
//! an automatic backup, and the local preference for the check at opening.

use crate::{
    diagnostics::traced,
    error::{DesktopError, DesktopResult},
    state::DesktopState,
    updates::{
        AvailableUpdate, InstallUpdateResult, PendingUpdate, UpdateChannel, UpdateCheck,
        UpdatePreferences, UpdateStatus, backup_filename, failure_category, load_preferences,
        save_preferences,
    },
};
use std::{fs, time::Duration};
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// How long one look at the manifest may take before it counts as unavailable.
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);

/// Update operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;
    use crate::{commands::backup::ops::export_backup_to_path, files::ExportBackupResult};

    /// Looks at the channel and remembers the announced update. Never fails: offline, a server
    /// error or a malformed manifest become `Unavailable`, logged by category only, and the
    /// application goes on as before.
    pub async fn check_for_update<R: Runtime>(
        app: &AppHandle<R>,
        channel: Option<&UpdateChannel>,
        pending: &PendingUpdate,
    ) -> UpdateCheck {
        let Some(channel) = channel else {
            return UpdateCheck::without_update(UpdateStatus::Disabled);
        };
        match fetch_announced(app, channel).await {
            Ok(Some(update)) => {
                let available = AvailableUpdate::from_update(&update);
                pending.replace(Some(update)).await;
                UpdateCheck {
                    available: Some(available),
                    ..UpdateCheck::without_update(UpdateStatus::Available)
                }
            }
            Ok(None) => {
                pending.replace(None).await;
                UpdateCheck::without_update(UpdateStatus::UpToDate)
            }
            Err(error) => {
                tracing::warn!(
                    error_category = failure_category(&error),
                    "consulta de atualização indisponível"
                );
                UpdateCheck::without_update(UpdateStatus::Unavailable)
            }
        }
    }

    async fn fetch_announced<R: Runtime>(
        app: &AppHandle<R>,
        channel: &UpdateChannel,
    ) -> Result<Option<Update>, tauri_plugin_updater::Error> {
        app.updater_builder()
            .pubkey(channel.pubkey.clone())
            .endpoints(vec![channel.endpoint.clone()])?
            .timeout(CHECK_TIMEOUT)
            .build()?
            .check()
            .await
    }

    /// Downloads the package and verifies it against the build's public key; a package that does
    /// not match the signature is discarded and never installed.
    pub async fn download_verified(update: &Update) -> DesktopResult<Vec<u8>> {
        update.download(|_, _| {}, || {}).await.map_err(|error| {
            let category = failure_category(&error);
            tracing::warn!(error_category = category, "download da atualização recusado");
            if category == "signature" {
                DesktopError::integrity(
                    "O pacote de atualização não confere com a assinatura do AIMOB e foi descartado.",
                )
            } else {
                DesktopError::io(
                    "Não foi possível baixar a atualização. Verifique a conexão e tente de novo.",
                )
            }
        })
    }

    /// Saves a full local backup under `backups\` before the installer replaces the application.
    pub async fn backup_before_update(
        state: &DesktopState,
        target_version: &str,
    ) -> DesktopResult<ExportBackupResult> {
        let dir = state.backups_dir();
        fs::create_dir_all(&dir)?;
        export_backup_to_path(state, &dir.join(backup_filename(target_version))).await
    }

    /// Update preference of this machine.
    pub fn get_update_preferences(state: &DesktopState) -> UpdatePreferences {
        load_preferences(state.data_dir())
    }

    /// Persists the update preference of this machine.
    pub fn save_update_preferences(
        state: &DesktopState,
        preferences: UpdatePreferences,
    ) -> DesktopResult<UpdatePreferences> {
        save_preferences(state.data_dir(), preferences)?;
        Ok(preferences)
    }
}

#[tauri::command]
pub async fn check_for_update<R: Runtime>(
    app: AppHandle<R>,
    pending: State<'_, PendingUpdate>,
) -> DesktopResult<UpdateCheck> {
    traced("check_for_update", None, async {
        Ok(ops::check_for_update(&app, UpdateChannel::from_build().as_ref(), &pending).await)
    })
    .await
}

/// Installs the update the last check announced, once the user confirmed that version: download
/// and signature check, backup, then the installer. On Windows the installer closes the application.
#[tauri::command]
pub async fn install_update(
    state: State<'_, DesktopState>,
    pending: State<'_, PendingUpdate>,
    version: String,
) -> DesktopResult<InstallUpdateResult> {
    traced("install_update", None, async {
        let update = pending.confirmed(&version).await?;
        let bytes = ops::download_verified(&update).await?;
        let backup = ops::backup_before_update(&state, &update.version).await?;
        let backup_path = backup.path.unwrap_or_default();
        tracing::info!(version = %update.version, "iniciando o instalador da atualização");
        update.install(&bytes).map_err(|error| {
            tracing::warn!(error_category = failure_category(&error), "instalador não iniciou");
            DesktopError::io("Não foi possível iniciar o instalador da atualização.")
        })?;
        Ok(InstallUpdateResult { version: update.version, backup_path })
    })
    .await
}

#[tauri::command]
pub async fn get_update_preferences(
    state: State<'_, DesktopState>,
) -> DesktopResult<UpdatePreferences> {
    traced("get_update_preferences", None, async { Ok(ops::get_update_preferences(&state)) }).await
}

#[tauri::command]
pub async fn save_update_preferences(
    state: State<'_, DesktopState>,
    preferences: UpdatePreferences,
) -> DesktopResult<UpdatePreferences> {
    traced("save_update_preferences", None, async {
        ops::save_update_preferences(&state, preferences)
    })
    .await
}
