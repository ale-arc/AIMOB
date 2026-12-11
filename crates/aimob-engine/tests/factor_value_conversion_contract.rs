//! F5 (#707): candidate magnitudes of the IC80 components in the same frozen reference. Unit to
//! total multiplies by the declared base, total to unit divides; nothing is clipped, zeroed,
//! carried to the appraised property or adopted.

use aimob_engine::factors::{mean_interval::DocumentEvidence, value_conversion};
use serde_json::{Value, json};

fn wire() -> Value {
    serde_json::from_str(include_str!(
        "../../../apps/web/src/runtime/fixtures/factor-mean-interval-fa.json"
    ))
    .unwrap()
}

fn project(wire: &Value, source: Value) -> Result<Value, aimob_engine::EngineError> {
    let evidence = DocumentEvidence {
        status: "evidence_only_unqualified",
        subject_id: wire["subject_property_id"].as_str().unwrap(),
        mean_interval_contract: &wire["mean_interval_contract"],
        family_ref: &wire["family_ref"],
        scope: &wire["scope"],
        preparation: &wire["preparation"],
        homogenization_evidence: &wire["homogenizationEvidence"],
        mean_interval: &wire["meanInterval"],
        scientific_qualification: &wire["scientificQualification"],
        eligibility: &wire["eligibility"],
    };
    value_conversion::project(&evidence, source)
}
fn converted(wire: &Value) -> Value {
    project(wire, json!({"executionId": "fixture"})).unwrap()
}
fn close(value: &Value, expected: f64) {
    let actual = value.as_f64().unwrap();
    assert!((actual - expected).abs() <= 1e-9 * expected.abs().max(1.0), "{actual} != {expected}");
}
/// Declares the prices as totals over the same base, keeping every component as published.
fn as_total(wire: &mut Value) {
    let price = &mut wire["preparation"]["priceBasis"];
    price["category"]["kind"] = json!("total");
    price["unit"] = json!("BRL");
}

#[test]
fn the_contract_and_procedure_are_the_sealed_protocol_identities() {
    assert_eq!(
        value_conversion::contract().sha256,
        "64bee362d901b037eed547eaceddb60ce4df71ddd0c1f46aae62c4cd3293ff52"
    );
    assert_eq!(
        value_conversion::conversion_ref()["conversionHash"],
        "7af2a8346aa39333200135bc9a3aad458e41af5bf7f22b1700b882412356ad60"
    );
}

#[test]
fn a_unit_mean_multiplies_by_its_frozen_base_without_adopting_or_moving_the_reference() {
    let wire = wire();
    let result = converted(&wire);
    let mean = &wire["meanInterval"];
    assert_eq!(result["state"], "computed_limited");
    assert_eq!(result["originalMagnitude"], json!({"category": "unit", "unit": "BRL/m2"}));
    assert_eq!(result["complementaryMagnitude"], json!({"category": "total", "unit": "BRL"}));
    assert_eq!(
        (result["base"]["key"].clone(), result["base"]["value"].clone()),
        (json!("area"), json!(10.0))
    );
    assert_eq!(result["operation"], "multiply_by_base");
    close(
        &result["converted"]["center"]["value"],
        mean["center"]["value"].as_f64().unwrap() * 10.0,
    );
    for field in ["candidateInterval", "profileBand", "intersection"] {
        for bound in ["lower", "upper"] {
            close(&result["converted"][field][bound], mean[field][bound].as_f64().unwrap() * 10.0);
        }
        assert_eq!(result["original"][field], mean[field]);
    }
    assert_eq!(result["converted"]["intersection"]["inheritsCoverage"], false);
    assert_eq!(result["originalRelativeWidthPercent"], mean["originalRelativeWidthPercent"]);
    assert_eq!(result["widthSource"], "original_candidate_interval");
    assert_eq!(result["target"]["state"], "same_frozen_reference");
    assert_eq!(result["target"]["passageToAppraisedProperty"], "not_performed");
    for key in ["precision", "pointAdoption", "intervalAdoption", "reportConclusion"] {
        assert_eq!(result["eligibility"][key], false, "{key}");
    }
    assert!(result.get("adoptedValue").is_none());
}

