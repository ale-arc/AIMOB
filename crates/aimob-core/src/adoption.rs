//! Base para adoção exposta à interface: os mesmos números que a guarda de `decisions` compara,
//! já em texto decimal canônico, para que o valor pré-preenchido e a guarda nunca divirjam.

use crate::{CoreError, Result, models::FrozenCalculation};
use aimob_engine::methods::{AdoptionBasis, Interval};
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;
use uuid::Uuid;

/// Casas decimais com que o núcleo lê a estimativa do motor e compara o valor adotado.
const ADOPTION_SCALE: usize = 8;

/// Converte um número do motor no decimal que a guarda de adoção compara (8 casas).
pub fn engine_decimal(value: f64) -> Result<Decimal> {
    format!("{:.*}", ADOPTION_SCALE, value)
        .parse::<Decimal>()
        .map_err(|_| CoreError::invalid("Estimativa inválida."))
}

/// Intervalo com limites em texto decimal canônico.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DecimalInterval {
    pub low: String,
    pub high: String,
}

/// Interseções de A.10: valor de mercado com o IC, preço com o IP.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdmissibleView {
    pub market_value: Option<DecimalInterval>,
    pub price: Option<DecimalInterval>,
}

/// Base para adoção de um par execução/avaliando, pronta para exibir e pré-preencher.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdoptionView {
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub method: crate::models::ExecutionMethod,
    pub unit: String,
    /// Estimativa de tendência central exatamente como a guarda do Grau III a compara.
    pub point_estimate: String,
    pub confidence_interval: Option<DecimalInterval>,
    pub prediction_interval: Option<DecimalInterval>,
    pub arbitration_interval: Option<DecimalInterval>,
    pub admissible_value_interval: AdmissibleView,
    pub maximum_deviation_percent: Option<f64>,
    /// Motivo do motor para cada valor ausente: `confidence_interval`, `prediction_interval`,
    /// `arbitration_interval`, `market_value` e `price`.
    pub unavailable_reasons: BTreeMap<String, String>,
}

/// Lê a base para adoção do avaliando na execução congelada, sem recalcular nada.
pub fn view(frozen: &FrozenCalculation, subject_id: Uuid) -> Result<AdoptionView> {
    if !frozen.document.subjects.iter().any(|subject| subject.id == subject_id) {
        return Err(CoreError::invalid("O resultado não pertence a este avaliando."));
    }
    let basis = frozen
        .recognized
        .adoption_basis(&subject_id.to_string())
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    from_basis(frozen, subject_id, &basis)
}

fn from_basis(
    frozen: &FrozenCalculation,
    subject_id: Uuid,
    basis: &AdoptionBasis,
) -> Result<AdoptionView> {
    let mut unavailable_reasons = basis.unavailable_reasons.clone();
    if let Some(reason) = &basis.arbitration_unavailable_reason {
        unavailable_reasons.insert("arbitration_interval".into(), reason.clone());
    }
    Ok(AdoptionView {
        execution_id: frozen.execution.id,
        subject_id,
        method: frozen.execution.method,
        unit: frozen.document.dependent.unit.clone(),
        point_estimate: engine_decimal(basis.point_estimate)?.to_string(),
        confidence_interval: interval(basis.confidence_interval.as_ref())?,
        prediction_interval: interval(basis.prediction_interval.as_ref())?,
        arbitration_interval: interval(basis.arbitration_interval.as_ref())?,
        admissible_value_interval: AdmissibleView {
            market_value: interval(basis.admissible_value_interval.market_value.as_ref())?,
            price: interval(basis.admissible_value_interval.price.as_ref())?,
        },
        maximum_deviation_percent: basis.maximum_deviation_percent,
        unavailable_reasons,
    })
}

fn interval(source: Option<&Interval>) -> Result<Option<DecimalInterval>> {
    source
        .map(|interval| {
            Ok(DecimalInterval {
                low: engine_decimal(interval.low)?.to_string(),
                high: engine_decimal(interval.high)?.to_string(),
            })
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_decimal_keeps_eight_places_and_rounds_the_ninth() {
        assert_eq!(engine_decimal(6523.413729154).unwrap().to_string(), "6523.41372915");
        assert_eq!(engine_decimal(6500.0).unwrap().to_string(), "6500.00000000");
        assert_eq!(engine_decimal(0.000000016).unwrap().to_string(), "0.00000002");
    }

    #[test]
    fn displayed_text_is_what_the_guard_compares() {
        let estimate = 6523.413729154_f64;
        let text = engine_decimal(estimate).unwrap().to_string();
        let parsed = crate::decisions::parse_adopted_value(&text).unwrap();
        assert_eq!(parsed, engine_decimal(estimate).unwrap());
        let altered = crate::decisions::parse_adopted_value("6523.41372916").unwrap();
        assert_ne!(altered, engine_decimal(estimate).unwrap());
    }
}
