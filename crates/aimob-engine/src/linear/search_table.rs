//! Mesa da busca de modelos (`model-search-table`, #717): por candidato da mesa, o sinal de
//! cada regressora na escala original lido sobre a amostra (#799), o intercepto com o motivo
//! de não ter esse sinal (1.1.0, #122) e a projeção de cada avaliando pela rotina da
//! regressão do mesmo modelo.

use super::behavior::Projector;
use super::models::{ModelSearchRequest, NamedProjection, RegressionRequest};
use super::regression::estimate;
use super::transforms::transform_derivative;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}

/// A published version of the contract: who produces it and what it adds to the table.
struct Edition {
    version: &'static str,
    document: &'static [u8],
    producer: &'static str,
    publishes_intercept: bool,
}

const EDITION_1_0_0: Edition = Edition {
    version: "1.0.0",
    document: include_bytes!("../../../../protocols/model-search-table/1.0.0.json"),
    producer: "2.12.0",
    publishes_intercept: false,
};
const EDITION_1_1_0: Edition = Edition {
    version: "1.1.0",
    document: include_bytes!("../../../../protocols/model-search-table/1.1.0.json"),
    producer: PRODUCER,
    publishes_intercept: true,
};

/// Producer of searches published under the current contract.
pub const PRODUCER: &str = "2.13.0";

impl Edition {
    fn contract(&self) -> Contract {
        Contract {
            version: self.version.into(),
            sha256: crate::canonical::sha256_hex(self.document),
        }
    }
    fn of(reference: &Contract) -> Option<&'static Self> {
        [&EDITION_1_0_0, &EDITION_1_1_0]
            .into_iter()
            .find(|edition| edition.contract() == *reference)
    }
}

/// Current contract: every candidate also publishes its intercept.
pub fn contract() -> Contract {
    EDITION_1_1_0.contract()
}

/// Contract of searches sealed before that; they are recognized and replayed as they were,
/// without the intercept.
pub fn contract_1_0_0() -> Contract {
    EDITION_1_0_0.contract()
}

/// Producer of a search published under a validated reference.
pub fn producer(reference: &Contract) -> &'static str {
    Edition::of(reference).map_or(PRODUCER, |edition| edition.producer)
}

pub fn validate(reference: Option<&Contract>) -> Result<(), String> {
    match reference {
        Some(reference) if Edition::of(reference).is_none() => {
            Err("Versão ou hash do contrato da mesa da busca divergente.".into())
        }
        _ => Ok(()),
    }
}

/// Direction (±1) in which `kind` moves with its argument over `values`, from the sign of g′.
/// Zero derivatives do not decide; a sign change means g is not monotone over the sample.
fn direction(kind: &str, values: &[f64]) -> Result<f64, String> {
    let mut found: Option<f64> = None;
    for &value in values {
        let derivative = transform_derivative(value, kind)?;
        if derivative == 0.0 {
            continue;
        }
        let sign = derivative.signum();
        if found.is_some_and(|previous| previous != sign) {
            return Err(format!(
                "A transformação '{kind}' não é monótona sobre a amostra: o sinal na escala original não é definido."
            ));
        }
        found = Some(sign);
    }
    Ok(found.unwrap_or(1.0))
}

/// Sign of the effect of a regressor on Y in the original scale: sign(β)·sign(g′(x))·sign(h′(y))
/// over the samples of the regressor and of Y (dY/dz = 1/h′(Y) has the sign of h′).
pub fn original_scale_sign(
    coefficient: f64,
    dependent_kind: &str,
    dependent_values: &[f64],
    regressor_kind: &str,
    regressor_values: &[f64],
) -> Result<f64, String> {
    let direction =
        direction(dependent_kind, dependent_values)? * direction(regressor_kind, regressor_values)?;
    Ok(coefficient.signum() * direction)
}

/// Original-scale sign of one coefficient as published in the table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignReading {
    /// `positive`, `negative` or `zero`; absent when the transformation is not monotone.
    pub sign: Option<String>,
    pub contrary_to_expected: bool,
    pub unavailable_reason: Option<String>,
}

impl SignReading {
    pub fn read(sign: &Result<f64, String>, expected: Option<&str>) -> Self {
        match sign {
            Ok(value) => {
                let label = if *value > 0.0 {
                    "positive"
                } else if *value < 0.0 {
                    "negative"
                } else {
                    "zero"
                };
                Self {
                    sign: Some(label.into()),
                    contrary_to_expected: expected.is_some_and(|expected| {
                        matches!(expected, "positive" | "negative") && expected != label
                    }),
                    unavailable_reason: None,
                }
            }
            Err(reason) => Self {
                sign: None,
                contrary_to_expected: false,
                unavailable_reason: Some(reason.clone()),
            },
        }
    }
}

const INTERCEPT_WITHOUT_SIGN: &str = "o sinal na escala original é o do efeito de uma regressora sobre Y, e o intercepto não multiplica regressora.";

/// Intercept of a candidate as published in the table: its coefficient, and why the
/// original-scale sign does not apply to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Intercept {
    pub coefficient: f64,
    pub sign_not_applicable_reason: String,
}

impl Intercept {
    /// `None` under the contracts that do not publish it.
    pub fn publish(reference: Option<&Contract>, coefficient: f64) -> Option<Self> {
        reference.and_then(Edition::of).filter(|edition| edition.publishes_intercept).map(|_| {
            Self { coefficient, sign_not_applicable_reason: INTERCEPT_WITHOUT_SIGN.into() }
        })
    }
}

/// Projection of every subject by the regression routine of the same model.
pub fn project(
    request: &ModelSearchRequest,
    scale: &str,
    variables: &[String],
    transforms: &[String],
) -> Vec<Value> {
    let transformations: BTreeMap<_, _> =
        variables.iter().cloned().zip(transforms.iter().cloned()).collect();
    let regression = serde_json::from_value::<RegressionRequest>(json!({
        "rows": request.rows,
        "dependent_variable": request.dependent_variable,
        "dependent_transformation": scale,
        "independent_variables": variables,
        "transformations": transformations,
        "confidence_level": request.confidence_level,
        "numerical_contract": super::least_squares::numerical_contract(),
        // The table contract names y-retransformation/1.0.0; another one needs a new version of it.
        "retransformation_contract": super::retransformation::historical_contract(),
        "retransformation_method": "inverse_function",
    }))
    .map_err(|error| error.to_string());
    let fitted = regression.and_then(|regression| {
        super::regression::validate_contracts(&regression)?;
        let estimation = estimate(&regression)?;
        Ok((regression, estimation))
    });
    request
        .projections
        .iter()
        .map(|subject| {
            let projected =
                fitted.as_ref().map_err(Clone::clone).and_then(|(regression, estimation)| {
                    Projector::new(regression, estimation).estimate_with_intervals(&subject.values)
                });
            labelled(subject, projected)
        })
        .collect()
}

fn labelled(subject: &NamedProjection, projected: Result<Value, String>) -> Value {
    let mut value = projected.unwrap_or_else(|reason| {
        json!({"point_estimate": null, "confidence_interval": null, "unavailable_reason": reason})
    });
    value["subject_property_id"] = json!(subject.subject_property_id);
    value["designation"] = json!(subject.designation);
    value
}
