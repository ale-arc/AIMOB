//! Data models, DTOs, and serialization invariants for factor treatment.
//!
//! Enforces exact structural compatibility with the JSON Schema specification
//! (`protocols/method-execution/1.0.0/methods/direct_comparative_factors/result.schema.json`)
//! and explicitly forbids any declaration of O2 parity across all DTOs, metadata,
//! and state, conforming to the acceptance criteria of CG-WORKER-FACTORS-COMPAT.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SubjectKind {
    AppraisedProperty,
    ParadigmSituation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectDeclaration {
    pub kind: SubjectKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub justification: Option<String>,
    pub typology: String,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceApplicationField {
    pub characteristics: Vec<String>,
    pub typology: String,
    pub region: String,
    pub valid_until: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorSource {
    pub id: String,
    pub origin: String,
    pub attributes: BTreeMap<String, String>,
    pub reviewed_at: String,
    pub application_field: SourceApplicationField,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclaredFactor {
    pub name: String,
    pub value: f64,
    pub source_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorElement {
    pub id: String,
    pub observed_unit_price: f64,
    pub factors: Vec<DeclaredFactor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfferFactor {
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub justification: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanitationChoice {
    pub criterion: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_level: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactorTreatmentRequest {
    pub subject: SubjectDeclaration,
    pub reference_date: String,
    pub sources: Vec<FactorSource>,
    pub elements: Vec<FactorElement>,
    pub offer_factor: OfferFactor,
    pub sanitation: SanitationChoice,
    #[serde(default = "default_profile")]
    pub profile: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_document: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<serde_json::Value>,
}

fn default_profile() -> serde_json::Value {
    serde_json::json!({
        "classification": "official",
        "edition": "2011",
        "label": "ABNT NBR 14653-2:2011",
        "profileHash": "7c2bfa97f5a6fd011fb2f4d7801556aa7d0a633f917a350d6324393f9e70cb39",
        "profileId": "NBR14653-2",
        "profileVersion": "2011.v4"
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorContribution {
    pub name: String,
    pub value: f64,
    pub contribution: f64,
    pub source_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ElementHomogenization {
    pub id: String,
    pub observed_unit_price: f64,
    pub contributions: Vec<FactorContribution>,
    pub contribution_sum: f64,
    pub adjustment_multiplier: f64,
    pub offer_factor: f64,
    pub homogenized_unit_price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubjectCharacterization {
    pub kind: String,
    pub table3_item_id: String,
    pub foundation_grade_ceiling: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SanitationRound {
    pub round: usize,
    pub active_element_ids: Vec<String>,
    pub mean: f64,
    pub standard_deviation: f64,
    pub candidate_element_id: String,
    pub candidate_deviation: f64,
    pub statistic: Option<f64>,
    pub threshold: Option<f64>,
    pub decision: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SanitationTrail {
    pub criterion: String,
    pub confidence_level: Option<f64>,
    pub rounds: Vec<SanitationRound>,
    pub excluded_element_ids: Vec<String>,
    pub stopped_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorDiagnostic {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statistic: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p_value: Option<f64>,
    pub status: String,
    pub execution_status: String,
    pub message: String,
    pub details: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorSetElementFraming {
    pub element_id: String,
    pub adjustment_multiplier: f64,
    pub grade: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorSetFraming {
    pub grade: Option<String>,
    pub interval_source: String,
    pub interval: Option<Interval>,
    pub elements: Vec<FactorSetElementFraming>,
    pub outside_element_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FoundationFraming {
    pub candidate_grade: Option<String>,
    pub points: Option<i32>,
    pub is_final: bool,
    pub missing_professional_items: Vec<String>,
    pub pending_additional_requirements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorNormativeCheck {
    pub id: String,
    pub label: String,
    pub reference: String,
    pub reference_id: String,
    pub status: String,
    pub impact: String,
    pub message: String,
    pub group: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_grade: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorTreatmentCompliance {
    pub profile: serde_json::Value,
    pub automatic_foundation_ceiling: Option<String>,
    pub factor_set: FactorSetFraming,
    pub precision_grade: Option<String>,
    pub precision_state: Option<String>,
    pub precision_unclassified_reason: Option<String>,
    pub interval_relative_width: Option<f64>,
    pub arbitration_interval: Option<Interval>,
    pub admissible_value_interval: Option<Interval>,
    pub unavailable_reasons: BTreeMap<String, String>,
    pub foundation_framing: FoundationFraming,
    pub is_final: bool,
    pub normative_warning: String,
    pub checks: Vec<FactorNormativeCheck>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FactorTreatmentResult {
    pub input_hash: String,
    pub elements: Vec<ElementHomogenization>,
    pub characterization: SubjectCharacterization,
    pub sanitation: SanitationTrail,
    pub diagnostics: BTreeMap<String, FactorDiagnostic>,
    pub active_element_ids: Vec<String>,
    pub central_estimate: f64,
    pub standard_deviation: f64,
    pub mean_confidence_interval: Interval,
    pub confidence_level: f64,
    pub compliance: FactorTreatmentCompliance,
}

/// Recursively scans JSON values to ensure that no DTO, state, report, or metadata declares
/// an O2 parity claim.
///
/// Under ADR 0039 and Ticket #472, the factor treatment worker runs purely as an observable
/// compatibility layer (CG-WORKER-FACTORS-COMPAT) and must never assert O2 parity,
/// normative completeness, institutional approval, or equivalence to O2-tier solvers.
pub fn validate_no_o2_parity_claim(value: &serde_json::Value) -> Result<(), String> {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let lower_key = k.to_ascii_lowercase();
                if lower_key == "o2"
                    || lower_key == "o2_parity"
                    || lower_key == "parity_o2"
                    || lower_key == "o2_claim"
                    || lower_key == "claim_o2"
                {
                    return Err(format!(
                        "Declaração de paridade O2 proibida encontrada no campo '{k}'. O worker de fatores opera estritamente em modo de compatibilidade."
                    ));
                }
                if let serde_json::Value::String(s) = v {
                    let lower_val = s.to_ascii_lowercase();
                    if lower_key.contains("parity")
                        && (lower_val == "o2" || lower_val.contains("o2_parity"))
                    {
                        return Err(format!(
                            "Declaração de paridade O2 proibida encontrada no valor de '{k}': '{s}'."
                        ));
                    }
                    if lower_key.contains("claim") && lower_val.contains("o2") {
                        return Err(format!(
                            "Alegação de conformidade O2 proibida encontrada no valor de '{k}': '{s}'."
                        ));
                    }
                }
                validate_no_o2_parity_claim(v)?;
            }
        }
        serde_json::Value::Array(list) => {
            for item in list {
                validate_no_o2_parity_claim(item)?;
            }
        }
        serde_json::Value::String(s) => {
            let lower = s.to_ascii_lowercase();
            if lower == "o2_parity" || lower == "parity_o2" || lower == "claim_o2" {
                return Err(format!("Declaração de paridade O2 proibida: '{s}'."));
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rejects_o2_parity_in_payload() {
        let bad_payload = serde_json::json!({
            "parity": "O2",
            "subject": {
                "kind": "appraised_property",
                "identifier": "AV-1",
                "typology": "urban_residential",
                "region": "Centro"
            }
        });
        assert!(validate_no_o2_parity_claim(&bad_payload).is_err());

        let bad_field = serde_json::json!({
            "o2_parity": true
        });
        assert!(validate_no_o2_parity_claim(&bad_field).is_err());

        let good_payload = serde_json::json!({
            "status": "met",
            "scope": "worker.factors-compat"
        });
        assert!(validate_no_o2_parity_claim(&good_payload).is_ok());
    }
}
