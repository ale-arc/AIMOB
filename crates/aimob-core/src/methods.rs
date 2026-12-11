//! Application compilation and hash-verified recognition for the three active calculation methods.

use crate::{
    CoreError, Result,
    domain::Document,
    variables::{expected_signs, materialize},
};
use aimob_engine::methods::{Command, Method, RecognizedResult};
use serde_json::{Value, json};

/// Embedded canonical normative profile for NBR 14653-2 urban appraisals.
pub const URBAN_NORMATIVE_PROFILE_JSON: &str =
    include_str!("../../../normative/profiles/NBR14653-2-2011.v5.json");

/// Embedded canonical normative profile for NBR 14653-1 (general rules, report minimum content),
/// inherited by every NBR 14653-2 profile and verified against the same official manifest.
pub const GENERAL_NORMATIVE_PROFILE_JSON: &str =
    include_str!("../../../normative/profiles/NBR14653-1-2019.v1.json");

/// Verifies the stored wire value against `result_hash` before interpreting method-specific fields.
pub fn recognize(method: &str, wire: Value, result_hash: Option<&str>) -> Result<RecognizedResult> {
    crate::sealed_read::confer_result(&wire, result_hash)?;
    let kind = Method::try_from(method).map_err(|error| CoreError::invalid(error.to_string()))?;
    RecognizedResult::decode(kind, wire).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Validates and compiles a self-contained engine command from a confirmed appraisal document.
pub fn prepare(document: &Document, method: Method) -> Result<Command> {
    prepare_with_history(document, method, false)
}

/// Compiles a command recording whether a model search already explored this sample, so the
/// regression's selection provenance preserves that history (see [`crate::inference`]).
pub fn prepare_with_history(
    document: &Document,
    method: Method,
    searched_same_sample: bool,
) -> Result<Command> {
    document.validate()?;
    if document.subjects.is_empty() {
        return Err(CoreError::invalid("Cadastre ao menos um avaliando."));
    }
    crate::variables::conversion_requirements(document)?;
    match method {
        Method::Factors => prepare_factors(document, method),
        Method::Regression => prepare_linear(document, method, false, searched_same_sample),
        Method::ModelSearch => prepare_linear(document, method, true, searched_same_sample),
    }
}

fn prepare_factors(document: &Document, kind: Method) -> Result<Command> {
    let payload = document
        .factors
        .clone()
        .ok_or_else(|| CoreError::invalid("Configure o tratamento por fatores."))?;
    let request: aimob_engine::factors::FactorTreatmentRequest =
        serde_json::from_value(payload.clone())?;
    if !request
        .subject
        .identifier
        .as_deref()
        .is_some_and(|id| document.subjects.iter().any(|subject| subject.id.to_string() == id))
    {
        return Err(CoreError::invalid(
            "O tratamento por fatores deve identificar um avaliando deste caso.",
        ));
    }
    aimob_engine::factors::validate_request(&request)
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    Command::decode(kind, payload).map_err(|error| CoreError::invalid(error.to_string()))
}

fn prepare_linear(
    document: &Document,
    kind: Method,
    is_model_search: bool,
    searched_same_sample: bool,
) -> Result<Command> {
    if document.independent_variables.is_empty() {
        return Err(CoreError::invalid("Selecione ao menos uma regressora."));
    }
    let active: Vec<_> = document.sample.iter().filter(|record| !record.excluded).collect();
    if active.len() < 4 || active.len() <= document.independent_variables.len() + 1 {
        return Err(CoreError::invalid("Amostra insuficiente para os parâmetros selecionados."));
    }
    // Derived columns (binary coding, interactions) are computed here, never typed.
    let rows: Vec<_> = active
        .iter()
        .map(|record| materialize(document, &record.values, &record.text_values))
        .collect();
    let projections: Vec<_> = document
        .subjects
        .iter()
        .map(|subject| materialize(document, &subject.values, &subject.text_values))
        .collect();
    for key in std::iter::once(&document.dependent.key).chain(&document.independent_variables) {
        if rows.iter().any(|row| !row.contains_key(key)) {
            return Err(CoreError::invalid(format!(
                "A amostra não possui todos os valores de {key}."
            )));
        }
    }
    for values in &projections {
        if document.independent_variables.iter().any(|key| !values.contains_key(key)) {
            return Err(CoreError::invalid("Preencha os valores de cada avaliando."));
        }
    }
    let variable_definitions: Vec<_> = document
        .variables
        .iter()
        .filter(|v| v.representation != "text")
        .map(|v| {
            let mut definition = json!({
                "key": v.key,
                "label": v.label,
                "unit": v.unit,
                "representation": v.representation
            });
            // Semântica declarada para o suporte multivariado (#676): estados e origem binária.
            if let Some(scale) = &v.scale {
                definition["scale"] = json!({"codes": scale.codes});
            }
            if let Some(derivation) = &v.derivation {
                definition["derivation"] = json!(derivation);
            }
            definition
        })
        .collect();
    let mut payload = json!({
        "rows": rows,
        "element_ids": active.iter().map(|record| &record.id).collect::<Vec<_>>(),
        "dependent_variable": document.dependent.key,
        "dependent_transformation": document.dependent_transformation,
        "independent_variables": document.independent_variables,
        "transformations": document.transformations,
        "confidence_level": document.confidence_level,
        "projection": projections[0],
        "projections": document.subjects.iter().zip(&projections).map(|(s, values)| json!({
            "subject_property_id": s.id,
            "designation": s.designation,
            "values": values
        })).collect::<Vec<_>>(),
        "variable_definitions": variable_definitions,
        "dependent_variable_definition": {
            "key": document.dependent.key,
            "label": document.dependent.label,
            "unit": document.dependent.unit
        },
        "profile_document": serde_json::from_str::<Value>(URBAN_NORMATIVE_PROFILE_JSON)?
    });
    if is_model_search {
        crate::model_search::compile(document, &mut payload);
        let signs = expected_signs(document);
        if !signs.is_empty() {
            payload["expected_signs"] = json!(signs);
        }
    } else {
        crate::inference::bind(document, &mut payload, searched_same_sample)?;
    }
    Command::decode(kind, payload).map_err(|error| CoreError::invalid(error.to_string()))
}
