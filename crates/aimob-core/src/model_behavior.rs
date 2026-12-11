//! Análise do comportamento do modelo (NBR 14653-2:2011, 9.2.1.1 b): veredito profissional de
//! coerência por variável, registrado no documento, e curva de resposta sob demanda.
//!
//! O veredito é do avaliador: o sistema não o infere pelo sinal do coeficiente e não marca
//! requisito do enquadramento como atendido por causa dele.

use crate::models::{ExecutionMethod, ExecutionStatus};
use crate::{
    CoreError, Result,
    domain::{Document, justification},
    models::{Execution, FrozenCalculation},
};
use aimob_engine::linear::{RegressionRequest, behavior};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use uuid::Uuid;

/// Leitura profissional da coerência de uma variável com o mercado.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoherenceVerdictKind {
    Coherent,
    NotCoherent,
}

/// Veredito de coerência ancorado na execução de regressão em que foi lido.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoherenceVerdict {
    pub variable: String,
    pub verdict: CoherenceVerdictKind,
    pub justification: String,
    pub execution_id: Uuid,
    pub result_hash: String,
}

impl CoherenceVerdict {
    /// Um veredito vale para a execução cujo resultado leu; outro modelo o torna desatualizado.
    pub fn is_current_for(&self, execution: &Execution) -> bool {
        execution.method == ExecutionMethod::Regression
            && execution.status == ExecutionStatus::Completed
            && execution.result_hash.as_deref() == Some(self.result_hash.as_str())
    }
}

/// Invariantes estruturais dos vereditos de um documento.
///
/// O veredito é histórico: vale para a execução que leu, não para o cadastro atual. Remover ou
/// renomear a variável depois não o invalida nem trava o documento; ele só fica desatualizado.
pub fn validate(document: &Document) -> Result<()> {
    let mut variables = BTreeSet::new();
    for verdict in &document.model_coherence {
        if verdict.variable.trim().is_empty() || !variables.insert(verdict.variable.as_str()) {
            return Err(CoreError::invalid("Veredito de coerência sem variável ou repetido."));
        }
        if verdict.result_hash.len() != 64
            || !verdict
                .result_hash
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            return Err(CoreError::invalid("Veredito de coerência sem selo de resultado válido."));
        }
        justification(&verdict.justification)?;
    }
    Ok(())
}

/// Confere que cada veredito aponta para uma regressão concluída desta avaliação, com o mesmo
/// selo, e para uma regressora daquela execução. A regressora é lida na entrada do cálculo
/// congelado; entrada adulterada é incidente de integridade, não referência inválida.
pub fn validate_references(
    appraisal_id: Uuid,
    document: &Document,
    frozen: impl Fn(Uuid) -> Result<FrozenCalculation>,
) -> Result<()> {
    for verdict in &document.model_coherence {
        let calculation = match frozen(verdict.execution_id) {
            Err(error @ CoreError::Integrity(_)) => return Err(error),
            other => other.ok(),
        };
        let anchored = calculation.is_some_and(|frozen| {
            let run = &frozen.execution;
            run.appraisal_id == appraisal_id
                && verdict.is_current_for(run)
                && frozen.input["independent_variables"]
                    .as_array()
                    .is_some_and(|keys| keys.iter().any(|key| key == verdict.variable.as_str()))
        });
        if !anchored {
            return Err(CoreError::invalid(
                "Veredito de coerência deve apontar para uma regressão concluída desta avaliação.",
            ));
        }
    }
    Ok(())
}

/// Curva de resposta lida na entrada selada da execução; não altera o resultado nem o hash.
pub fn response_curve(
    frozen: &FrozenCalculation,
    subject_id: Uuid,
    variable: &str,
) -> Result<Value> {
    if frozen.execution.method != ExecutionMethod::Regression {
        return Err(CoreError::invalid("A curva de resposta exige uma execução de regressão."));
    }
    let request: RegressionRequest = serde_json::from_value(frozen.input.clone())?;
    let subject = request
        .projections
        .iter()
        .find(|projection| {
            projection.subject_property_id.as_deref() == Some(&subject_id.to_string())
        })
        .ok_or_else(|| CoreError::invalid("O avaliando não pertence a esta execução."))?;
    behavior::response_curve(&request, subject, variable).map_err(CoreError::invalid)
}
