//! Explicit, read-only Chauvenet preview over the current homogenization command (F3, #707).
//!
//! The professional names the preview contract and the criterion; nothing is chosen by default.
//! Simulated removals never touch the sample, confirm an exclusion, publish an interval or an
//! adoptable estimate.
use crate::{CoreError, Result, domain::Document, factor_homogenization, factor_preparation};
use aimob_engine::{
    factors::{
        sanitation_preview::{self, CriterionRef},
        source_contract::{Contract, SourceVersion},
    },
    methods::Command,
};
use serde::{Deserialize, Serialize};

/// The explicit selection of the preview: contract and criterion, both named objects.
#[derive(Clone, Debug, Serialize)]
pub struct Selection {
    pub contract: Contract,
    pub criterion: CriterionRef,
}

impl<'de> Deserialize<'de> for Selection {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            contract: Contract,
            criterion: CriterionRef,
        }
        let value = serde_json::Value::deserialize(deserializer)?;
        if !value.is_object() || !value["contract"].is_object() || !value["criterion"].is_object() {
            return Err(serde::de::Error::custom(
                "Seleção, contrato e critério da prévia exigem objetos JSON.",
            ));
        }
        let wire = Wire::deserialize(&value).map_err(serde::de::Error::custom)?;
        Ok(Self { contract: wire.contract, criterion: wire.criterion })
    }
}

/// Compiles the preview over the current homogenization of the canonical preparation.
pub fn prepare(
    document: &Document,
    sources: &[SourceVersion],
    selection: &Selection,
) -> Result<Command> {
    if selection.contract != sanitation_preview::contract()
        || selection.criterion != sanitation_preview::criterion_ref()
    {
        return Err(CoreError::invalid(
            "Escolha o contrato e o critério explícitos da prévia atual.",
        ));
    }
    let mut wire = factor_homogenization::prepare(document, sources)?.into_wire();
    wire["sanitation_preview_contract"] = serde_json::to_value(&selection.contract)?;
    wire["criterion_ref"] = serde_json::to_value(&selection.criterion)?;
    factor_preparation::decode(wire)
}
