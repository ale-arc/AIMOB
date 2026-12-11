//! Variable registry rules: metadata, text variables, derived columns (binary coding and
//! interactions), groupings and the unit/total conversion of the dependent variable.
//!
//! Derived values are computed here and only here; the interface declares, the core derives.

use crate::models::{ExecutionMethod, ExecutionStatus};
use crate::{
    CoreError, Execution, Result,
    domain::{Document, Subject, Variable, justification},
};
use aimob_engine::linear::model_search::original_scale_sign;
use aimob_engine::linear::search_table::original_scale_sign as original_scale_sign_over;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// Accepted variable representations. `text` identifies data and never enters the model.
pub const REPRESENTATIONS: [&str; 6] =
    ["quantitative", "dichotomous", "proxy", "allocated_code", "adjusted_code", "text"];

const TEXT_LIMIT: usize = 4000;
const TEXT_VALUE_LIMIT: usize = 500;
const MAX_DECIMALS: u8 = 10;

/// How a variable's values are produced from other variables of the same record.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Derivation {
    /// Binary coding: 1 when the source variable equals `category`, 0 otherwise.
    Indicator { source: String, category: String },
    /// Declared interaction: product of two variables.
    Product { factors: Vec<String> },
}

fn find<'a>(document: &'a Document, key: &str) -> Option<&'a Variable> {
    document.variables.iter().find(|v| v.key == key)
}

fn too_long(value: &str) -> bool {
    value.chars().count() > TEXT_LIMIT
}

/// Validates metadata, derivations, groupings, Y category, base and text values.
pub fn validate(document: &Document) -> Result<()> {
    let dependent = &document.dependent;
    if dependent.representation == "text" || dependent.derivation.is_some() {
        return Err(CoreError::invalid("A variável explicada deve ser numérica e lançada."));
    }
    for variable in std::iter::once(dependent).chain(&document.variables) {
        validate_metadata(variable)?;
    }
    for variable in &document.variables {
        if variable.representation == "text"
            && document.independent_variables.contains(&variable.key)
        {
            return Err(CoreError::invalid(format!(
                "{} é variável de texto e não pode ser regressora.",
                variable.label
            )));
        }
        if let Some(derivation) = &variable.derivation {
            validate_derivation(document, variable, derivation)?;
        }
    }
    validate_groupings(document)?;
    if document.dependent_category.as_deref().is_some_and(|c| !["total", "unit"].contains(&c)) {
        return Err(CoreError::invalid("Categoria da variável explicada inválida."));
    }
    if let Some(base) = &document.base_variable
        && find(document, base).is_none()
    {
        return Err(CoreError::invalid(format!("Variável-base não declarada: {base}")));
    }
    if !document.interaction_verification.trim().is_empty() {
        justification(&document.interaction_verification)?;
    }
    let text_maps = document
        .subjects
        .iter()
        .map(|s| &s.text_values)
        .chain(document.sample.iter().map(|c| &c.text_values));
    for map in text_maps {
        for (key, value) in map {
            if find(document, key).is_none_or(|v| v.representation != "text") {
                return Err(CoreError::invalid(format!(
                    "Valor de texto para variável que não é de texto: {key}"
                )));
            }
            if value.chars().count() > TEXT_VALUE_LIMIT {
                return Err(CoreError::invalid(format!(
                    "Texto de {key} excede {TEXT_VALUE_LIMIT} caracteres."
                )));
            }
        }
    }
    Ok(())
}

fn validate_metadata(variable: &Variable) -> Result<()> {
    if too_long(&variable.description) || too_long(&variable.sign_justification) {
        return Err(CoreError::invalid(format!(
            "Descrição ou justificativa de {} excede {TEXT_LIMIT} caracteres.",
            variable.label
        )));
    }
    if variable.distribution.as_deref().is_some_and(|d| !["discrete", "continuous"].contains(&d)) {
        return Err(CoreError::invalid("Distribuição deve ser discreta ou contínua."));
    }
    if variable.decimals.is_some_and(|d| d > MAX_DECIMALS) {
        return Err(CoreError::invalid(format!(
            "Casas decimais de exibição vão de 0 a {MAX_DECIMALS}."
        )));
    }
    if variable
        .expected_sign
        .as_deref()
        .is_some_and(|s| !["positive", "negative", "indeterminate"].contains(&s))
    {
        return Err(CoreError::invalid("Sinal esperado inválido."));
    }
    Ok(())
}

