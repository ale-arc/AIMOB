//! Queries for factor evidence memories (F5, #707). Rows are immutable once inserted.

use super::rows::parse_uuid_col;
use crate::{CoreError, Result, factor_documents::FactorDocument};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

const COLUMNS: &str = "id, appraisal_id, execution_id, subject_id, idempotency_key, command_hash, \
                       assembly, assembly_hash, artifact, created_at";

pub(super) fn insert(conn: &Connection, document: &FactorDocument) -> Result<()> {
    conn.execute(
        &format!(
            "INSERT INTO factor_documents ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
        ),
        params![
            document.id.to_string(),
            document.appraisal_id.to_string(),
            document.execution_id.to_string(),
            document.subject_id.to_string(),
            document.idempotency_key,
            document.command_hash,
            serde_json::to_string(&document.assembly)?,
            document.assembly_hash,
            serde_json::to_string(&document.artifact)?,
            document.created_at,
        ],
    )?;
    Ok(())
}

pub(super) fn get(conn: &Connection, id: Uuid) -> Result<FactorDocument> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM factor_documents WHERE id = ?1"),
        params![id.to_string()],
        row_to_document,
    )
    .optional()?
    .ok_or_else(|| CoreError::not_found("Memória de fatores não encontrada."))
}

pub(super) fn by_key(
    conn: &Connection,
    appraisal_id: Uuid,
    key: &str,
) -> Result<Option<FactorDocument>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM factor_documents WHERE appraisal_id = ?1 AND idempotency_key = ?2"
            ),
            params![appraisal_id.to_string(), key],
            row_to_document,
        )
        .optional()?)
}

pub(super) fn list(conn: &Connection, appraisal_id: Uuid) -> Result<Vec<FactorDocument>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM factor_documents WHERE appraisal_id = ?1
             ORDER BY created_at DESC, id DESC"
    ))?;
    let rows = stmt.query_map(params![appraisal_id.to_string()], row_to_document)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn row_to_document(row: &rusqlite::Row<'_>) -> rusqlite::Result<FactorDocument> {
    let text = |idx: usize| row.get::<_, String>(idx);
    fn json<T: serde::de::DeserializeOwned>(idx: usize, raw: String) -> rusqlite::Result<T> {
        serde_json::from_str(&raw).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                idx,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
    }
    Ok(FactorDocument {
        id: parse_uuid_col(0, &text(0)?)?,
        appraisal_id: parse_uuid_col(1, &text(1)?)?,
        execution_id: parse_uuid_col(2, &text(2)?)?,
        subject_id: parse_uuid_col(3, &text(3)?)?,
        idempotency_key: text(4)?,
        command_hash: text(5)?,
        assembly: json(6, text(6)?)?,
        assembly_hash: text(7)?,
        artifact: json(8, text(8)?)?,
        created_at: text(9)?,
    })
}
