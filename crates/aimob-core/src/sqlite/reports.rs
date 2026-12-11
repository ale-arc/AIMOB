//! Queries for generated reports (laudos).

use super::{
    appraisals::list_appraisal_rows,
    rows::{REPORT_COLUMNS, row_to_report},
};
use crate::{CoreError, Result, models::Report};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

pub(super) fn insert_report(conn: &Connection, report: &Report) -> Result<Report> {
    let artifact_json = report.artifact.as_ref().map(serde_json::to_string).transpose()?;
    conn.execute(
        &format!(
            "INSERT INTO reports ({REPORT_COLUMNS})
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
        ),
        params![
            report.id.to_string(),
            report.appraisal_id.to_string(),
            report.decision_id.to_string(),
            report.execution_id.to_string(),
            report.assembly_hash,
            report.status,
            artifact_json,
            report.error,
            report.created_at,
            report.app_version,
        ],
    )?;
    Ok(report.clone())
}

pub(super) fn get_report(conn: &Connection, id: Uuid) -> Result<Report> {
    conn.query_row(
        &format!("SELECT {REPORT_COLUMNS} FROM reports WHERE id = ?1"),
        params![id.to_string()],
        row_to_report,
    )
    .optional()?
    .ok_or_else(|| CoreError::not_found("Laudo não encontrado."))
}

pub(super) fn list_reports(conn: &Connection, appraisal_id: Uuid) -> Result<Vec<Report>> {
    list_appraisal_rows(
        conn,
        appraisal_id,
        &format!(
            "SELECT {REPORT_COLUMNS}
                 FROM reports
                 WHERE appraisal_id = ?1
                 ORDER BY created_at DESC, id DESC
                 LIMIT 100"
        ),
        row_to_report,
    )
}
