//! Importação de amostra e perfis de mapeamento de colunas.

use super::*;

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Evaluates a CSV sample import proposal against the exact expected revision without saving.
    pub fn preview_sample_import(
        &self,
        id: Uuid,
        expected_revision: i32,
        input: &ImportInput,
        decisions: &[ImportDecision],
        reason: &str,
    ) -> Result<Preview> {
        let appraisal = self.get_appraisal(id)?;
        if appraisal.revision != expected_revision {
            return Err(CoreError::conflict("O caso mudou. Recarregue antes de importar."));
        }
        sample_import::review(&appraisal.document, input, decisions, reason)
    }

    /// Confirms a previously hashed CSV import proposal and saves the resulting new revision.
    pub fn confirm_sample_import(
        &self,
        id: Uuid,
        expected_revision: i32,
        input: &ImportInput,
        preview_hash: &str,
        decisions: &[ImportDecision],
        reason: &str,
    ) -> Result<Appraisal> {
        let appraisal = self.get_appraisal(id)?;
        if appraisal.revision != expected_revision {
            return Err(CoreError::conflict("O caso mudou. Recarregue antes de importar."));
        }
        let imported =
            sample_import::confirm(&appraisal.document, input, preview_hash, decisions, reason)?;
        let saved = self.update_appraisal(id, expected_revision, imported, reason)?;
        if input.mapping.version == sample_import::PER_COLUMN {
            // The revision is already saved: the memorized mapping is only a convenience, so a
            // failure here must not report the confirmed import as failed.
            let _ = sample_import::headers(&input.csv).and_then(|headers| {
                self.store.save_import_mapping(&MappingProfile {
                    signature: import_mappings::signature(&headers),
                    headers,
                    columns: input.mapping.columns.clone(),
                    state_encoding: input.mapping.state_encoding,
                    updated_at: saved.updated_at.clone(),
                })
            });
        }
        Ok(saved)
    }

    /// Finds the mapping memorized for these sheet headers, to be proposed as a suggestion.
    pub fn find_import_mapping(&self, headers: &[String]) -> Result<Option<MappingProfile>> {
        self.store.find_import_mapping(&import_mappings::signature(headers))
    }

    /// Deletes a memorized mapping at the appraiser's request.
    pub fn delete_import_mapping(&self, signature: &str) -> Result<()> {
        if signature.len() != 64 {
            return Err(CoreError::invalid("Assinatura de mapeamento inválida."));
        }
        self.store.delete_import_mapping(signature)
    }
}
