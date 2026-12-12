//! Professional value adoption with `rust_decimal` precision and Grade III 9.2.1.1 guards.

use crate::{
    CoreError, Result,
    adoption::engine_decimal as decimal,
    domain::{Document, Subject, justification, resolve_professional_identity},
    models::{Decision, FramingReview, FrozenCalculation, LocalProfile},
};
use aimob_engine::methods::AdoptionBasis;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

/// Input payload to adopt a final appraisal value over a completed, frozen calculation.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionInput {
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub value: String,
    pub justification: String,
    #[serde(default)]
    pub professional_name: String,
    #[serde(default)]
    pub professional_registration: String,
    #[serde(default)]
    pub framing_review_id: Option<Uuid>,
    /// 8.2.1.5.3: the only way to seal a value outside the arbitration field.
    #[serde(default)]
    pub arbitration_insufficiency: Option<ArbitrationInsufficiency>,
}

/// Records that the arbitration field was insufficient, with its own professional justification.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArbitrationInsufficiency {
    pub justification: String,
}

/// Integrity-verified decision paired with its matching document and frozen calculation.
#[derive(Clone, Debug)]
pub struct VerifiedDecision {
    pub decision: Decision,
    pub document: Document,
    pub frozen: FrozenCalculation,
}

/// Parses and validates a positive adopted decimal value with at most 8 fractional digits.
pub fn parse_adopted_value(raw: &str) -> Result<Decimal> {
    let value = raw.parse::<Decimal>().map_err(|_| {
        CoreError::invalid(
            "Valor adotado deve ser um decimal com ponto, sem separadores de milhar.",
        )
    })?;
    if value <= Decimal::ZERO || value.scale() > 8 {
        return Err(CoreError::invalid("Valor adotado inválido."));
    }
    Ok(value)
}

/// The subject of the frozen calculation and its adoption basis. Fails when the subject does not
/// belong to the calculation or the method yields no adoptable estimate (model search, factor
/// preparation, limited homogenization, sanitation preview).
pub fn adoption_target(
    frozen: &FrozenCalculation,
    subject_id: Uuid,
) -> Result<(&Subject, AdoptionBasis)> {
    let subject = frozen
        .document
        .subjects
        .iter()
        .find(|subject| subject.id == subject_id)
        .ok_or_else(|| CoreError::invalid("O resultado não pertence a este avaliando."))?;
    let basis = frozen
        .recognized
        .adoption_basis(&subject_id.to_string())
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    Ok((subject, basis))
}

/// Current regression opens adoption only under an accepted professional framing judgment.
pub fn require_framing_regime(
    frozen: &FrozenCalculation,
    framing_review: Option<&FramingReview>,
) -> Result<()> {
    match frozen.recognized.regression_review_requirements() {
        Some(requirements) => crate::review_regime::require_accepted(
            requirements,
            framing_review.map(|review| &review.document),
        ),
        None => Ok(()),
    }
}

/// A basis that opens only central adoption (qualified factor IC80, #47): the adopted value is
/// the central estimate C itself, and no arbitration or field insufficiency is recorded.
fn require_central(input: &DecisionInput, basis: &AdoptionBasis, value: Decimal) -> Result<()> {
    if basis.central_only
        && (value != decimal(basis.point_estimate)? || input.arbitration_insufficiency.is_some())
    {
        return Err(CoreError::invalid(
            "No tratamento por fatores a adoção é central: o valor adotado é a média homogeneizada C; arbitramento não é suportado.",
        ));
    }
    Ok(())
}

/// Grade III judgment: only the central tendency estimate of 9.2.1.1 can be adopted.
pub fn requires_point_estimate(framing_review: &FramingReview) -> bool {
    framing_review.document["framing"]["final_grade"] == "III"
}

/// Validates adoption rules and builds the canonical, sealed JSON document for a decision.
pub fn build_decision_document(
    input: &DecisionInput,
    frozen: &FrozenCalculation,
    framing_review: Option<&FramingReview>,
    local_profile: &LocalProfile,
) -> Result<(Value, String)> {
    justification(&input.justification)?;
    let value = parse_adopted_value(&input.value)?;
    let (professional_name, professional_registration) = resolve_professional_identity(
        &input.professional_name,
        &input.professional_registration,
        &local_profile.evaluator_name,
        &local_profile.professional_registration,
        "Identifique o responsável técnico e o registro profissional.",
    )?;

    let (subject, basis) = adoption_target(frozen, input.subject_id)?;
    require_framing_regime(frozen, framing_review)?;
    require_central(input, &basis, value)?;
    let arbitration = arbitration_record(input, &basis, value, framing_review)?;

    let framing_review_value = if let Some(review) = framing_review {
        if requires_point_estimate(review) && value != decimal(basis.point_estimate)? {
            return Err(CoreError::invalid(
                "Grau III exige adotar a estimativa de tendência central de 9.2.1.1.",
            ));
        }
        Some(json!({
            "id": review.id,
            "hash": review.hash,
            "document": review.document,
        }))
    } else {
        None
    };

    let body = json!({
        "executionId": frozen.execution.id,
        "resultHash": frozen.execution.result_hash,
        "snapshotHash": frozen.execution.snapshot_hash,
        "subjectId": input.subject_id,
        "subject": subject,
        "value": value.normalize().to_string(),
        "unit": frozen.document.dependent.unit,
        "justification": input.justification,
        "professionalName": professional_name,
        "professionalRegistration": professional_registration,
        // Local de elaboração do laudo (NBR 14653-2, 10.1 m), selado com o responsável técnico.
        "preparationCity": local_profile.city.trim(),
        "credentialStatus": "declared",
        "document": frozen.document,
        "framingReview": framing_review_value,
        "arbitration": arbitration,
    });
    let hash =
        crate::sealed_read::seal(&body).map_err(|_| CoreError::invalid("Decisão inválida."))?;
    Ok((body, hash))
}

