//! F2 (#707): limited additive homogenization and effect analysis over the canonical preparation.
//!
//! The command tracers are the historical runtime ones (#671), on the offline document; the last
//! tests go through the service and SQLite.

use crate::factor_case;

use aimob_core::models::ExecutionMethod;
use aimob_core::{domain::Document, factor_homogenization, factor_preparation};
use aimob_engine::{
    factors::source_contract::{SourceVersion, assess_application},
    methods::{Command, Method, RecognizedResult},
};
use factor_case::{assignments, fixture, grow, library_case};
use serde_json::{Value, json};

const HASH: &str = "530d37b78d5734f12a08e8df8da7abeb46ca13f04bf477f69c33532879f8c9ec";

fn request() -> Value {
    let (document, source) = fixture();
    request_for(&document, source)
}
fn request_for(document: &Document, source: SourceVersion) -> Value {
    factor_homogenization::prepare(document, &[source]).unwrap().into_wire()
}
fn reseal(source: &mut SourceVersion) {
    source.application = assess_application(&source.document, &source.evidence_snapshots);
    source.hash = source.publication_hash().unwrap();
}
fn approximate(actual: &Value, expected: f64) {
    let actual = actual.as_f64().expect("numeric result");
    assert!(
        (actual - expected).abs() <= 1e-9_f64.max(1e-12 * expected.abs().max(actual.abs())),
        "{actual} != {expected}"
    );
}

#[test]
fn the_offline_envelope_freezes_the_current_contract_units_and_text_keys() {
    let wire = request();
    assert_eq!(wire["homogenization_contract"], json!({"version":"1.0.1","sha256":HASH}));
    assert_eq!(wire["attribute_units"], json!({"price":"BRL/m2","area":"m2","location":"index"}));
    assert_eq!(wire["text_keys"], json!(["typology", "region"]));
}

#[test]
fn fa_uses_individual_offers_and_additive_parcels_on_the_same_canonical_cohort() {
    let request = request();
    let original = request.clone();
    let result = Command::decode(Method::Factors, request).unwrap().execute().unwrap();
    assert!(result.adoption_basis(original["preparation"]["subjectId"].as_str().unwrap()).is_err());
    let result = result.into_wire();
    assert_eq!(result["engine_version"], "2.1.1");
    assert_eq!(result["classification"], "limited_homogenization");
    assert_eq!(result["preparation"], original["preparation"]);
    assert_eq!(result["homogenization"]["state"], "computed");
    for (row, expected) in
        result["homogenization"]["elements"].as_array().unwrap().iter().zip([99.0, 108.0, 126.0])
    {
        approximate(&row["homogenizedValue"], expected);
    }
    assert_eq!(result["homogenization"]["elements"][0]["additiveMultiplier"], "1.1");
    assert_eq!(result["homogenization"]["elements"][0]["factors"][0]["delta"], "0.2");
    approximate(&result["analysis"]["original"]["mean"], 310.0 / 3.0);
    approximate(&result["analysis"]["original"]["sampleVariance"], 700.0 / 3.0);
    approximate(&result["analysis"]["homogenized"]["mean"], 111.0);
    approximate(&result["analysis"]["homogenized"]["sampleVariance"], 189.0);
    approximate(&result["analysis"]["offerAdjusted"]["sampleVariance"], 300.0);
    for effect in result["analysis"]["isolated"].as_array().unwrap() {
        let expected = if effect["characteristicKey"] == "location" { 108.0 } else { 417.0 };
        approximate(&effect["dispersion"]["sampleVariance"], expected);
        assert_eq!(effect["dispersion"]["elementIds"], result["analysis"]["activeIds"]);
    }
    assert_eq!(result["scientificQualification"]["status"], "not_established");
    assert_eq!(result["eligibility"]["adoption"], false);
    assert!(result.get("mean_confidence_interval").is_none());
}

fn replace_source(wire: &mut Value, mut source: SourceVersion) {
    reseal(&mut source);
    for element in wire["preparation"]["elements"].as_array_mut().unwrap() {
        if let Some(factors) = element["assignment"]["factors"].as_array_mut() {
            for factor in factors {
                factor["sourceRef"]["hash"] = json!(source.hash);
            }
        }
    }
    wire["preparation"]["sourceVersions"] = json!([source]);
}

