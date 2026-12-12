//! Biblioteca de fontes de fatores e evidências anexadas.

use super::*;

const MAX_EVIDENCE_BYTES: usize = 19 * 1024 * 1024;

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Author recorded on source publications: the local professional, when declared.
    fn source_actor(&self) -> Result<String> {
        let profile = self.store.get_local_profile()?;
        let name = profile.evaluator_name.trim();
        Ok(if name.is_empty() { "local".into() } else { name.into() })
    }

    /// Current evidence of a source, read from the documents of the cited cases.
    fn source_evidence(
        &self,
        scope: &aimob_engine::factors::source_contract::Scope,
        owner: Option<Uuid>,
        document: &aimob_engine::factors::source_contract::SourceDocument,
    ) -> Result<Vec<Value>> {
        factor_sources::evidence_snapshots(
            scope,
            owner,
            document,
            |appraisal| Ok(self.get_appraisal(appraisal)?.document),
            &*self.blobs,
        )
    }

    /// Lists the factor library and case studies with every version and withdrawal: a source with
    /// a divergent item is listed as an integrity incident and the others stay available.
    pub fn list_factor_sources(&self) -> Result<Vec<SourceListItem>> {
        self.store.list_factor_sources()?.into_iter().map(RawFactorSource::verify_listed).collect()
    }

    /// One factor source through the sealed read: every publication and withdrawal conferred.
    fn factor_source(&self, id: Uuid) -> Result<Option<SourceRecord>> {
        self.store.factor_source(id)?.map(RawFactorSource::verify).transpose()
    }

    /// Publishes a new source (library) or case study at version 1.
    pub fn create_factor_source(&self, input: CreateSource) -> Result<SourceRecord> {
        use aimob_engine::factors::source_contract::Scope;
        if (input.scope == Scope::Case) != input.appraisal_id.is_some() {
            return Err(CoreError::invalid(
                "Escopo do estudo e caso proprietário devem corresponder.",
            ));
        }
        if let Some(owner) = input.appraisal_id {
            self.get_appraisal(owner)?;
        }
        let id = Uuid::new_v4();
        let recorded_at = crate::calendar::now_rfc3339();
        let snapshots = self.source_evidence(&input.scope, input.appraisal_id, &input.document)?;
        let first = factor_sources::publication(
            (id, &input.scope, input.appraisal_id),
            1,
            input.document,
            snapshots,
            &self.source_actor()?,
            &recorded_at,
        )?;
        let record = SourceRecord {
            id,
            scope: input.scope,
            appraisal_id: input.appraisal_id,
            created_at: recorded_at,
            versions: vec![first],
            withdrawals: Vec::new(),
        };
        self.store.insert_factor_source(&record)?;
        Ok(record)
    }

    /// Publishes the next version of a source; earlier versions and their uses stay intact.
    pub fn add_factor_source_version(
        &self,
        id: Uuid,
        input: NewVersion,
    ) -> Result<aimob_engine::factors::source_contract::SourceVersion> {
        let record = self
            .factor_source(id)?
            .ok_or_else(|| CoreError::not_found("Fonte de fatores não encontrada."))?;
        if record.withdrawn() {
            return Err(CoreError::invalid(
                "Fonte retirada de novo uso conserva somente seu histórico.",
            ));
        }
        if record.versions.last().map(|v| v.version) != Some(input.expected_version) {
            return Err(CoreError::conflict(
                "A fonte mudou desde a versão lida; revise a versão atual antes de publicar.",
            ));
        }
        let snapshots =
            self.source_evidence(&record.scope, record.appraisal_id, &input.document)?;
        let version = factor_sources::publication(
            (id, &record.scope, record.appraisal_id),
            input.expected_version + 1,
            input.document,
            snapshots,
            &self.source_actor()?,
            &crate::calendar::now_rfc3339(),
        )?;
        self.store.append_factor_source_version(&version)?;
        Ok(version)
    }

    /// Withdraws a source from new use, with justification; its versions remain reproducible.
    pub fn withdraw_factor_source(&self, id: Uuid, justification: &str) -> Result<Withdrawal> {
        self.factor_source(id)?
            .ok_or_else(|| CoreError::not_found("Fonte de fatores não encontrada."))?;
        let act = factor_sources::withdrawal(
            id,
            justification,
            &self.source_actor()?,
            &crate::calendar::now_rfc3339(),
        )?;
        self.store.append_factor_source_withdrawal(&act)?;
        Ok(act)
    }

    /// Source versions cited by the appraisal's factor preparation, resolved for a new run.
    pub(crate) fn resolved_factor_sources(
        &self,
        appraisal_id: Uuid,
        document: &Document,
    ) -> Result<Vec<factor_sources::Publication>> {
        let references = factor_sources::active_references(document)?;
        factor_sources::resolve(
            appraisal_id,
            &references,
            |id| self.factor_source(id),
            |publication| {
                let owner = publication
                    .appraisal_id
                    .as_deref()
                    .map(|value| {
                        Uuid::parse_str(value)
                            .map_err(|_| CoreError::invalid("Caso do estudo inválido."))
                    })
                    .transpose()?;
                self.source_evidence(&publication.scope, owner, &publication.document)
            },
        )
    }

    /// Validates, stores, and registers an immutable local evidence file for the target subjects.
    pub fn attach_evidence(
        &self,
        id: Uuid,
        input: AttachEvidenceInput,
    ) -> Result<EvidenceReference> {
        let name = input.original_name.trim();
        let origin = input.origin.trim();
        if name.is_empty()
            || name.chars().count() > 200
            || name.chars().any(|c| c.is_control() || ['/', '\\', '"'].contains(&c))
            || origin.is_empty()
            || origin.chars().count() > 4000
        {
            return Err(CoreError::invalid("Informe nome seguro e origem identificável."));
        }
        if input.bytes.is_empty() || input.bytes.len() > MAX_EVIDENCE_BYTES {
            return Err(CoreError::invalid("Arquivo vazio ou maior que 19 MB."));
        }
        let extension = detect_evidence_extension(&input.media_type, &input.bytes)?;

        let appraisal = self.get_appraisal(id)?;
        if appraisal.revision != input.expected_revision {
            return Err(CoreError::conflict("O caso mudou. Recarregue antes de anexar."));
        }
        dossier::targets(&input.subject_ids, &appraisal.document)?;

        self.store_blob_then(extension, &input.media_type, &input.bytes, |artifact| {
            let reference = EvidenceReference {
                id: Uuid::new_v4(),
                appraisal_id: id,
                subject_ids: input.subject_ids,
                created_revision: appraisal.revision + 1,
                original_name: name.to_string(),
                origin: origin.to_string(),
                recorded_at: crate::calendar::now_rfc3339(),
                artifact,
            };
            self.store.insert_evidence(id, appraisal.revision, &reference)?;
            Ok(reference)
        })
    }

    /// Reads an attached evidence file for an exact revision and subject, verifying all hashes.
    pub fn read_evidence_bytes(
        &self,
        id: Uuid,
        revision: i32,
        subject_id: Uuid,
        evidence_id: Uuid,
    ) -> Result<(EvidenceReference, Vec<u8>)> {
        let document = self.load_sealed_document(id, revision)?;
        let evidence = document
            .evidence
            .iter()
            .find(|e| {
                e.id == evidence_id
                    && e.subject_ids.contains(&subject_id)
                    && document.subjects.iter().any(|s| s.id == subject_id)
            })
            .cloned()
            .ok_or_else(|| CoreError::not_found("Evidência não encontrada para esta revisão."))?;
        self.validate_evidence_references(id, revision, &document)?;
        let bytes = self.blobs.get(&evidence.artifact)?;
        Ok((evidence, bytes))
    }
}

fn detect_evidence_extension(media_type: &str, bytes: &[u8]) -> Result<&'static str> {
    match media_type {
        "application/pdf" if bytes.starts_with(b"%PDF-") => Ok("pdf"),
        "image/png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Ok("png"),
        "image/jpeg" if bytes.starts_with(&[0xff, 0xd8, 0xff]) => Ok("jpg"),
        _ => Err(CoreError::invalid(
            "Envie documento PDF ou foto PNG/JPEG com tipo correspondente ao conteúdo.",
        )),
    }
}
