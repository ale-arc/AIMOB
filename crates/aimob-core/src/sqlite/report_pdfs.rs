//! Queries for PDFs derived from report DOCX files (#746), with their PDF/A evidence (#48).

use super::rows::parse_uuid_col;
use crate::{
    CoreError, Result,
    report_pdf::{
        ConverterKind, PdfaEvidence, PdfaFlavour, PdfaResult, ReportPdf, ValidatorInfo,
        ValidatorKind,
    },
};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

const COLUMNS: &str = "id, report_id, docx_sha256, pdf_sha256, pdf_size_bytes, converter, \
                       converter_version, created_at, pdfa_part, pdfa_level, pdfa_result, \
                       pdfa_validator, pdfa_validator_version, pdfa_report_sha256, \
                       pdfa_report_size_bytes";

pub(super) fn insert_report_pdf(conn: &Connection, pdf: &ReportPdf) -> Result<()> {
    let size = i64::try_from(pdf.artifact.size_bytes)
        .map_err(|_| CoreError::invalid("Tamanho do PDF inválido."))?;
    let pdfa = pdf.pdfa.as_ref();
    let report = pdfa.and_then(|e| e.report.as_ref());
    let report_size = report
        .map(|r| i64::try_from(r.size_bytes))
        .transpose()
        .map_err(|_| CoreError::invalid("Tamanho do relatório de validação PDF/A inválido."))?;
    let validator = pdfa.and_then(|e| e.validator.as_ref());
    conn.execute(
        &format!(
            "INSERT INTO report_pdfs ({COLUMNS})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)"
        ),
        params![
            pdf.id.to_string(),
            pdf.report_id.to_string(),
            pdf.docx_sha256,
            pdf.artifact.sha256,
            size,
            pdf.converter.as_str(),
            pdf.converter_version,
            pdf.created_at,
            pdfa.map(|e| e.flavour.part()),
            pdfa.map(|e| e.flavour.level()),
            pdfa.map(|e| e.result.as_str()),
            validator.map(|v| v.kind.as_str()),
            validator.map(|v| v.version.as_str()),
            report.map(|r| r.sha256.as_str()),
            report_size,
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

fn invalid(idx: usize, err: CoreError) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(idx, rusqlite::types::Type::Text, Box::new(err))
}

fn size_col(idx: usize, size: i64, what: &str) -> rusqlite::Result<usize> {
    usize::try_from(size)
        .map_err(|_| invalid(idx, CoreError::integrity(format!("Tamanho {what} inválido."))))
}

fn row_to_report_pdf(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReportPdf> {
    let id: String = row.get(0)?;
    let report_id: String = row.get(1)?;
    let size: i64 = row.get(4)?;
    let converter: String = row.get(5)?;
    Ok(ReportPdf {
        id: parse_uuid_col(0, &id)?,
        report_id: parse_uuid_col(1, &report_id)?,
        docx_sha256: row.get(2)?,
        artifact: ReportPdf::pdf_artifact(row.get(3)?, size_col(4, size, "do PDF")?),
        converter: ConverterKind::parse(&converter).map_err(|err| invalid(5, err))?,
        converter_version: row.get(6)?,
        created_at: row.get(7)?,
        pdfa: row_to_pdfa(row)?,
    })
}

/// `None` when the row has no PDF/A part: plain PDFs and every PDF recorded before #48.
fn row_to_pdfa(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<PdfaEvidence>> {
    let Some(part) = row.get::<_, Option<i64>>(8)? else {
        return Ok(None);
    };
    let level: String = row.get(9)?;
    let flavour = PdfaFlavour::from_parts(part, &level).map_err(|err| invalid(8, err))?;
    let result: String = row.get(10)?;
    let result = PdfaResult::parse(&result).map_err(|err| invalid(10, err))?;
    if result == PdfaResult::NaoValidado {
        return Ok(Some(PdfaEvidence::not_validated(flavour)));
    }
    let validator: String = row.get(11)?;
    let validator = ValidatorInfo::new(
        ValidatorKind::parse(&validator).map_err(|err| invalid(11, err))?,
        row.get::<_, String>(12)?,
    );
    let report_size: i64 = row.get(14)?;
    let report = PdfaEvidence::report_artifact(
        row.get(13)?,
        size_col(14, report_size, "do relatório de validação PDF/A")?,
    );
    Ok(Some(PdfaEvidence::validated(flavour, validator, result == PdfaResult::Conforme, report)))
}