#[test]
fn documentary_pending_never_becomes_favorable_application_or_a_smaller_numeric_cohort() {
    for missing_field in [false, true] {
        let (_, mut source) = fixture();
        if missing_field {
            source.document.application_field.characteristics[0].input_field = None;
        } else {
            source.document.methodology.clear();
        }
        let mut wire = request();
        replace_source(&mut wire, source);
        let ids = json!(["FA-A", "FA-B", "FA-C"]);
        let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
        assert_eq!(result["homogenization"]["state"], "unavailable");
        assert!(result["homogenization"]["elements"].as_array().unwrap().is_empty());
        assert!(!result["homogenization"]["reasons"].as_array().unwrap().is_empty());
        assert_eq!(result["analysis"]["activeIds"], ids);
        assert_eq!(result["analysis"]["homogenized"]["elementIds"], ids);
        assert_eq!(result["analysis"]["homogenized"]["sampleVariance"], Value::Null);
        assert_eq!(
            result["normativeComponents"]["adjustmentIntervals"]["III"]["satisfied"],
            Value::Null
        );
        assert_eq!(result["eligibility"]["adoption"], false);
    }
}

#[test]
fn the_direct_command_refuses_incoherent_sample_reference_units_or_unresolved_assignments() {
    let valid = request();
    for mutation in 0..14 {
        let mut candidate = valid.clone();
        match mutation {
            0 => candidate["preparation"]["elements"][1]["id"] = json!("FA-A"),
            1 => {
                candidate["preparation"]["elements"][0]["assignment"]["elementId"] = json!("OTHER")
            }
            2 => {
                candidate["preparation"]["elements"][0]["assignment"]["factors"][0]["sourceRef"]["hash"] =
                    json!("0".repeat(64))
            }
            3 => candidate["preparation"]["elements"][0]["observedValue"] = json!(101),
            4 => candidate["preparation"]["canonicalSampleHash"] = json!("0".repeat(64)),
            5 => candidate["attribute_units"]["location"] = json!("m2"),
            6 => candidate["preparation"]["reference"]["id"] = json!("OTHER"),
            7 => candidate["text_keys"] = json!(["typology"]),
            8 => candidate["preparation"]["elements"][0]["texts"]["region"] = json!("OUTSIDE"),
            9 => candidate["preparation"]["reference"]["values"]["area"] = json!(11),
            10 => candidate["preparation"]["elements"][0]["baseValue"] = json!(12),
            11 => {
                let factor =
                    candidate["preparation"]["elements"][0]["assignment"]["factors"][0].clone();
                candidate["preparation"]["elements"][0]["assignment"]["factors"]
                    .as_array_mut()
                    .unwrap()
                    .push(factor);
            }
            12 => {
                candidate["preparation"]["elements"][0]["assignment"]["factors"][0]["sourceRef"]["version"] =
                    json!(2)
            }
            _ => {
                candidate["preparation"]["elements"][0]["assignment"]["factors"][0]["value"] =
                    json!(4)
            }
        }
        assert!(Command::decode(Method::Factors, candidate).is_err(), "mutation {mutation}");
    }
}

#[test]
fn a_declared_zero_factor_alerts_without_blocking_a_positive_additive_set() {
    let mut wire = request();
    let (_, mut source) = fixture();
    for field in &mut source.document.application_field.characteristics {
        field.minimum = 0.0;
    }
    replace_source(&mut wire, source);
    let factors = &mut wire["preparation"]["elements"][0]["assignment"];
    factors["offer"]["value"] = json!(1);
    factors["factors"][0]["value"] = json!(0);
    factors["factors"][1]["value"] = json!(2);
    let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["homogenization"]["state"], "computed");
    let row = &result["homogenization"]["elements"][0];
    assert_eq!(row["additiveMultiplier"], "1");
    approximate(&row["homogenizedValue"], 100.0);
    approximate(&row["factors"][0]["isolatedHomogenizedValue"], 0.0);
    assert_eq!(result["normativeComponents"]["b22Alerts"].as_array().unwrap().len(), 1);
    assert_eq!(result["analysis"]["activeIds"], json!(["FA-A", "FA-B", "FA-C"]));
}

#[test]
fn zero_factor_admission_is_reserved_for_the_new_homogenization_builder() {
    let (mut document, mut source) = fixture();
    for field in &mut source.document.application_field.characteristics {
        field.minimum = 0.0;
    }
    reseal(&mut source);
    for assignment in assignments(&mut document) {
        for factor in &mut assignment.factors {
            factor.source_ref.hash = source.hash.clone();
        }
    }
    assignments(&mut document)[0].factors[0].value = 0.0;
    assignments(&mut document)[0].factors[1].value = 2.0;
    assert!(factor_preparation::prepare(&document, std::slice::from_ref(&source)).is_err());
    assert!(factor_homogenization::prepare(&document, &[source]).is_ok());
}

