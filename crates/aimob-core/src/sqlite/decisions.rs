//! Queries for sealed professional decisions.

use super::{
    appraisals::{ensure_appraisal_exists, list_appraisal_rows},
    rows::{SealedRecord, row_to_decision},
    sealed::{SealedTable, get_sealed_record, insert_sealed_record},
};
use crate::{Result, models::Decision};
use rusqlite::{Connection, params};
use uuid::Uuid;

pub(super) fn insert_decision(conn: &Connection, decision: &Decision) -> Result<Decision> {
    insert_sealed_record(
        conn,
        SealedTable::Decisions,
        SealedRecord {
            id: decision.id,
            appraisal_id: decision.appraisal_id,
            execution_id: decision.execution_id,
            subject_id: decision.subject_id,
            hash: decision.hash.clone(),
            document: decision.document.clone(),
            created_at: decision.created_at.clone(),
        },
    )?;
    Ok(decision.clone())
}

pub(super) fn get_decision(conn: &Connection, id: Uuid) -> Result<Decision> {
    get_sealed_record(conn, SealedTable::Decisions, id, row_to_decision)
}

pub(super) fn list_decisions(conn: &Connection, appraisal_id: Uuid) -> Result<Vec<Decision>> {
    list_appraisal_rows(conn, appraisal_id, SealedTable::Decisions.list_sql(), row_to_decision)
}

/// Selects over the rows of `list_decisions`, its limit included, so both see the same decisions.
/// The cast reads the column as `body_col` does, whatever its storage class, and the `CASE` keeps
/// `json_extract` away from a body that is not JSON, which would fail the whole query.
pub(super) fn list_decisions_of_category(
    conn: &Connection,
    appraisal_id: Uuid,
    category: &str,
) -> Result<Vec<Decision>> {
    let id_str = appraisal_id.to_string();
    ensure_appraisal_exists(conn, &id_str)?;
    let mut stmt = conn.prepare(&format!(
        "SELECT * FROM ({})
         WHERE CASE WHEN json_valid(CAST(document AS TEXT))
                    THEN json_extract(CAST(document AS TEXT), '$.document.dependentCategory') = ?2
                    ELSE 0 END
         ORDER BY created_at DESC, id DESC",
        SealedTable::Decisions.list_sql()
    ))?;
    let rows = stmt.query_map(params![id_str, category], row_to_decision)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