fn validate_derivation(
    document: &Document,
    variable: &Variable,
    derivation: &Derivation,
) -> Result<()> {
    let invalid = |reason: &str| Err(CoreError::invalid(format!("{}: {reason}", variable.label)));
    match derivation {
        Derivation::Indicator { source, category } => {
            let Some(origin) = find(document, source) else {
                return invalid("variável de origem da codificação binária não declarada.");
            };
            if variable.representation != "dichotomous"
                || origin.derivation.is_some()
                || !["text", "allocated_code", "adjusted_code"]
                    .contains(&origin.representation.as_str())
                || category.trim().is_empty()
            {
                return invalid(
                    "a codificação binária deriva uma dicotômica de uma categoria de variável de texto ou de código.",
                );
            }
        }
        Derivation::Product { factors } => {
            let distinct: BTreeSet<_> = factors.iter().collect();
            let valid = factors.len() == 2
                && distinct.len() == 2
                && factors.iter().all(|key| {
                    find(document, key).is_some_and(|factor| {
                        factor.representation != "text"
                            && !matches!(factor.derivation, Some(Derivation::Product { .. }))
                    })
                });
            if variable.representation != "quantitative" || !valid {
                return invalid(
                    "a interação é o produto de duas variáveis numéricas distintas já declaradas.",
                );
            }
        }
    }
    Ok(())
}

fn validate_groupings(document: &Document) -> Result<()> {
    let mut keys = BTreeSet::new();
    let mut grouped = BTreeSet::new();
    for grouping in &document.groupings {
        let members_valid = !grouping.members.is_empty()
            && grouping.members.iter().all(|key| {
                grouped.insert(key.as_str())
                    && find(document, key).is_some_and(|v| v.representation == "dichotomous")
            });
        if grouping.key.trim().is_empty()
            || grouping.label.trim().is_empty()
            || !keys.insert(grouping.key.as_str())
            || !members_valid
            || grouping.source.as_deref().is_some_and(|s| find(document, s).is_none())
            || grouping.reference.as_deref().is_some_and(|r| r.trim().is_empty())
        {
            return Err(CoreError::invalid(format!(
                "Agrupamento inválido: {}. Cada agrupamento reúne dicotômicas declaradas, \
                 e cada dicotômica pertence a um agrupamento só.",
                grouping.label
            )));
        }
    }
    Ok(())
}

fn indicator(
    document: &Document,
    source: &str,
    category: &str,
    values: &BTreeMap<String, f64>,
    text: &BTreeMap<String, String>,
) -> Option<f64> {
    let hit = if find(document, source)?.representation == "text" {
        text.get(source)?.trim() == category.trim()
    } else {
        category.trim().parse::<f64>().ok() == Some(*values.get(source)?)
    };
    Some(if hit { 1.0 } else { 0.0 })
}

/// Numeric values of a record including derived columns. A derived column is absent when any of
/// its sources is absent, so the usual completeness checks name it.
pub fn materialize(
    document: &Document,
    values: &BTreeMap<String, f64>,
    text: &BTreeMap<String, String>,
) -> BTreeMap<String, f64> {
    let mut row = values.clone();
    for variable in &document.variables {
        if let Some(Derivation::Indicator { source, category }) = &variable.derivation
            && let Some(value) = indicator(document, source, category, values, text)
        {
            row.insert(variable.key.clone(), value);
        }
    }
    for variable in &document.variables {
        if let Some(Derivation::Product { factors }) = &variable.derivation
            && let [a, b] = factors.as_slice()
            && let (Some(x), Some(y)) = (row.get(a), row.get(b))
        {
            row.insert(variable.key.clone(), x * y);
        }
    }
    row
}

/// Whether the record lacks a recorded or derived value for any analyzed variable among `keys`.
/// Text variables identify data and are not analyzed, so they never count as missing.
pub fn lacks_analyzed_value<'a>(
    document: &Document,
    keys: impl IntoIterator<Item = &'a String>,
    values: &BTreeMap<String, f64>,
    text: &BTreeMap<String, String>,
) -> bool {
    let row = materialize(document, values, text);
    keys.into_iter().any(|key| {
        find(document, key).is_none_or(|v| v.representation != "text") && !row.contains_key(key)
    })
}

