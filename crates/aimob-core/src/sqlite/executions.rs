//! Queries for method executions and their stored input/snapshot payloads.

use super::{
    appraisals::list_appraisal_rows,
    rows::{EXECUTION_COLUMNS, parse_json_col, row_to_execution},
};
use crate::{
    CoreError, Result,
    models::{Execution, NewExecutionRecord},
    sealed_read::RawExecutionPayload,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use uuid::Uuid;

pub(super) fn insert_execution(
    conn: &Connection,
    record: &NewExecutionRecord,
) -> Result<Execution> {
    let input_json = serde_json::to_string(&record.input)?;
    let snapshot_json = serde_json::to_string(&record.snapshot)?;
    let result_json = record.result.as_ref().map(serde_json::to_string).transpose()?;
    let id_str = record.id.to_string();
    conn.execute(
        "INSERT INTO executions (
                id, appraisal_id, revision, method, input, snapshot,
                input_hash, snapshot_hash, engine_version, status,
                result, result_hash, error, created_at, completed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            id_str,
            record.appraisal_id.to_string(),
            record.revision,
            record.method.as_str(),
            input_json,
            snapshot_json,
            record.input_hash,
            record.snapshot_hash,
            record.engine_version,
            record.status.as_str(),
            result_json,
            record.result_hash,
            record.error,
            record.created_at,
            record.completed_at,
        ],
    )?;
    let sql = format!("SELECT {EXECUTION_COLUMNS} FROM executions WHERE id = ?1");
    let row = conn
        .query_row(&sql, params![id_str], row_to_execution)
        .optional()?
        .ok_or_else(|| CoreError::persistence("Execução não localizada após gravação."))?;
    Ok(row)
}

pub(super) fn get_execution(conn: &Connection, id: Uuid) -> Result<Execution> {
    let sql = format!("SELECT {EXECUTION_COLUMNS} FROM executions WHERE id = ?1");
    conn.query_row(&sql, params![id.to_string()], row_to_execution)
        .optional()?
        .ok_or_else(|| CoreError::not_found("Execução não encontrada."))
}

pub(super) fn get_execution_with_payload(
    conn: &Connection,
    id: Uuid,
) -> Result<RawExecutionPayload> {
    let sql = format!("SELECT {EXECUTION_COLUMNS}, input, snapshot FROM executions WHERE id = ?1");
    conn.query_row(&sql, params![id.to_string()], |row| {
        let execution = row_to_execution(row)?;
        let input_str: String = row.get(13)?;
        let snapshot_str: String = row.get(14)?;
        let input: Value = parse_json_col(13, &input_str)?;
        let snapshot: Value = parse_json_col(14, &snapshot_str)?;
        Ok(RawExecutionPayload::new(execution, input, snapshot))
    })
    .optional()?
    .ok_or_else(|| CoreError::not_found("Execução não encontrada."))
}

pub(super) fn list_executions(conn: &Connection, appraisal_id: Uuid) -> Result<Vec<Execution>> {
    let sql = format!(
        "SELECT {EXECUTION_COLUMNS} FROM executions
             WHERE appraisal_id = ?1
             ORDER BY created_at DESC, id DESC
             LIMIT 100"
    );
    list_appraisal_rows(conn, appraisal_id, &sql, row_to_execution)
}
