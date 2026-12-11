//! Explicit IC80 candidate of the arithmetic mean over the current homogenization (F5, #707).
//!
//! The professional names the contract and the family; nothing is chosen by default. The scope
//! is compiled here only: the current head and every sealed F4 act and receipt of the case. The
//! interval is mathematical evidence; it is not qualified and never becomes an adoption basis.
use crate::{
    CoreError, Result, factor_homogenization, factor_preparation, factor_sample_judgments::Fact,
    models::Appraisal,
};
use aimob_engine::{
    factors::{
        mean_interval::{self, CurrentHead, FactRef, FamilyRef, Scope},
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

/// Compiles the IC80 candidate over the current homogenization of the canonical preparation.
pub fn prepare(
    appraisal: &Appraisal,
    sources: &[SourceVersion],
    facts: &SealedFacts,
    selection: &Selection,
) -> Result<Command> {
    if selection.contract != mean_interval::contract()
        || selection.family_ref != mean_interval::family_ref()
    {
        return Err(CoreError::invalid(
            "Escolha o contrato e a família explícitos do IC80 candidato atual.",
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
        factor_treatment: "not_established".into(),
    };
    wire["mean_interval_contract"] = serde_json::to_value(&selection.contract)?;
    wire["family_ref"] = serde_json::to_value(&selection.family_ref)?;
    wire["scope"] = serde_json::to_value(scope)?;
    factor_preparation::decode(wire)
}
