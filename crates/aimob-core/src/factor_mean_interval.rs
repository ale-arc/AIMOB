//! Explicit IC80 of the arithmetic mean over the current homogenization (F5, #707; #47).
//!
//! The professional names the contract and the family; nothing is chosen by default. The scope
//! is compiled here only: the current head, every sealed F4 act and receipt of the case and the
//! sanitation trajectory they show. The engine qualifies the family only inside the studied
//! scope; outside it the interval stays evidence with its named reason.
use crate::{
    CoreError, Result, domain::Document, factor_homogenization, factor_preparation,
    factor_sample_judgments::Fact, models::Appraisal,
};
use aimob_engine::{
    factors::{
        mean_interval::{
            self, CurrentHead, Exclusion, FactRef, FamilyRef, Sanitation, SanitationReason, Scope,
        },
        source_contract::{Contract, SourceVersion},
    },
    methods::Command,
};
use serde::{Deserialize, Serialize};

/// The explicit selection of the IC80 candidate: contract and family, both named objects.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub contract: Contract,
    pub family_ref: FamilyRef,
}

impl<'de> Deserialize<'de> for Selection {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Wire {
            contract: Contract,
            family_ref: FamilyRef,
        }
        let value = serde_json::Value::deserialize(deserializer)?;
        if !value.is_object() || !value["contract"].is_object() || !value["familyRef"].is_object() {
            return Err(serde::de::Error::custom(
                "Seleção, contrato e família do IC80 exigem objetos JSON.",
            ));
        }
        let wire = Wire::deserialize(&value).map_err(serde::de::Error::custom)?;
        Ok(Self { contract: wire.contract, family_ref: wire.family_ref })
    }
}

/// Sealed F4 facts of the case, in recording order, as the scope references them.
pub struct SealedFacts {
    pub acts: Vec<Fact>,
    pub receipts: Vec<Fact>,
}

fn refs(facts: &[Fact]) -> Vec<FactRef> {
    facts.iter().map(|fact| FactRef { id: fact.id.to_string(), hash: fact.hash.clone() }).collect()
}

const CHAUVENET: &str = "chauvenet-candidate";

/// The sanitation trajectory of the current sample, from the sealed F4 facts of the subject
/// (#47). Only a trajectory of acts confirmed one by one over a Chauvenet preview, with no
/// reintroduction after it and no change of sample or factors since the last confirmation, is
/// inside the studied scope; every other one keeps its named reason. `revision` reads an exact
/// sealed revision of the case.
pub fn sanitation(
    appraisal: &Appraisal,
    facts: &SealedFacts,
    revision: impl Fn(i32) -> Result<Document>,
) -> Result<Sanitation> {
    let document = &appraisal.document;
    let subject = document
        .factor_preparation
        .as_ref()
        .map(|preparation| preparation.subject_id.to_string())
        .ok_or_else(|| CoreError::invalid("Caso sem configuração de fatores."))?;
    let own = |fact: &&Fact| fact.document["subjectId"] == subject.as_str();
    let receipts: Vec<&Fact> = facts.receipts.iter().filter(own).collect();
    let acts: Vec<&Fact> = facts.acts.iter().filter(own).collect();
    let trajectory = receipts
        .iter()
        .rposition(|receipt| matches!(receipt.document["kind"].as_str(), Some("apply_prefix" | "retain_next")));
    let reintroduced: Vec<String> = receipts
        .iter()
        .enumerate()
        .filter(|(index, receipt)| {
            receipt.document["kind"] == "reintroduce" && trajectory.is_none_or(|last| *index > last)
        })
        .flat_map(|(_, receipt)| {
            acts.iter()
                .filter(|act| act.document["receiptId"] == receipt.id.to_string())
                .filter_map(|act| act.document["elementId"].as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .collect();
    let out = |reason, element_ids| Ok(Sanitation::OutOfScope { reason, element_ids });
    if !reintroduced.is_empty() {
        return out(SanitationReason::ReintroductionWithoutNewAnalysis, reintroduced);
    }
    let excluded: Vec<_> = document.sample.iter().filter(|row| row.excluded).collect();
    if excluded.is_empty() {
        return Ok(Sanitation::None);
    }
    let mut exclusions = Vec::new();
    let (mut legacy, mut unconfirmed) = (Vec::new(), Vec::new());
    for row in &excluded {
        let latest = acts.iter().rev().find(|act| act.document["elementId"] == row.id.as_str());
        match latest {
            Some(act)
                if act.document["action"] == "exclude"
                    && act.document["previewRef"]["criterionRef"]["criterionId"] == CHAUVENET =>
            {
                exclusions.push(Exclusion {
                    element_id: row.id.clone(),
                    act_id: act.id.to_string(),
                    act_hash: act.hash.clone(),
                });
            }
            _ if row.sanitation.is_some() => legacy.push(row.id.clone()),
            _ => unconfirmed.push(row.id.clone()),
        }
    }
    if !legacy.is_empty() {
        return out(SanitationReason::LegacyIcCriterion, legacy);
    }
    if !unconfirmed.is_empty() {
        return out(SanitationReason::ExclusionWithoutAct, unconfirmed);
    }
    let last = trajectory
        .map(|index| receipts[index])
        .ok_or_else(|| CoreError::integrity("Exclusão confirmada sem recibo de trajetória."))?;
    let after: i32 = serde_json::from_value(last.document["afterHead"]["revision"].clone())?;
    let confirmed = revision(after)?;
    if serde_json::to_value(&confirmed.sample)? != serde_json::to_value(&document.sample)?
        || serde_json::to_value(&confirmed.factor_preparation)?
            != serde_json::to_value(&document.factor_preparation)?
    {
        let ids = excluded.iter().map(|row| row.id.clone()).collect();
        return out(SanitationReason::StalePreview, ids);
    }
    Ok(Sanitation::ChauvenetConfirmedPrefix { exclusions })
}

/// Compiles the IC80 over the current homogenization of the canonical preparation, with the
/// sanitation the runtime compiled from the sealed facts.
pub fn prepare(
    appraisal: &Appraisal,
    sources: &[SourceVersion],
    facts: &SealedFacts,
    sanitation: Sanitation,
    selection: &Selection,
) -> Result<Command> {
    if selection.contract != mean_interval::contract()
        || selection.family_ref != mean_interval::family_ref()
    {
        return Err(CoreError::invalid(
            "Escolha o contrato e a família explícitos do IC80 atual.",
        ));
    }
    let mut wire = factor_homogenization::prepare(&appraisal.document, sources)?.into_wire();
    let scope = Scope {
        current_head: CurrentHead {
            appraisal_id: appraisal.id.to_string(),
            revision: appraisal.revision,
            document_hash: appraisal.document_hash.clone(),
            canonical_sample_hash: wire["preparation"]["canonicalSampleHash"]
                .as_str()
                .ok_or_else(|| CoreError::invalid("Preparação sem amostra canônica reconhecida."))?
                .to_owned(),
        },
        act_refs: refs(&facts.acts),
        receipt_refs: refs(&facts.receipts),
        factor_treatment: "engine_assessed".into(),
        sanitation: Some(sanitation),
    };
    wire["mean_interval_contract"] = serde_json::to_value(&selection.contract)?;
    wire["family_ref"] = serde_json::to_value(&selection.family_ref)?;
    wire["scope"] = serde_json::to_value(scope)?;
    factor_preparation::decode(wire)
}
