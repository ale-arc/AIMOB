//! Anotação profissional sobre o suporte multivariado do avaliando (#676).
//!
//! A análise de suporte é publicada pelo motor dentro da projeção da execução congelada; aqui só
//! se registra a leitura do avaliador, ancorada no bloco, na execução, no avaliando e no hash do
//! suporte. A anotação não apaga o diagnóstico, não concede aprovação metodológica e não altera
//! amostra, modelo, valor adotado ou grau.

use crate::models::{ExecutionMethod, ExecutionStatus};
use crate::{
    CoreError, Result,
    domain::{Document, justification},
    models::Execution,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

/// Bloco do suporte a que a anotação se refere.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum SupportBlock {
    Ranges,
    Coverage,
    Leverage,
    Neighbors,
    Hull,
}

/// Observação do avaliador vinculada a um bloco do suporte de um avaliando numa execução.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupportNote {
    pub subject_id: Uuid,
    pub block: SupportBlock,
    pub note: String,
    pub execution_id: Uuid,
    pub result_hash: String,
    pub support_hash: String,
}

fn is_hash(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// Suporte publicado para o avaliando numa execução de regressão concluída.
pub fn subject_support(execution: &Execution, subject_id: Uuid) -> Option<&Value> {
    if execution.method != ExecutionMethod::Regression
        || execution.status != ExecutionStatus::Completed
    {
        return None;
    }
    execution.result.as_ref()?["projections"].as_array()?.iter().find_map(|projection| {
        (projection["subject_property_id"].as_str() == Some(&subject_id.to_string()))
            .then_some(&projection["support"])
            .filter(|support| support.is_object())
    })
}

/// Anotações do avaliando que o laudo transcreve (#752): as do documento congelado da decisão
/// cujo selo de resultado e hash de suporte coincidem com os da execução da decisão. Anotar gera
/// uma revisão nova, então a anotação só chega ao laudo pela execução seguinte sobre essa revisão,
/// que reproduz o mesmo resultado; nunca altera um laudo já selado.
pub fn report_notes(document: &Document, execution: &Execution, subject_id: Uuid) -> Vec<Value> {
    let Some(support_hash) =
        subject_support(execution, subject_id).and_then(|support| support["support_hash"].as_str())
    else {
        return Vec::new();
    };
    document
        .support_notes
        .iter()
        .filter(|note| {
            note.subject_id == subject_id
                && execution.result_hash.as_deref() == Some(note.result_hash.as_str())
                && note.support_hash == support_hash
        })
        .map(|note| {
            json!({
                "block": note.block,
                "execution_id": note.execution_id,
                "note": note.note,
            })
        })
        .collect()
}

/// Invariantes estruturais: uma anotação por execução, avaliando e bloco.
pub fn validate(document: &Document) -> Result<()> {
    let mut seen = BTreeSet::new();
    for note in &document.support_notes {
        if !seen.insert((note.execution_id, note.subject_id, note.block)) {
            return Err(CoreError::invalid("Anotação de suporte repetida para o mesmo bloco."));
        }
        if !is_hash(&note.result_hash) || !is_hash(&note.support_hash) {
            return Err(CoreError::invalid("Anotação de suporte sem selo válido."));
        }
        justification(&note.note)?;
    }
    Ok(())
}

/// Confere que cada anotação aponta para uma regressão concluída desta avaliação, com o mesmo
/// selo de resultado e o mesmo hash de suporte do avaliando.
pub fn validate_references(
    appraisal_id: Uuid,
    document: &Document,
    execution: impl Fn(Uuid) -> Result<Execution>,
) -> Result<()> {
    for note in &document.support_notes {
        let anchored = execution(note.execution_id).ok().is_some_and(|run| {
            run.appraisal_id == appraisal_id
                && run.result_hash.as_deref() == Some(note.result_hash.as_str())
                && subject_support(&run, note.subject_id).is_some_and(|support| {
                    support["support_hash"].as_str() == Some(note.support_hash.as_str())
                })
        });
        if !anchored {
            return Err(CoreError::invalid(
                "Anotação de suporte deve apontar para o suporte publicado por uma regressão concluída desta avaliação.",
            ));
        }
    }
    Ok(())
}