/// Guards 8.2.1.5: outside the field the value is sealed only with the insufficiency consigned
/// (8.2.1.5.3), and then the minimum grade is not reached, so no graded framing is accepted.
fn arbitration_record(
    input: &DecisionInput,
    basis: &AdoptionBasis,
    value: Decimal,
    framing_review: Option<&FramingReview>,
) -> Result<Value> {
    let insufficiency = input.arbitration_insufficiency.as_ref();
    let Some(field) = &basis.arbitration_interval else {
        // A field the engine declared unavailable keeps its reason; a result sealed before the
        // rule carries neither and is read as prior to it. Nothing is recalculated in either case.
        let reason = basis.arbitration_unavailable_reason.as_deref();
        if insufficiency.is_some() {
            return Err(CoreError::invalid(match reason {
                Some(reason) => format!("Campo de arbítrio indisponível: {reason}"),
                None => "Resultado anterior ao campo de arbítrio; execute novamente para consignar a insuficiência.".into(),
            }));
        }
        return Ok(reason.map_or(
            Value::Null,
            |reason| json!({"interval": null, "unavailableReason": reason, "insufficiency": null}),
        ));
    };
    let inside = decimal(field.low)? <= value && value <= decimal(field.high)?;
    match (inside, insufficiency) {
        (false, None) => {
            return Err(CoreError::invalid(
                "Valor fora do campo de arbítrio (8.2.1.5); consigne a insuficiência do campo (8.2.1.5.3) com justificativa própria.",
            ));
        }
        (true, Some(_)) => {
            return Err(CoreError::invalid(
                "Valor dentro do campo de arbítrio; não há insuficiência a consignar.",
            ));
        }
        (false, Some(record)) => {
            justification(&record.justification)?;
            if framing_review
                .is_some_and(|review| !review.document["framing"]["final_grade"].is_null())
            {
                return Err(CoreError::invalid(
                    "Com a insuficiência do campo de arbítrio consignada, o grau mínimo não é atingido (8.2.1.5.3); vincule enquadramento sem grau.",
                ));
            }
        }
        (true, None) => {}
    }
    let estimate = decimal(basis.point_estimate)?;
    // An estimate below the 8-digit resolution has no meaningful relative deviation.
    let deviation = (value - estimate)
        .checked_div(estimate)
        .map(|ratio| (ratio * Decimal::ONE_HUNDRED).round_dp(8).normalize().to_string());
    Ok(json!({
        "interval": {"low": field.low, "high": field.high},
        "pointEstimate": basis.point_estimate,
        "deviationPercent": deviation,
        "insufficiency": insufficiency,
    }))
}

/// Cross-checks every field of a decision that already passed the sealed read against its frozen
/// calculation, read in place, and returns the document the decision sealed.
pub(crate) fn check_decision_against_frozen(
    decision: &Decision,
    appraisal_id: Uuid,
    frozen: &FrozenCalculation,
) -> Result<Document> {
    if decision.appraisal_id != appraisal_id {
        return Err(CoreError::invalid("Decisão pertence a outra avaliação."));
    }

    let body = &decision.document;
    if frozen.execution.appraisal_id != appraisal_id
        || body["executionId"] != json!(decision.execution_id)
        || body["subjectId"] != json!(decision.subject_id)
        || body["snapshotHash"] != json!(frozen.execution.snapshot_hash)
        || body["resultHash"] != json!(frozen.execution.result_hash)
    {
        return Err(CoreError::invalid(
            "Decisão não corresponde à execução e ao avaliando registrados.",
        ));
    }

    let document: Document = serde_json::from_value(body["document"].clone())?;
    if serde_json::to_value(&document)? != serde_json::to_value(&frozen.document)? {
        return Err(CoreError::invalid("Documento da decisão diverge do snapshot da execução."));
    }
    let frozen_subject = frozen
        .document
        .subjects
        .iter()
        .find(|item| item.id == decision.subject_id)
        .ok_or_else(|| CoreError::invalid("Avaliando ausente do snapshot da execução."))?;
    if body["subject"] != serde_json::to_value(frozen_subject)?
        || body["unit"] != json!(document.dependent.unit)
    {
        return Err(CoreError::invalid(
            "Avaliando ou unidade da decisão diverge do snapshot da execução.",
        ));
    }

    Ok(document)
}

/// Checks the decision against its frozen calculation and pairs the two.
pub fn verify_decision_against_frozen(
    decision: Decision,
    appraisal_id: Uuid,
    frozen: FrozenCalculation,
) -> Result<VerifiedDecision> {
    let document = check_decision_against_frozen(&decision, appraisal_id, &frozen)?;
    Ok(VerifiedDecision { decision, document, frozen })
}
