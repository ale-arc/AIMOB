//! Individual factor sample acts (F4, `urban-factor-sample-judgments@1.0.0`) in the offline
//! edition. A Chauvenet preview is context, never qualification: each act names one
//! observation, carries its own justification and basis, and one command writes its acts, one
//! receipt and the next appraisal revision atomically. The local profile stands in for the
//! online credential: its sealed declaration identifies the professional of every act.

use crate::{
    CoreError, Result,
    domain::Document,
    models::{Appraisal, ExecutionMethod, FrozenCalculation, LocalProfile},
    ports::{AppraisalStore, BlobStore},
    sealed_read::seal_document,
    service::AppraisalService,
};
use aimob_engine::{
    canonical::canonical_hash,
    factors::sample_judgments::{
        self as judgments, Basis, Command, ConfirmedPrefixFacts, CurrentObservationFacts, FactRef,
        Head, Kind, Plan, PriorExclusion, PriorExclusionFacts, PriorExclusionState,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

/// One sealed receipt or act exactly as stored.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fact {
    pub id: Uuid,
    pub hash: String,
    pub document: Value,
}

/// Everything one confirmation writes in a single transaction.
pub struct Commit<'a> {
    pub appraisal_id: Uuid,
    pub expected_revision: i32,
    pub document_wire: &'a Value,
    pub document_hash: &'a str,
    pub justification: &'a str,
    pub recorded_at: &'a str,
    pub subject_id: &'a str,
    pub idempotency_key: &'a str,
    pub command_hash: &'a str,
    pub receipt: Fact,
    pub acts: Vec<Fact>,
}

/// Response of a confirmation or of its idempotent replay.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub appraisal: Appraisal,
    pub receipt: Fact,
    pub acts: Vec<Fact>,
}

/// Sealed declaration of the local professional that every act references.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfessionalDeclaration {
    pub credential_id: String,
    pub credential_hash: String,
    pub professional_name: String,
    pub registration: String,
}

/// Derives the declaration from the local profile; an incomplete profile cannot sign acts.
pub fn declaration(profile: &LocalProfile) -> Result<ProfessionalDeclaration> {
    let (name, registration) = crate::domain::resolve_professional_identity(
        "",
        "",
        &profile.evaluator_name,
        &profile.professional_registration,
        "Preencha nome e registro profissional no perfil local antes de confirmar atos.",
    )?;
    let hash = canonical_hash(&json!({
        "kind": "local_profile", "professionalName": name, "registration": registration
    }))
    .map_err(|_| CoreError::invalid("Declaração profissional não canonicalizável."))?;
    // Deterministic RFC 9562 UUIDv8 over the declaration hash: same profile, same identity.
    let mut bytes = [0u8; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hash[index * 2..index * 2 + 2], 16)
            .map_err(|_| CoreError::integrity("Selo da declaração profissional inválido."))?;
    }
    let id = uuid::Builder::from_custom_bytes(bytes).into_uuid().to_string();
    Ok(ProfessionalDeclaration {
        credential_id: id,
        credential_hash: hash,
        professional_name: name,
        registration,
    })
}

fn invalid(error: impl ToString) -> CoreError {
    CoreError::invalid(error.to_string())
}

fn hash(value: &Value) -> Result<String> {
    canonical_hash(value).map_err(|_| CoreError::invalid("Fato de fatores não canonicalizável."))
}

fn uuid(value: &str) -> Result<Uuid> {
    Uuid::parse_str(value).map_err(|_| CoreError::invalid("Identificador inválido no ato."))
}

/// Seals a receipt or act over its document with the seal the sealed read confers.
fn sealed(id: Uuid, document: Value) -> Result<Fact> {
    Ok(Fact { id, hash: crate::sealed_read::seal(&document)?, document })
}

/// Binding of a conferred receipt or act to the case it was read from: the sealed document names
/// its own identity and case, and both must be the ones of the stored row.
fn bound_to_case(appraisal_id: Uuid, fact: Fact) -> Result<Fact> {
    if fact.document["id"] != fact.id.to_string()
        || fact.document["appraisalId"] != appraisal_id.to_string()
    {
        return Err(CoreError::integrity("Ato de fatores divergente do selo registrado."));
    }
    Ok(fact)
}

fn observation_in_revision<'a>(document: &'a Value, element_id: &str) -> Result<&'a Value> {
    document["sample"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"] == element_id))
        .ok_or_else(|| CoreError::invalid("Observação ausente ou inválida na história causal."))
}

