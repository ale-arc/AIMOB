//! Factor evidence memory and adoption domain of the offline edition (F5, #707).
//!
//! The memory transcribes one sealed IC80 execution, its documentary plan, its conversion and
//! the F4 acts it cites into an immutable DOCX evidence draft. The memory never concludes a
//! report itself: the conclusion goes into the case report through a sealed decision (#47), and a
//! memory produced after that decision transcribes it as the responsibility (#61).
//! Readiness lists what is missing, and the adoption domain answers with the central market
//! value of a qualified IC80, or with the reasons the interval stays evidence.
use crate::{
    CoreError, Result,
    decisions::verify_decision_against_frozen,
    factor_documentary_framing, factor_framing, factor_value_conversion,
    models::{Artifact, Decision, ExecutionMethod, FrozenCalculation, SealedListItem},
    ports::{AppraisalStore, BlobStore},
    reports::{DOCX_EXTENSION, DOCX_MEDIA_TYPE},
    sealed_read::sealed_basis,
    service::AppraisalService,
};
use aimob_engine::{
    canonical::canonical_hash,
    factors::mean_interval::DocumentEvidence,
    report::{docx::validate_docx_invariants, factor_document},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

/// One stored memory. The assembly is kept to re-verify the artifact on every read.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FactorDocument {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub idempotency_key: String,
    pub command_hash: String,
    #[serde(skip)]
    pub assembly: Value,
    pub assembly_hash: String,
    pub artifact: Artifact,
    pub created_at: String,
}

/// The production command: the memory names only its origin, never a conclusion.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Command {
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub idempotency_key: String,
}

/// What the adoption domain is asked about.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Objective {
    MarketValue,
    Price,
}

/// Central adoption from the IC80 or an arbitrated value.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AdoptionKind {
    Central,
    Arbitrated,
}

/// A read-only question to the adoption domain of a sealed IC80 execution.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdoptionIntent {
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub objective: Objective,
    pub kind: AdoptionKind,
    pub interval_requested: bool,
}

const RESPONSIBILITY: &str = "Esta memória de evidências não possui conclusão profissional e responsabilidade vinculadas à versão. Declaração nominal não comprova habilitação.";
const STALE_HEAD: &str = "O caso mudou após este cálculo; a evidência preserva a revisão histórica, sem adoção na revisão atual.";

