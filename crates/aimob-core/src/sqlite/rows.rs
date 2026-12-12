//! Row → model conversions shared by the per-aggregate queries.

use crate::{
    models::{Decision, Execution, ExecutionMethod, ExecutionStatus, FramingReview, Report},
    sealed_read::{RawAppraisal, RawAppraisalRevision},
};
use rusqlite::types::ValueRef;
use serde_json::Value;
use uuid::Uuid;

pub(super) fn parse_uuid_col(idx: usize, raw: &str) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(idx, rusqlite::types::Type::Text, Box::new(err))
    })
}

/// A JSON column, or `None` when what is stored there does not read as `T`.
pub(super) fn json_col<T: serde::de::DeserializeOwned>(
    row: &rusqlite::Row<'_>,
    idx: usize,
) -> rusqlite::Result<Option<T>> {
    let stored = row.get_ref(idx)?;
    Ok(stored.as_bytes().ok().and_then(|raw| serde_json::from_slice(raw).ok()))
}

/// The body of a sealed record. What is not JSON comes as `Null`, which no recorded seal matches
/// because every sealed body is an object: the sealed read refuses that record as divergent, and
/// the other rows of a list stay readable.
pub(super) fn body_col(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<Value> {
    Ok(json_col(row, idx)?.unwrap_or_default())
}

pub(super) const APPRAISAL_COLUMNS: &str =
    "id, document, revision, document_hash, created_at, updated_at";

pub(super) fn row_to_appraisal(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawAppraisal> {
    let id_str: String = row.get(0)?;
    let id = parse_uuid_col(0, &id_str)?;
    let document = body_col(row, 1)?;
    Ok(RawAppraisal::new(id, document, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?))
}

pub(super) const REVISION_COLUMNS: &str =
    "appraisal_id, revision, document, document_hash, justification, created_at";

pub(super) fn row_to_revision(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawAppraisalRevision> {
    let id_str: String = row.get(0)?;
    let id = parse_uuid_col(0, &id_str)?;
    let document = body_col(row, 2)?;
    Ok(RawAppraisalRevision::new(id, row.get(1)?, document, row.get(3)?, row.get(4)?, row.get(5)?))
}

pub(super) const EXECUTION_COLUMNS: &str = "id, appraisal_id, revision, method, status, input_hash, snapshot_hash, engine_version, result, result_hash, error, created_at, completed_at";

/// Colunas de `reports` na ordem que `row_to_report` lê.
pub(super) const REPORT_COLUMNS: &str = "id, appraisal_id, decision_id, execution_id, assembly_hash, status, artifact, error, created_at, app_version";

/// Reads a text column through a fallible conversion, reporting the column on failure.
fn parse_text_col<T, E>(
    idx: usize,
    raw: &str,
    parse: impl FnOnce(&str) -> std::result::Result<T, E>,
) -> rusqlite::Result<T>
where
    E: std::error::Error + Send + Sync + 'static,
{
    parse(raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(idx, rusqlite::types::Type::Text, Box::new(err))
    })
}

pub(super) fn row_to_execution(row: &rusqlite::Row<'_>) -> rusqlite::Result<Execution> {
    let id_str: String = row.get(0)?;
    let appraisal_id_str: String = row.get(1)?;
    let method_str: String = row.get(3)?;
    let status_str: String = row.get(4)?;
    let result = match row.get_ref(8)? {
        ValueRef::Null => None,
        _ => Some(body_col(row, 8)?),
    };
    Ok(Execution {
        id: parse_uuid_col(0, &id_str)?,
        appraisal_id: parse_uuid_col(1, &appraisal_id_str)?,
        revision: row.get(2)?,
        method: parse_text_col(3, &method_str, |raw| ExecutionMethod::try_from(raw))?,
        status: parse_text_col(4, &status_str, |raw| ExecutionStatus::try_from(raw))?,
        input_hash: row.get(5)?,
        snapshot_hash: row.get(6)?,
        engine_version: row.get(7)?,
        result,
        result_hash: row.get(9)?,
        error: row.get(10)?,
        created_at: row.get(11)?,
        completed_at: row.get(12)?,
        conversions: Vec::new(),
        sign_checks: Vec::new(),
    })
}

pub(super) struct SealedRecord {
    pub(super) id: Uuid,
    pub(super) appraisal_id: Uuid,
    pub(super) execution_id: Uuid,
    pub(super) subject_id: Uuid,
    pub(super) hash: String,
    pub(super) document: Value,
    pub(super) created_at: String,
}

fn row_to_sealed_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<SealedRecord> {
    let id_str: String = row.get(0)?;
    let appraisal_id_str: String = row.get(1)?;
    let execution_id_str: String = row.get(2)?;
    let subject_id_str: String = row.get(3)?;
    let hash: String = row.get(4)?;
    let created_at: String = row.get(6)?;
    Ok(SealedRecord {
        id: parse_uuid_col(0, &id_str)?,
        appraisal_id: parse_uuid_col(1, &appraisal_id_str)?,
        execution_id: parse_uuid_col(2, &execution_id_str)?,
        subject_id: parse_uuid_col(3, &subject_id_str)?,
        hash,
        document: body_col(row, 5)?,
        created_at,
    })
}

pub(super) fn row_to_framing_review(row: &rusqlite::Row<'_>) -> rusqlite::Result<FramingReview> {
    let rec = row_to_sealed_record(row)?;
    Ok(FramingReview {
        id: rec.id,
        appraisal_id: rec.appraisal_id,
        execution_id: rec.execution_id,
        subject_id: rec.subject_id,
        hash: rec.hash,
        document: rec.document,
        created_at: rec.created_at,
    })
}

pub(super) fn row_to_decision(row: &rusqlite::Row<'_>) -> rusqlite::Result<Decision> {
    let rec = row_to_sealed_record(row)?;
    Ok(Decision {
        id: rec.id,
        appraisal_id: rec.appraisal_id,
        execution_id: rec.execution_id,
        subject_id: rec.subject_id,
        hash: rec.hash,
        document: rec.document,
        created_at: rec.created_at,
    })
}

pub(super) fn row_to_report(row: &rusqlite::Row<'_>) -> rusqlite::Result<Report> {
    let id_str: String = row.get(0)?;
    let appraisal_id_str: String = row.get(1)?;
    let decision_id_str: String = row.get(2)?;
    let execution_id_str: String = row.get(3)?;
    Ok(Report {
        id: parse_uuid_col(0, &id_str)?,
        appraisal_id: parse_uuid_col(1, &appraisal_id_str)?,
        decision_id: parse_uuid_col(2, &decision_id_str)?,
        execution_id: parse_uuid_col(3, &execution_id_str)?,
        assembly_hash: row.get(4)?,
        status: row.get(5)?,
        // An unreadable artifact reads as absent, which the report check refuses when ready.
        artifact: json_col(row, 6)?,
        error: row.get(7)?,
        created_at: row.get(8)?,
        app_version: row.get(9)?,
        seal: None,
    })
}
