//! Explicit individual draft judgments. A preview is context, never qualification.
use super::{
    sanitation_preview,
    source_contract::{Contract, valid_hash},
};
use crate::{EngineError, canonical::canonical_hash};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub fn contract() -> Contract {
    let protocol: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-sample-judgments/1.0.0.json"
    ))
    .expect("bundled judgment protocol");
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-sample-judgments/schemas-1.0.0.json"
    ))
    .expect("bundled judgment schemas");
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&json!({"protocol":protocol,"schemas":schemas}))
            .expect("finite judgment contract"),
    }
}
fn invalid(reason: &str) -> EngineError {
    EngineError::Domain(reason.into())
}
fn object(value: &Value, fields: &[&str]) -> Result<(), EngineError> {
    let value = value.as_object().ok_or_else(|| invalid("O ato de fatores exige objetos JSON."))?;
    if value.len() != fields.len() || fields.iter().any(|field| !value.contains_key(*field)) {
        return Err(invalid("Campos ausentes ou fora do contrato de atos de fatores."));
    }
    Ok(())
}
fn uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() }
        })
}
fn justification(value: &str) -> Result<(), EngineError> {
    if !(10..=4000).contains(&value.chars().filter(|c| !c.is_whitespace()).count()) {
        return Err(invalid("Cada ato exige justificativa de 10 a 4000 caracteres não brancos."));
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Head {
    pub revision: i32,
    pub document_hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfessionalRef {
    pub credential_id: String,
    pub credential_hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FactRef {
    pub id: String,
    pub hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceRef {
    pub evidence_id: String,
    pub sha256: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewRef {
    pub execution_id: String,
    pub input_hash: String,
    pub snapshot_hash: String,
    pub result_hash: String,
    pub sanitation_preview_contract: Contract,
    pub criterion_ref: sanitation_preview::CriterionRef,
    pub initial_state_hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptRef {
    pub receipt_id: String,
    pub hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cursor {
    pub preview: PreviewRef,
    pub continued_from: Option<ReceiptRef>,
    pub confirmed_prefix_count: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Basis {
    ObservationReview { evidence_refs: Vec<EvidenceRef> },
    QualifiedCriterion { qualification_ref: FactRef },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Decision {
    pub round_index: usize,
    pub element_id: String,
    pub input_state_hash: String,
    pub output_state_hash: String,
    pub basis: Basis,
    pub justification: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PriorExclusion {
    F4Act { act_id: String, hash: String },
    AuditedRevision { revision: i32, document_hash: String },
    AuditedBaseline { revision: i32, document_hash: String },
}
// Flat command closure is checked before these two projections deserialize.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Common {
    pub contract: Contract,
    pub idempotency_key: String,
    pub subject_id: String,
    pub expected_head: Head,
    pub professional: ProfessionalRef,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Kind {
    ApplyPrefix {
        cursor: Cursor,
        decisions: Vec<Decision>,
    },
    RetainNext {
        cursor: Cursor,
        round_index: usize,
        element_id: String,
        input_state_hash: String,
        basis: Basis,
        justification: String,
    },
    Reintroduce {
        element_id: String,
        prior_exclusion: PriorExclusion,
        basis: Basis,
        justification: String,
    },
}
#[derive(Clone, Debug, Serialize)]
pub struct Command {
    #[serde(flatten)]
    pub common: Common,
    #[serde(flatten)]
    pub kind: Kind,
}
fn basis_shape(wire: &Value) -> Result<(), EngineError> {
    match wire["kind"].as_str() {
        Some("observation_review") => {
            object(wire, &["kind", "evidenceRefs"])?;
            for reference in wire["evidenceRefs"]
                .as_array()
                .ok_or_else(|| invalid("Informe referências de evidência em array."))?
            {
                object(reference, &["evidenceId", "sha256"])?;
            }
        }
        Some("qualified_criterion") => {
            object(wire, &["kind", "qualificationRef"])?;
            object(&wire["qualificationRef"], &["id", "hash"])?;
        }
        _ => return Err(invalid("Escolha explicitamente a base individual do ato.")),
    }
    Ok(())
}
fn cursor_shape(wire: &Value) -> Result<(), EngineError> {
    object(wire, &["preview", "continuedFrom", "confirmedPrefixCount"])?;
    object(
        &wire["preview"],
        &[
            "executionId",
            "inputHash",
            "snapshotHash",
            "resultHash",
            "sanitationPreviewContract",
            "criterionRef",
            "initialStateHash",
        ],
    )?;
    object(&wire["preview"]["sanitationPreviewContract"], &["version", "sha256"])?;
    object(
        &wire["preview"]["criterionRef"],
        &["criterionId", "criterionVersion", "criterionHash"],
    )?;
    if !wire["continuedFrom"].is_null() {
        object(&wire["continuedFrom"], &["receiptId", "hash"])?;
    }
    Ok(())
}
impl Command {
    pub fn common(&self) -> &Common {
        &self.common
    }
    pub fn kind(&self) -> &Kind {
        &self.kind
    }
    pub fn cursor(&self) -> Option<&Cursor> {
        match &self.kind {
            Kind::ApplyPrefix { cursor, .. } | Kind::RetainNext { cursor, .. } => Some(cursor),
            Kind::Reintroduce { .. } => None,
        }
    }
    pub fn prior_exclusion(&self) -> Option<&PriorExclusion> {
        match &self.kind {
            Kind::Reintroduce { prior_exclusion, .. } => Some(prior_exclusion),
            _ => None,
        }
    }
    pub fn decode(wire: &Value) -> Result<Self, EngineError> {
        let mut fields =
            vec!["contract", "idempotencyKey", "subjectId", "expectedHead", "professional", "kind"];
        match wire["kind"].as_str() {
            Some("apply_prefix") => fields.extend(["cursor", "decisions"]),
            Some("retain_next") => fields.extend([
                "cursor",
                "roundIndex",
                "elementId",
                "inputStateHash",
                "basis",
                "justification",
            ]),
            Some("reintroduce") => {
                fields.extend(["elementId", "priorExclusion", "basis", "justification"])
            }
            _ => return Err(invalid("Operação de ato de fatores desconhecida.")),
        }
        object(wire, &fields)?;
        object(&wire["contract"], &["version", "sha256"])?;
        object(&wire["expectedHead"], &["revision", "documentHash"])?;
        object(&wire["professional"], &["credentialId", "credentialHash"])?;
        if wire["kind"] == "apply_prefix" {
            cursor_shape(&wire["cursor"])?;
            for decision in wire["decisions"]
                .as_array()
                .ok_or_else(|| invalid("Informe decisões individuais em array."))?
            {
                object(
                    decision,
                    &[
                        "roundIndex",
                        "elementId",
                        "inputStateHash",
                        "outputStateHash",
                        "basis",
                        "justification",
                    ],
                )?;
                basis_shape(&decision["basis"])?;
            }
        } else {
            basis_shape(&wire["basis"])?;
            if wire["kind"] == "retain_next" {
                cursor_shape(&wire["cursor"])?;
            } else {
                let prior = &wire["priorExclusion"];
                match prior["kind"].as_str() {
                    Some("f4_act") => object(prior, &["kind", "actId", "hash"])?,
                    Some("audited_revision" | "audited_baseline") => {
                        object(prior, &["kind", "revision", "documentHash"])?
                    }
                    _ => return Err(invalid("Identifique a exclusão anterior exata.")),
                }
            }
        }
        let command = Self { common: Common::deserialize(wire)?, kind: Kind::deserialize(wire)? };
        command.validate()?;
        Ok(command)
    }
    pub fn validate(&self) -> Result<(), EngineError> {
        let common = &self.common;
        if common.contract != contract()
            || !uuid(&common.idempotency_key)
            || !uuid(&common.subject_id)
            || !uuid(&common.professional.credential_id)
            || !valid_hash(&common.professional.credential_hash)
            || common.expected_head.revision < 1
            || !valid_hash(&common.expected_head.document_hash)
        {
            return Err(invalid("Contrato, identidade ou head de atos de fatores inválido."));
        }
        match &self.kind {
            Kind::ApplyPrefix { cursor, decisions } => {
                validate_cursor(cursor)?;
                if decisions.is_empty() || decisions.len() > 64 {
                    return Err(invalid(
                        "Confirme um prefixo não vazio de até 64 atos individuais.",
                    ));
                }
                for decision in decisions {
                    validate_decision(
                        decision.round_index,
                        &decision.element_id,
                        &decision.input_state_hash,
                        &decision.basis,
                        &decision.justification,
                    )?;
                    if !valid_hash(&decision.output_state_hash) {
                        return Err(invalid("Estado resultante individual sem hash válido."));
                    }
                }
            }
            Kind::RetainNext {
                cursor,
                round_index,
                element_id,
                input_state_hash,
                basis,
                justification,
            } => {
                validate_cursor(cursor)?;
                validate_decision(
                    *round_index,
                    element_id,
                    input_state_hash,
                    basis,
                    justification,
                )?;
            }
            Kind::Reintroduce { element_id, prior_exclusion, basis, justification: reason } => {
                if element_id.trim().is_empty() {
                    return Err(invalid("Identifique o elemento da reintrodução."));
                }
                validate_basis(basis)?;
                justification(reason)?;
                match prior_exclusion {
                    PriorExclusion::F4Act { act_id, hash } if uuid(act_id) && valid_hash(hash) => {}
                    PriorExclusion::AuditedRevision { revision, document_hash }
                        if *revision >= 2 && valid_hash(document_hash) => {}
                    PriorExclusion::AuditedBaseline { revision: 1, document_hash }
                        if valid_hash(document_hash) => {}
                    _ => return Err(invalid("Referência de exclusão anterior inválida.")),
                }
            }
        }
        Ok(())
    }
}
fn validate_cursor(cursor: &Cursor) -> Result<(), EngineError> {
    let preview = &cursor.preview;
    if !uuid(&preview.execution_id)
        || ![
            &preview.input_hash,
            &preview.snapshot_hash,
            &preview.result_hash,
            &preview.initial_state_hash,
        ]
        .into_iter()
        .all(|hash| valid_hash(hash))
        || preview.sanitation_preview_contract != sanitation_preview::contract()
        || preview.criterion_ref != sanitation_preview::criterion_ref()
        || cursor.confirmed_prefix_count > 64
        || cursor
            .continued_from
            .as_ref()
            .is_some_and(|r| !uuid(&r.receipt_id) || !valid_hash(&r.hash))
    {
        return Err(invalid("Referência exata da prévia ou do recibo de continuação inválida."));
    }
    Ok(())
}
fn validate_basis(basis: &Basis) -> Result<(), EngineError> {
    let Basis::ObservationReview { evidence_refs } = basis else {
        return Err(invalid(
            "Critério qualificado indisponível: Chauvenet candidato não possui qualificação estabelecida.",
        ));
    };
    let mut ids = BTreeSet::new();
    if evidence_refs
        .iter()
        .any(|r| !uuid(&r.evidence_id) || !valid_hash(&r.sha256) || !ids.insert(&r.evidence_id))
    {
        return Err(invalid("Referências de evidência individual inválidas ou duplicadas."));
    }
    Ok(())
}
fn validate_decision(
    index: usize,
    id: &str,
    hash: &str,
    basis: &Basis,
    reason: &str,
) -> Result<(), EngineError> {
    if !(1..=64).contains(&index) || id.trim().is_empty() || !valid_hash(hash) {
        return Err(invalid("Identidade ou estado anterior da rodada inválido."));
    }
    validate_basis(basis)?;
    justification(reason)
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Exclude,
    Retain,
    Reintroduce,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CursorState {
    Open,
    Closed,
}
/// Facts from the runtime receipt owner; never deserialized from a client command.
#[derive(Debug)]
pub struct ConfirmedPrefixFacts {
    pub receipt_id: String,
    pub receipt_hash: String,
    pub subject_id: String,
    pub preview: PreviewRef,
    pub prefix_before: usize,
    pub prefix_after: usize,
    pub trajectory_state_hash: String,
    pub cursor_state: CursorState,
    pub after_head: Head,
    pub act_refs: Vec<FactRef>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundEvidence<'a> {
    pub index: usize,
    pub candidate: &'a Value,
    pub mean: Option<f64>,
    pub sample_standard_deviation: Option<f64>,
    pub critical_z: Option<f64>,
    pub z: Option<f64>,
    pub expected_count: &'a Value,
    pub input_state_hash: &'a str,
    pub simulated_output_state_hash: &'a str,
    pub preview_decision: &'a str,
}
#[derive(Debug, Serialize)]
pub struct Evidence<'a> {
    pub observation: &'a Value,
    pub round: Option<RoundEvidence<'a>>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedAct<'a> {
    pub action: Action,
    pub element_id: &'a str,
    pub justification: &'a str,
    pub basis: &'a Basis,
    pub input_state_hash: Option<&'a str>,
    pub output_state_hash: Option<&'a str>,
    pub evidence: Evidence<'a>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan<'a> {
    pub acts: Vec<PlannedAct<'a>>,
    pub prefix_before: Option<usize>,
    pub prefix_after: Option<usize>,
    pub input_state_hash: Option<&'a str>,
    pub output_state_hash: Option<&'a str>,
    pub cursor_state: CursorState,
}
fn string<'a>(wire: &'a Value, field: &str) -> Result<&'a str, EngineError> {
    wire[field].as_str().ok_or_else(|| invalid("Evidência reconhecida de fatores incompleta."))
}
pub(crate) fn admit_prefix<'a>(
    wire: &'a Value,
    command: &'a Command,
    continuation: Option<&ConfirmedPrefixFacts>,
) -> Result<Plan<'a>, EngineError> {
    command.validate()?;
    let (cursor, count) = match &command.kind {
        Kind::ApplyPrefix { cursor, decisions } => (cursor, decisions.len()),
        Kind::RetainNext { cursor, .. } => (cursor, 1),
        _ => {
            return Err(invalid(
                "Reintrodução exige exame da observação atual, não uma rodada F3.",
            ));
        }
    };
    if string(wire, "subject_property_id")? != command.common.subject_id
        || string(wire, "input_hash")? != cursor.preview.input_hash
        || wire["sanitation_preview_contract"]
            != serde_json::to_value(&cursor.preview.sanitation_preview_contract)?
        || wire["criterion_ref"] != serde_json::to_value(&cursor.preview.criterion_ref)?
        || string(&wire["preview"], "initialStateHash")? != cursor.preview.initial_state_hash
    {
        return Err(invalid("Prévia, avaliando ou estado de origem diverge do ato."));
    }
    let rounds = wire["preview"]["rounds"]
        .as_array()
        .ok_or_else(|| invalid("Trajetória reconhecida ausente."))?;
    let start = cursor.confirmed_prefix_count;
    let input_hash = if start == 0 {
        string(&wire["preview"], "initialStateHash")?
    } else {
        string(
            rounds
                .get(start - 1)
                .ok_or_else(|| invalid("Prefixo confirmado excede a trajetória."))?,
            "outputStateHash",
        )?
    };
    match (&cursor.continued_from, continuation) {
        (None, None) if start == 0 => {}
        (Some(reference), Some(facts)) => {
            let mut ids = BTreeSet::new();
            if reference.receipt_id != facts.receipt_id
                || reference.hash != facts.receipt_hash
                || facts.subject_id != command.common.subject_id
                || facts.preview != cursor.preview
                || facts.prefix_after != start
                || facts.prefix_before >= facts.prefix_after
                || facts.act_refs.len() != facts.prefix_after - facts.prefix_before
                || facts
                    .act_refs
                    .iter()
                    .any(|r| !uuid(&r.id) || !valid_hash(&r.hash) || !ids.insert(&r.id))
                || facts.trajectory_state_hash != input_hash
                || facts.cursor_state != CursorState::Open
                || facts.after_head != command.common.expected_head
            {
                return Err(invalid(
                    "Recibo, head ou prefixo de continuação divergente ou fechado.",
                ));
            }
        }
        _ => {
            return Err(invalid(
                "Continuação exige recibo reconhecido exato; prefixo inicial começa em zero.",
            ));
        }
    }
    let selected = rounds
        .get(start..start + count)
        .ok_or_else(|| invalid("Prefixo solicitado excede as rodadas publicadas."))?;
    let mut acts = Vec::with_capacity(count);
    let mut state_hash = input_hash;
    for (offset, round) in selected.iter().enumerate() {
        if round["decision"] != "remove_simulated" || string(round, "inputStateHash")? != state_hash
        {
            return Err(invalid(
                "Ato depende de rodada sem retirada simulada ou estado encadeado divergente.",
            ));
        }
        let id = string(&round["candidate"], "elementId")?;
        let expected_index = start + offset + 1;
        let simulated_output = string(round, "outputStateHash")?;
        let (action, basis, reason, output_hash) = match &command.kind {
            Kind::ApplyPrefix { decisions, .. } => {
                let d = &decisions[offset];
                if d.round_index != expected_index
                    || d.element_id != id
                    || d.input_state_hash != state_hash
                    || d.output_state_hash != simulated_output
                {
                    return Err(invalid(
                        "Confirme somente o prefixo consecutivo exato da trajetória.",
                    ));
                }
                (Action::Exclude, &d.basis, d.justification.as_str(), simulated_output)
            }
            Kind::RetainNext {
                round_index,
                element_id,
                input_state_hash,
                basis,
                justification,
                ..
            } => {
                if *round_index != expected_index
                    || element_id != id
                    || input_state_hash != state_hash
                {
                    return Err(invalid(
                        "Manutenção deve examinar exatamente o próximo candidato.",
                    ));
                }
                (Action::Retain, basis, justification.as_str(), state_hash)
            }
            _ => unreachable!(),
        };
        let observation = wire["preparation"]["elements"]
            .as_array()
            .and_then(|rows| rows.iter().find(|e| e["id"] == id))
            .ok_or_else(|| invalid("Observação auditada do candidato ausente."))?;
        if observation["excluded"] != false
            || (action == Action::Exclude
                && observation["justification"]
                    .as_str()
                    .is_some_and(|previous| previous.trim() == reason.trim()))
        {
            return Err(invalid(
                "Exclusão exige observação ativa e nova justificativa individual.",
            ));
        }
        acts.push(PlannedAct {
            action,
            element_id: id,
            justification: reason,
            basis,
            input_state_hash: Some(state_hash),
            output_state_hash: Some(output_hash),
            evidence: Evidence {
                observation,
                round: Some(RoundEvidence {
                    index: expected_index,
                    candidate: &round["candidate"],
                    mean: round["mean"].as_f64(),
                    sample_standard_deviation: round["sampleStandardDeviation"].as_f64(),
                    critical_z: round["criticalZ"].as_f64(),
                    z: round["z"].as_f64(),
                    expected_count: &round["expectedCount"],
                    input_state_hash: state_hash,
                    simulated_output_state_hash: simulated_output,
                    preview_decision: "remove_simulated",
                }),
            },
        });
        state_hash = output_hash;
    }
    let retained = matches!(command.kind, Kind::RetainNext { .. });
    let after = if retained { start } else { start + count };
    let open = !retained && rounds.get(after).is_some_and(|r| r["decision"] == "remove_simulated");
    Ok(Plan {
        acts,
        prefix_before: Some(start),
        prefix_after: Some(after),
        input_state_hash: Some(input_hash),
        output_state_hash: Some(state_hash),
        cursor_state: if open { CursorState::Open } else { CursorState::Closed },
    })
}

pub struct CurrentObservationFacts<'a> {
    pub element_id: &'a str,
    pub excluded: bool,
    pub justification: &'a str,
    pub observation: &'a Value,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriorExclusionState {
    LatestExclude,
    InitialExcludedBaseline,
    Superseded,
}
pub struct PriorExclusionFacts<'a> {
    pub reference: &'a PriorExclusion,
    pub element_id: &'a str,
    pub state: PriorExclusionState,
}
pub fn admit_reintroduction<'a>(
    command: &'a Command,
    current: &'a CurrentObservationFacts<'a>,
    prior: &PriorExclusionFacts<'_>,
) -> Result<Plan<'a>, EngineError> {
    command.validate()?;
    let Kind::Reintroduce { element_id, prior_exclusion, basis, justification } = &command.kind
    else {
        return Err(invalid("Exame de reintrodução exige comando próprio."));
    };
    let causal = matches!(
        (prior_exclusion, prior.state),
        (PriorExclusion::AuditedBaseline { .. }, PriorExclusionState::InitialExcludedBaseline)
            | (
                PriorExclusion::F4Act { .. } | PriorExclusion::AuditedRevision { .. },
                PriorExclusionState::LatestExclude
            )
    );
    if !current.excluded
        || current.element_id != element_id
        || current.observation["id"] != element_id.as_str()
        || current.observation["excluded"] != true
        || current.observation["justification"] != current.justification
        || prior.element_id != element_id
        || prior.reference != prior_exclusion
        || !causal
        || current.justification.trim() == justification.trim()
    {
        return Err(invalid(
            "Reintrodução exige exclusão atual causal e nova justificativa individual.",
        ));
    }
    Ok(Plan {
        acts: vec![PlannedAct {
            action: Action::Reintroduce,
            element_id,
            justification,
            basis,
            input_state_hash: None,
            output_state_hash: None,
            evidence: Evidence { observation: current.observation, round: None },
        }],
        prefix_before: None,
        prefix_after: None,
        input_state_hash: None,
        output_state_hash: None,
        cursor_state: CursorState::Closed,
    })
}
