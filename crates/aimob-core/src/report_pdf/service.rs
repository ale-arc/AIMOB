//! Report PDF use cases on [`AppraisalService`]: derive, list and read, always through the
//! verified DOCX.

use super::{
    PDF_EXTENSION, PDF_MEDIA_TYPE, PDFA_REPORT_EXTENSION, PDFA_REPORT_MEDIA_TYPE, PdfConverter,
    PdfaEvidence, PdfaValidator, ReportPdf,
};
use crate::{
    AppraisalService, CoreError, Report, Result,
    ports::{AppraisalStore, BlobStore},
};
use uuid::Uuid;

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Converts the report's DOCX, read and verified by seal, hash and OPC invariants, into a PDF
    /// stored as a blob and linked to the DOCX hash. The DOCX, its seal and the assembly stay as
    /// they were: the PDF is a derived artifact.
    pub fn generate_report_pdf(
        &self,
        report_id: Uuid,
        converter: &dyn PdfConverter,
    ) -> Result<ReportPdf> {
        let (report, docx) = self.read_report_docx(report_id)?;
        let docx_sha256 = docx_sha256(&report)?;
        let info = converter.info();
        let pdf = converter.convert(&docx)?;
        self.store_blob_then(PDF_EXTENSION, PDF_MEDIA_TYPE, &pdf, |artifact| {
            let record = ReportPdf {
                id: Uuid::new_v4(),
                report_id: report.id,
                docx_sha256,
                artifact,
                converter: info.kind,
                converter_version: info.version,
                created_at: crate::calendar::now_rfc3339(),
                pdfa: None,
            };
            self.store.insert_report_pdf(&record)?;
            Ok(record)
        })
    }

    /// "Gerar PDF/A" (#48): converts the verified DOCX into the PDF/A the converter declares
    /// and, when a validator is installed, validates it against that flavour. The verdict and
    /// the validator's report are recorded with the PDF; a rejected PDF is kept, recorded as
    /// `reprovado`. Without a validator the PDF/A is recorded as declared, not validated.
    pub fn generate_report_pdfa(
        &self,
        report_id: Uuid,
        converter: &dyn PdfConverter,
        validator: Option<&dyn PdfaValidator>,
    ) -> Result<ReportPdf> {
        let (report, docx) = self.read_report_docx(report_id)?;
        let docx_sha256 = docx_sha256(&report)?;
        let info = converter.info();
        let flavour = info.kind.pdfa_flavour();
        let pdf = converter.convert_pdfa(&docx)?;
        let judged = validator
            .map(|validator| {
                let verdict = validator.validate(&pdf, flavour)?;
                Ok::<_, CoreError>((validator.info(), verdict))
            })
            .transpose()?;
        let report_blob = judged.as_ref().map(|(_, verdict)| {
            (PDFA_REPORT_EXTENSION, PDFA_REPORT_MEDIA_TYPE, verdict.report.as_slice())
        });
        self.store_blob_pair_then(
            (PDF_EXTENSION, PDF_MEDIA_TYPE, &pdf),
            report_blob,
            |artifact, report_artifact| {
                let evidence = match (judged.as_ref(), report_artifact) {
                    (Some((validator, verdict)), Some(report)) => PdfaEvidence::validated(
                        flavour,
                        validator.clone(),
                        verdict.compliant,
                        report,
                    ),
                    _ => PdfaEvidence::not_validated(flavour),
                };
                let record = ReportPdf {
                    id: Uuid::new_v4(),
                    report_id: report.id,
                    docx_sha256,
                    artifact,
                    converter: info.kind,
                    converter_version: info.version,
                    created_at: crate::calendar::now_rfc3339(),
                    pdfa: Some(evidence),
                };
                self.store.insert_report_pdf(&record)?;
                Ok(record)
            },
        )
    }

    /// PDFs derived from a report, newest first, after verifying the report's seal.
    pub fn list_report_pdfs(&self, report_id: Uuid) -> Result<Vec<ReportPdf>> {
        let report = self.get_report(report_id)?;
        let docx_sha256 = docx_sha256(&report)?;
        let pdfs = self.store.list_report_pdfs(report_id)?;
        for pdf in &pdfs {
            require_link(pdf, &docx_sha256)?;
        }
        Ok(pdfs)
    }

    /// Reads a derived PDF after verifying its report's seal, the DOCX link and the PDF hash.
    pub fn read_report_pdf(&self, pdf_id: Uuid) -> Result<(ReportPdf, Vec<u8>)> {
        let pdf = self.store.get_report_pdf(pdf_id)?;
        let report = self.get_report(pdf.report_id)?;
        require_link(&pdf, &docx_sha256(&report)?)?;
        let bytes = self.blobs.get(&pdf.artifact)?;
        Ok((pdf, bytes))
    }

    /// Reads the PDF/A validation report recorded with a PDF, verified like the PDF itself.
    pub fn read_report_pdfa_report(&self, pdf_id: Uuid) -> Result<(ReportPdf, Vec<u8>)> {
        let pdf = self.store.get_report_pdf(pdf_id)?;
        let report = self.get_report(pdf.report_id)?;
        require_link(&pdf, &docx_sha256(&report)?)?;
        let artifact =
            pdf.pdfa.as_ref().and_then(|evidence| evidence.report.clone()).ok_or_else(|| {
                CoreError::not_found("Este PDF não tem relatório de validação PDF/A.")
            })?;
        let bytes = self.blobs.get(&artifact)?;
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
