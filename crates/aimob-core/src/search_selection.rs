//! Professional choice of a model-search candidate (#717, criterion 9): the revision records
//! which search, which candidate, under which criterion and why. The shape is judged with the
//! document; the anchoring against the sealed search is state authority and lives here.

use crate::models::{ExecutionMethod, ExecutionStatus};
use crate::{CoreError, Result, domain::Document, models::FrozenCalculation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

const MAXIMUM_JUSTIFICATION: usize = 4000;

/// Model applied from the candidate: scale of Y and regressors with their transformation,
/// in the candidate's order.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CandidateModel {
    pub dependent_transformation: String,
    pub variables: Vec<CandidateVariable>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CandidateVariable {
    pub key: String,
    pub transform: String,
}

/// Metric that ordered the table and the value the appraiser compared.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Criterion {
    pub metric: String,
    pub value: f64,
}

/// Link between the revision's model and the sealed search it came from.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selection {
    pub execution_id: Uuid,
    pub result_hash: String,
    pub candidate_hash: String,
    pub criterion: Criterion,
    pub model: CandidateModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justification: Option<String>,
}

impl CandidateModel {
    fn of(document: &Document) -> Self {
        Self {
            dependent_transformation: document.dependent_transformation.clone(),
            variables: document
                .independent_variables
                .iter()
                .map(|key| CandidateVariable {
                    key: key.clone(),
                    transform: document
                        .transformations
                        .get(key)
                        .cloned()
                        .unwrap_or_else(|| "identity".into()),
                })
                .collect(),
        }
    }

    fn of_candidate(candidate: &Value) -> Option<Self> {
        serde_json::from_value(serde_json::json!({
            "dependentTransformation": candidate["dependent_transform"],
            "variables": candidate["variables"],
        }))
        .ok()
    }
}

/// Shape of the link: sealed identities, finite criterion, bounded justification, and the
/// revision's model still being the chosen candidate.
pub fn validate(document: &Document) -> Result<()> {
    let Some(selection) = &document.search_selection else { return Ok(()) };
    let hex = |text: &str| text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex(&selection.result_hash)
        || selection.candidate_hash.trim().is_empty()
        || selection.criterion.metric.trim().is_empty()
        || !selection.criterion.value.is_finite()
    {
        return Err(CoreError::invalid(
            "A escolha na busca exige busca selada, candidato e critério com valor.",
        ));
    }
    if selection.justification.as_ref().is_some_and(|text| text.len() > MAXIMUM_JUSTIFICATION) {
        return Err(CoreError::invalid("Justificativa da escolha excede 4000 caracteres."));
    }
    if selection.model != CandidateModel::of(document) {
        return Err(CoreError::invalid(
            "O modelo do rascunho não é mais o candidato escolhido na busca; retire o vínculo com a busca.",
        ));
    }
    Ok(())
}

/// A new or changed link must name a completed search of this appraisal, a candidate of its
/// sealed table with the criterion it was ordered by, and the justification a partial search
/// requires. A search over another sample or configuration is obsolete.
pub fn validate_new(
    appraisal_id: Uuid,
    previous: &Document,
    next: &Document,
    frozen: impl Fn(Uuid) -> Result<FrozenCalculation>,
) -> Result<()> {
    let Some(selection) = &next.search_selection else { return Ok(()) };
    if previous.search_selection.as_ref() == Some(selection) {
        return Ok(());
    }
    let search = frozen(selection.execution_id).ok().filter(|search| {
        search.execution.appraisal_id == appraisal_id
            && search.execution.method == ExecutionMethod::ModelSearch
            && search.execution.status == ExecutionStatus::Completed
    });
    let Some(search) = search else {
        return Err(CoreError::invalid(
            "A escolha deve apontar para uma busca de modelos concluída desta avaliação.",
        ));
    };
    if search.execution.result_hash.as_deref() != Some(selection.result_hash.as_str()) {
        return Err(CoreError::invalid("O selo do resultado da busca não confere com a escolha."));
    }
    let result = search
        .execution
        .result
        .as_ref()
        .ok_or_else(|| CoreError::integrity("Busca concluída sem resultado."))?;
    let candidate = result["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|candidate| candidate["candidate_hash"] == selection.candidate_hash.as_str())
        .ok_or_else(|| CoreError::invalid("O candidato escolhido não está na mesa da busca."))?;
    if CandidateModel::of_candidate(candidate).as_ref() != Some(&selection.model) {
        return Err(CoreError::invalid("O modelo registrado não é o do candidato escolhido."));
    }
    let metric = selection.criterion.metric.as_str();
    if result["ranking_metric"] != metric
        || candidate[metric].as_f64() != Some(selection.criterion.value)
    {
        return Err(CoreError::invalid(
            "O critério da escolha deve ser a métrica que ordenou a mesa, com o valor do candidato.",
        ));
    }
    let justified = selection.justification.as_deref().is_some_and(|text| !text.trim().is_empty());
    if result["truncated"] == true && !justified {
        return Err(CoreError::invalid("Escolha em busca parcial exige justificativa."));
    }
    if search.document.active_sample_hash() != next.active_sample_hash() {
        return Err(CoreError::invalid(
            "Busca obsoleta: a amostra mudou desde a execução. Reexecute a busca antes de escolher.",
        ));
    }
    if configuration(&search.document) != configuration(next) {
        return Err(CoreError::invalid(
            "Busca obsoleta: a configuração da busca mudou desde a execução. Reexecute a busca antes de escolher.",
        ));
    }
    Ok(())
}

/// What the search answered for besides the sample: Y, its declared configuration and the
/// expected signs that filtered candidates.
fn configuration(document: &Document) -> (String, Value, BTreeMap<String, Option<String>>) {
    let signs = document
        .variables
        .iter()
        .map(|variable| (variable.key.clone(), variable.expected_sign.clone()))
        .collect();
    (
        document.dependent.key.clone(),
        serde_json::to_value(&document.model_search).unwrap_or(Value::Null),
        signs,
    )
}
