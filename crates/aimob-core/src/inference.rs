//! Inference scope of the fixed regression: the sealed contract and statistical policy the
//! engine consumes, the declared selection provenance and serial scope, and the same-sample
//! selection history that a later declaration cannot erase.

use crate::{CoreError, Result, domain::Document};
use aimob_engine::linear::{
    RegressionRequest, diagnostics,
    inference_scope::{self, Configuration, SelectionDeclaration},
    least_squares, lognormal_interval, policy, regression, retransformation, review_requirements,
    sanitation, support,
};
use serde_json::Value;
use std::collections::BTreeSet;

/// Validates the professional declaration stored in the appraisal document.
pub fn validate(configuration: &Configuration) -> Result<()> {
    configuration.selection.validate().map_err(CoreError::invalid)
}

/// Binds the inference contract, the reference policy, the declared serial scope and the
/// selection provenance to a compiled regression payload.
///
/// `known_same_sample_selection` records material choices already made on this sample
/// (sanitation exclusions or a model search over the same elements); it is never cleared
/// by a subsequent declaration of a pre-specified model.
pub fn bind(
    document: &Document,
    payload: &mut Value,
    known_same_sample_selection: bool,
) -> Result<()> {
    payload["inference_contract"] = serde_json::to_value(inference_scope::contract())?;
    payload["diagnostics_contract"] = serde_json::to_value(diagnostics::contract())?;
    payload["policy_document"] = policy::reference_document();
    payload["support_contract"] = serde_json::to_value(support::contract())?;
    payload["sanitation_contract"] = serde_json::to_value(sanitation::contract())?;
    bind_retransformation(document, payload)?;
    let configuration = document.inference_scope.as_ref();
    if let Some(serial) = configuration.and_then(|scope| scope.serial.as_ref()) {
        payload["serial_scope"] = serde_json::to_value(serial)?;
    }
    let declaration: SelectionDeclaration =
        configuration.map(|scope| scope.selection.clone()).unwrap_or_default();
    let request: RegressionRequest = serde_json::from_value(payload.clone())?;
    let known = known_same_sample_selection || document.sample.iter().any(|row| row.excluded);
    let provenance =
        inference_scope::provenance(&request, declaration, known).map_err(CoreError::invalid)?;
    payload["selection_provenance"] = serde_json::to_value(provenance)?;
    let bound: RegressionRequest = serde_json::from_value(payload.clone())?;
    inference_scope::admit(&bound).map_err(CoreError::invalid)?;
    diagnostics::admit(&bound).map_err(CoreError::invalid)?;
    regression::validate_contracts(&bound).map_err(CoreError::invalid)?;
    Ok(())
}

/// Every new regression fits under the numerical contract and declares its estimator of Y;
/// the lognormal mean also carries its conservative interval leaf.
fn bind_retransformation(document: &Document, payload: &mut Value) -> Result<()> {
    payload["numerical_contract"] = serde_json::to_value(least_squares::numerical_contract())?;
    payload["retransformation_contract"] = serde_json::to_value(retransformation::contract())?;
    payload["review_contract"] = serde_json::to_value(review_requirements::contract())?;
    let configuration =
        document.retransformation.clone().unwrap_or(retransformation::Configuration {
            method: retransformation::Method::InverseFunction,
            assumptions: None,
        });
    payload["retransformation_method"] = serde_json::json!(configuration.method.key());
    if let Some(assumptions) = &configuration.assumptions {
        payload["retransformation_assumptions"] = serde_json::to_value(assumptions)?;
    }
    if configuration.method == retransformation::Method::LognormalMean {
        payload["lognormal_interval_contract"] =
            serde_json::to_value(lognormal_interval::contract())?;
    }
    Ok(())
}

/// Whether a prior model search explored this same sample: the same dependent variable and
/// at least one shared market element. Mutable metadata and later declarations do not matter.
pub fn searched_same_sample<'a>(
    document: &Document,
    searched_documents: impl IntoIterator<Item = &'a Value>,
) -> bool {
    let current: BTreeSet<&str> = document.sample.iter().map(|row| row.id.as_str()).collect();
    searched_documents.into_iter().any(|prior| {
        prior["dependent"]["key"].as_str() == Some(document.dependent.key.as_str())
            && prior["sample"].as_array().is_some_and(|rows| {
                rows.iter().filter_map(|row| row["id"].as_str()).any(|id| current.contains(id))
            })
    })
}