#[test]
fn decimal_combination_and_real_neighbors_preserve_inclusive_bounds_without_offer_or_epsilon() {
    for (x, multiplier, outside) in [
        (0.6, "0.8", false),
        (0.5999999999999999, "0.7999999999999999", true),
        (0.6000000000000001, "0.8000000000000001", false),
    ] {
        let mut wire = request();
        let elements = wire["preparation"]["elements"].as_array_mut().unwrap();
        elements[0]["assignment"]["offer"]["value"] = json!(0.1);
        elements[0]["assignment"]["factors"][0]["value"] = json!(x);
        elements[0]["assignment"]["factors"][1]["value"] = json!(1.2);
        for element in &mut elements[1..] {
            element["assignment"]["factors"] = json!([]);
        }
        let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
        assert_eq!(result["homogenization"]["elements"][0]["additiveMultiplier"], multiplier);
        let violations =
            result["normativeComponents"]["adjustmentIntervals"]["III"]["violatingIds"]
                .as_array()
                .unwrap();
        assert_eq!(violations.contains(&json!("FA-A")), outside);
        if !outside {
            approximate(&result["homogenization"]["elements"][0]["homogenizedValue"], 8.0);
        }
    }
}

#[test]
fn grade_interval_components_are_inclusive_and_small_sample_uses_its_own_range() {
    for count in [3, 5] {
        for (value, grades, alert) in [
            (0.4, vec!["I"], true),
            (0.5, vec!["II", "I"], false),
            (0.8, vec!["III", "II", "I"], false),
            (1.25, vec!["III", "II", "I"], false),
            (2.0, vec!["II", "I"], false),
            (2.5, vec!["I"], true),
        ] {
            let (mut document, source) = fixture();
            grow(&mut document, count, "FA-EXTRA");
            for assignment in assignments(&mut document) {
                let mut factor = assignment.factors[0].clone();
                factor.value = value;
                assignment.factors = vec![factor];
                assignment.offer.value = 1.0;
            }
            let result = Command::decode(Method::Factors, request_for(&document, source))
                .unwrap()
                .execute()
                .unwrap()
                .into_wire();
            assert_eq!(result["homogenization"]["elements"].as_array().unwrap().len(), count);
            assert_eq!(
                result["normativeComponents"]["b22Alerts"].as_array().unwrap().len(),
                if alert { count } else { 0 }
            );
            let checks = &result["normativeComponents"]["adjustmentIntervals"];
            assert_eq!(checks["smallSampleOverride"], count < 5);
            for grade in ["III", "II", "I"] {
                assert_eq!(
                    checks[grade]["satisfied"],
                    if count < 5 { (0.8..=1.25).contains(&value) } else { grades.contains(&grade) },
                    "count{count},value{value},grade{grade}"
                );
            }
            assert_eq!(result["eligibility"]["adoption"], false);
        }
    }
}

#[test]
fn exclusions_have_their_own_original_comparison_and_never_change_the_homogenization_cohort() {
    let (mut document, source) = fixture();
    document.sample[2].excluded = true;
    document.sample[2].justification =
        "Exclusão DEMO registrada no caso, sem saneamento ou ato produzido pelo cálculo.".into();
    let result = Command::decode(Method::Factors, request_for(&document, source.clone()))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let ids = json!(["FA-A", "FA-B"]);
    assert_eq!(result["analysis"]["activeIds"], ids);
    assert_eq!(result["analysis"]["original"]["elementIds"], ids);
    assert_eq!(result["analysis"]["homogenized"]["elementIds"], ids);
    approximate(&result["analysis"]["original"]["sampleVariance"], 200.0);
    approximate(&result["analysis"]["homogenized"]["sampleVariance"], 40.5);
    approximate(&result["exclusionEffect"]["originalAllRecorded"]["sampleVariance"], 700.0 / 3.0);
    assert_eq!(result["exclusionEffect"]["excludedIds"], json!(["FA-C"]));
    document.sample[2].values.remove("price");
    let result = Command::decode(Method::Factors, request_for(&document, source.clone()))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    assert_eq!(result["exclusionEffect"]["originalAllRecorded"]["state"], "unavailable");
    assert_eq!(result["exclusionEffect"]["originalAllRecorded"]["count"], 3);
    assert_eq!(result["analysis"]["activeIds"], ids);
    document.sample[2].values.insert("price".into(), 0.0);
    let result = Command::decode(Method::Factors, request_for(&document, source))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    assert_eq!(result["exclusionEffect"]["originalAllRecorded"]["state"], "unavailable");
    assert_eq!(result["exclusionEffect"]["originalAllRecorded"]["count"], 3);
}