/// Responsibility of the memory: the sealed decision and the professional it names, or
/// pending while no decision adopts this calculation for the subject.
fn responsibility(decision: Option<&Decision>) -> Value {
    let Some(decision) = decision else {
        return json!({"status": factor_document::RESPONSIBILITY_PENDING, "reason": RESPONSIBILITY});
    };
    json!({
        "status": factor_document::RESPONSIBILITY_DECIDED,
        "decisionId": decision.id, "decisionHash": decision.hash,
        "professionalName": decision.document["professionalName"],
        "professionalRegistration": decision.document["professionalRegistration"],
        "credentialStatus": decision.document["credentialStatus"],
    })
}
fn hashed(value: &Value) -> Result<String> {
    canonical_hash(value)
        .map_err(|_| CoreError::integrity("Memória de fatores não canonicalizável."))
}
fn domain(error: impl std::fmt::Display) -> CoreError {
    CoreError::invalid(error.to_string())
}
fn evidence<'a>(frozen: &'a FrozenCalculation, subject: Uuid) -> Result<DocumentEvidence<'a>> {
    if frozen.execution.method != ExecutionMethod::Factors {
        return Err(CoreError::invalid("Memória de fatores exige execução de fatores."));
    }
    frozen.recognized.factor_document_evidence(&subject.to_string()).map_err(domain)
}
fn reasons(evidence: &DocumentEvidence<'_>) -> Result<Vec<String>> {
    Ok(evidence.eligibility["reasons"]
        .as_array()
        .ok_or_else(|| CoreError::invalid("F5 sem motivos próprios de elegibilidade."))?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect())
}
fn check(key: &str, label: &str, satisfied: bool, reason: &str) -> Value {
    json!({"key": key, "label": label, "satisfied": satisfied,
        "reason": if satisfied { Value::Null } else { json!(reason) }})
}

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// The latest sealed decision that adopts this frozen calculation for the subject, conferred
    /// against the calculation itself. The assembly freezes the one found when the memory is
    /// produced; readiness looks it up again on every read.
    fn factor_decision(
        &self,
        frozen: &FrozenCalculation,
        subject_id: Uuid,
    ) -> Result<Option<Decision>> {
        let execution = &frozen.execution;
        self.sealed_decisions(execution.appraisal_id)?
            .into_iter()
            .find(|item| item.execution_id == execution.id && item.subject_id == subject_id)
            .map(|decision| {
                verify_decision_against_frozen(decision, execution.appraisal_id, frozen.clone())
                    .map(|verified| verified.decision)
            })
            .transpose()
    }

    /// Produces the evidence memory of a sealed IC80 execution, once per idempotency key. A
    /// repeated key returns the stored memory; the same key with another command is a conflict.
    pub fn generate_factor_document(&self, command: Command) -> Result<FactorDocument> {
        let command =
            Command { idempotency_key: command.idempotency_key.trim().to_owned(), ..command };
        let key = command.idempotency_key.as_str();
        if key.is_empty() || key.len() > 200 {
            return Err(CoreError::invalid("Informe a chave do comando (até 200 caracteres)."));
        }
        let frozen = self.frozen_calculation(command.execution_id)?;
        let appraisal_id = frozen.execution.appraisal_id;
        let command_hash = hashed(&serde_json::to_value(&command)?)?;
        if let Some(raw) = self.store.factor_document_by_key(appraisal_id, key)? {
            let stored = raw.verify()?;
            if stored.command_hash != command_hash {
                return Err(CoreError::conflict(
                    "Chave da memória já utilizada com outro comando.",
                ));
            }
            return self.verify_factor_document(stored);
        }
        let framing = factor_documentary_framing::project(&frozen)?;
        if framing["source"]["subjectId"] != command.subject_id.to_string() {
            return Err(CoreError::invalid("Avaliando diverge do avaliando do cálculo congelado."));
        }
        let conversion = factor_value_conversion::project(&frozen)?;
        let evidence = evidence(&frozen, command.subject_id)?;
        let sealed = self.sealed_factor_facts(appraisal_id)?;
        let pick = |facts: &[crate::factor_sample_judgments::Fact], refs: &Value| {
            refs.as_array()
                .ok_or_else(|| CoreError::invalid("Escopo sem referências de atos."))?
                .iter()
                .map(|reference| {
                    facts
                        .iter()
                        .find(|fact| {
                            reference["id"] == fact.id.to_string() && reference["hash"] == fact.hash
                        })
                        .map(|fact| json!({"id": fact.id, "hash": fact.hash, "document": fact.document}))
                        .ok_or_else(|| {
                            CoreError::integrity("Ato citado pelo cálculo não está selado no caso.")
                        })
                })
                .collect::<Result<Vec<_>>>()
        };
        let acts = pick(&sealed.acts, &evidence.scope["actRefs"])?;
        let receipts = pick(&sealed.receipts, &evidence.scope["receiptRefs"])?;
        let decision = self.factor_decision(&frozen, command.subject_id)?;
        let id = Uuid::new_v4();
        let created_at = crate::calendar::now_rfc3339();
        let execution = &frozen.execution;
        let assembly = json!({
            "assemblyVersion": factor_document::ASSEMBLY_VERSION, "state": factor_document::STATE,
            "id": id, "appraisalId": appraisal_id, "subjectId": command.subject_id,
            "sourceExecutionId": execution.id, "revision": execution.revision,
            "inputHash": execution.input_hash, "resultHash": execution.result_hash,
            "snapshotHash": execution.snapshot_hash, "preparedAt": created_at,
            "sourceDocument": serde_json::to_value(&frozen.document)?,
            "calculation": execution.result, "framing": framing, "conversion": conversion,
            "documentaryFacts": {"sampleActs": acts, "sampleReceipts": receipts,
                "responsibility": responsibility(decision.as_ref())},
        });
        let bytes = factor_document::render(&assembly).map_err(domain)?;
        validate_docx_invariants(&bytes).map_err(CoreError::integrity)?;
        let assembly_hash = crate::sealed_read::seal(&assembly)?;
        self.store_blob_then(DOCX_EXTENSION, DOCX_MEDIA_TYPE, &bytes, |artifact| {
            let document = FactorDocument {
                id,
                appraisal_id,
                execution_id: execution.id,
                subject_id: command.subject_id,
                idempotency_key: key.to_owned(),
                command_hash,
                assembly_hash,
                assembly,
                artifact,
                created_at,
            };
            self.store.insert_factor_document(&document)?;
            Ok(document)
        })
    }

    /// The memories of a case, newest first. A memory that diverges from its seal, its execution or
    /// its artifact is listed as an integrity incident and the others stay available.
    pub fn list_factor_documents(
        &self,
        appraisal_id: Uuid,
    ) -> Result<Vec<SealedListItem<FactorDocument>>> {
        self.store
            .list_factor_documents(appraisal_id)?
            .into_iter()
            .map(|raw| raw.verify_listed(|document| self.verify_factor_document(document)))
            .collect()
    }

    /// The DOCX bytes of a memory after re-verifying the assembly, the execution and the blob.
    pub fn read_factor_document_docx(&self, id: Uuid) -> Result<(FactorDocument, Vec<u8>)> {
        let document = self.sealed_factor_document(id)?;
        let bytes = self.blobs.get(&document.artifact)?;
        validate_docx_invariants(&bytes).map_err(CoreError::integrity)?;
        Ok((document, bytes))
    }

    /// One memory through its sealed read, bound to its execution and artifact.
    fn sealed_factor_document(&self, id: Uuid) -> Result<FactorDocument> {
        self.verify_factor_document(self.store.get_factor_document(id)?.verify()?)
    }

    /// Binding of a memory whose assembly the sealed read already conferred: the assembly names
    /// the stored identity, case, subject and sealed execution, and renders the stored bytes.
    fn verify_factor_document(&self, document: FactorDocument) -> Result<FactorDocument> {
        let frozen = sealed_basis(
            "A execução da memória não confere com o registro.",
            self.frozen_calculation(document.execution_id),
        )?;
        let assembly = &document.assembly;
        let rendered = factor_document::render(assembly).map_err(|_| {
            CoreError::integrity("Montagem da memória de fatores diverge dos selos registrados.")
        })?;
        if assembly["id"] != document.id.to_string()
            || assembly["appraisalId"] != document.appraisal_id.to_string()
            || assembly["subjectId"] != document.subject_id.to_string()
            || assembly["sourceExecutionId"] != document.execution_id.to_string()
            || frozen.execution.appraisal_id != document.appraisal_id
            || assembly["resultHash"].as_str() != frozen.execution.result_hash.as_deref()
            || crate::blobs::sha256_hex(&rendered) != document.artifact.sha256
            || document.artifact.media_type != DOCX_MEDIA_TYPE
        {
            return Err(CoreError::integrity(
                "Memória de fatores diverge da execução congelada ou do artefato registrado.",
            ));
        }
        Ok(document)
    }

    /// What the memory still lacks to become a concluded report (#47): current revision,
    /// qualified family, foundation item by item, precision, central adoption and the
    /// responsibility of a decision sealed by the local profile over this execution and subject.
    /// The foundation is the grade of the professional judgment of items 1 and 3 (#59).
    /// Independent review is no longer required; it returns only with second-person review.
    pub fn factor_document_readiness(&self, id: Uuid) -> Result<Value> {
        let document = self.sealed_factor_document(id)?;
        let frozen = self.frozen_calculation(document.execution_id)?;
        let evidence = evidence(&frozen, document.subject_id)?;
        let current = self.get_appraisal(document.appraisal_id)?;
        let decision = self.factor_decision(&frozen, document.subject_id)?;
        let reviews = self.bound_framing_reviews(&frozen, document.subject_id)?;
        let foundation = factor_framing::pending_reason(decision.as_ref(), &reviews);
        let current_head = current.revision == frozen.execution.revision
            && evidence.scope["currentHead"]["documentHash"] == current.document_hash;
        let eligibility = evidence.eligibility;
        let reasons = reasons(&evidence)?.join(" ");
        let checks = vec![
            check("document_production", "Produção DOCX", true, ""),
            check(
                "current_source_head",
                "Revisão atual do caso",
                current_head,
                "O caso foi alterado após este cálculo; a memória preserva a revisão histórica e não a torna atual.",
            ),
            check(
                "factor_family_qualification",
                "IC80, fatores, fontes e trajetória qualificados",
                evidence.scientific_qualification["status"] == "qualified_in_scope"
                    && eligibility["reportConclusion"] == true,
                &reasons,
            ),
            check(
                "foundation",
                "Fundamentação item a item",
                foundation.is_none(),
                foundation.as_deref().unwrap_or_default(),
            ),
            check(
                "precision",
                "Precisão própria qualificada",
                eligibility["precision"] == true,
                evidence.mean_interval["precision"]["reason"]
                    .as_str()
                    .unwrap_or("IC80 sem precisão qualificada."),
            ),
            check(
                "point_adoption",
                "Adoção central pontual",
                eligibility["pointAdoption"] == true,
                &reasons,
            ),
            check(
                "interval_adoption",
                "Adoção central intervalar",
                eligibility["intervalAdoption"] == true,
                &reasons,
            ),
            check(
                "professional_responsibility",
                "Responsabilidade técnica desta versão",
                decision.is_some(),
                "Nenhuma decisão selada pelo perfil local adota este cálculo para o avaliando; declaração nominal não comprova habilitação.",
            ),
        ];
        let ready = checks.iter().all(|check| check["satisfied"] == true);
        Ok(json!({
            "version": "1.1.0", "regime": "factor-evidence-only",
            "state": if ready { "ready" } else { "blocked" },
            "canSubmit": false, "canApprove": false, "publishable": false,
            "decisionId": decision.as_ref().map(|decision| decision.id),
            "scope": {"documentId": document.id, "appraisalId": document.appraisal_id,
                "sourceExecutionId": document.execution_id, "subjectId": document.subject_id,
                "revision": frozen.execution.revision, "inputHash": frozen.execution.input_hash,
                "resultHash": frozen.execution.result_hash,
                "snapshotHash": frozen.execution.snapshot_hash,
                "assemblyHash": document.assembly_hash, "documentSha256": document.artifact.sha256,
                "contract": evidence.mean_interval_contract, "familyRef": evidence.family_ref},
            "checks": checks,
        }))
    }

    /// Answers whether the IC80 of a sealed execution can be adopted centrally. Price and
    /// arbitrated adoption are refused; market value is always blocked with its reasons.
    pub fn factor_adoption_domain(
        &self,
        appraisal_id: Uuid,
        intent: AdoptionIntent,
    ) -> Result<Value> {
        if intent.objective != Objective::MarketValue {
            return Err(CoreError::invalid(
                "Preço de transação/IP não é suportado pelo IC80 da média dos fatores.",
            ));
        }
        if intent.kind != AdoptionKind::Central {
            return Err(CoreError::invalid(
                "Arbitramento de fatores exige extensão própria; esta jornada atende adoção central.",
            ));
        }
        let frozen = self.frozen_calculation(intent.execution_id)?;
        if frozen.execution.appraisal_id != appraisal_id {
            return Err(CoreError::invalid("Domínio de fatores pertence a outra origem ou caso."));
        }
        let evidence = evidence(&frozen, intent.subject_id)?;
        let current = self.get_appraisal(appraisal_id)?;
        let mut reasons = reasons(&evidence)?;
        let stale = current.revision != frozen.execution.revision
            || evidence.scope["currentHead"]["documentHash"] != current.document_hash;
        if stale {
            reasons.push(STALE_HEAD.into());
        }
        let execution = &frozen.execution;
        let interval = evidence.mean_interval;
        // Central market value of a qualified IC80 over the current revision: the point is C
        // with no resulting interval; a requested interval evaluation publishes I and B apart
        // and the admissible I∩B, which inherits no coverage.
        let eligible = !stale && evidence.eligibility["pointAdoption"] == true;
        let (adopted, evaluation) = if eligible {
            let evaluation = intent.interval_requested.then(|| {
                json!({"confidenceInterval": interval["candidateInterval"],
                    "profileBand": interval["profileBand"], "admissible": interval["intersection"],
                    "inheritsCoverage": false})
            });
            (interval["center"]["value"].clone(), evaluation.unwrap_or(Value::Null))
        } else {
            (Value::Null, Value::Null)
        };
        Ok(json!({
            "version": "1.1.0",
            "regime": if eligible { "factor-central-market-value" } else { "factor-central-evidence-only" },
            "state": if eligible { "eligible" } else { "blocked" },
            "eligible": eligible,
            "intent": {"objective": "market_value", "kind": "central",
                "intervalRequested": intent.interval_requested},
            "source": {"appraisalId": appraisal_id, "executionId": execution.id,
                "subjectId": intent.subject_id, "revision": execution.revision,
                "inputHash": execution.input_hash, "resultHash": execution.result_hash,
                "snapshotHash": execution.snapshot_hash,
                "contract": evidence.mean_interval_contract, "familyRef": evidence.family_ref},
            "evidence": {"center": interval["center"], "candidateInterval": interval["candidateInterval"],
                "profileBand": interval["profileBand"], "intersection": interval["intersection"],
                "originalRelativeWidthPercent": interval["originalRelativeWidthPercent"],
                "target": interval["target"]},
            "scientificQualification": evidence.scientific_qualification,
            "eligibility": evidence.eligibility,
            "probabilityAssigned": false, "evaluationInterval": evaluation, "adoptedValue": adopted,
            "reasons": reasons,
        }))
    }
}
