//! Read-only documentary plan of a sealed IC80 execution (F5, #707).
//!
//! The plan is derived from the frozen execution itself, never from the current revision, and
//! is not stored: reading it twice gives the same plan and changes nothing in the case.
use crate::{
    CoreError, Result,
    models::{ExecutionMethod, ExecutionStatus, FrozenCalculation},
    sealed_read::seal_document,
};
use aimob_engine::{canonical::canonical_hash, factors::documentary_framing};
use serde_json::{Value, json};

fn integrity(error: impl std::fmt::Display) -> CoreError {
    CoreError::integrity(error.to_string())
}

/// Projects the plan after binding the evidence to the sealed execution, head and subject.
pub fn project(frozen: &FrozenCalculation) -> Result<Value> {
    let execution = &frozen.execution;
    if execution.method != ExecutionMethod::Factors
        || execution.status != ExecutionStatus::Completed
    {
        return Err(CoreError::invalid("Plano documental exige execução de fatores concluída."));
    }
    let subject = frozen.input["preparation"]["subjectId"]
        .as_str()
        .ok_or_else(|| CoreError::invalid("Origem sem avaliando próprio de fatores."))?;
    let evidence = frozen
        .recognized
        .factor_document_evidence(subject)
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    let head = &evidence.scope["currentHead"];
    if frozen.recognized.hash().map_err(integrity)?.as_str()
        != execution.result_hash.as_deref().unwrap_or_default()
        || canonical_hash(&frozen.input).map_err(integrity)? != execution.input_hash
        || head["appraisalId"] != execution.appraisal_id.to_string()
        || head["revision"] != execution.revision
        || head["documentHash"] != seal_document(&frozen.document).map_err(integrity)?.1
        || evidence.preparation != &frozen.input["preparation"]
        || !frozen.document.subjects.iter().any(|value| value.id.to_string() == subject)
    {
        return Err(CoreError::integrity(
            "Plano documental diverge da execução, da revisão ou do avaliando congelados.",
        ));
    }
    let source = json!({
        "executionId": execution.id, "appraisalId": execution.appraisal_id,
        "revision": execution.revision, "inputHash": execution.input_hash,
        "resultHash": execution.result_hash, "snapshotHash": execution.snapshot_hash,
    });
    documentary_framing::project(&evidence, source)
        .map_err(|error| CoreError::invalid(error.to_string()))
}