#[test]
fn singleton_constant_and_unrepresentable_variance_keep_distinct_descriptive_states() {
    for (values, expected_variance) in
        [(vec![100.0], None), (vec![100.0; 6], Some(0.0)), (vec![1e-200, 2e-200, 3e-200], None)]
    {
        let (mut document, source) = fixture();
        document.sample.truncate(1);
        assignments(&mut document).truncate(1);
        grow(&mut document, values.len(), "STAT");
        for (element, value) in document.sample.iter_mut().zip(&values) {
            element.values.insert("price".into(), *value);
        }
        for assignment in assignments(&mut document) {
            assignment.factors.clear();
            assignment.offer.value = 1.0;
        }
        let result = Command::decode(Method::Factors, request_for(&document, source))
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
        let statistics = &result["analysis"]["homogenized"];
        assert_eq!(statistics["count"], values.len());
        assert!(statistics["mean"].as_f64().unwrap() > 0.0);
        assert_eq!(
            statistics["state"],
            if expected_variance.is_some() { "computed" } else { "unavailable" }
        );
        assert_eq!(
            statistics["sampleVariance"],
            expected_variance.map_or(Value::Null, |value| json!(value))
        );
        assert_eq!(result["homogenization"]["state"], "computed");
        assert_eq!(result["eligibility"]["adoption"], false);
    }
}

#[test]
fn nonpositive_sets_and_unrepresentable_coefficients_or_prices_do_not_drop_any_active() {
    for failure in ["nonpositive", "scale", "magnitude", "price"] {
        let mut wire = request();
        let (_, mut source) = fixture();
        for field in &mut source.document.application_field.characteristics {
            field.minimum = 0.0;
            field.maximum = 1e30;
        }
        replace_source(&mut wire, source);
        let assignment = &mut wire["preparation"]["elements"][0]["assignment"];
        match failure {
            "nonpositive" => {
                for factor in assignment["factors"].as_array_mut().unwrap() {
                    factor["value"] = json!(0.1);
                }
            }
            "scale" => assignment["factors"][0]["value"] = json!(1e-29),
            "magnitude" => assignment["factors"][0]["value"] = json!(1e29),
            _ => assignment["offer"]["value"] = json!(1e308),
        }
        let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
        assert_eq!(result["homogenization"]["state"], "unavailable", "{failure}");
        assert!(result["homogenization"]["elements"].as_array().unwrap().is_empty());
        assert!(!result["homogenization"]["reasons"].as_array().unwrap().is_empty());
        assert_eq!(result["analysis"]["activeIds"], json!(["FA-A", "FA-B", "FA-C"]));
        assert_eq!(result["analysis"]["homogenized"]["count"], 3);
        assert_eq!(result["analysis"]["homogenized"]["mean"], Value::Null);
        assert_eq!(result["eligibility"]["adoption"], false);
    }
}

#[test]
fn a_zero_counterfactual_has_real_zero_variance_and_undefined_cv_without_fabricated_eligibility() {
    let mut wire = request();
    let (_, mut source) = fixture();
    for field in &mut source.document.application_field.characteristics {
        field.minimum = 0.0;
    }
    replace_source(&mut wire, source);
    let prototype = wire["preparation"]["elements"][0]["assignment"]["factors"].clone();
    for element in wire["preparation"]["elements"].as_array_mut().unwrap() {
        element["assignment"]["offer"]["value"] = json!(1);
        let mut factors = prototype.clone();
        factors[0]["value"] = json!(0);
        factors[1]["value"] = json!(2);
        element["assignment"]["factors"] = factors;
    }
    let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
    let effect = result["analysis"]["isolated"]
        .as_array()
        .unwrap()
        .iter()
        .find(|effect| effect["characteristicKey"] == "location")
        .unwrap();
    assert_eq!(effect["dispersion"]["state"], "unavailable");
    approximate(&effect["dispersion"]["mean"], 0.0);
    approximate(&effect["dispersion"]["sampleVariance"], 0.0);
    approximate(&effect["dispersion"]["sampleStandardDeviation"], 0.0);
    assert_eq!(effect["dispersion"]["coefficientOfVariationPercent"], Value::Null);
    assert_eq!(result["homogenization"]["state"], "computed");
    assert_eq!(result["eligibility"]["adoption"], false);
}

