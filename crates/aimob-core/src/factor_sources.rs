//! Versioned factor sources: organization library and case studies (F1, `urban-factor-sources`).
//!
//! Each publication is immutable and sealed by its hash. A new revision creates a new version;
//! withdrawal only blocks new use. Bibliographic metadata and the documentary assessment never
//! qualify a source scientifically.

use crate::{CoreError, Result, domain::Document, ports::BlobStore, sealed_read::seal};
use aimob_engine::factors::source_contract::{
    self, ScientificQualification, Scope, SourceDocument, SourceRef, SourceVersion,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Publication sealed by its hash; re-exported for the transport adapters.
pub use aimob_engine::factors::source_contract::SourceVersion as Publication;

/// Withdrawal of a source from new use; the act is appended and sealed, versions stay intact.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Withdrawal {
    pub id: Uuid,
    pub source_id: Uuid,
    pub justification: String,
    pub actor_id: String,
    pub recorded_at: String,
    pub hash: String,
}

impl Withdrawal {
    /// Corpo selado do ato: a única declaração do que o selo cobre, usada para selar em
    /// [`withdrawal`] e para conferir na leitura selada (`crate::sealed_read`).
    pub(crate) fn body(&self) -> Value {
        serde_json::json!({"id": self.id, "sourceId": self.source_id,
            "justification": self.justification, "actorId": self.actor_id,
            "recordedAt": self.recorded_at})
    }
}

/// A source with every published version and withdrawal, in order.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRecord {
    pub id: Uuid,
    pub scope: Scope,
    pub appraisal_id: Option<Uuid>,
    pub created_at: String,
    pub versions: Vec<SourceVersion>,
    pub withdrawals: Vec<Withdrawal>,
}

impl SourceRecord {
    pub fn withdrawn(&self) -> bool {
        !self.withdrawals.is_empty()
    }
}

/// Item da listagem de fontes: a fonte com todas as publicações e retiradas conferidas, ou o
/// incidente de integridade da que tem um item divergente do selo (#75). O incidente leva só a
/// identidade, o número da última versão publicada e o motivo; o conteúdo lido nunca sai do
/// núcleo (ADR 0049).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SourceListItem {
    Verified { record: Box<SourceRecord> },
    IntegrityIncident { id: Uuid, version: u32, reason: String },
}

impl SourceListItem {
    /// A fonte conferida, quando o item não é incidente.
    pub fn verified(&self) -> Option<&SourceRecord> {
        match self {
            Self::Verified { record } => Some(record.as_ref()),
            Self::IntegrityIncident { .. } => None,
        }
    }
}

/// New source in the library (`organization`) or study of one case (`case`).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSource {
    pub scope: Scope,
    pub appraisal_id: Option<Uuid>,
    pub document: SourceDocument,
}

/// New version of an existing source, published over the version the author saw.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewVersion {
    pub expected_version: u32,
    pub document: SourceDocument,
}

/// Reads and checks the evidence each reference cites: confirmed in the source case document,
/// identity preserved and bytes matching the hash. A case study only cites its own case.
pub fn evidence_snapshots(
    scope: &Scope,
    owner: Option<Uuid>,
    document: &SourceDocument,
    case_document: impl Fn(Uuid) -> Result<Document>,
    blobs: &impl BlobStore,
) -> Result<Vec<Value>> {
    let mut snapshots = Vec::new();
    let mut seen = BTreeSet::new();
    for reference in &document.evidence_refs {
        let appraisal = Uuid::parse_str(&reference.appraisal_id)
            .map_err(|_| CoreError::invalid("Caso da evidência inválido."))?;
        let evidence = Uuid::parse_str(&reference.evidence_id)
            .map_err(|_| CoreError::invalid("Identidade da evidência inválida."))?;
        if !seen.insert((appraisal, evidence))
            || (*scope == Scope::Case && owner != Some(appraisal))
        {
            return Err(CoreError::invalid("Evidência repetida ou de outro caso do estudo."));
        }
        let linked = case_document(appraisal)?
            .evidence
            .into_iter()
            .find(|linked| linked.id == evidence && linked.appraisal_id == appraisal)
            .ok_or_else(|| {
                CoreError::invalid(
                    "Evidência deve estar confirmada no dossiê de origem, com sua identidade preservada.",
                )
            })?;
        blobs.get(&linked.artifact).map_err(|_| {
            CoreError::invalid("Conteúdo da evidência ausente ou divergente do hash.")
        })?;
        snapshots.push(serde_json::to_value(linked)?);
    }
    Ok(snapshots)
}

