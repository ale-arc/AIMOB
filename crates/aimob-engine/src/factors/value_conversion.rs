//! Candidate magnitudes of the IC80 components in the same frozen reference (F5, #707).
//!
//! A deterministic unit ↔ total transformation by the declared positive base of that reference.
//! It is not another statistical family: the width stays the original published one, coverage
//! is not inherited, the paradigm is not carried to the appraised property and nothing becomes
//! an adoption basis.
use super::mean_interval::DocumentEvidence;
use super::source_contract::{Contract, PriceBasis, ValueCategory};
use crate::{EngineError, canonical::canonical_hash};
use serde_json::{Value, json};

const COMPONENTS: [&str; 5] =
    ["center", "halfWidth", "candidateInterval", "profileBand", "intersection"];

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-value-conversion/1.0.0.json"
    ))
    .expect("bundled factor conversion protocol")
}

/// Identity of the conversion contract: protocol and schemas, canonically hashed.
pub fn contract() -> Contract {
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-value-conversion/schemas-1.0.0.json"
    ))
    .expect("bundled factor conversion schemas");
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&json!({"protocol":protocol(),"schemas":schemas}))
            .expect("finite factor conversion contract"),
    }
}

/// Identity of the conversion procedure declared by the protocol.
pub fn conversion_ref() -> Value {
    let conversion = &protocol()["conversion"];
    json!({
        "conversionId": conversion["conversionId"],
        "conversionVersion": conversion["conversionVersion"],
        "conversionHash": canonical_hash(conversion).expect("finite conversion policy"),
    })
}

fn number(source: &Value, category: &ValueCategory, base: f64) -> Value {
    if source["state"] == "unavailable" {
        return source.clone();
    }
    match source["value"].as_f64().and_then(|value| category.convert(value, base)) {
        Some(value) => json!({"state": "computed", "value": value, "reason": null}),
        None => json!({"state": "unavailable", "value": null,
            "reason": "Conversão não representável; overflow e underflow não recebem zero fabricado."}),
    }
}

fn interval(source: &Value, category: &ValueCategory, base: f64) -> Value {
    if source["state"] == "unavailable" {
        return source.clone();
    }
    let converted = source["lower"]
        .as_f64()
        .zip(source["upper"].as_f64())
        .and_then(|(lower, upper)| category.convert(lower, base).zip(category.convert(upper, base)))
        .filter(|(lower, upper)| lower < upper);
    let mut result = source.clone();
    if let Some((lower, upper)) = converted {
        result["lower"] = json!(lower);
        result["upper"] = json!(upper);
    } else {
        result["state"] = json!("unavailable");
        result["lower"] = Value::Null;
        result["upper"] = Value::Null;
        result["reason"] = json!(
            "Limites convertidos não representáveis ou indistintos; sem truncamento, intervalo zero ou cobertura fabricada."
        );
    }
    result
}

/// Projects the recognized components with the base of the same frozen reference. `source` is
/// the already verified origin of the documentary plan.
pub fn project(evidence: &DocumentEvidence<'_>, source: Value) -> Result<Value, EngineError> {
    let invalid = |message: &str| EngineError::Domain(message.into());
    let price: PriceBasis = serde_json::from_value(evidence.preparation["priceBasis"].clone())
        .map_err(|_| invalid("Base de preço do IC80 não reconhecida."))?;
    let category = &price.category;
    let (key, _, base_unit) = category.base().ok_or_else(|| invalid("Categoria sem base."))?;
    let (modeled_unit, complementary_unit) =
        category.units().ok_or_else(|| invalid("Unidades de conversão ausentes."))?;
    let (complementary_category, operation) = category.complementary();
    let base = price.reference_base;
    let reference = &evidence.preparation["reference"];
    if !base.is_finite()
        || base <= 0.0
        || reference["values"][key].as_f64() != Some(base)
        || modeled_unit != price.unit
    {
        return Err(invalid(
            "Base ou unidade diverge da mesma referência congelada, ou não é finita e positiva.",
        ));
    }
    let components = evidence.mean_interval;
    let mut original = json!({});
    let mut converted = json!({});
    for field in COMPONENTS {
        original[field] = components[field].clone();
        converted[field] = if field == "center" || field == "halfWidth" {
            number(&components[field], category, base)
        } else {
            interval(&components[field], category, base)
        };
    }
    let available = COMPONENTS.iter().filter(|field| converted[**field]["state"] == "computed");
    let state = match available.count() {
        5 => "computed_limited",
        0 => "unavailable",
        _ => "partial",
    };
    Ok(json!({
        "contract": contract(), "conversionRef": conversion_ref(),
        "classification": "limited_reference_value_conversion", "state": state, "source": source,
        "target": {"state": "same_frozen_reference", "reference": reference,
            "correspondence": components["target"]["correspondence"],
            "passageToAppraisedProperty": "not_performed"},
        "originalMagnitude": {"category": category.kind(), "unit": modeled_unit},
        "complementaryMagnitude": {"category": complementary_category, "unit": complementary_unit},
        "base": {"key": key, "label": price.base_label, "unit": base_unit, "value": base,
            "source": price.source},
        "operation": operation, "original": original, "converted": converted,
        "originalRelativeWidthPercent": components["originalRelativeWidthPercent"],
        "widthSource": "original_candidate_interval", "inheritsCoverage": false,
        "scientificQualification": evidence.scientific_qualification,
        "eligibility": {"precision": false, "pointAdoption": false, "intervalAdoption": false,
            "reportConclusion": false},
        "limitations": [
            "Conversão determinística pela base declarada positiva na mesma referência; não propaga a incerteza desconhecida da base nem confere cobertura de 80%.",
            "Magnitude complementar não é adoção, intervalo de predição, arbítrio nem passagem qualificada do paradigma ao imóvel; o resultado do IC80 permanece imutável.",
            "A amplitude publicada pertence ao IC original; limites convertidos indisponíveis não fabricam precisão nem intervalo zero."
        ],
    }))
}