#[test]
fn the_emitted_legacy_zero_record_remains_exact_and_the_new_contract_corrects_only_new_execution() {
    let wire: Value =
        serde_json::from_str(include_str!("fixtures/factor-historical-excluded-zero.json"))
            .unwrap();
    let expected_hash = "f0bfa63f506b9d0eba8bdbfce5fa18a593d8d64fdb87fe88ec8c2401772bf74f";
    let old = RecognizedResult::decode(Method::Factors, wire.clone()).unwrap();
    assert_eq!(old.hash().unwrap(), expected_hash);
    assert_eq!(old.into_wire(), wire);
    assert_eq!(wire["exclusionEffect"]["originalAllRecorded"]["state"], "computed");
    let mut input = json!({"sources_contract":wire["sources_contract"],"homogenization_contract":wire["homogenization_contract"],
        "preparation":wire["preparation"],"attribute_units":wire["attribute_units"],"text_keys":wire["text_keys"]});
    let historical =
        Command::decode(Method::Factors, input.clone()).unwrap().execute().unwrap().into_wire();
    assert_eq!(historical, wire);
    input["homogenization_contract"] = json!({"version":"1.0.1","sha256":HASH});
    let current = Command::decode(Method::Factors, input).unwrap().execute().unwrap().into_wire();
    assert_eq!(current["engine_version"], "2.1.1");
    assert_eq!(current["preparation"], wire["preparation"]);
    assert_eq!(current["exclusionEffect"]["originalAllRecorded"]["state"], "unavailable");
    assert_eq!(current["exclusionEffect"]["originalAllRecorded"]["count"], 3);
    assert_eq!(current["eligibility"]["adoption"], false);
}

#[test]
fn homogenization_is_an_explicit_start_sealed_as_a_factors_execution() {
    let (_dir, service, case, published) = library_case();
    let plain =
        service.run_method(case.id, ExecutionMethod::Factors, case.revision).expect("preparação");
    let plain = service.frozen_calculation(plain.id).unwrap().recognized.into_wire();
    assert_eq!(plain["classification"], "source_preparation");

    assert_eq!(serde_json::to_value(&published.application.state).unwrap(), "documented");
    let execution =
        service.run_factor_homogenization(case.id, case.revision).expect("homogeneização");
    assert_eq!((execution.method.as_str(), execution.status.as_str()), ("factors", "completed"));
    let frozen = service.frozen_calculation(execution.id).expect("congelada");
    let wire = frozen.recognized.clone().into_wire();
    assert_eq!(wire["classification"], "limited_homogenization");
    assert_eq!(wire["homogenization_contract"]["version"], "1.0.1");
    assert_eq!(wire["preparation"]["sourceVersions"][0]["hash"], published.hash);
    approximate(&wire["analysis"]["homogenized"]["mean"], 111.0);
    let subject = case.document.subjects[0].id.to_string();
    let refused = frozen.recognized.adoption_basis(&subject).unwrap_err().to_string();
    assert!(refused.contains("não produz base elegível para adoção"), "{refused}");
}

#[test]
fn homogenization_requires_the_canonical_preparation_and_the_current_revision() {
    let (_dir, service, case, _) = library_case();
    assert!(service.run_factor_homogenization(case.id, case.revision + 1).is_err());
    let mut document = case.document.clone();
    document.factor_preparation = None;
    let without = service
        .update_appraisal(case.id, case.revision, document, "Preparação descartada.")
        .expect("revisão");
    let error = service.run_factor_homogenization(without.id, without.revision).unwrap_err();
    assert!(error.to_string().contains("exige a preparação"), "{error}");
}

/// The web fixture is the real wire of the F-A command; TS contracts and the UI decode it.
/// `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change of the producer.
#[test]
fn the_web_fixture_is_the_current_wire_of_the_public_command() {
    let wire = Command::decode(Method::Factors, request()).unwrap().execute().unwrap().into_wire();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-homogenization-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&wire).unwrap() + "\n").unwrap();
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(fixture, wire);
}