#[test]
fn total_to_unit_divides_and_negative_bounds_stay_negative_for_a_paradigm() {
    let mut wire = wire();
    as_total(&mut wire);
    let result = converted(&wire);
    assert_eq!(result["operation"], "divide_by_base");
    assert_eq!(result["complementaryMagnitude"]["unit"], "BRL/m2");
    close(
        &result["converted"]["center"]["value"],
        wire["meanInterval"]["center"]["value"].as_f64().unwrap() / 10.0,
    );

    let mut wide = self::wire();
    wide["meanInterval"]["candidateInterval"]["lower"] = json!(-40.0);
    wide["preparation"]["reference"]["kind"] = json!("paradigm_situation");
    wide["meanInterval"]["target"]["correspondence"] = json!("unqualified_paradigm");
    let result = converted(&wide);
    close(&result["converted"]["candidateInterval"]["lower"], -400.0);
    assert_eq!(result["target"]["reference"]["kind"], "paradigm_situation");
    assert_eq!(result["target"]["correspondence"], "unqualified_paradigm");
    assert_eq!(result["target"]["passageToAppraisedProperty"], "not_performed");
}

#[test]
fn absence_overflow_and_underflow_stay_unavailable_without_fabricated_zeros() {
    let mut absent = wire();
    absent["meanInterval"]["candidateInterval"] = json!({"state": "unavailable", "lower": null,
        "upper": null, "reason": "Preços constantes.", "nominalConfidence": 0.8,
        "estimand": "arithmetic_mean_in_declared_reference"});
    let result = converted(&absent);
    assert_eq!(result["state"], "partial");
    assert_eq!(
        result["converted"]["candidateInterval"],
        absent["meanInterval"]["candidateInterval"]
    );

    let mut overflow = wire();
    overflow["meanInterval"]["center"]["value"] = json!(f64::MAX / 2.0);
    let result = converted(&overflow);
    assert_eq!(result["converted"]["center"]["state"], "unavailable");
    assert_eq!(result["converted"]["center"]["value"], Value::Null);

    let mut underflow = wire();
    as_total(&mut underflow);
    underflow["meanInterval"]["center"]["value"] = json!(f64::MIN_POSITIVE * f64::EPSILON);
    let result = converted(&underflow);
    assert_eq!(result["converted"]["center"]["state"], "unavailable");
    assert_eq!(result["originalRelativeWidthPercent"]["state"], "computed");
}

#[test]
fn indistinct_limits_are_unavailable_and_a_substituted_base_or_unit_is_refused() {
    let mut indistinct = wire();
    as_total(&mut indistinct);
    let lower = f64::MIN_POSITIVE * f64::EPSILON;
    indistinct["meanInterval"]["profileBand"]["lower"] = json!(lower);
    indistinct["meanInterval"]["profileBand"]["upper"] = json!(lower * 2.0);
    let result = converted(&indistinct);
    assert_eq!(result["original"]["profileBand"]["state"], "computed");
    assert_eq!(result["converted"]["profileBand"]["state"], "unavailable");
    assert_eq!(result["converted"]["profileBand"]["lower"], Value::Null);

    let mut base = wire();
    base["preparation"]["reference"]["values"]["area"] = json!(12.0);
    assert!(project(&base, json!({})).is_err());
    let mut unit = wire();
    unit["preparation"]["priceBasis"]["unit"] = json!("BRL");
    assert!(project(&unit, json!({})).is_err());
    let mut negative = wire();
    negative["preparation"]["priceBasis"]["referenceBase"] = json!(-10.0);
    negative["preparation"]["reference"]["values"]["area"] = json!(-10.0);
    assert!(project(&negative, json!({})).is_err());
}

/// The web fixture is the conversion of the F-A IC80 fixture under a fixed synthetic source.
/// `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change of the projection.
#[test]
fn the_web_fixture_is_the_current_conversion() {
    let plan: Value = serde_json::from_str(include_str!(
        "../../../apps/web/src/runtime/fixtures/factor-documentary-framing-fa.json"
    ))
    .unwrap();
    let result = project(&wire(), plan["source"].clone()).unwrap();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-value-conversion-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&result).unwrap() + "\n").unwrap();
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(fixture, result);
}
