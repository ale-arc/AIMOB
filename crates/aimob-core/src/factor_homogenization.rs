//! Explicit homogenization command over the canonical source preparation (F2, #707).
//!
//! Limited additive arithmetic and descriptive effect analysis: it never qualifies the source,
//! the procedure or an adoption. Prices and attributes still come from the audited sample.
use crate::{Result, domain::Document, factor_preparation};
use aimob_engine::{
    factors::{homogenization, source_contract::SourceVersion},
    methods::Command,
};
use std::collections::BTreeMap;

/// Compiles the homogenization command under the current contract only; executions sealed under
/// an earlier contract keep their own reading.
pub fn prepare(document: &Document, sources: &[SourceVersion]) -> Result<Command> {
    let mut wire = factor_preparation::prepare_for_homogenization(document, sources)?;
    let attribute_units: BTreeMap<_, _> = std::iter::once(&document.dependent)
        .chain(&document.variables)
        .filter(|variable| variable.representation != "text")
        .map(|variable| (variable.key.clone(), variable.unit.clone()))
        .collect();
    let text_keys: Vec<_> = document
        .variables
        .iter()
        .filter(|variable| variable.representation == "text")
        .map(|variable| variable.key.clone())
        .collect();
    wire["homogenization_contract"] = serde_json::to_value(homogenization::contract())?;
    wire["attribute_units"] = serde_json::to_value(attribute_units)?;
    wire["text_keys"] = serde_json::to_value(text_keys)?;
    factor_preparation::decode(wire)
}