/// Seals one publication: validated declarations, evidence snapshots, derived documentary
/// assessment and `not_established` scientific qualification.
pub fn publication(
    identity: (Uuid, &Scope, Option<Uuid>),
    version: u32,
    document: SourceDocument,
    snapshots: Vec<Value>,
    actor_id: &str,
    recorded_at: &str,
) -> Result<SourceVersion> {
    let (id, scope, owner) = identity;
    source_contract::validate_source_document(&document)
        .map_err(|e| CoreError::invalid(e.to_string()))?;
    let application = source_contract::assess_application(&document, &snapshots);
    let mut publication = SourceVersion {
        source_id: id.to_string(),
        version,
        scope: scope.clone(),
        appraisal_id: owner.map(|value| value.to_string()),
        document,
        evidence_snapshots: snapshots,
        actor_id: actor_id.into(),
        recorded_at: recorded_at.into(),
        hash: String::new(),
        application,
        scientific_qualification: ScientificQualification::not_established(),
    };
    publication.hash = seal(&publication.publication())?;
    publication.verify().map_err(|e| CoreError::invalid(e.to_string()))?;
    Ok(publication)
}

/// Seals a withdrawal act with its justification.
pub fn withdrawal(
    source_id: Uuid,
    justification: &str,
    actor_id: &str,
    recorded_at: &str,
) -> Result<Withdrawal> {
    crate::domain::justification(justification)?;
    let mut act = Withdrawal {
        id: Uuid::new_v4(),
        source_id,
        justification: justification.into(),
        actor_id: actor_id.into(),
        recorded_at: recorded_at.into(),
        hash: String::new(),
    };
    act.hash = seal(&act.body())?;
    Ok(act)
}

/// Explicit source references of the active elements, one hash per version.
pub fn active_references(document: &Document) -> Result<BTreeMap<(Uuid, u32), String>> {
    let Some(configuration) = &document.factor_preparation else {
        return Err(CoreError::invalid("Configure fontes e fatores na amostra canônica."));
    };
    let active: BTreeSet<_> =
        document.sample.iter().filter(|e| !e.excluded).map(|e| e.id.as_str()).collect();
    let mut references = BTreeMap::new();
    for assignment in &configuration.assignments {
        if !document.sample.iter().any(|element| element.id == assignment.element_id) {
            return Err(CoreError::invalid(
                "Ajuste vinculado a elemento ausente da amostra auditada.",
            ));
        }
        if !active.contains(assignment.element_id.as_str()) {
            continue;
        }
        for factor in &assignment.factors {
            let SourceRef { source_id, version, hash } = &factor.source_ref;
            let source = Uuid::parse_str(source_id)
                .map_err(|_| CoreError::invalid("Identidade da fonte inválida."))?;
            if *version == 0 || !source_contract::valid_hash(hash) {
                return Err(CoreError::invalid("Selecione versão e hash explícitos da fonte."));
            }
            if references.insert((source, *version), hash.clone()).is_some_and(|h| h != *hash) {
                return Err(CoreError::invalid(
                    "A mesma versão da fonte possui hashes divergentes.",
                ));
            }
        }
    }
    Ok(references)
}

/// Resolves the referenced publications for a new preparation of `appraisal`: scope, withdrawal,
/// frozen hash and current evidence are checked before anything is compiled.
pub fn resolve(
    appraisal: Uuid,
    references: &BTreeMap<(Uuid, u32), String>,
    record: impl Fn(Uuid) -> Result<Option<SourceRecord>>,
    current_evidence: impl Fn(&SourceVersion) -> Result<Vec<Value>>,
) -> Result<Vec<SourceVersion>> {
    let mut sources = Vec::new();
    for ((id, version), hash) in references {
        let record = record(*id)?
            .ok_or_else(|| CoreError::invalid("Fonte inexistente na biblioteca local."))?;
        if record.scope == Scope::Case && record.appraisal_id != Some(appraisal) {
            return Err(CoreError::invalid(
                "Estudo pertence a outro caso e não constitui fonte da biblioteca.",
            ));
        }
        if record.withdrawn() {
            return Err(CoreError::invalid(
                "Fonte retirada de novo uso; versões históricas continuam reproduzíveis.",
            ));
        }
        let publication = record
            .versions
            .iter()
            .find(|candidate| candidate.version == *version)
            .ok_or_else(|| CoreError::invalid("Versão da fonte inexistente na biblioteca."))?;
        publication.verify().map_err(|e| CoreError::invalid(e.to_string()))?;
        if publication.hash != *hash
            || publication.source_id != id.to_string()
            || publication.scope != record.scope
            || publication.appraisal_id != record.appraisal_id.map(|value| value.to_string())
        {
            return Err(CoreError::invalid(
                "Fonte, versão ou hash diverge da publicação congelada.",
            ));
        }
        if current_evidence(publication)? != publication.evidence_snapshots {
            return Err(CoreError::invalid("Evidência da fonte diverge de sua publicação."));
        }
        sources.push(publication.clone());
    }
    Ok(sources)
}
