//! Factor evidence memory (F5): production, listing, readiness, verified export and the
//! read-only adoption domain. None of them concludes, adopts or signs anything.

use super::{parse_uuid, pick_save_path};
use crate::{
    diagnostics::traced,
    error::DesktopResult,
    files::{ExportReportResult, require_non_blank_path, write_exported_docx},
    state::DesktopState,
};
use aimob_core::{
    SealedListItem,
    factor_documents::{AdoptionIntent, Command, FactorDocument},
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Runtime, State};
use uuid::Uuid;

/// Default file name of an exported memory, distinct from the report's.
pub fn default_factor_document_filename(id: Uuid) -> String {
    let prefix: String = id.to_string().chars().take(8).collect();
    format!("aimob-memoria-fatores-{prefix}.docx")
}

/// F5 memory operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Produces the memory of a sealed IC80 execution once per idempotency key.
    pub async fn generate_factor_document(
        state: &DesktopState,
        execution_id: &str,
        subject_id: &str,
        idempotency_key: String,
    ) -> DesktopResult<FactorDocument> {
        let command = Command {
            execution_id: parse_uuid(execution_id, "execução")?,
            subject_id: parse_uuid(subject_id, "avaliando")?,
            idempotency_key,
        };
        state.run_blocking(move |service| service.generate_factor_document(command)).await
    }

    /// Lists the memories of an appraisal, the divergent ones as integrity incidents.
    pub async fn list_factor_documents(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<SealedListItem<FactorDocument>>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_factor_documents(id)).await
    }

    /// What the memory still lacks; always blocked.
    pub async fn factor_document_readiness(
        state: &DesktopState,
        document_id: &str,
    ) -> DesktopResult<Value> {
        let id = parse_uuid(document_id, "memória de fatores")?;
        state.run_blocking(move |service| service.factor_document_readiness(id)).await
    }

    /// Reads the verified DOCX bytes of a memory with its recorded digest.
    pub async fn read_factor_document_docx(
        state: &DesktopState,
        document_id: &str,
    ) -> DesktopResult<(FactorDocument, Vec<u8>)> {
        let id = parse_uuid(document_id, "memória de fatores")?;
        state.run_blocking(move |service| service.read_factor_document_docx(id)).await
    }

    /// Atomically writes verified memory bytes to `destination`.
    pub async fn write_factor_document_docx(
        state: &DesktopState,
        destination: PathBuf,
        document: FactorDocument,
        bytes: Vec<u8>,
    ) -> DesktopResult<ExportReportResult> {
        state
            .run_blocking(move |_| {
                let written = write_exported_docx(&destination, &bytes)?;
                Ok::<_, crate::error::DesktopError>(ExportReportResult {
                    exported: true,
                    path: Some(written.to_string_lossy().into_owned()),
                    sha256: document.artifact.sha256,
                    size_bytes: bytes.len(),
                })
            })
            .await
    }

    /// Reads, verifies and exports a memory to `destination`.
    pub async fn export_factor_document_docx_to_path(
        state: &DesktopState,
        document_id: &str,
        destination: &Path,
    ) -> DesktopResult<ExportReportResult> {
        require_non_blank_path(
            destination,
            "Informe o caminho de destino para exportar a memória de fatores.",
        )?;
        let (document, bytes) = read_factor_document_docx(state, document_id).await?;
        write_factor_document_docx(state, destination.to_path_buf(), document, bytes).await
    }

    /// Read-only central-adoption domain of a sealed IC80 execution; always blocked.
    pub async fn factor_adoption_domain(
        state: &DesktopState,
        appraisal_id: &str,
        intent: AdoptionIntent,
    ) -> DesktopResult<Value> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.factor_adoption_domain(id, intent)).await
    }
}

#[tauri::command]
pub async fn generate_factor_document(
    state: State<'_, DesktopState>,
    execution_id: String,
    subject_id: String,
    idempotency_key: String,
) -> DesktopResult<FactorDocument> {
    traced("generate_factor_document", None, async {
        ops::generate_factor_document(&state, &execution_id, &subject_id, idempotency_key).await
    })
    .await
}

#[tauri::command]
pub async fn list_factor_documents(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<SealedListItem<FactorDocument>>> {
    traced("list_factor_documents", Some(&appraisal_id), async {
        ops::list_factor_documents(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn factor_document_readiness(
    state: State<'_, DesktopState>,
    document_id: String,
) -> DesktopResult<Value> {
    traced("factor_document_readiness", None, async {
        ops::factor_document_readiness(&state, &document_id).await
    })
    .await
}

#[tauri::command]
pub async fn export_factor_document_docx<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    document_id: String,
    destination_path: Option<String>,
) -> DesktopResult<ExportReportResult> {
    traced("export_factor_document_docx", None, async {
        if let Some(raw_path) = destination_path {
            return ops::export_factor_document_docx_to_path(
                &state,
                &document_id,
                Path::new(&raw_path),
            )
            .await;
        }
        let (document, bytes) = ops::read_factor_document_docx(&state, &document_id).await?;
        let picked = pick_save_path(
            &app,
            "Salvar memória de tratamento por fatores (DOCX)",
            default_factor_document_filename(document.id),
            "Documento Word (*.docx)",
            &["docx"],
        )
        .await?;
        let Some(destination) = picked else {
            return Ok(ExportReportResult {
                exported: false,
                path: None,
                sha256: document.artifact.sha256,
                size_bytes: bytes.len(),
            });
        };
        ops::write_factor_document_docx(&state, destination, document, bytes).await
    })
    .await
}

#[tauri::command]
pub async fn factor_adoption_domain(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    intent: AdoptionIntent,
) -> DesktopResult<Value> {
    traced("factor_adoption_domain", Some(&appraisal_id), async {
        ops::factor_adoption_domain(&state, &appraisal_id, intent).await
    })
    .await
}
