//! Local backup commands: export, inspection before restore, and restore.

use super::{pick_open_path, pick_save_path};
use crate::{
    diagnostics::traced,
    error::{DesktopError, DesktopResult},
    files::{ExportBackupResult, InspectBackupResult, RestoreBackupResult, require_non_blank_path},
    state::DesktopState,
};
use std::path::Path;
use tauri::{AppHandle, Runtime, State};

/// Backup operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Exports an atomic local ZIP backup containing SQLite (`VACUUM INTO`), blobs, and `manifest.json`.
    pub async fn export_backup_to_path(
        state: &DesktopState,
        destination: &Path,
    ) -> DesktopResult<ExportBackupResult> {
        require_non_blank_path(
            destination,
            "Informe o caminho de destino para exportar o backup.",
        )?;
        if destination.is_dir() {
            return Err(DesktopError::invalid(
                "O destino selecionado é uma pasta; informe um arquivo .zip.",
            ));
        }
        let dest = destination.to_path_buf();
        state
            .run_blocking(move |service| {
                let summary = service.export_backup(&dest)?;
                Ok::<_, DesktopError>(ExportBackupResult {
                    exported: true,
                    path: Some(summary.path.to_string_lossy().into_owned()),
                    sha256: summary.sha256,
                    size_bytes: summary.size_bytes,
                    manifest: Some(summary.manifest),
                })
            })
            .await
    }

    /// Validates a backup ZIP completely and returns its manifest without touching local state.
    pub async fn inspect_backup_at_path(
        state: &DesktopState,
        source: &Path,
    ) -> DesktopResult<InspectBackupResult> {
        require_non_blank_path(source, "Informe o caminho do arquivo de backup para restauração.")?;
        let src = source.to_path_buf();
        state
            .run_blocking(move |_| {
                let manifest = aimob_core::backup::inspect_backup(&src)?;
                Ok::<_, DesktopError>(InspectBackupResult {
                    selected: true,
                    source_path: Some(src.to_string_lossy().into_owned()),
                    manifest: Some(manifest),
                })
            })
            .await
    }

    /// Validates a backup ZIP completely, saves a pre-restore safety backup, and restores SQLite + blobs.
    pub async fn restore_backup_from_path(
        state: &DesktopState,
        source: &Path,
    ) -> DesktopResult<RestoreBackupResult> {
        require_non_blank_path(source, "Informe o caminho do arquivo de backup para restauração.")?;
        let src = source.to_path_buf();
        let safety_dir = state.backups_dir();
        state
            .run_blocking(move |service| {
                let summary = service.restore_backup(&src, Some(&safety_dir))?;
                Ok::<_, DesktopError>(RestoreBackupResult {
                    restored: true,
                    source_path: Some(summary.source_path.to_string_lossy().into_owned()),
                    safety_backup_path: summary
                        .safety_backup_path
                        .map(|p| p.to_string_lossy().into_owned()),
                    manifest: Some(summary.manifest),
                })
            })
            .await
    }
}

#[tauri::command]
pub async fn export_backup<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    destination_path: Option<String>,
) -> DesktopResult<ExportBackupResult> {
    traced("export_backup", None, async {
        if let Some(raw_path) = destination_path {
            return ops::export_backup_to_path(&state, Path::new(&raw_path)).await;
        }
        let picked = pick_save_path(
            &app,
            "Exportar backup local (ZIP)",
            aimob_core::backup::default_backup_filename(),
            "Pacote de backup AIMOB (*.zip)",
            &["zip"],
        )
        .await?;
        let Some(destination) = picked else {
            return Ok(ExportBackupResult {
                exported: false,
                path: None,
                sha256: String::new(),
                size_bytes: 0,
                manifest: None,
            });
        };
        ops::export_backup_to_path(&state, &destination).await
    })
    .await
}

/// Picks (or receives) a backup package and returns its verified manifest for user confirmation.
#[tauri::command]
pub async fn inspect_backup<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    source_path: Option<String>,
) -> DesktopResult<InspectBackupResult> {
    traced("inspect_backup", None, async {
        if let Some(raw_path) = source_path {
            return ops::inspect_backup_at_path(&state, Path::new(&raw_path)).await;
        }
        let picked = pick_open_path(
            &app,
            "Restaurar backup local (ZIP)",
            "Pacote de backup AIMOB (*.zip)",
            &["zip"],
        )
        .await?;
        let Some(source) = picked else {
            return Ok(InspectBackupResult { selected: false, source_path: None, manifest: None });
        };
        ops::inspect_backup_at_path(&state, &source).await
    })
    .await
}

/// Restores a package the user already previewed with `inspect_backup` and confirmed.
#[tauri::command]
pub async fn restore_backup(
    state: State<'_, DesktopState>,
    source_path: String,
) -> DesktopResult<RestoreBackupResult> {
    traced("restore_backup", None, async {
        ops::restore_backup_from_path(&state, Path::new(&source_path)).await
    })
    .await
}
