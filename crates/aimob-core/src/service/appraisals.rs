//! Cadastro, revisões, histórico e exclusão das avaliações.

use super::*;
use crate::sealed_read::{self, RawAppraisal, RawAppraisalRevision};

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Lists appraisals stored locally ordered from newest update to oldest.
    /// Each appraisal is verified on its own: one diverging from its seal is listed as an
    /// integrity incident and the others stay usable (#23). Opening it still refuses.
    pub fn list_appraisals(&self) -> Result<Vec<AppraisalListItem>> {
        self.store.list_appraisals()?.into_iter().map(RawAppraisal::verify_listed).collect()
    }

    /// Loads an appraisal through the sealed read of its current document.
    pub fn get_appraisal(&self, id: Uuid) -> Result<Appraisal> {
        self.store.get_appraisal(id)?.verify()
    }

    /// Creates a new appraisal case at revision 1.
    pub fn create_appraisal(&self, mut document: Document) -> Result<Appraisal> {
        document.validate()?;
        if !document.evidence.is_empty() {
            return Err(CoreError::invalid("Crie o caso antes de anexar evidências."));
        }
        if !document.model_coherence.is_empty() {
            return Err(CoreError::invalid(
                "Registre vereditos de coerência sobre uma regressão do caso já criado.",
            ));
        }
        if !document.support_notes.is_empty() {
            return Err(CoreError::invalid(
                "Registre anotações de suporte sobre uma regressão do caso já criado.",
            ));
        }
        crate::cost_evolutive::validate_new(None, &document, |appraisal, decision| {
            self.load_verified_decision(appraisal, decision)
        })?;
        dossier::stamp_timestamps(&mut document, None);
        let (wire, hash) = sealed_read::seal_document(&document)?;
        let now = crate::calendar::now_rfc3339();
        let appraisal = Appraisal {
            id: Uuid::new_v4(),
            sample_hash: document.active_sample_hash(),
            document,
            revision: 1,
            document_hash: hash,
            created_at: now.clone(),
            updated_at: now,
        };
        self.store.create_appraisal(&appraisal, &wire, "Criação da avaliação.")?.verify()
    }

    /// Saves a new immutable revision of an appraisal enforcing optimistic concurrency.
    pub fn update_appraisal(
        &self,
        id: Uuid,
        expected_revision: i32,
        mut document: Document,
        reason: &str,
    ) -> Result<Appraisal> {
        document.validate()?;
        justification(reason)?;
        let previous = self.get_appraisal(id)?;
        if previous.revision != expected_revision {
            return Err(CoreError::conflict("O rascunho mudou. Recarregue antes de salvar."));
        }
        let (wire, hash) = self.seal_revision(&previous, &mut document)?;
        let updated_at = crate::calendar::now_rfc3339();
        self.store
            .update_appraisal(id, expected_revision, &wire, &hash, reason, &updated_at)?
            .verify()
    }

    /// Validates the next revision of `previous` against its references, stamps its dossier and
    /// returns the canonical wire with its hash, ready for an atomic write.
    pub(crate) fn seal_revision(
        &self,
        previous: &Appraisal,
        document: &mut Document,
    ) -> Result<(Value, String)> {
        let id = previous.id;
        let document = &mut *document;
        self.validate_evidence_references(id, previous.revision + 1, document)?;
        dossier::validate_revision(document, &previous.document)?;
        model_behavior::validate_references(id, document, |execution_id| {
            self.frozen_calculation(execution_id)
        })?;
        crate::support::validate_references(id, document, |execution| {
            self.get_execution(execution)
        })?;
        crate::sanitation::validate_new_origins(id, &previous.document, document, |execution| {
            self.get_execution(execution)
        })?;
        crate::search_selection::validate_new(id, &previous.document, document, |execution| {
            self.frozen_calculation(execution)
        })?;
        crate::cost_evolutive::validate_new(
            Some(&previous.document),
            document,
            |appraisal, decision| self.load_verified_decision(appraisal, decision),
        )?;
        dossier::stamp_timestamps(document, Some(&previous.document));
        sealed_read::seal_document(document)
    }

    /// Counts what deleting the appraisal would remove, so the UI can ask for explicit confirmation.
    pub fn appraisal_deletion_impact(&self, id: Uuid) -> Result<AppraisalDeletionImpact> {
        self.store.appraisal_deletion_impact(id)
    }

    /// Deletes a local appraisal case with its cascaded records and returns once that is
    /// committed; the stored files no record references any longer go in the background
    /// (ADR 0046, #72).
    pub fn delete_appraisal(&self, id: Uuid) -> Result<()>
    where
        S: 'static,
        B: 'static,
    {
        self.store.delete_appraisal(id)?;
        // A failed sweep goes to the log and leaves orphans for the next one; the committed
        // deletion is not reported as failed.
        self.request_orphan_sweep();
        Ok(())
    }

    /// Returns all revisions of an appraisal through the sealed read of each one; a revision
    /// diverging from its seal comes as an integrity incident instead of refusing the whole
    /// history (ADR 0049, #74).
    pub fn list_appraisal_history(&self, id: Uuid) -> Result<Vec<AppraisalHistoryItem>> {
        self.store
            .list_revisions(id)?
            .into_iter()
            .map(RawAppraisalRevision::verify_listed)
            .collect()
    }

    /// Loads an exact revision through its sealed read.
    pub(crate) fn sealed_revision(&self, id: Uuid, revision: i32) -> Result<AppraisalRevision> {
        self.store.get_revision(id, revision)?.verify()
    }

    /// Loads an exact revision's document through its sealed read.
    pub(crate) fn load_sealed_document(&self, id: Uuid, revision: i32) -> Result<Document> {
        Ok(self.sealed_revision(id, revision)?.document)
    }

    /// Verifies that every evidence reference embedded in `document` matches staged records.
    pub fn validate_evidence_references(
        &self,
        id: Uuid,
        revision: i32,
        document: &Document,
    ) -> Result<()> {
        for evidence in &document.evidence {
            if evidence.appraisal_id != id
                || evidence.created_revision > revision
                || evidence.created_revision < 1
            {
                return Err(CoreError::invalid("Evidência de outro caso ou revisão."));
            }
            let stored = self.store.get_evidence_reference(id, evidence.id)?;
            if stored.as_ref() != Some(&serde_json::to_value(evidence)?) {
                return Err(CoreError::invalid("Referência de evidência inexistente ou alterada."));
            }
        }
        Ok(())
    }
}