/// Derived columns frozen with an execution snapshot; `None` when the document declares none.
pub fn derived_columns(document: &Document) -> Option<Value> {
    let derived: Vec<_> =
        document.variables.iter().filter(|v| v.derivation.is_some()).map(|v| &v.key).collect();
    if derived.is_empty() {
        return None;
    }
    let only_derived = |values: &BTreeMap<String, f64>, text: &BTreeMap<String, String>| {
        materialize(document, values, text)
            .into_iter()
            .filter(|(key, _)| derived.contains(&key))
            .collect::<BTreeMap<_, _>>()
    };
    Some(json!({
        "sample": document.sample.iter().map(|c| (c.id.clone(), only_derived(&c.values, &c.text_values))).collect::<BTreeMap<_, _>>(),
        "subjects": document.subjects.iter().map(|s| (s.id.to_string(), only_derived(&s.values, &s.text_values))).collect::<BTreeMap<_, _>>(),
    }))
}

/// Signs declared as part of the research plan, in the engine's `expected_signs` vocabulary.
pub fn expected_signs(document: &Document) -> BTreeMap<String, String> {
    document
        .independent_variables
        .iter()
        .filter_map(|key| {
            let sign = find(document, key)?.expected_sign.as_deref()?;
            matches!(sign, "positive" | "negative").then(|| (key.clone(), sign.to_string()))
        })
        .collect()
}

/// A base must be a typed quantitative variable: never a code, a dummy or a derived column.
fn is_recorded_quantity(variable: &Variable) -> bool {
    variable.representation == "quantitative" && variable.derivation.is_none()
}

/// Refuses an execution whose declared unit Y cannot be converted to the property's total value.
pub fn conversion_requirements(document: &Document) -> Result<()> {
    if document.dependent_category.as_deref() != Some("unit") {
        return Ok(());
    }
    let key = document.base_variable.as_deref().ok_or_else(|| {
        CoreError::invalid(format!(
            "{} está declarada como valor unitário: declare a variável-base (por exemplo, a área) antes de executar.",
            document.dependent.label
        ))
    })?;
    let base = find(document, key)
        .ok_or_else(|| CoreError::invalid(format!("Variável-base não declarada: {key}")))?;
    if !is_recorded_quantity(base) {
        return Err(CoreError::invalid(format!(
            "A variável-base {} deve ser quantitativa e lançada.",
            base.label
        )));
    }
    for subject in &document.subjects {
        if !subject.values.get(key).is_some_and(|v| *v > 0.0) {
            return Err(CoreError::invalid(format!(
                "O avaliando {} precisa de valor positivo em {} (variável-base).",
                subject.designation, base.label
            )));
        }
    }
    Ok(())
}

/// Derived complement of the modeled value, with its calculation memory. The modeled value stays
/// authoritative; this is informative only.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conversion {
    pub subject_id: Uuid,
    pub designation: String,
    pub modeled_category: String,
    pub modeled_value: f64,
    pub modeled_unit: String,
    pub base_variable: String,
    pub base_label: String,
    pub base_value: f64,
    pub base_unit: String,
    pub derived_category: String,
    pub derived_value: f64,
    pub formula: String,
}

/// Converts the modeled value of `subject` between unit and total using the declared base.
pub fn convert(document: &Document, subject: &Subject, modeled: f64) -> Option<Conversion> {
    let category = document.dependent_category.as_deref()?;
    let base =
        find(document, document.base_variable.as_deref()?).filter(|v| is_recorded_quantity(v))?;
    let base_value = *subject.values.get(&base.key).filter(|v| **v > 0.0)?;
    let (derived_category, derived_value, formula) = match category {
        "unit" => ("total", modeled * base_value, format!("total = unitário × {}", base.label)),
        "total" => ("unit", modeled / base_value, format!("unitário = total ÷ {}", base.label)),
        _ => return None,
    };
    Some(Conversion {
        subject_id: subject.id,
        designation: subject.designation.clone(),
        modeled_category: category.into(),
        modeled_value: modeled,
        modeled_unit: document.dependent.unit.clone(),
        base_variable: base.key.clone(),
        base_label: base.label.clone(),
        base_value,
        base_unit: base.unit.clone(),
        derived_category: derived_category.into(),
        derived_value,
        formula,
    })
}

