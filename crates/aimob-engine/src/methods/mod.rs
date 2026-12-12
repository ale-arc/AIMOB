//! Meaning belongs to the method; queue, tenant and attempt state belong to the runtime.
mod factors;
pub mod memory;
mod regression;
mod search;

use crate::{EngineError, canonical::canonical_hash};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    #[serde(rename = "regression")]
    Regression,
    #[serde(rename = "model-search")]
    ModelSearch,
    #[serde(rename = "factors")]
    Factors,
}
impl TryFrom<&str> for Method {
    type Error = EngineError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "regression" => Ok(Self::Regression),
            "model-search" => Ok(Self::ModelSearch),
            "factors" => Ok(Self::Factors),
            other => Err(EngineError::UnsupportedMethod(other.into())),
        }
    }
}
impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Regression => "regression",
            Self::ModelSearch => "model-search",
            Self::Factors => "factors",
        }
    }
}

#[derive(Clone, Debug)]
enum Prepared {
    Regression(Box<crate::linear::RegressionRequest>),
    Search(Box<crate::linear::ModelSearchRequest>),
    Factors(Box<factors::Input>),
    FactorPreparation(Box<crate::factors::source_contract::Request>),
    FactorHomogenization(Box<crate::factors::homogenization::Request>),
    FactorSanitationPreview(Box<crate::factors::sanitation_preview::Request>),
    FactorMeanInterval(Box<crate::factors::mean_interval::Request>),
}
#[derive(Clone, Debug)]
pub struct Command {
    prepared: Prepared,
    wire: Value,
}
impl Command {
    pub fn decode(method: Method, wire: Value) -> Result<Self, EngineError> {
        let prepared = match method {
            Method::Regression => Prepared::Regression(Box::new(regression::prepare(&wire)?)),
            Method::ModelSearch => Prepared::Search(Box::new(search::prepare(&wire)?)),
            Method::Factors if wire.get("mean_interval_contract").is_some() => {
                Prepared::FactorMeanInterval(Box::new(crate::factors::mean_interval::prepare(
                    &wire,
                )?))
            }
            Method::Factors if wire.get("sanitation_preview_contract").is_some() => {
                Prepared::FactorSanitationPreview(Box::new(
                    crate::factors::sanitation_preview::prepare(&wire)?,
                ))
            }
            Method::Factors if wire.get("homogenization_contract").is_some() => {
                Prepared::FactorHomogenization(Box::new(crate::factors::homogenization::prepare(
                    &wire,
                )?))
            }
            Method::Factors if wire.get("sources_contract").is_some() => {
                Prepared::FactorPreparation(Box::new(crate::factors::source_contract::prepare(
                    &wire,
                )?))
            }
            Method::Factors => Prepared::Factors(Box::new(factors::prepare(&wire)?)),
        };
        Ok(Self { prepared, wire })
    }
    /// The original queued input, read in place.
    pub fn wire(&self) -> &Value {
        &self.wire
    }
    /// Storage encoding preserves the original queued input, including its canonical identity.
    pub fn into_wire(self) -> Value {
        self.wire
    }
    pub fn method(&self) -> Method {
        match self.prepared {
            Prepared::Regression(_) => Method::Regression,
            Prepared::Search(_) => Method::ModelSearch,
            Prepared::Factors(_)
            | Prepared::FactorPreparation(_)
            | Prepared::FactorHomogenization(_)
            | Prepared::FactorSanitationPreview(_)
            | Prepared::FactorMeanInterval(_) => Method::Factors,
        }
    }
    pub fn execute(self) -> Result<RecognizedResult, EngineError> {
        self.execute_observed(&|_| std::ops::ControlFlow::Continue(()))
    }
    /// Executes under an observer. Only the model search reports progress and can be stopped,
    /// with `EngineError::Cancelled`; the other methods are fast and ignore the observer.
    pub fn execute_observed(
        self,
        observer: crate::linear::model_search::SearchObserver<'_>,
    ) -> Result<RecognizedResult, EngineError> {
        let method = self.method();
        let wire = match self.prepared {
            Prepared::Regression(request) => regression::execute(&request)?,
            Prepared::Search(request) => search::execute(&request, observer)?,
            Prepared::Factors(input) => factors::execute(&input)?,
            Prepared::FactorPreparation(input) => {
                crate::factors::source_contract::execute(&input, self.wire)?
            }
            Prepared::FactorHomogenization(input) => {
                crate::factors::homogenization::execute(&input, self.wire)?
            }
            Prepared::FactorSanitationPreview(input) => {
                crate::factors::sanitation_preview::execute(*input, self.wire)?
            }
            Prepared::FactorMeanInterval(input) => {
                crate::factors::mean_interval::execute(*input, self.wire)?
            }
        };
        RecognizedResult::decode(method, wire)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}
impl Interval {
    fn validate(&self) -> Result<(), EngineError> {
        if !self.low.is_finite() || !self.high.is_finite() || self.low > self.high {
            return Err(EngineError::Domain("Intervalo de resultado inválido.".into()));
        }
        Ok(())
    }
}
/// A.10 intersections: market value with the IC, price with the IP.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct AdmissibleIntervals {
    #[serde(default)]
    pub market_value: Option<Interval>,
    #[serde(default)]
    pub price: Option<Interval>,
}
#[derive(Clone, Debug)]
pub struct AdoptionBasis {
    pub subject_id: String,
    pub point_estimate: f64,
    pub confidence_interval: Option<Interval>,
    /// Results sealed before the profile rules carry `None` and are read as prior to them.
    pub prediction_interval: Option<Interval>,
    pub arbitration_interval: Option<Interval>,
    /// Set when the engine evaluated the field and declared it unavailable; `None` with no
    /// field means the result predates the rule.
    pub arbitration_unavailable_reason: Option<String>,
    pub admissible_value_interval: AdmissibleIntervals,
    /// The engine's own reason for each absent interval, keyed `confidence_interval`,
    /// `prediction_interval`, `market_value` and `price`.
    pub unavailable_reasons: BTreeMap<String, String>,
    /// 8.2.1.5 limit the field was built with, when the profile declared it.
    pub maximum_deviation_percent: Option<f64>,
    pub sample_count: usize,
    pub statistics: ReportStatistics,
    /// Only the central estimate can be adopted (qualified factor IC80, #47): the value must be
    /// the point estimate and no arbitration happens.
    pub central_only: bool,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct ReportStatistics {
    pub r_squared: Option<f64>,
    pub adjusted_r_squared: Option<f64>,
    pub f_statistic: Option<f64>,
}
#[derive(Clone, Debug)]
enum Meaning {
    Regression(Box<regression::ResultMeaning>),
    Search(Box<crate::linear::ModelSearchResult>),
    Factors(Box<factors::ResultMeaning>),
    FactorPreparation(Box<crate::factors::source_contract::PreparedResult>),
    FactorHomogenization(Box<crate::factors::homogenization::ResultMeaning>),
    FactorSanitationPreview(Box<crate::factors::sanitation_preview::ResultMeaning>),
    FactorMeanInterval(Box<crate::factors::mean_interval::ResultMeaning>),
}
/// Central market-value basis of a qualified IC80: C, I, B and I∩B of the same subject; price,
/// IP and arbitration have no basis. Outside the scope the named reasons are the refusal.
fn factor_mean_interval_basis(
    result: &crate::factors::mean_interval::ResultMeaning,
    subject_id: &str,
) -> Result<AdoptionBasis, EngineError> {
    if result.subject_property_id != subject_id {
        return Err(EngineError::Domain("IC80 candidato pertence a outro avaliando.".into()));
    }
    let Some(qualified) = &result.qualified else {
        let mut reason =
            "IC80 candidato não qualificado: adoção pontual e intervalar indisponíveis.".to_owned();
        if !result.reasons.is_empty() {
            reason.push(' ');
            reason.push_str(&result.reasons.join(" "));
        }
        return Err(EngineError::Domain(reason));
    };
    let interval = |b: crate::factors::mean_interval::Bounds| {
        let interval = Interval { low: b.lower, high: b.upper };
        interval.validate().map(|()| interval)
    };
    let no_price =
        "O IC80 da média dos fatores não é intervalo de predição: preço e IP não são suportados.";
    Ok(AdoptionBasis {
        subject_id: subject_id.into(),
        point_estimate: qualified.center,
        confidence_interval: Some(interval(qualified.interval)?),
        prediction_interval: None,
        arbitration_interval: Some(interval(qualified.band)?),
        arbitration_unavailable_reason: None,
        admissible_value_interval: AdmissibleIntervals {
            market_value: Some(interval(qualified.intersection)?),
            price: None,
        },
        unavailable_reasons: BTreeMap::from([
            ("prediction_interval".to_string(), no_price.to_string()),
            ("price".to_string(), no_price.to_string()),
        ]),
        maximum_deviation_percent: None,
        sample_count: qualified.count,
        statistics: ReportStatistics::default(),
        central_only: true,
    })
}
#[derive(Clone, Debug)]
pub struct RecognizedResult {
    wire: Value,
    meaning: Meaning,
}
impl RecognizedResult {
    pub fn decode(method: Method, wire: Value) -> Result<Self, EngineError> {
        let meaning = match method {
            Method::Regression => Meaning::Regression(Box::new(regression::recognize(&wire)?)),
            Method::ModelSearch => Meaning::Search(Box::new(search::recognize(&wire)?)),
            Method::Factors if wire.get("mean_interval_contract").is_some() => {
                Meaning::FactorMeanInterval(Box::new(crate::factors::mean_interval::recognize(
                    &wire,
                )?))
            }
            Method::Factors if wire.get("sanitation_preview_contract").is_some() => {
                Meaning::FactorSanitationPreview(Box::new(
                    crate::factors::sanitation_preview::recognize(&wire)?,
                ))
            }
            Method::Factors if wire.get("homogenization_contract").is_some() => {
                Meaning::FactorHomogenization(Box::new(crate::factors::homogenization::recognize(
                    &wire,
                )?))
            }
            Method::Factors if wire.get("sources_contract").is_some() => {
                Meaning::FactorPreparation(Box::new(crate::factors::source_contract::recognize(
                    &wire,
                )?))
            }
            Method::Factors => Meaning::Factors(Box::new(factors::recognize(&wire)?)),
        };
        Ok(Self { wire, meaning })
    }
    /// A search produces candidates, never an adopted estimate.
    pub fn adoption_basis(&self, subject_id: &str) -> Result<AdoptionBasis, EngineError> {
        match &self.meaning {
            Meaning::Regression(result) => regression::adoption_basis(result, subject_id),
            Meaning::Factors(result) => factors::adoption_basis(result, subject_id),
            Meaning::Search(_) => Err(EngineError::Domain(
                "A busca de modelos não produz estimativa adotável por avaliando.".into(),
            )),
            Meaning::FactorPreparation(result) => Err(EngineError::Domain(
                if result.subject_property_id != subject_id {
                    "A preparação de fatores pertence a outro avaliando."
                } else {
                    "Preparação de fatores não produz estimativa adotável."
                }
                .into(),
            )),
            Meaning::FactorHomogenization(result) => Err(EngineError::Domain(
                if result.subject_property_id != subject_id {
                    "A matemática limitada pertence a outro avaliando."
                } else {
                    "Matemática limitada de fatores não produz base elegível para adoção."
                }
                .into(),
            )),
            Meaning::FactorSanitationPreview(result) => Err(EngineError::Domain(
                if result.subject_property_id != subject_id {
                    "A prévia de saneamento pertence a outro avaliando."
                } else {
                    "Prévia somente leitura não produz base elegível para adoção."
                }
                .into(),
            )),
            Meaning::FactorMeanInterval(result) => factor_mean_interval_basis(result, subject_id),
        }
    }
    /// Memória do modelo para o laudo; só a regressão a publica.
    pub fn model_memory(&self, subject_id: &str) -> Option<memory::ModelMemory> {
        match &self.meaning {
            Meaning::Regression(result) => Some(regression::model_memory(result, subject_id)),
            Meaning::Factors(_)
            | Meaning::Search(_)
            | Meaning::FactorPreparation(_)
            | Meaning::FactorHomogenization(_)
            | Meaning::FactorSanitationPreview(_)
            | Meaning::FactorMeanInterval(_) => None,
        }
    }
    /// Documentary evidence of the IC80 candidate for one subject; never an adoption basis.
    pub fn factor_document_evidence(
        &self,
        subject_id: &str,
    ) -> Result<crate::factors::mean_interval::DocumentEvidence<'_>, EngineError> {
        match &self.meaning {
            Meaning::FactorMeanInterval(_) => {
                crate::factors::mean_interval::document_evidence(&self.wire, subject_id)
            }
            _ => Err(EngineError::Domain(
                "Evidência documental própria exige novo resultado F5 reconhecido.".into(),
            )),
        }
    }
    /// Individual sample acts use an existing recognized preview as context only.
    pub fn factor_sample_plan<'a>(
        &'a self,
        command: &'a crate::factors::sample_judgments::Command,
        continuation: Option<&crate::factors::sample_judgments::ConfirmedPrefixFacts>,
    ) -> Result<crate::factors::sample_judgments::Plan<'a>, EngineError> {
        match &self.meaning {
            Meaning::FactorSanitationPreview(_) => {
                crate::factors::sample_judgments::admit_prefix(&self.wire, command, continuation)
            }
            _ => Err(EngineError::Domain(
                "Atos de fatores exigem prévia F3 reconhecida; nenhuma família histórica é promovida."
                    .into(),
            )),
        }
    }
    /// Normative profile reference the homogenization sealed into a recognized IC80 (#47), read
    /// in place; `None` for any other result.
    pub fn factor_mean_interval_profile(&self) -> Option<&Value> {
        match &self.meaning {
            Meaning::FactorMeanInterval(_) => {
                Some(&self.wire["homogenizationEvidence"]["normativeComponents"]["profile"])
            }
            _ => None,
        }
    }
    /// Review requirements a regression froze under the professional review regime, read in
    /// place; `None` for a regression prior to the regime and for any other method.
    pub fn regression_review_requirements(&self) -> Option<&Value> {
        match &self.meaning {
            Meaning::Regression(_) if crate::linear::review_requirements::applies(&self.wire) => {
                Some(&self.wire["review_requirements"])
            }
            _ => None,
        }
    }
    /// Estimator of Y a regression published, read in place; `Null` when the regression predates
    /// it, `None` for any other method.
    pub fn regression_retransformation_details(&self) -> Option<&Value> {
        match &self.meaning {
            Meaning::Regression(_) => Some(&self.wire["retransformation_details"]),
            _ => None,
        }
    }
    pub fn search_result(&self) -> Option<&crate::linear::ModelSearchResult> {
        if let Meaning::Search(result) = &self.meaning { Some(result) } else { None }
    }
    pub fn hash(&self) -> Result<String, EngineError> {
        canonical_hash(&self.wire).map_err(EngineError::Canonicalization)
    }
    /// Only transport/storage adapters serialize a recognized result; no normalization rewrites history.
    pub fn into_wire(self) -> Value {
        self.wire
    }
}
