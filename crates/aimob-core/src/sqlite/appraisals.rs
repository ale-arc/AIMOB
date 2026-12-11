//! Queries for appraisals, their immutable revisions and the deletion impact.

use super::rows::{APPRAISAL_COLUMNS, REVISION_COLUMNS, row_to_appraisal, row_to_revision};
use crate::{
    CoreError, Result,
    models::{Appraisal, AppraisalDeletionImpact},
    sealed_read::{RawAppraisal, RawAppraisalRevision},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
use uuid::Uuid;

pub(super) fn ensure_appraisal_exists(conn: &Connection, id_str: &str) -> Result<()> {
    let exists: Option<String> = conn
        .query_row("SELECT id FROM appraisals WHERE id = ?1", params![id_str], |row| row.get(0))
        .optional()?;
    if exists.is_none() {
        return Err(CoreError::not_found("Avaliação não encontrada."));
    }
    Ok(())
}

/// Lists the rows of one appraisal's child table, refusing an unknown appraisal first.
pub(super) fn list_appraisal_rows<T>(
    conn: &Connection,
    appraisal_id: Uuid,
    sql: &str,
    mapper: fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let id_str = appraisal_id.to_string();
    ensure_appraisal_exists(conn, &id_str)?;
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![id_str], mapper)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(CoreError::from)
}

pub(super) fn list_appraisals(conn: &Connection) -> Result<Vec<RawAppraisal>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {APPRAISAL_COLUMNS}
             FROM appraisals
             ORDER BY updated_at DESC, id DESC
             LIMIT 200"
    ))?;
    let rows = stmt.query_map([], row_to_appraisal)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(CoreError::from)
}

pub(super) fn get_appraisal(conn: &Connection, id: Uuid) -> Result<RawAppraisal> {
    conn.query_row(
        &format!("SELECT {APPRAISAL_COLUMNS} FROM appraisals WHERE id = ?1"),
        params![id.to_string()],
        row_to_appraisal,
    )
    .optional()?
    .ok_or_else(|| CoreError::not_found("Avaliação não encontrada."))
}

pub(super) fn create_appraisal(
    conn: &mut Connection,
    appraisal: &Appraisal,
    document_wire: &Value,
    justification: &str,
) -> Result<RawAppraisal> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let doc_json = serde_json::to_string(document_wire)?;
    let id_str = appraisal.id.to_string();
    tx.execute(
        "INSERT INTO appraisals (id, document, revision, document_hash, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id_str,
            doc_json,
            appraisal.revision,
            appraisal.document_hash,
            appraisal.created_at,
            appraisal.updated_at,
        ],
    )?;
    tx.execute(
        "INSERT INTO appraisal_revisions (appraisal_id, revision, document, document_hash, justification, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id_str,
            appraisal.revision,
            doc_json,
            appraisal.document_hash,
            justification,
            appraisal.created_at,
        ],
    )?;
    let stored = get_appraisal(&tx, appraisal.id)?;
    tx.commit()?;
    Ok(stored)
}

pub(super) fn update_appraisal(
    conn: &mut Connection,
    id: Uuid,
    expected_revision: i32,
    document_wire: &Value,
    document_hash: &str,
    justification: &str,
    updated_at: &str,
) -> Result<RawAppraisal> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let updated = revise(
        &tx,
        id,
        expected_revision,
        document_wire,
        document_hash,
        justification,
        updated_at,
    )?;
    tx.commit()?;
    Ok(updated)
}

/// Writes the next revision inside the caller's transaction, enforcing `expected_revision`.
pub(super) fn revise(
    tx: &rusqlite::Transaction<'_>,
    id: Uuid,
    expected_revision: i32,
    document_wire: &Value,
    document_hash: &str,
    justification: &str,
    updated_at: &str,
) -> Result<RawAppraisal> {
    let id_str = id.to_string();
    let current_revision: i32 = tx
        .query_row("SELECT revision FROM appraisals WHERE id = ?1", params![id_str], |row| {
            row.get(0)
        })
        .optional()?
        .ok_or_else(|| CoreError::not_found("Avaliação não encontrada."))?;

    if current_revision != expected_revision {
        return Err(CoreError::conflict("O rascunho mudou. Recarregue antes de salvar."));
    }

    let doc_json = serde_json::to_string(document_wire)?;
    let affected = tx.execute(
        "UPDATE appraisals
             SET document = ?1, document_hash = ?2, revision = revision + 1, updated_at = ?3
             WHERE id = ?4 AND revision = ?5",
        params![doc_json, document_hash, updated_at, id_str, expected_revision],
    )?;
    if affected != 1 {
        return Err(CoreError::conflict("O rascunho mudou. Recarregue antes de salvar."));
    }

    let next_revision = expected_revision + 1;
    tx.execute(
        "INSERT INTO appraisal_revisions (appraisal_id, revision, document, document_hash, justification, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id_str, next_revision, doc_json, document_hash, justification, updated_at],
    )?;
    get_appraisal(tx, id)
}

pub(super) fn appraisal_deletion_impact(
    conn: &Connection,
    id: Uuid,
) -> Result<AppraisalDeletionImpact> {
    let id_str = id.to_string();
    ensure_appraisal_exists(conn, &id_str)?;
    // `source` is a table owned by the appraisal, optionally joined to the one that links it.
    let count = |source: &str| -> Result<usize> {
        let sql = format!("SELECT COUNT(*) FROM {source} WHERE appraisal_id = ?1");
        let total: i64 = conn.query_row(&sql, params![id_str], |row| row.get(0))?;
        usize::try_from(total)
            .map_err(|_| CoreError::integrity("Contagem de registros inválida no banco local."))
    };
    Ok(AppraisalDeletionImpact {
        revisions: count("appraisal_revisions")?,
        executions: count("executions")?,
        framing_reviews: count("framing_reviews")?,
        decisions: count("decisions")?,
        reports: count("reports")?,
        report_pdfs: count("report_pdfs JOIN reports ON reports.id = report_pdfs.report_id")?,
    })
}

pub(super) fn delete_appraisal(conn: &Connection, id: Uuid) -> Result<()> {
    let affected = conn.execute("DELETE FROM appraisals WHERE id = ?1", params![id.to_string()])?;
    if affected != 1 {
        return Err(CoreError::not_found("Avaliação não encontrada."));
    }
    Ok(())
}

pub(super) fn list_revisions(
    conn: &Connection,
    appraisal_id: Uuid,
) -> Result<Vec<RawAppraisalRevision>> {
    list_appraisal_rows(
        conn,
        appraisal_id,
        &format!(
            "SELECT {REVISION_COLUMNS}
                 FROM appraisal_revisions
                 WHERE appraisal_id = ?1
                 ORDER BY revision DESC
                 LIMIT 100"
        ),
        row_to_revision,
    )
}

pub(super) fn get_revision(
    conn: &Connection,
    appraisal_id: Uuid,
    revision: i32,
) -> Result<RawAppraisalRevision> {
    conn.query_row(
        &format!(
            "SELECT {REVISION_COLUMNS}
                 FROM appraisal_revisions
                 WHERE appraisal_id = ?1 AND revision = ?2"
        ),
        params![appraisal_id.to_string(), revision],
        row_to_revision,
    )
    .optional()?
    .ok_or_else(|| CoreError::not_found("Revisão da avaliação não encontrada."))
}
