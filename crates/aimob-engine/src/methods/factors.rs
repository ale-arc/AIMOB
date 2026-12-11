use super::{AdmissibleIntervals, AdoptionBasis, Interval, ReportStatistics};
use crate::{
    EngineError,
    canonical::canonical_hash,
    factors::{
        FactorTreatmentRequest, FactorTreatmentResult, execute_factor_treatment,
        validate_no_o2_parity_claim, validate_request, verify_method_envelope,
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
pub(super) struct Input {
    request: FactorTreatmentRequest,
    payload: Value,
}
pub(super) fn prepare(wire: &Value) -> Result<Input, EngineError> {
    validate_no_o2_parity_claim(wire).map_err(|message| {
        EngineError::Domain(format!("Violação de guarda CG-WORKER-FACTORS-COMPAT: {message}"))
    })?;
    let payload = verify_method_envelope(wire)?;
    let request: FactorTreatmentRequest = serde_json::from_value(payload.clone())?;
    validate_request(&request).map_err(|error| EngineError::Domain(error.to_string()))?;
    Ok(Input { request, payload })
}
pub(super) fn execute(input: &Input) -> Result<Value, EngineError> {
    let hash = canonical_hash(&input.payload).map_err(EngineError::Canonicalization)?;
    let result = execute_factor_treatment(&input.request, hash)
        .map_err(|error| EngineError::Domain(error.to_string()))?;
    let mut wire = serde_json::to_value(result)?;
    if let Some(id) = &input.request.subject.identifier {
        wire["subject_property_id"] = Value::String(id.clone());
    }
    Ok(wire)
}
#[derive(Clone, Debug, Deserialize)]
pub(super) struct ResultMeaning {
    #[serde(flatten)]
    calculation: FactorTreatmentResult,
    #[serde(default)]
    subject_property_id: Option<String>,
}
pub(super) fn recognize(wire: &Value) -> Result<ResultMeaning, EngineError> {
    let result: ResultMeaning = serde_json::from_value(wire.clone())?;
    if !result.calculation.central_estimate.is_finite() {
        return Err(EngineError::Domain("Estimativa não finita.".into()));
    }
    Interval {
        low: result.calculation.mean_confidence_interval.low,
        high: result.calculation.mean_confidence_interval.high,
    }
    .validate()?;
    for interval in [
        &result.calculation.compliance.factor_set.interval,
        &result.calculation.compliance.arbitration_interval,
        &result.calculation.compliance.admissible_value_interval,
    ]
    .into_iter()
    .flatten()
    {
        Interval { low: interval.low, high: interval.high }.validate()?;
    }
    Ok(result)
}
pub(super) fn adoption_basis(
    result: &ResultMeaning,
    subject_id: &str,
) -> Result<AdoptionBasis, EngineError> {
    if result.subject_property_id.as_deref() != Some(subject_id) {
        return Err(EngineError::Domain(
            "O tratamento por fatores pertence a outro avaliando.".into(),
        ));
    }
    let compliance = &result.calculation.compliance;
    let no_prediction = "O tratamento por fatores publica só o intervalo da média; não há intervalo de predição individual.";
    let mut unavailable_reasons = BTreeMap::from([
        ("prediction_interval".to_string(), no_prediction.to_string()),
        ("price".to_string(), no_prediction.to_string()),
    ]);
    if compliance.admissible_value_interval.is_none()
        && let Some(reason) = compliance.unavailable_reasons.get("admissible_value_interval")
    {
        unavailable_reasons.insert("market_value".into(), reason.clone());
    }
    Ok(AdoptionBasis {
        subject_id: subject_id.into(),
        point_estimate: result.calculation.central_estimate,
        confidence_interval: Some(Interval {
            low: result.calculation.mean_confidence_interval.low,
            high: result.calculation.mean_confidence_interval.high,
        }),
        // Factors publish the mean interval only; there is no individual prediction interval.
        prediction_interval: None,
        arbitration_interval: interval(&result.calculation.compliance.arbitration_interval),
        arbitration_unavailable_reason: result
            .calculation
            .compliance
            .unavailable_reasons
            .get("arbitration_interval")
            .cloned(),
        admissible_value_interval: AdmissibleIntervals {
            market_value: interval(&result.calculation.compliance.admissible_value_interval),
            price: None,
        },
        unavailable_reasons,
        maximum_deviation_percent: None,
        sample_count: result.calculation.active_element_ids.len(),
        statistics: ReportStatistics::default(),
        central_only: false,
    })
}
fn interval(source: &Option<crate::factors::Interval>) -> Option<Interval> {
    source.as_ref().map(|i| Interval { low: i.low, high: i.high })
}
