//! Prontidão, geração e leitura do laudo.

use super::*;
use crate::sealed_read::{listed_record, sealed_basis};

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Lista dos requisitos obrigatórios da modalidade para a decisão, lida do perfil efetivo e
    /// verificada sobre a montagem que seria selada. Não grava nada.
    pub fn report_readiness(
        &self,
        appraisal_id: Uuid,
        decision_id: Uuid,
        modality: ReportModality,
    ) -> Result<Readiness> {
        let verified = self.load_verified_decision(appraisal_id, decision_id)?;
        let prepared_at = crate::calendar::now_rfc3339();
        Ok(reports::prepare(&verified, Uuid::nil(), &prepared_at, modality)?.readiness)
    }

    /// Generates and persists an immutable native DOCX report of the chosen modality from a
    /// verified decision. The full report is refused while a required item is pending, and the
    /// simplified one when the registered grade requires the full modality; nothing is stored.
    pub fn generate_report_docx(
        &self,
        appraisal_id: Uuid,
        decision_id: Uuid,
        modality: ReportModality,
    ) -> Result<Report> {
        let verified = self.load_verified_decision(appraisal_id, decision_id)?;
        self.validate_evidence_references(
            appraisal_id,
            verified.frozen.execution.revision,
            &verified.document,
        )?;
        let report_id = Uuid::new_v4();
        let created_at = crate::calendar::now_rfc3339();
        let prepared = reports::prepare(&verified, report_id, &created_at, modality)?;
        if !prepared.readiness.can_generate {
            return Err(CoreError::invalid(prepared.readiness.refusal_message()));
        }
        let docx_bytes = reports::render_and_validate_docx(&prepared.assembly)?;
        let docx = (reports::DOCX_EXTENSION, reports::DOCX_MEDIA_TYPE);
        let mut stored = self.store_blob_then(docx.0, docx.1, &docx_bytes, |artifact| {
            self.store.insert_report(&Report {
                id: report_id,
                appraisal_id,
                decision_id,
                execution_id: verified.frozen.execution.id,
                assembly_hash: prepared.hash,
                status: "ready".into(),
                artifact: Some(artifact),
                error: None,
                created_at,
                app_version: Some(prepared.app_version.to_string()),
                seal: None,
            })
        })?;
        stored.seal = Some(reports::ReportSeal {
            assembly_version: reports::ASSEMBLY_VERSION,
            modality: Some(modality),
        });
        Ok(stored)
    }

    /// Reconstrói a montagem que reproduz o selo do laudo, com a versão e a modalidade que
    /// conferiram. Recusa o laudo cuja decisão, execução ou montagem diverge do registro.
    fn sealed_report_assembly(
        &self,
        report: &Report,
    ) -> Result<(reports::ReportSeal, serde_json::Value)> {
        let verified = sealed_basis(
            "A decisão do laudo não confere com o registro.",
            self.load_verified_decision(report.appraisal_id, report.decision_id),
        )?;
        if report.execution_id != verified.frozen.execution.id {
            return Err(CoreError::integrity(
                "Laudo não corresponde à execução congelada da decisão.",
            ));
        }
        reports::assembly_matches(
            &verified,
            report.id,
            &report.created_at,
            report.app_version.as_deref(),
            &report.assembly_hash,
        )?
        .ok_or_else(|| {
            CoreError::integrity("Integridade da montagem do laudo divergente do selo registrado.")
        })
    }

    /// Confere o selo e devolve o laudo, com a versão da montagem e a modalidade que conferiram, e
    /// a montagem reconstruída.
    fn verified_report(&self, mut report: Report) -> Result<(Report, serde_json::Value)> {
        let (seal, assembly) = self.sealed_report_assembly(&report)?;
        if report.status == "ready" && report.artifact.is_none() {
            return Err(CoreError::integrity(
                "Laudo pronto sem artefato DOCX legível no registro.",
            ));
        }
        report.seal = Some(seal);
        Ok((report, assembly))
    }

    fn verify_report_integrity(&self, report: Report) -> Result<Report> {
        self.verified_report(report).map(|(report, _)| report)
    }

    /// Lists generated reports for an appraisal, newest first. A report `get_report` would refuse,
    /// for its own seal or for the decision it was generated from, is listed as an integrity
    /// incident; the others stay available.
    pub fn list_reports(&self, appraisal_id: Uuid) -> Result<Vec<SealedListItem<Report>>> {
        self.store
            .list_reports(appraisal_id)?
            .into_iter()
            .map(|report| listed_record(report.id, self.verify_report_integrity(report)))
            .collect()
    }

    /// Loads a single report record by ID after verifying its assembly seal and decision integrity.
    pub fn get_report(&self, report_id: Uuid) -> Result<Report> {
        self.verify_report_integrity(self.store.get_report(report_id)?)
    }

    /// Reads the generated DOCX bytes for a report after verifying assembly seal, SHA-256, and OPC invariants.
    pub fn read_report_docx(&self, report_id: Uuid) -> Result<(Report, Vec<u8>)> {
        self.read_report_docx_and_assembly(report_id).map(|(report, docx, _)| (report, docx))
    }

    /// [`Self::read_report_docx`] com a montagem reconstruída na conferência do selo, da qual o
    /// PDF do laudo é renderizado sem conferir o selo de novo.
    pub(crate) fn read_report_docx_and_assembly(
        &self,
        report_id: Uuid,
    ) -> Result<(Report, Vec<u8>, serde_json::Value)> {
        let (report, assembly) = self.verified_report(self.store.get_report(report_id)?)?;
        if report.status != "ready" {
            return Err(CoreError::invalid("O laudo selecionado não está pronto para leitura."));
        }
        let artifact = report
            .artifact
            .as_ref()
            .ok_or_else(|| CoreError::integrity("Laudo pronto sem artefato DOCX registrado."))?;
        if artifact.media_type != reports::DOCX_MEDIA_TYPE {
            return Err(CoreError::integrity("Tipo de artefato do laudo inválido."));
        }
        let bytes = self.blobs.get(artifact)?;
        aimob_engine::report::validate_docx_invariants(&bytes).map_err(CoreError::integrity)?;
        Ok((report, bytes, assembly))
    }
}
