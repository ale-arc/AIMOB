//! Busca de modelos declarada pelo avaliador no rascunho (#717).
//!
//! A configuração é um bloco opcional e versionado do documento. Sem ele, o compilador gera
//! exatamente o pedido histórico (os padrões abaixo). Com ele, encaminha ao motor as escalas
//! de Y, as transformações por regressora, o orçamento, o máximo de regressoras, a mesa e o
//! critério de ordenação. As recusas que dependem da amostra (escala incomparável, orçamento
//! sem candidato por escala) são do motor, na decodificação do pedido, antes de qualquer
//! execução gravada.

pub use aimob_engine::linear::model_search::{SearchObserver, SearchProgress};

use crate::{CoreError, Result, domain::Document};
use aimob_engine::linear::{model_search::RANKING_CRITERIA, transforms::is_supported_transform};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Versão do bloco `modelSearch` aceita por este núcleo.
pub const VERSION: u32 = 1;
/// Transformações candidatas de cada regressora quando o avaliador não as declara.
pub const DEFAULT_TRANSFORMS: [&str; 4] = ["identity", "log", "inverse", "sqrt"];
pub const DEFAULT_BUDGET: usize = 100;
pub const DEFAULT_RESULT_LIMIT: usize = 10;
/// Teto do máximo de regressoras: a enumeração cresce combinatoriamente com ele.
pub const MAXIMUM_VARIABLES: usize = 5;
const MAXIMUM_BUDGET: usize = 10_000;
const MAXIMUM_RESULT_LIMIT: usize = 50;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub version: u32,
    /// Escalas de Y buscadas; mais de uma só se compara pelo AICc na escala original.
    pub dependent_transformations: Vec<String>,
    /// Transformações permitidas por regressora; a regressora ausente usa os padrões.
    #[serde(default)]
    pub transforms_by_variable: BTreeMap<String, Vec<String>>,
    pub budget: usize,
    pub maximum_variables: usize,
    pub result_limit: usize,
    /// `aicc`, `adjusted_r_squared` ou `f_statistic`.
    pub ranking_criterion: String,
}

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::invalid(message.into())
}

fn transform_list(list: &[String], what: &str) -> Result<()> {
    let unique: BTreeSet<_> = list.iter().collect();
    if list.is_empty() || unique.len() != list.len() {
        return Err(invalid(format!(
            "Declare ao menos uma transformação, sem repetição, para {what}."
        )));
    }
    if let Some(unknown) = list.iter().find(|kind| !is_supported_transform(kind)) {
        return Err(invalid(format!("Transformação não suportada em {what}: {unknown}.")));
    }
    Ok(())
}

/// Forma do bloco, independente da amostra.
pub fn validate(document: &Document) -> Result<()> {
    let Some(configuration) = &document.model_search else {
        return Ok(());
    };
    if configuration.version != VERSION {
        return Err(invalid(format!(
            "Versão {} da configuração da busca não reconhecida.",
            configuration.version
        )));
    }
    transform_list(&configuration.dependent_transformations, "as escalas de Y")?;
    // An entry of a regressor left out of the model is inert: `compile` reads only the
    // current regressors, so removing or renaming a variable never blocks the draft.
    for (key, list) in &configuration.transforms_by_variable {
        let label = document.variables.iter().find(|v| &v.key == key).map_or(key, |v| &v.label);
        transform_list(list, label)?;
    }
    if !(1..=MAXIMUM_BUDGET).contains(&configuration.budget) {
        return Err(invalid(format!(
            "O orçamento da busca deve ficar entre 1 e {MAXIMUM_BUDGET} ajustes."
        )));
    }
    if !(1..=MAXIMUM_VARIABLES).contains(&configuration.maximum_variables) {
        return Err(invalid(format!(
            "O máximo de regressoras da busca deve ficar entre 1 e {MAXIMUM_VARIABLES}."
        )));
    }
    if !(1..=MAXIMUM_RESULT_LIMIT).contains(&configuration.result_limit) {
        return Err(invalid(format!(
            "A mesa deve ter entre 1 e {MAXIMUM_RESULT_LIMIT} candidatos."
        )));
    }
    if !RANKING_CRITERIA.contains(&configuration.ranking_criterion.as_str()) {
        return Err(invalid("Critério de ordenação desconhecido. Use AICc, R² ajustado ou F."));
    }
    if configuration.ranking_criterion != "aicc"
        && configuration.dependent_transformations.len() > 1
    {
        return Err(invalid(
            "R² ajustado e F só ordenam candidatos de uma escala de Y; entre escalas, use o AICc na escala original.",
        ));
    }
    Ok(())
}

/// Campos da busca no pedido ao motor: os declarados, ou os padrões históricos.
pub fn compile(document: &Document, payload: &mut Value) {
    let candidates = &document.independent_variables;
    payload["candidate_variables"] = json!(candidates);
    payload["transforms"] = json!(DEFAULT_TRANSFORMS);
    // Every new search publishes the full table: signs over the sample and projections.
    payload["table_contract"] = json!(aimob_engine::linear::search_table::contract());
    let Some(configuration) = &document.model_search else {
        payload["maximum_variables"] = json!(candidates.len().min(MAXIMUM_VARIABLES));
        payload["budget"] = json!(DEFAULT_BUDGET);
        payload["result_limit"] = json!(DEFAULT_RESULT_LIMIT);
        return;
    };
    payload["maximum_variables"] = json!(candidates.len().min(configuration.maximum_variables));
    payload["budget"] = json!(configuration.budget);
    payload["result_limit"] = json!(configuration.result_limit);
    payload["dependent_transformations"] = json!(configuration.dependent_transformations);
    payload["ranking_criterion"] = json!(configuration.ranking_criterion);
    let by_variable: BTreeMap<_, _> = candidates
        .iter()
        .map(|key| {
            let list = configuration.transforms_by_variable.get(key).map_or_else(
                || DEFAULT_TRANSFORMS.iter().map(ToString::to_string).collect(),
                Clone::clone,
            );
            (key.clone(), list)
        })
        .collect();
    payload["transforms_by_variable"] = json!(by_variable);
}
