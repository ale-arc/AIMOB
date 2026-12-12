//! Thin `#[tauri::command]` boundary split by aggregate, plus the shared helpers they use.

use crate::error::{DesktopError, DesktopResult};
use aimob_core::Report;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

pub mod about;
pub mod analysis_docx;
pub mod appraisals;
pub mod backup;
pub mod cost;
pub mod cost_evolutive;
pub mod decisions;
pub mod diagnostics;
pub mod evidence;
pub mod executions;
pub mod factor_documents;
pub mod factor_judgments;
pub mod factor_sources;
pub mod framing;
pub mod income_scenarios;
pub mod periodic_backup;
pub mod profile;
pub mod report_pdfs;
pub mod reports;
pub mod sample;
pub mod updates;

/// Testable application-layer operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    pub use super::about::ops::*;
    pub use super::analysis_docx::ops::*;
    pub use super::appraisals::ops::*;
    pub use super::backup::ops::*;
    pub use super::cost::ops::*;
    pub use super::cost_evolutive::ops::*;
    pub use super::decisions::ops::*;
    pub use super::diagnostics::ops::*;
    pub use super::evidence::ops::*;
    pub use super::executions::ops::*;
    pub use super::factor_documents::ops::*;
    pub use super::factor_judgments::ops::*;
    pub use super::factor_sources::ops::*;
    pub use super::framing::ops::*;
    pub use super::income_scenarios::ops::*;
    pub use super::periodic_backup::ops::*;
    pub use super::profile::ops::*;
    pub use super::report_pdfs::ops::*;
    pub use super::reports::ops::*;
    pub use super::sample::ops::*;
    pub use super::updates::ops::*;
}

/// Verified DOCX report payload paired with its recorded SHA-256 digest.
#[derive(Clone, Debug)]
pub struct VerifiedReportDocx {
    pub report: Report,
    pub sha256: String,
    pub bytes: Vec<u8>,
}

/// IPC request payload to attach local evidence bytes or a file on disk to an appraisal revision.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadEvidenceRequest {
    pub appraisal_id: String,
    pub expected_revision: i32,
    pub subject_ids: Vec<String>,
    pub origin: String,
    pub original_name: String,
    pub media_type: String,
    #[serde(default)]
    pub bytes: Option<Vec<u8>>,
    #[serde(default)]
    pub file_path: Option<String>,
}

fn parse_uuid(raw: &str, label: &str) -> DesktopResult<Uuid> {
    let trimmed = raw.trim();
    Uuid::parse_str(trimmed)
        .map_err(|_| DesktopError::invalid(format!("Identificador de {label} inválido.")))
}

/// Parses the IPC method name into the closed set; an unknown name is a validation error
/// carrying the engine's own message.
fn parse_method(raw: &str) -> DesktopResult<aimob_core::models::ExecutionMethod> {
    aimob_core::models::ExecutionMethod::try_from(raw)
        .map_err(|error| DesktopError::invalid(error.to_string()))
}

fn validate_revision(revision: i32) -> DesktopResult<i32> {
    if revision <= 0 {
        return Err(DesktopError::invalid("Número de revisão inválido."));
    }
    Ok(revision)
}

fn open_with_system<R: Runtime>(app: &AppHandle<R>, path: &str, label: &str) -> DesktopResult<()> {
    app.opener().open_path(path, None::<&str>).map_err(|err| {
        DesktopError::io(format!("Não foi possível abrir {label} no aplicativo padrão: {err}"))
    })
}

/// Opens the native save dialog and waits for the chosen local path; `None` when cancelled.
async fn pick_save_path<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    file_name: String,
    filter_name: &str,
    extensions: &[&str],
) -> DesktopResult<Option<PathBuf>> {
    if let Some(injected) = crate::e2e::save_path(&file_name)? {
        return Ok(Some(injected));
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(title)
        .set_file_name(file_name)
        .add_filter(filter_name, extensions)
        .save_file(move |picked| {
            let _ = tx.send(picked);
        });
    let picked = rx
        .await
        .map_err(|_| DesktopError::internal("Falha ao aguardar a janela nativa de salvamento."))?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let destination = file_path.into_path().map_err(|err| {
        DesktopError::invalid(format!(
            "Caminho de salvamento selecionado não é um arquivo local válido: {err}"
        ))
    })?;
    Ok(Some(destination))
}

/// Opens the native file picker and waits for the chosen local path; `None` when cancelled.
async fn pick_open_path<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    filter_name: &str,
    extensions: &[&str],
) -> DesktopResult<Option<PathBuf>> {
    if let Some(injected) = crate::e2e::open_path(extensions)? {
        return Ok(Some(injected));
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title(title).add_filter(filter_name, extensions).pick_file(
        move |picked| {
            let _ = tx.send(picked);
        },
    );
    let picked = rx
        .await
        .map_err(|_| DesktopError::internal("Falha ao aguardar a janela nativa de seleção."))?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let source = file_path.into_path().map_err(|err| {
        DesktopError::invalid(format!("Caminho selecionado não é um arquivo local válido: {err}"))
    })?;
    Ok(Some(source))
}

/// Opens the native folder picker and waits for the chosen local folder; `None` when cancelled.
async fn pick_folder<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
) -> DesktopResult<Option<PathBuf>> {
    if let Some(injected) = crate::e2e::folder()? {
        return Ok(Some(injected));
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title(title).pick_folder(move |picked| {
        let _ = tx.send(picked);
    });
    let picked = rx
        .await
        .map_err(|_| DesktopError::internal("Falha ao aguardar a janela nativa de seleção."))?;
    picked
        .map(|folder| {
            folder.into_path().map_err(|err| {
                DesktopError::invalid(format!("A pasta selecionada não é local: {err}"))
            })
        })
        .transpose()
}
