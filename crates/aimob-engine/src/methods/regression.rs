use super::{
    AdmissibleIntervals, AdoptionBasis, Interval, ReportStatistics,
    memory::{CoefficientRow, Equation, ModelMemory, ObservedEstimated, PointValue},
};
use crate::{
    EngineError,
    linear::{
        RegressionRequest, RegressionResult, diagnostics, inference_scope, least_squares,
        lognormal_interval,
        policy::Policy,
        regression::{
            DIAGNOSTICS_PRODUCER, INFERENCE_PRODUCER, RETRANSFORMATION_PRODUCER, REVIEW_PRODUCER,
            fit_linear_regression, validate_contracts,
        },
        retransformation, review_requirements, sanitation,
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn prepare(wire: &Value) -> Result<RegressionRequest, EngineError> {
    for key in [
        "diagnostics_contract",
        "inference_contract",
        "lognormal_interval_contract",
        "numerical_contract",
        "policy_document",
        "retransformation_assumptions",
        "retransformation_contract",
        "review_contract",
        "sanitation_contract",
        "selection_provenance",
        "serial_scope",
        "support_contract",
    ] {
        if wire.get(key).is_some_and(Value::is_null) {
            return Err(EngineError::Domain(format!("Declaração {key} não pode ser nula.")));
        }
    }
    let request: RegressionRequest = serde_json::from_value(wire.clone())?;
    inference_scope::admit(&request).map_err(EngineError::Domain)?;
    diagnostics::admit(&request).map_err(EngineError::Domain)?;
    validate_contracts(&request).map_err(EngineError::Domain)?;
    Ok(request)
}
/// The 2.10 producer must carry the sealed numerical and retransformation contracts; a
/// lognormal-mean interval is evidence of its own contract and never a qualified CI.
fn recognize_retransformation(calculation: &RegressionResult) -> Result<(), EngineError> {
    if [RETRANSFORMATION_PRODUCER, REVIEW_PRODUCER].contains(&calculation.engine_version.as_str())
        && calculation.numerical_contract.is_none()
    {
        return Err(EngineError::Domain("Produtor 2.10+ exige o contrato numérico.".into()));
    }
    if calculation.retransformation_contract.is_some() && calculation.numerical_contract.is_none() {
        return Err(EngineError::Domain(
            "Contrato de retransformação exige o contrato numérico compartilhado.".into(),
        ));
    }
    least_squares::validate(calculation.numerical_contract.as_ref())
        .map_err(EngineError::Domain)?;
    if let Some(reference) = &calculation.retransformation_contract {
        retransformation::admit(Some(reference), &calculation.retransformation_method)
            .map_err(EngineError::Domain)?;
    }
    if calculation.lognormal_interval_contract.as_ref().is_some_and(|reference| {
        *reference != lognormal_interval::contract()
            || calculation.numerical_contract.is_none()
            || calculation.retransformation_contract.is_none()
            || calculation.inference_contract.is_none()
            || calculation.retransformation_method != "lognormal_mean"
            || !matches!(calculation.dependent_transformation.as_str(), "log" | "log10")
    }) {
        return Err(EngineError::Domain(
            "Família do IC lognormal exige contratos e escala próprios.".into(),
        ));
    }
    let projections = calculation.projection.iter().chain(&calculation.projections);
    for projection in projections {
        if calculation.retransformation_contract.is_some()
            && projection.get("retransformation_details")
                != calculation.retransformation_details.as_ref()
        {
            return Err(EngineError::Domain(
                "Estimando da projeção diverge do estimando congelado da execução.".into(),
            ));
        }
        if calculation.retransformation_contract.is_some()
            && retransformation::confidence_unavailable_reason(&calculation.retransformation_method)
                .is_some()
            && !projection["confidence_interval"].is_null()
        {
            return Err(EngineError::Domain(
                "Estimador da média publicado com IC clássico, que ele não qualifica.".into(),
            ));
        }
        let evidence = projection.get("lognormal_mean_interval");
        match (&calculation.lognormal_interval_contract, evidence) {
            (Some(_), Some(evidence)) => {
                let evidence: lognormal_interval::Evidence =
                    serde_json::from_value(evidence.clone())?;
                evidence.validate().map_err(EngineError::Domain)?;
            }
            (None, Some(_)) => {
                return Err(EngineError::Domain(
                    "Evidência lognormal sem contrato próprio.".into(),
                ));
            }
            (Some(_), None) => {
                return Err(EngineError::Domain(
                    "Contrato do IC lognormal sem evidência na projeção.".into(),
                ));
            }
            (None, None) => {}
        }
    }
    Ok(())
}
/// A current producer must carry its sealed contract, scope and effective policy; a result
/// without them is only readable as the earlier producer, never reinterpreted as current.
/// The complementary diagnostics leaf must keep its frozen protocol and never promote a
/// conditional candidate to qualified inference.
fn recognize_diagnostics(wire: &Value, calculation: &RegressionResult) -> Result<(), EngineError> {
    if wire.get("diagnostics_contract").is_some_and(Value::is_null) {
        return Err(EngineError::Domain("Contrato de diagnósticos não pode ser nulo.".into()));
    }
    if calculation.engine_version == DIAGNOSTICS_PRODUCER
        && calculation.diagnostics_contract.is_none()
    {
        return Err(EngineError::Domain("Produtor 2.9 exige o contrato de diagnósticos.".into()));
    }
    diagnostics::validate(
        calculation.diagnostics_contract.as_ref(),
        calculation.inference_contract.is_some(),
    )
    .map_err(EngineError::Domain)?;
    if calculation.diagnostics_contract.is_some() {
        diagnostics::verify_wire(wire).map_err(EngineError::Domain)?;
    }
    Ok(())
}
fn recognize_inference(calculation: &RegressionResult) -> Result<(), EngineError> {
    let Some(reference) = &calculation.inference_contract else {
        if [INFERENCE_PRODUCER, DIAGNOSTICS_PRODUCER].contains(&calculation.engine_version.as_str())
            || (calculation.engine_version == RETRANSFORMATION_PRODUCER
                && calculation.diagnostics_contract.is_some())
            || calculation.engine_version == REVIEW_PRODUCER
            || calculation.inference_scope.is_some()
            || calculation.policy_document.is_some()
        {
            return Err(EngineError::Domain(
                "Resultado de inferência sem contrato, escopo ou política efetiva.".into(),
            ));
        }
        return Ok(());
    };
    inference_scope::validate(Some(reference)).map_err(EngineError::Domain)?;
    if calculation.inference_scope.as_ref().is_none_or(|scope| scope.contract != *reference)
        || calculation.policy_document.is_none()
    {
        return Err(EngineError::Domain(
            "Resultado sem evidência e política do contrato de inferência.".into(),
        ));
    }
    Policy::resolve(Some(&calculation.policy), calculation.policy_document.as_ref())
        .map_err(EngineError::Domain)?;
    Ok(())
}
pub(super) fn execute(request: &RegressionRequest) -> Result<Value, EngineError> {
    serde_json::to_value(fit_linear_regression(request).map_err(EngineError::Domain)?)
        .map_err(Into::into)
}
#[derive(Clone, Debug, Deserialize)]
struct Projection {
    subject_property_id: Option<String>,
    point_estimate: f64,
    confidence_interval: Option<Interval>,
    interval_unavailable_reason: Option<String>,
    prediction_interval: Option<Interval>,
    #[serde(default)]
    arbitration_interval: Option<Interval>,
    #[serde(default)]
    admissible_value_interval: Option<AdmissibleIntervals>,
    #[serde(default)]
    arbitration: Option<Value>,
}
impl Projection {
    fn validate(&self) -> Result<(), EngineError> {
        if !self.point_estimate.is_finite() {
            return Err(EngineError::Domain("Estimativa não finita.".into()));
        }
        if let Some(interval) = &self.confidence_interval {
            interval.validate()?;
        } else if self
            .interval_unavailable_reason
            .as_deref()
            .is_none_or(|reason| reason.trim().is_empty())
        {
            return Err(EngineError::Domain("Intervalo indisponível sem motivo.".into()));
        }
        let admissible = self.admissible_value_interval.as_ref();
        for interval in [
            self.prediction_interval.as_ref(),
            self.arbitration_interval.as_ref(),
            admissible.and_then(|a| a.market_value.as_ref()),
            admissible.and_then(|a| a.price.as_ref()),
        ]
        .into_iter()
        .flatten()
        {
            interval.validate()?;
        }
        Ok(())
    }
}
#[derive(Deserialize)]
struct Observation {
    position: usize,
    observed_original: f64,
    fitted_original: f64,
    residual_original: f64,
    transformed_fitted: f64,
    transformed_residual: f64,
    leverage: f64,
}
impl Observation {
    fn validate(&self) -> Result<(), EngineError> {
        if self.position == 0
            || [
                self.observed_original,
                self.fitted_original,
                self.residual_original,
                self.transformed_fitted,
                self.transformed_residual,
                self.leverage,
            ]
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err(EngineError::Domain("Observação de resultado inválida.".into()));
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub(super) struct ResultMeaning {
    calculation: RegressionResult,
    projections: Vec<Projection>,
}
pub(super) fn recognize(wire: &Value) -> Result<ResultMeaning, EngineError> {
    let calculation: RegressionResult = serde_json::from_value(wire.clone())?;
    recognize_inference(&calculation)?;
    recognize_diagnostics(wire, &calculation)?;
    recognize_retransformation(&calculation)?;
    review_requirements::verify_wire(wire).map_err(EngineError::Domain)?;
    sanitation::verify_wire(wire).map_err(EngineError::Domain)?;
    for observation in &calculation.observations {
        serde_json::from_value::<Observation>(observation.clone())?.validate()?;
    }
    if let Some(projection) = &calculation.projection {
        serde_json::from_value::<Projection>(projection.clone())?.validate()?;
    }
    let projections: Vec<Projection> = calculation
        .projections
        .iter()
        .map(|projection| serde_json::from_value(projection.clone()))
        .collect::<Result<_, _>>()?;
    let mut identities = BTreeSet::new();
    for projection in &projections {
        projection.validate()?;
        if let Some(id) = &projection.subject_property_id
            && (id.trim().is_empty() || !identities.insert(id.clone()))
        {
            return Err(EngineError::Domain(
                "Identidade de avaliando ausente ou duplicada.".into(),
            ));
        }
    }
    Ok(ResultMeaning { calculation, projections })
}
/// Memória do modelo para o laudo, lida do resultado reconhecido sem recalcular nada.
pub(super) fn model_memory(result: &ResultMeaning, subject_id: &str) -> ModelMemory {
    let calculation = &result.calculation;
    let behavior = calculation.model_behavior.as_ref();
    let equation = behavior.and_then(|b| {
        let function = &b["estimating_function"];
        Some(Equation {
            dependent_scale: function["dependent_scale"].as_str()?.to_string(),
            transformed_scale: function["transformed_scale"].as_str()?.to_string(),
        })
    });
    let coefficients = calculation
        .coefficient_statistics
        .iter()
        .filter_map(|(name, stats)| {
            Some(CoefficientRow {
                name: name.clone(),
                estimate: stats["estimate"].as_f64()?,
                t_statistic: stats["t_statistic"].as_f64(),
                p_value: stats["p_value"].as_f64(),
                confidence_interval: stats["confidence_interval"]["low"]
                    .as_f64()
                    .zip(stats["confidence_interval"]["high"].as_f64()),
                transformation: stats["transformation"].as_str().unwrap_or("identity").to_string(),
            })
        })
        .collect();
    let elasticities = behavior
        .and_then(|b| b["elasticity"]["points"].as_array())
        .and_then(|points| {
            points.iter().find(|p| p["subject_property_id"].as_str() == Some(subject_id))
        })
        .and_then(|point| point["elasticities"].as_object())
        .map(|map| {
            map.iter()
                .map(|(name, entry)| {
                    let value = match entry["value"].as_f64() {
                        Some(value) => PointValue::Value(value),
                        None => PointValue::Unavailable(
                            entry["unavailable_reason"]
                                .as_str()
                                .unwrap_or("Elasticidade não publicada pelo motor.")
                                .to_string(),
                        ),
                    };
                    (name.clone(), value)
                })
                .collect()
        });
    let observations = calculation
        .observations
        .iter()
        .filter_map(|o| {
            Some(ObservedEstimated {
                element_id: o["element_id"].as_str().map(String::from),
                observed: o["observed_original"].as_f64()?,
                estimated: o["fitted_original"].as_f64()?,
            })
        })
        .collect();
    ModelMemory {
        confidence_percent: calculation.confidence_percent,
        dependent_transformation: calculation.dependent_transformation.clone(),
        equation,
        coefficients,
        r_squared: calculation.r_squared,
        adjusted_r_squared: calculation.adjusted_r_squared,
        f_statistic: calculation.f_statistic,
        model_p_value: calculation.model_p_value,
        elasticities,
        observations,
    }
}
pub(super) fn adoption_basis(
    result: &ResultMeaning,
    subject_id: &str,
) -> Result<AdoptionBasis, EngineError> {
    let projection = result
        .projections
        .iter()
        .find(|projection| projection.subject_property_id.as_deref() == Some(subject_id))
        .ok_or_else(|| {
            EngineError::Domain(
                "A execução não produziu projeção válida para este avaliando.".into(),
            )
        })?;
    let evidence = projection.arbitration.as_ref();
    let evidence_reason =
        |key: &str| evidence.and_then(|e| e["unavailable_reasons"][key].as_str()).map(String::from);
    let mut unavailable_reasons = BTreeMap::new();
    let interval_reason = projection.interval_unavailable_reason.clone();
    let admissible = projection.admissible_value_interval.as_ref();
    for (key, absent, reason) in [
        ("confidence_interval", projection.confidence_interval.is_none(), interval_reason.clone()),
        ("prediction_interval", projection.prediction_interval.is_none(), interval_reason),
        (
            "market_value",
            admissible.is_none_or(|a| a.market_value.is_none()),
            evidence_reason("market_value"),
        ),
        ("price", admissible.is_none_or(|a| a.price.is_none()), evidence_reason("price")),
    ] {
        if let (true, Some(reason)) = (absent, reason) {
            unavailable_reasons.insert(key.to_string(), reason);
        }
    }
    Ok(AdoptionBasis {
        subject_id: subject_id.into(),
        point_estimate: projection.point_estimate,
        confidence_interval: projection.confidence_interval.clone(),
        prediction_interval: projection.prediction_interval.clone(),
        arbitration_interval: projection.arbitration_interval.clone(),
        arbitration_unavailable_reason: evidence_reason("arbitration_interval"),
        admissible_value_interval: projection.admissible_value_interval.clone().unwrap_or_default(),
        unavailable_reasons,
        maximum_deviation_percent: evidence.and_then(|e| e["maximum_deviation_percent"].as_f64()),
        sample_count: result.calculation.observation_count,
        statistics: ReportStatistics {
            r_squared: Some(result.calculation.r_squared),
            adjusted_r_squared: Some(result.calculation.adjusted_r_squared),
            f_statistic: result.calculation.f_statistic,
        },
        central_only: false,
    })
}
