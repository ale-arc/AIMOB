//! Queries for sealed professional decisions.

use super::{
    appraisals::list_appraisal_rows,
    rows::{SealedRecord, row_to_decision},
    sealed::{SealedTable, get_sealed_record, insert_sealed_record},
};
use crate::{Result, models::Decision};
use rusqlite::Connection;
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
