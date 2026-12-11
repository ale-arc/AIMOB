//! Estado de conclusão da avaliação: projeção derivada, recalculada a cada leitura, do que pode
//! ser adotado e sob qual julgamento profissional. Não é ato profissional nem decisão; a decisão
//! continua sendo `record_decision`, que aplica as mesmas guardas.

use crate::{
    CoreError, Result, decisions,
    models::{Decision, ExecutionMethod, FramingReview, FrozenCalculation},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Every completed execution of the appraisal, crossed with every subject of its sealed document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConclusionState {
    pub executions: Vec<ExecutionConclusion>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionConclusion {
    pub execution_id: Uuid,
    pub method: ExecutionMethod,
    pub revision: i32,
    pub subjects: Vec<SubjectConclusion>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectConclusion {
    pub subject_id: Uuid,
    /// Why no value can be adopted for this pair under any judgment; `None` when it can.
    pub refusal: Option<String>,
    /// Why adopting without a professional judgment is refused; `None` when it is accepted.
    pub without_review_refusal: Option<String>,
    /// Professional judgments bound to this exact result and subject.
    pub reviews: Vec<BoundReview>,
    /// Decisions already recorded over this pair.
    pub decision_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundReview {
    pub framing_review_id: Uuid,
    pub final_grade: Option<String>,
    /// Why adopting under this judgment is refused; `None` when it is accepted.
    pub refusal: Option<String>,
    /// Grade III: only the central tendency estimate of 9.2.1.1 can be adopted.
    pub requires_point_estimate: bool,
}

/// Turns a guard into a projected refusal. Only a domain refusal becomes a reason; integrity and
/// storage failures propagate, as they would from `record_decision`.
pub(crate) fn refusal<T>(outcome: Result<T>) -> Result<Option<String>> {
    match outcome {
        Ok(_) => Ok(None),
        Err(CoreError::Invalid(message)) => Ok(Some(message)),
        Err(error) => Err(error),
    }
}

/// Projects one execution × subject pair. `published` is the refusal of the execution-level guard
/// (status, appraisal, evidence); `bind` checks a judgment against this exact pair.
pub(crate) fn subject_conclusion(
    frozen: &FrozenCalculation,
    subject_id: Uuid,
    published: Option<&str>,
    reviews: &[FramingReview],
    decisions: &[Decision],
    bind: impl Fn(&FramingReview) -> Result<()>,
) -> Result<SubjectConclusion> {
    let refusal_reason = match published {
        Some(reason) => Some(reason.to_string()),
        None => refusal(decisions::adoption_target(frozen, subject_id))?,
    };
    let mut without_review_refusal = None;
    let mut bound = Vec::new();
    if refusal_reason.is_none() {
        without_review_refusal = refusal(decisions::require_framing_regime(frozen, None))?;
        for review in reviews {
            if refusal(bind(review))?.is_some() {
                continue;
            }
            bound.push(BoundReview {
                framing_review_id: review.id,
                final_grade: review.document["framing"]["final_grade"].as_str().map(String::from),
                refusal: refusal(decisions::require_framing_regime(frozen, Some(review)))?,
                requires_point_estimate: decisions::requires_point_estimate(review),
            });
        }
    }
    Ok(SubjectConclusion {
        subject_id,
        refusal: refusal_reason,
        without_review_refusal,
        reviews: bound,
        decision_ids: decisions
            .iter()
            .filter(|decision| {
                decision.execution_id == frozen.execution.id && decision.subject_id == subject_id
            })
            .map(|decision| decision.id)
            .collect(),
    })
}
