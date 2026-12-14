//! Report PDF use cases on [`AppraisalService`]: render, list and read, always through the
//! verified report.

use super::{PDF_EXTENSION, PDF_MEDIA_TYPE, PdfRenderer, ReportPdf};
use crate::{
    AppraisalService, CoreError, Report, Result,
    ports::{AppraisalStore, BlobStore},
    reports,
};
use uuid::Uuid;

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Renders the PDF/A-2b of a ready report from the assembly that reproduces its seal, after
    /// reading and verifying its DOCX by hash and OPC invariants, and stores it as a blob linked
    /// to the DOCX hash. The DOCX, its seal and the assembly stay as they were. The same report
    /// always renders the same bytes.
    pub fn generate_report_pdf(&self, report_id: Uuid) -> Result<ReportPdf> {
        let (report, _docx, assembly) = self.read_report_docx_and_assembly(report_id)?;
        let docx_sha256 = docx_sha256(&report)?;
        let pdf = reports::render_report_pdf(&assembly)?;
        self.store_blob_then(PDF_EXTENSION, PDF_MEDIA_TYPE, &pdf, |artifact| {
            let record = ReportPdf {
                id: Uuid::new_v4(),
                report_id: report.id,
                docx_sha256,
                artifact,
                renderer: PdfRenderer::AimobEngine,
                renderer_version: aimob_engine::PDF_LAYOUT_VERSION.into(),
                created_at: crate::calendar::now_rfc3339(),
            };
            self.store.insert_report_pdf(&record)?;
            Ok(record)
        })
    }

    /// PDFs of a report, newest first, after verifying the report's seal.
    pub fn list_report_pdfs(&self, report_id: Uuid) -> Result<Vec<ReportPdf>> {
        let report = self.get_report(report_id)?;
        let docx_sha256 = docx_sha256(&report)?;
        let pdfs = self.store.list_report_pdfs(report_id)?;
        for pdf in &pdfs {
            require_link(pdf, &docx_sha256)?;
        }
        Ok(pdfs)
    }

    /// Reads a report PDF after verifying its report's seal, the DOCX link and the PDF hash.
    pub fn read_report_pdf(&self, pdf_id: Uuid) -> Result<(ReportPdf, Vec<u8>)> {
        let pdf = self.store.get_report_pdf(pdf_id)?;
        let report = self.get_report(pdf.report_id)?;
        require_link(&pdf, &docx_sha256(&report)?)?;
        let bytes = self.blobs.get(&pdf.artifact)?;
        Ok((pdf, bytes))
    }
}

fn docx_sha256(report: &Report) -> Result<String> {
    report
        .artifact
        .as_ref()
        .map(|artifact| artifact.sha256.clone())
        .ok_or_else(|| CoreError::integrity("Laudo sem artefato DOCX registrado."))
}

fn require_link(pdf: &ReportPdf, docx_sha256: &str) -> Result<()> {
    if pdf.docx_sha256 != docx_sha256 {
        return Err(CoreError::integrity("O PDF registrado não corresponde ao DOCX do laudo."));
    }
    Ok(())
}
