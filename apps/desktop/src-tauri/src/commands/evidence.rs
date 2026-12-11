//! Evidence commands: attaching local evidence and opening a verified preview copy.

use super::{UploadEvidenceRequest, open_with_system, parse_uuid, validate_revision};
use crate::{
    diagnostics::traced,
    error::{DesktopError, DesktopResult},
    files::{OpenedFile, materialize_preview_file, read_evidence_file},
    state::DesktopState,
};
use aimob_core::{AttachEvidenceInput, dossier::EvidenceReference};
use std::path::PathBuf;
use tauri::{AppHandle, Runtime, State};

enum EvidenceSource {
    Bytes(Vec<u8>),
    FilePath(PathBuf),
}

fn resolve_evidence_source(
    bytes: Option<Vec<u8>>,
    file_path: Option<String>,
) -> DesktopResult<EvidenceSource> {
    match (bytes, file_path) {
        (Some(bytes), None) => Ok(EvidenceSource::Bytes(bytes)),
        (None, Some(path)) => Ok(EvidenceSource::FilePath(PathBuf::from(path))),
        _ => Err(DesktopError::invalid(
            "Informe os bytes do arquivo ou o caminho local da evidência, nunca ambos.",
        )),
    }
}

/// Evidence operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Validates, reads bounded file when needed, and persists an immutable evidence reference.
    pub async fn upload_evidence(
        state: &DesktopState,
        request: UploadEvidenceRequest,
    ) -> DesktopResult<EvidenceReference> {
        let appraisal_id = parse_uuid(&request.appraisal_id, "avaliação")?;
        let expected_revision = validate_revision(request.expected_revision)?;
        let subject_ids = request
            .subject_ids
            .iter()
            .map(|raw| parse_uuid(raw, "avaliando"))
            .collect::<DesktopResult<Vec<_>>>()?;
        let source = resolve_evidence_source(request.bytes, request.file_path)?;
        let origin = request.origin;
        let original_name = request.original_name;
        let media_type = request.media_type;

        state
            .run_blocking(move |service| {
                let bytes = match source {
                    EvidenceSource::Bytes(bytes) => bytes,
                    EvidenceSource::FilePath(path) => read_evidence_file(&path)?,
                };
                let reference = service.attach_evidence(
                    appraisal_id,
                    AttachEvidenceInput {
                        expected_revision,
                        subject_ids,
                        origin,
                        original_name,
                        media_type,
                        bytes,
                    },
                )?;
                Ok::<_, DesktopError>(reference)
            })
            .await
    }

    /// Reads an attached evidence blob, verifies SHA-256 integrity, and stages a safe preview file.
    pub async fn prepare_open_evidence(
        state: &DesktopState,
        appraisal_id: &str,
        revision: i32,
        subject_id: &str,
        evidence_id: &str,
    ) -> DesktopResult<OpenedFile> {
        let appraisal_uuid = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(revision)?;
        let subject_uuid = parse_uuid(subject_id, "avaliando")?;
        let evidence_uuid = parse_uuid(evidence_id, "evidência")?;
        let preview_root = state.preview_dir();

        state
            .run_blocking(move |service| {
                let (reference, bytes) = service.read_evidence_bytes(
                    appraisal_uuid,
                    revision,
                    subject_uuid,
                    evidence_uuid,
                )?;
                materialize_preview_file(
                    &preview_root,
                    "evidence",
                    &reference.artifact.sha256,
                    &reference.original_name,
                    &reference.artifact.media_type,
                    &bytes,
                )
            })
            .await
    }
}

#[tauri::command]
pub async fn upload_evidence(
    state: State<'_, DesktopState>,
    input: UploadEvidenceRequest,
) -> DesktopResult<EvidenceReference> {
    let appraisal_id = input.appraisal_id.clone();
    traced("upload_evidence", Some(&appraisal_id), async {
        ops::upload_evidence(&state, input).await
    })
    .await
}

#[tauri::command]
pub async fn open_evidence<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, DesktopState>,
    appraisal_id: String,
    revision: i32,
    subject_id: String,
    evidence_id: String,
) -> DesktopResult<OpenedFile> {
    traced("open_evidence", Some(&appraisal_id), async {
        let opened =
            ops::prepare_open_evidence(&state, &appraisal_id, revision, &subject_id, &evidence_id)
                .await?;
        open_with_system(&app, &opened.path, "a evidência")?;
        Ok(opened)
    })
    .await
}
