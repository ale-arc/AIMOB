//! Queries for evidence file references, immutable and tied to a base revision.

use crate::{CoreError, Result, dossier::EvidenceReference};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use uuid::Uuid;

pub(super) fn insert_evidence(
    conn: &Connection,
    appraisal_id: Uuid,
    base_revision: i32,
    reference: &EvidenceReference,
) -> Result<()> {
    let reference_json = serde_json::to_string(reference)?;
    conn.execute(
        "INSERT INTO evidence_files (id, appraisal_id, base_revision, reference, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            reference.id.to_string(),
            appraisal_id.to_string(),
            base_revision,
            reference_json,
            reference.recorded_at,
        ],
    )?;
    Ok(())
}

pub(super) fn get_evidence_reference(
    conn: &Connection,
    appraisal_id: Uuid,
    evidence_id: Uuid,
) -> Result<Option<Value>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT reference FROM evidence_files WHERE appraisal_id = ?1 AND id = ?2",
            params![appraisal_id.to_string(), evidence_id.to_string()],
            |row| row.get(0),
        )
        .optional()?;
    raw.map(|text| serde_json::from_str(&text).map_err(CoreError::from)).transpose()
}
