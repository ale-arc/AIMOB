//! Queries for report PDFs (#746, ADR 0050).

use super::rows::parse_uuid_col;
use crate::{
    CoreError, Result,
    report_pdf::{PdfRenderer, ReportPdf},
};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

const COLUMNS: &str = "id, report_id, docx_sha256, pdf_sha256, pdf_size_bytes, renderer, \
                       renderer_version, created_at";

pub(super) fn insert_report_pdf(conn: &Connection, pdf: &ReportPdf) -> Result<()> {
    let size = i64::try_from(pdf.artifact.size_bytes)
        .map_err(|_| CoreError::invalid("Tamanho do PDF inválido."))?;
    conn.execute(
        &format!("INSERT INTO report_pdfs ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"),
        params![
            pdf.id.to_string(),
            pdf.report_id.to_string(),
            pdf.docx_sha256,
            pdf.artifact.sha256,
            size,
            pdf.renderer.as_str(),
            pdf.renderer_version,
            pdf.created_at,
        ],
    )?;
    Ok(())
}

pub(super) fn get_report_pdf(conn: &Connection, id: Uuid) -> Result<ReportPdf> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM report_pdfs WHERE id = ?1"),
        params![id.to_string()],
        row_to_report_pdf,
    )
    .optional()?
    .ok_or_else(|| CoreError::not_found("PDF do laudo não encontrado."))
}

pub(super) fn list_report_pdfs(conn: &Connection, report_id: Uuid) -> Result<Vec<ReportPdf>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM report_pdfs WHERE report_id = ?1
             ORDER BY created_at DESC, id DESC"
    ))?;
    let rows = stmt.query_map(params![report_id.to_string()], row_to_report_pdf)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn row_to_report_pdf(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReportPdf> {
    let id: String = row.get(0)?;
    let report_id: String = row.get(1)?;
    let size: i64 = row.get(4)?;
    let renderer: String = row.get(5)?;
    let invalid = |idx: usize, err: CoreError| {
        rusqlite::Error::FromSqlConversionFailure(idx, rusqlite::types::Type::Text, Box::new(err))
    };
    Ok(ReportPdf {
        id: parse_uuid_col(0, &id)?,
        report_id: parse_uuid_col(1, &report_id)?,
        docx_sha256: row.get(2)?,
        artifact: ReportPdf::pdf_artifact(
            row.get(3)?,
            usize::try_from(size)
                .map_err(|_| invalid(4, CoreError::integrity("Tamanho do PDF inválido.")))?,
        ),
        renderer: PdfRenderer::parse(&renderer).map_err(|_| {
            invalid(
                5,
                CoreError::integrity(format!(
                    "O PDF do laudo {id} tem renderizador desconhecido no registro: \"{renderer}\"."
                )),
            )
        })?,
        renderer_version: row.get(6)?,
        created_at: row.get(7)?,
    })
}