/// Informative comparison between a declared sign and the estimated one, read on the original
/// scale with the engine's own rule. It never blocks nor scores a model.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SignCheck {
    pub variable: String,
    pub expected: String,
    pub agrees: bool,
    /// Why the original-scale sign is undefined (transformation not monotone over the sample);
    /// `agrees` is then false and means "not confirmed", never "diverges".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<String>,
}

/// Sample range `[minimum, maximum]` of a variable, as published by the regression. Every
/// transformation of the catalog changes monotonicity only at zero, so the range decides.
fn sample_range(regression: &Value, key: &str) -> Option<[f64; 2]> {
    let statistics = &regression["descriptive_statistics"][key];
    Some([statistics["minimum"].as_f64()?, statistics["maximum"].as_f64()?])
}

/// Original-scale sign read over the sample (#799); results without descriptive statistics
/// keep the historical rule, which presumes positive values.
fn read_sign(
    regression: &Value,
    coefficient: f64,
    (dependent_key, dependent): (&str, &str),
    transform: &str,
    key: &str,
) -> std::result::Result<f64, String> {
    match (sample_range(regression, dependent_key), sample_range(regression, key)) {
        (Some(y), Some(x)) => original_scale_sign_over(coefficient, dependent, &y, transform, &x),
        _ => Ok(original_scale_sign(coefficient, dependent, transform)),
    }
}

/// Sign agreement of every regressor whose positive or negative sign was declared.
pub fn sign_checks(document: &Document, regression: &Value) -> Vec<SignCheck> {
    let dependent = regression["dependent_transformation"].as_str().unwrap_or("identity");
    document
        .variables
        .iter()
        .filter_map(|variable| {
            let expected = variable.expected_sign.as_deref()?;
            if !matches!(expected, "positive" | "negative") {
                return None;
            }
            let coefficient = regression["coefficients"][&variable.key].as_f64()?;
            let transform =
                regression["transformations"][&variable.key].as_str().unwrap_or("identity");
            let y = (document.dependent.key.as_str(), dependent);
            match read_sign(regression, coefficient, y, transform, &variable.key) {
                Ok(sign) => (sign != 0.0).then(|| SignCheck {
                    variable: variable.key.clone(),
                    expected: expected.into(),
                    agrees: (sign > 0.0) == (expected == "positive"),
                    unavailable_reason: None,
                }),
                Err(reason) => Some(SignCheck {
                    variable: variable.key.clone(),
                    expected: expected.into(),
                    agrees: false,
                    unavailable_reason: Some(reason),
                }),
            }
        })
        .collect()
}

/// Whether a completed execution estimates each subject in Y units (regression or factors).
pub fn estimates_subjects(execution: &Execution) -> bool {
    execution.status == ExecutionStatus::Completed
        && matches!(execution.method, ExecutionMethod::Regression | ExecutionMethod::Factors)
}

/// Adds the readings derived from the sealed revision: unit/total complement per subject and
/// sign agreement. Both are informative; neither is stored nor adopted.
pub fn annotate(mut execution: Execution, document: &Document) -> Execution {
    if !estimates_subjects(&execution) {
        return execution;
    }
    if execution.method == ExecutionMethod::Regression
        && let Some(result) = &execution.result
    {
        execution.sign_checks = sign_checks(document, result);
    }
    if document.dependent_category.is_none() {
        return execution;
    }
    let Ok(recognized) = execution.method_result() else {
        return execution;
    };
    execution.conversions = document
        .subjects
        .iter()
        .filter_map(|subject| {
            let basis = recognized.adoption_basis(&subject.id.to_string()).ok()?;
            convert(document, subject, basis.point_estimate)
        })
        .collect();
    execution
}

/// Pending item listed by the case projection while two or more groupings share the model
/// without a recorded interaction check (NBR 14653-2, 8.2.1.4.1 f).
pub fn interaction_pending(document: &Document) -> Option<String> {
    let in_model = document
        .groupings
        .iter()
        .filter(|g| g.members.iter().any(|m| document.independent_variables.contains(m)))
        .count();
    (in_model >= 2 && document.interaction_verification.trim().is_empty())
        .then(|| "Verificação de interações não registrada".to_string())
}