fn excluded_in_revision(document: &Value, element_id: &str) -> Result<bool> {
    // `excluded` defaults to false and is always serialized by the offline document.
    observation_in_revision(document, element_id)?["excluded"]
        .as_bool()
        .ok_or_else(|| CoreError::invalid("Estado inválido da observação na história causal."))
}

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Professional declaration that a new F4 command must reference.
    pub fn factor_professional_declaration(&self) -> Result<ProfessionalDeclaration> {
        declaration(&self.store.get_local_profile()?)
    }

    /// Lists the sealed F4 acts of the case, refusing any tampered record.
    pub fn list_factor_sample_acts(&self, appraisal_id: Uuid) -> Result<Vec<Fact>> {
        self.get_appraisal(appraisal_id)?;
        self.case_facts(appraisal_id, false)
    }

    /// The receipts or the acts of the case through the sealed read, each bound to the case.
    fn case_facts(&self, appraisal_id: Uuid, receipt: bool) -> Result<Vec<Fact>> {
        self.store
            .factor_sample_facts(appraisal_id, receipt)?
            .into_iter()
            .map(|raw| bound_to_case(appraisal_id, raw.verify()?))
            .collect()
    }

    /// Every sealed F4 act and receipt of the case, verified, in recording order.
    pub(crate) fn sealed_factor_facts(
        &self,
        appraisal_id: Uuid,
    ) -> Result<crate::factor_mean_interval::SealedFacts> {
        Ok(crate::factor_mean_interval::SealedFacts {
            acts: self.case_facts(appraisal_id, false)?,
            receipts: self.case_facts(appraisal_id, true)?,
        })
    }

    /// Confirms an F4 command: a consecutive prefix of exclusions, the retention of the next
    /// candidate or the reintroduction of a causally excluded observation.
    pub fn confirm_factor_sample_judgments(
        &self,
        appraisal_id: Uuid,
        wire: Value,
    ) -> Result<Outcome> {
        let key = wire["idempotencyKey"]
            .as_str()
            .ok_or_else(|| CoreError::invalid("Informe a chave do comando."))?;
        let command_hash = hash(&wire)?;
        let previous = self.get_appraisal(appraisal_id)?;
        if let Some((id, stored)) = self.store.factor_sample_receipt_by_key(appraisal_id, key)? {
            if stored != command_hash {
                return Err(CoreError::conflict("Chave do ato já utilizada com outro comando."));
            }
            return self.replay(appraisal_id, id, &wire);
        }
        let command = Command::decode(&wire).map_err(invalid)?;
        let common = command.common();
        if previous.revision != common.expected_head.revision
            || previous.document_hash != common.expected_head.document_hash
        {
            return Err(CoreError::conflict(
                "A amostra mudou. Produza nova prévia antes de confirmar os atos.",
            ));
        }
        let subject = uuid(&common.subject_id)?;
        if !previous.document.subjects.iter().any(|s| s.id == subject) {
            return Err(CoreError::invalid("Avaliando não pertence ao caso."));
        }
        let declaration = self.factor_professional_declaration()?;
        if declaration.credential_id != common.professional.credential_id
            || declaration.credential_hash != common.professional.credential_hash
        {
            return Err(CoreError::conflict(
                "O perfil profissional local mudou. Recarregue a declaração antes de confirmar.",
            ));
        }
        let professional = json!({
            "credential": {"id": declaration.credential_id, "hash": declaration.credential_hash},
            "professionalName": declaration.professional_name,
            "registration": declaration.registration,
            "source": "local_profile",
        });
        self.validate_evidence_references(appraisal_id, previous.revision, &previous.document)?;

        let frozen = match command.cursor() {
            Some(_) => Some(self.preview_origin(&previous, &command)?),
            None => None,
        };
        let reintroduction = match command.kind() {
            Kind::Reintroduce { .. } => Some(self.prepare_reintroduction(&previous, &command)?),
            _ => None,
        };
        let current = reintroduction
            .as_ref()
            .map(|(observation, _)| -> Result<CurrentObservationFacts<'_>> {
                Ok(CurrentObservationFacts {
                    element_id: observation["id"].as_str().ok_or_else(|| {
                        CoreError::invalid("Identidade atual da observação ausente.")
                    })?,
                    excluded: observation["excluded"]
                        .as_bool()
                        .ok_or_else(|| CoreError::invalid("Estado atual da observação ausente."))?,
                    justification: observation["justification"]
                        .as_str()
                        .ok_or_else(|| CoreError::invalid("Motivo atual da observação ausente."))?,
                    observation,
                })
            })
            .transpose()?;
        let confirmed = match &frozen {
            Some(frozen) => self.confirmed_prefix(appraisal_id, &command, frozen)?,
            None => None,
        };
        let plan = match (&frozen, &current, &reintroduction) {
            (Some(frozen), _, _) => {
                frozen.recognized.factor_sample_plan(&command, confirmed.as_ref())
            }
            (None, Some(current), Some((_, state))) => {
                let prior = PriorExclusionFacts {
                    reference: command.prior_exclusion().ok_or_else(|| {
                        CoreError::invalid("Referência causal da exclusão ausente.")
                    })?,
                    element_id: current.element_id,
                    state: *state,
                };
                judgments::admit_reintroduction(&command, current, &prior)
            }
            _ => return Err(CoreError::invalid("Comando de atos sem origem reconhecida.")),
        }
        .map_err(invalid)?;
        for act in &plan.acts {
            self.validate_act_evidence(&previous.document, subject, act.basis)?;
        }
        self.persist(&previous, &command, &wire, &command_hash, &professional, &plan)
    }

    /// The frozen preview the cursor names, checked against the current audited state.
    fn preview_origin(&self, previous: &Appraisal, command: &Command) -> Result<FrozenCalculation> {
        let cursor =
            command.cursor().ok_or_else(|| CoreError::invalid("Cursor da trajetória ausente."))?;
        let frozen = self.frozen_calculation(uuid(&cursor.preview.execution_id)?)?;
        if frozen.execution.appraisal_id != previous.id
            || frozen.execution.method != ExecutionMethod::Factors
            || frozen.execution.input_hash != cursor.preview.input_hash
            || frozen.execution.snapshot_hash != cursor.preview.snapshot_hash
            || frozen.execution.result_hash.as_deref() != Some(cursor.preview.result_hash.as_str())
        {
            return Err(CoreError::conflict("Origem da prévia diverge do estado auditado atual."));
        }
        if cursor.continued_from.is_none()
            && (frozen.execution.revision != previous.revision
                || hash(&serde_json::to_value(&frozen.document)?)? != previous.document_hash)
        {
            return Err(CoreError::conflict("A origem inicial da prévia perdeu atualidade."));
        }
        let sources = self.resolved_factor_sources(previous.id, &previous.document)?;
        if serde_json::to_value(&sources)? != frozen.input["preparation"]["sourceVersions"] {
            return Err(CoreError::invalid("Fontes atuais divergem da base congelada da prévia."));
        }
        Ok(frozen)
    }

    /// Current observation of a reintroduction and the causal state of its prior exclusion.
    /// The proposed active row is validated with the current sources without persisting it.
    fn prepare_reintroduction(
        &self,
        previous: &Appraisal,
        command: &Command,
    ) -> Result<(Value, PriorExclusionState)> {
        let Kind::Reintroduce { element_id, prior_exclusion, .. } = command.kind() else {
            return Err(CoreError::invalid("Comando de reinclusão ausente."));
        };
        let document = &previous.document;
        let index =
            document.sample.iter().position(|row| row.id == *element_id).ok_or_else(|| {
                CoreError::invalid("Observação da reinclusão ausente da amostra.")
            })?;
        if !document.sample[index].excluded {
            return Err(CoreError::conflict("Reinclusão exige observação atualmente excluída."));
        }
        if document.factor_preparation.as_ref().is_none_or(|preparation| {
            preparation.subject_id.to_string() != command.common.subject_id
        }) {
            return Err(CoreError::invalid(
                "Configuração atual de fatores pertence a outro avaliando.",
            ));
        }
        let observation = serde_json::to_value(&document.sample[index])?;
        let state = self.causal_exclusion(previous, command, element_id, prior_exclusion)?;
        let mut proposed = document.clone();
        proposed.sample[index].excluded = false;
        let sources = self.resolved_factor_sources(previous.id, &proposed)?;
        drop(crate::factor_homogenization::prepare(&proposed, &sources)?);
        Ok((observation, state))
    }

    /// Exact revision through its sealed read: the document as the acts compare it, and the
    /// seal the read conferred.
    fn verified_revision(&self, appraisal_id: Uuid, revision: i32) -> Result<(Value, String)> {
        let revision = self.sealed_revision(appraisal_id, revision)?;
        Ok((serde_json::to_value(&revision.document)?, revision.document_hash))
    }

    fn load_fact(&self, appraisal_id: Uuid, id: Uuid, receipt: bool) -> Result<Fact> {
        let raw = self
            .store
            .factor_sample_fact(appraisal_id, id, receipt)?
            .ok_or_else(|| CoreError::invalid("Recibo ou ato de fatores inexistente no caso."))?;
        bound_to_case(appraisal_id, raw.verify()?)
    }

    fn causal_exclusion(
        &self,
        previous: &Appraisal,
        command: &Command,
        element_id: &str,
        reference: &PriorExclusion,
    ) -> Result<PriorExclusionState> {
        let contract = serde_json::to_value(&command.common.contract)?;
        let (revision, document_hash, baseline, act_observation) = match reference {
            PriorExclusion::F4Act { act_id, hash: expected } => {
                let act = self.load_fact(previous.id, uuid(act_id)?, false)?;
                let record = &act.document;
                if act.hash != *expected
                    || record["contract"] != contract
                    || record["subjectId"] != command.common.subject_id
                    || record["elementId"] != element_id
                    || record["action"] != "exclude"
                {
                    return Err(CoreError::invalid(
                        "A referência não identifica uma exclusão deste elemento.",
                    ));
                }
                let receipt_id = uuid(record["receiptId"].as_str().unwrap_or_default())?;
                let receipt = self.load_fact(previous.id, receipt_id, true)?;
                let body = &receipt.document;
                let original = Command::decode(&body["command"]).map_err(invalid)?;
                let Kind::ApplyPrefix { decisions, .. } = original.kind() else {
                    return Err(CoreError::invalid(
                        "A exclusão não pertence a um prefixo confirmado.",
                    ));
                };
                let order: usize = serde_json::from_value(record["actOrder"].clone())?;
                let selected = order
                    .checked_sub(1)
                    .and_then(|index| decisions.get(index))
                    .ok_or_else(|| CoreError::invalid("Ordem causal do ato ausente do comando."))?;
                let refs: Vec<FactRef> = serde_json::from_value(body["actRefs"].clone())?;
                if body["contract"] != contract
                    || body["subjectId"] != command.common.subject_id
                    || original.common.subject_id != command.common.subject_id
                    || body["kind"] != "apply_prefix"
                    || body["professionalFacts"] != record["professionalFacts"]
                    || body["commandHash"] != hash(&body["command"])?
                    || body["beforeHead"] != serde_json::to_value(&original.common.expected_head)?
                    || refs.len() != decisions.len()
                    || refs.get(order - 1).is_none_or(|r| r.id != *act_id || r.hash != *expected)
                    || selected.element_id != element_id
                    || record["basis"] != serde_json::to_value(&selected.basis)?
                    || record["justification"] != selected.justification
                    || record["inputStateHash"] != selected.input_state_hash
                    || record["outputStateHash"] != selected.output_state_hash
                {
                    return Err(CoreError::invalid(
                        "A exclusão diverge do comando e do recibo auditados.",
                    ));
                }
                let before: Head = serde_json::from_value(body["beforeHead"].clone())?;
                let after: Head = serde_json::from_value(body["afterHead"].clone())?;
                if before.revision.checked_add(1) != Some(after.revision)
                    || self.verified_revision(previous.id, before.revision)?.1
                        != before.document_hash
                {
                    return Err(CoreError::invalid(
                        "Recibo não sustenta a revisão causal da exclusão.",
                    ));
                }
                let motive = record["justification"].clone();
                (
                    after.revision,
                    after.document_hash,
                    false,
                    Some((record["sampleObservation"].clone(), motive)),
                )
            }
            PriorExclusion::AuditedRevision { revision, document_hash } => {
                (*revision, document_hash.clone(), false, None)
            }
            PriorExclusion::AuditedBaseline { revision, document_hash } => {
                (*revision, document_hash.clone(), true, None)
            }
        };
        if revision > previous.revision || revision < 1 || baseline != (revision == 1) {
            return Err(CoreError::invalid("Revisão causal ou baseline inicial incoerente."));
        }
        let (origin, origin_hash) = self.verified_revision(previous.id, revision)?;
        let origin_observation = observation_in_revision(&origin, element_id)?;
        if origin_hash != document_hash
            || origin_observation["excluded"] != true
            || act_observation
                .as_ref()
                .is_some_and(|(_, motive)| origin_observation["justification"] != *motive)
        {
            return Err(CoreError::invalid("Selo ou exclusão da revisão causal divergente."));
        }
        if !baseline {
            let (before, _) = self.verified_revision(previous.id, revision - 1)?;
            if excluded_in_revision(&before, element_id)? {
                return Err(CoreError::invalid(
                    "A revisão não registra transição de ativo para excluído.",
                ));
            }
            if let Some((observation, _)) = &act_observation
                && observation_in_revision(&before, element_id)? != observation
            {
                return Err(CoreError::invalid(
                    "Observação anterior do ato diverge da revisão causal.",
                ));
            }
        }
        for later in revision + 1..=previous.revision {
            if !excluded_in_revision(&self.verified_revision(previous.id, later)?.0, element_id)? {
                return Err(CoreError::invalid(
                    "A exclusão referenciada foi substituída no histórico.",
                ));
            }
        }
        Ok(if baseline {
            PriorExclusionState::InitialExcludedBaseline
        } else {
            PriorExclusionState::LatestExclude
        })
    }

    /// Rebuilds, from the stored receipts, the prefix already confirmed on this trajectory.
    fn confirmed_prefix(
        &self,
        appraisal_id: Uuid,
        command: &Command,
        frozen: &FrozenCalculation,
    ) -> Result<Option<ConfirmedPrefixFacts>> {
        let cursor =
            command.cursor().ok_or_else(|| CoreError::invalid("Cursor da trajetória ausente."))?;
        let contract = serde_json::to_value(&command.common.contract)?;
        let preview = serde_json::to_value(&cursor.preview)?;
        let mut reference = cursor.continued_from.clone();
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        while let Some(parent) = reference {
            if chain.len() >= 64 || !visited.insert(parent.receipt_id.clone()) {
                return Err(CoreError::invalid("Cadeia de recibos inválida ou excessiva."));
            }
            let fact = self.load_fact(appraisal_id, uuid(&parent.receipt_id)?, true)?;
            if fact.hash != parent.hash {
                return Err(CoreError::invalid("Selo do recibo anterior divergente."));
            }
            let body = &fact.document;
            if body["cursorState"] == "closed" {
                return Err(CoreError::conflict(
                    "A trajetória foi encerrada. Produza nova prévia para julgamentos dependentes.",
                ));
            }
            if body["contract"] != contract
                || body["subjectId"] != command.common.subject_id
                || body["kind"] != "apply_prefix"
                || body["previewRef"] != preview
            {
                return Err(CoreError::invalid("Recibo pertence a outra trajetória ou avaliando."));
            }
            reference = serde_json::from_value(body["parentReceipt"].clone())?;
            chain.push(fact);
        }
        let mut confirmed: Option<ConfirmedPrefixFacts> = None;
        for fact in chain.iter().rev() {
            let body = &fact.document;
            let original = Command::decode(&body["command"]).map_err(invalid)?;
            if body["commandHash"] != hash(&body["command"])?
                || body["beforeHead"] != serde_json::to_value(&original.common.expected_head)?
            {
                return Err(CoreError::invalid("Comando do recibo diverge de sua origem."));
            }
            let before: Head = serde_json::from_value(body["beforeHead"].clone())?;
            let after: Head = serde_json::from_value(body["afterHead"].clone())?;
            if before.revision.checked_add(1) != Some(after.revision) {
                return Err(CoreError::invalid("Recibo não identifica uma revisão atômica."));
            }
            match &confirmed {
                Some(previous) if previous.after_head != before => {
                    return Err(CoreError::conflict(
                        "Houve edição fora da trajetória entre os recibos.",
                    ));
                }
                None if before.revision != frozen.execution.revision
                    || before.document_hash != seal_document(&frozen.document)?.1 =>
                {
                    return Err(CoreError::invalid(
                        "Primeiro recibo não parte da origem congelada.",
                    ));
                }
                _ => {}
            }
            for head in [&before, &after] {
                if self.verified_revision(appraisal_id, head.revision)?.1 != head.document_hash {
                    return Err(CoreError::invalid(
                        "Revisão do recibo diverge do selo documental.",
                    ));
                }
            }
            let plan = frozen
                .recognized
                .factor_sample_plan(&original, confirmed.as_ref())
                .map_err(invalid)?;
            let refs: Vec<FactRef> = serde_json::from_value(body["actRefs"].clone())?;
            if refs.len() != plan.acts.len()
                || body["prefixBefore"] != serde_json::to_value(plan.prefix_before)?
                || body["prefixAfter"] != serde_json::to_value(plan.prefix_after)?
                || body["trajectoryInputHash"] != serde_json::to_value(plan.input_state_hash)?
                || body["trajectoryOutputHash"] != serde_json::to_value(plan.output_state_hash)?
                || body["cursorState"] != serde_json::to_value(plan.cursor_state)?
            {
                return Err(CoreError::invalid(
                    "Recibo diverge da trajetória efetivamente admitida.",
                ));
            }
            for (index, (reference, planned)) in refs.iter().zip(&plan.acts).enumerate() {
                let act = self.load_fact(appraisal_id, uuid(&reference.id)?, false)?;
                let record = &act.document;
                if act.hash != reference.hash
                    || record["receiptId"] != fact.id.to_string()
                    || record["actOrder"] != index + 1
                    || record["elementId"] != planned.element_id
                    || record["action"] != "exclude"
                    || record["inputStateHash"] != serde_json::to_value(planned.input_state_hash)?
                    || record["outputStateHash"] != serde_json::to_value(planned.output_state_hash)?
                    || record["basis"] != serde_json::to_value(planned.basis)?
                    || record["justification"] != planned.justification
                {
                    return Err(CoreError::invalid(
                        "Ato individual diverge do recibo e da rodada.",
                    ));
                }
            }
            let missing = |what: &str| CoreError::invalid(format!("{what} ausente."));
            confirmed = Some(ConfirmedPrefixFacts {
                receipt_id: fact.id.to_string(),
                receipt_hash: fact.hash.clone(),
                subject_id: original.common.subject_id.clone(),
                preview: cursor.preview.clone(),
                prefix_before: plan.prefix_before.ok_or_else(|| missing("Prefixo anterior"))?,
                prefix_after: plan.prefix_after.ok_or_else(|| missing("Prefixo resultante"))?,
                trajectory_state_hash: plan
                    .output_state_hash
                    .ok_or_else(|| missing("Estado resultante"))?
                    .into(),
                cursor_state: plan.cursor_state,
                after_head: after,
                act_refs: refs,
            });
        }
        Ok(confirmed)
    }

    /// Each evidence reference must be an intact file of the case attached to this subject.
    fn validate_act_evidence(
        &self,
        document: &Document,
        subject: Uuid,
        basis: &Basis,
    ) -> Result<()> {
        let Basis::ObservationReview { evidence_refs } = basis else {
            return Err(CoreError::invalid("Critério estatístico não qualificado para este ato."));
        };
        for reference in evidence_refs {
            let id = uuid(&reference.evidence_id)?;
            let evidence = document
                .evidence
                .iter()
                .find(|e| {
                    e.id == id
                        && e.subject_ids.contains(&subject)
                        && e.artifact.sha256 == reference.sha256
                })
                .ok_or_else(|| {
                    CoreError::invalid("Evidência individual ausente ou de outro avaliando.")
                })?;
            self.blobs.get(&evidence.artifact)?;
        }
        Ok(())
    }

    fn persist(
        &self,
        previous: &Appraisal,
        command: &Command,
        wire: &Value,
        command_hash: &str,
        professional: &Value,
        plan: &Plan<'_>,
    ) -> Result<Outcome> {
        let common = command.common();
        let receipt_id = Uuid::new_v4();
        let recorded_at = crate::calendar::now_rfc3339();
        let preview = command.cursor().map(|cursor| &cursor.preview);
        let mut document = previous.document.clone();
        let mut acts = Vec::with_capacity(plan.acts.len());
        for (index, planned) in plan.acts.iter().enumerate() {
            let element = document
                .sample
                .iter_mut()
                .find(|e| e.id == planned.element_id)
                .ok_or_else(|| CoreError::invalid("Observação do ato ausente da amostra."))?;
            if element.excluded != matches!(planned.action, judgments::Action::Reintroduce) {
                return Err(CoreError::conflict(
                    "Estado atual da observação diverge do ato confirmado.",
                ));
            }
            let observation = serde_json::to_value(&*element)?;
            element.excluded = matches!(planned.action, judgments::Action::Exclude);
            element.justification = planned.justification.to_string();
            let id = Uuid::new_v4();
            acts.push(sealed(
                id,
                json!({"id": id, "contract": common.contract, "appraisalId": previous.id,
                    "subjectId": common.subject_id, "receiptId": receipt_id, "actOrder": index + 1,
                    "recordedAt": recorded_at, "professionalFacts": professional,
                    "elementId": planned.element_id, "action": planned.action, "basis": planned.basis,
                    "justification": planned.justification, "sampleObservation": observation,
                    "evidence": planned.evidence, "previewRef": preview,
                    "inputStateHash": planned.input_state_hash,
                    "outputStateHash": planned.output_state_hash,
                    "priorExclusion": command.prior_exclusion()}),
            )?);
        }
        document.validate()?;
        let (document_wire, document_hash) = self.seal_revision(previous, &mut document)?;
        let next = Appraisal {
            id: previous.id,
            sample_hash: document.active_sample_hash(),
            document,
            revision: previous.revision + 1,
            document_hash: document_hash.clone(),
            created_at: previous.created_at.clone(),
            updated_at: recorded_at.clone(),
        };
        let mut response_appraisal = serde_json::to_value(&next)?;
        if let Some(fields) = response_appraisal.as_object_mut() {
            fields.remove("document");
        }
        let refs: Vec<Value> = acts.iter().map(|a| json!({"id": a.id, "hash": a.hash})).collect();
        let receipt = sealed(
            receipt_id,
            json!({"id": receipt_id, "contract": common.contract, "appraisalId": previous.id,
                "subjectId": common.subject_id, "recordedAt": recorded_at,
                "professionalFacts": professional, "idempotencyKey": common.idempotency_key,
                "commandHash": command_hash, "command": wire, "kind": wire["kind"],
                "beforeHead": common.expected_head,
                "afterHead": {"revision": next.revision, "documentHash": next.document_hash},
                "parentReceipt": command.cursor().and_then(|c| c.continued_from.as_ref()),
                "previewRef": preview, "prefixBefore": plan.prefix_before,
                "prefixAfter": plan.prefix_after, "trajectoryInputHash": plan.input_state_hash,
                "trajectoryOutputHash": plan.output_state_hash, "actRefs": refs,
                "cursorState": plan.cursor_state, "responseAppraisal": response_appraisal}),
        )?;
        let justification = format!("Julgamentos individuais de fatores, recibo {receipt_id}.");
        let stored = self.store.commit_factor_sample_judgments(&Commit {
            appraisal_id: previous.id,
            expected_revision: previous.revision,
            document_wire: &document_wire,
            document_hash: &document_hash,
            justification: &justification,
            recorded_at: &recorded_at,
            subject_id: &common.subject_id,
            idempotency_key: &common.idempotency_key,
            command_hash,
            receipt: receipt.clone(),
            acts: acts.clone(),
        })?;
        let stored = stored.verify()?;
        if stored.revision != next.revision || stored.document_hash != next.document_hash {
            return Err(CoreError::integrity("Revisão gravada diverge do recibo dos atos."));
        }
        Ok(Outcome { appraisal: next, receipt, acts })
    }

    /// Idempotent replay: the same key and command return the facts already recorded.
    fn replay(&self, appraisal_id: Uuid, id: Uuid, wire: &Value) -> Result<Outcome> {
        let receipt = self.load_fact(appraisal_id, id, true)?;
        let body = &receipt.document;
        if body["command"] != *wire || body["commandHash"] != hash(wire)? {
            return Err(CoreError::conflict("O recibo histórico diverge do comando."));
        }
        let after: Head = serde_json::from_value(body["afterHead"].clone())?;
        let (document, document_hash) = self.verified_revision(appraisal_id, after.revision)?;
        if document_hash != after.document_hash {
            return Err(CoreError::integrity("Recibo diverge da revisão auditada."));
        }
        let mut appraisal = body["responseAppraisal"].clone();
        appraisal["document"] = document;
        let refs: Vec<FactRef> = serde_json::from_value(body["actRefs"].clone())?;
        let mut acts = Vec::with_capacity(refs.len());
        for reference in refs {
            let act = self.load_fact(appraisal_id, uuid(&reference.id)?, false)?;
            if act.hash != reference.hash || act.document["receiptId"] != id.to_string() {
                return Err(CoreError::integrity("Ato diverge do recibo histórico."));
            }
            acts.push(act);
        }
        Ok(Outcome { appraisal: serde_json::from_value(appraisal)?, receipt, acts })
    }
}
