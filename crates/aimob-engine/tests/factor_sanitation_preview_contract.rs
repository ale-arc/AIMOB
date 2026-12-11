use aimob_engine::{
    canonical::canonical_hash,
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};

const PREVIEW_HASH: &str = "9ca28f3af76c3f3480634f2ae5b154945c48a8dec82328a20c945439c9bdbf63";
const CRITERION_HASH: &str = "5e7426b6aede42518d49d55bb37a648ec01dcf51d87ddba19764782d7d1d254a";

fn request(prices: &[f64]) -> Value {
    let elements:Vec<_>=prices.iter().enumerate().map(|(i,price)|json!({
        "id":format!("E{i}"),"observedValue":price,"values":{"price":price,"area":10.0},
        "texts":{"region":"DEMO","typology":"DEMO"},"dataNature":"transaction",
        "collectedAt":"2026-10-01","source":"Exemplo matemático sintético independente",
        "excluded":false,"justification":"","baseValue":10,
        "assignment":{"elementId":format!("E{i}"),"offer":{"value":1,"justification":"Transação sintética sem desconto de anúncio aplicado explicitamente."},"factors":[]}
    })).collect();
    let sample:Vec<_>=elements.iter().map(|e|json!({"id":e["id"],"values":e["values"],"texts":e["texts"],"dataNature":e["dataNature"],"collectedAt":e["collectedAt"],"source":e["source"],"excluded":false,"justification":""})).collect();
    json!({"sources_contract":{"version":"1.0.0","sha256":"660bfee68ddad8bbd5ed7191cd0d5a419f4d36660e7dfa7db331e5960ff53bf2"},
      "homogenization_contract":{"version":"1.0.1","sha256":"530d37b78d5734f12a08e8df8da7abeb46ca13f04bf477f69c33532879f8c9ec"},
      "sanitation_preview_contract":{"version":"1.0.0","sha256":PREVIEW_HASH},
      "criterion_ref":{"criterionId":"chauvenet-candidate","criterionVersion":"1.0.0","criterionHash":CRITERION_HASH},
      "attribute_units":{"price":"BRL/m2","area":"m2"},"text_keys":["region","typology"],
      "preparation":{"subjectId":"12345678-1234-4234-8234-123456789abc","referenceDate":"2026-10-06",
        "contextKeys":{"regionKey":"region","typologyKey":"typology"},
        "reference":{"kind":"appraised_property","id":"12345678-1234-4234-8234-123456789abc","designation":"Referência matemática DEMO","values":{"area":10},"texts":{"region":"DEMO","typology":"DEMO"},"justification":"Referência explicitamente congelada no exemplo matemático sintético."},
        "priceBasis":{"dependentKey":"price","label":"Preço observado","unit":"BRL/m2","category":{"kind":"unit","baseKey":"area","currencyUnit":"BRL","baseUnit":"m2"},"baseLabel":"Área","referenceBase":10,"source":"Base declarada no exemplo matemático sintético, sem qualificação."},
        "canonicalSampleHash":canonical_hash(&json!(sample)).unwrap(),"elements":elements,"sourceVersions":[]}})
}
fn approximate(actual: &Value, expected: f64, absolute: f64, relative: f64) {
    let actual = actual.as_f64().expect("mathematical component");
    assert!(
        (actual - expected).abs() <= absolute.max(relative * expected.abs().max(actual.abs())),
        "{actual} != {expected}"
    );
}
fn capture_case(name: &str, result: &Value) {
    if let Ok(folder) = std::env::var("AIMOB_F3_CAPTURE_FOLDER") {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            std::path::Path::new(&folder).join(format!("{name}.json")),
            serde_json::to_string_pretty(result).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn an_independent_candidate_removes_only_in_simulation_then_stops_on_zero_deviation() {
    let wire = request(&[100., 100., 100., 100., 100., 200.]);
    let original = wire.clone();
    let recognized = Command::decode(Method::Factors, wire).unwrap().execute().unwrap();
    assert!(recognized.adoption_basis("12345678-1234-4234-8234-123456789abc").is_err());
    let result = recognized.into_wire();
    capture_case("degenerate", &result);
    assert_eq!(result["engine_version"], "3.0.0");
    assert_eq!(result["classification"], "sanitation_preview");
    assert_eq!(result["preparation"], original["preparation"]);
    assert_eq!(result["preview"]["state"], "degenerate");
    let rounds = &result["preview"]["rounds"];
    assert_eq!(rounds.as_array().unwrap().len(), 2);
    assert_eq!(rounds[0]["candidate"]["elementId"], "E5");
    approximate(&rounds[0]["mean"], 350. / 3., 1e-9, 1e-12);
    approximate(&rounds[0]["sampleVariance"], 5000. / 3., 1e-9, 1e-12);
    approximate(&rounds[0]["z"], 2.041241452319315, 1e-9, 1e-12);
    approximate(&rounds[0]["criticalZ"], 1.731_664_396_122_245, 5e-12, 5e-12);
    approximate(&rounds[0]["expectedCount"]["value"], 0.24736100002298217, 1e-9, 1e-12);
    assert_eq!(rounds[0]["decision"], "remove_simulated");
    assert_eq!(rounds[1]["decision"], "not_examined");
    assert_eq!(rounds[1]["sampleStandardDeviation"], 0.0);
    assert_eq!(rounds[0]["outputStateHash"], rounds[1]["inputStateHash"]);
    assert_eq!(result["scientificQualification"]["status"], "not_established");
    assert_eq!(result["eligibility"]["acts"], false);
    assert!(result.get("mean_confidence_interval").is_none());
    assert_eq!(
        RecognizedResult::decode(Method::Factors, result.clone()).unwrap().into_wire(),
        result
    );
    if let Ok(path) = std::env::var("AIMOB_F3_CAPTURE_PATH") {
        std::fs::write(path, serde_json::to_string_pretty(&result).unwrap()).unwrap();
    }
}

#[test]
fn exact_distance_ties_follow_frozen_order_across_successive_rounds() {
    let result = Command::decode(
        Method::Factors,
        request(&[50., 100., 100., 100., 100., 100., 100., 100., 100., 150.]),
    )
    .unwrap()
    .execute()
    .unwrap()
    .into_wire();
    let rounds = &result["preview"]["rounds"];
    assert_eq!(rounds[0]["candidate"]["elementId"], "E0");
    capture_case("tie", &result);
    assert_eq!(rounds[1]["candidate"]["elementId"], "E9");
    assert_eq!(rounds[1]["candidate"]["canonicalPosition"], 9);
    approximate(&rounds[0]["mean"], 100., 1e-9, 1e-12);
    approximate(&rounds[0]["criticalZ"], 1.9599639845400542, 5e-12, 5e-12);
    approximate(&rounds[0]["expectedCount"]["value"], 0.338_948_535_246_892_7, 1e-9, 1e-12);
    approximate(&rounds[1]["sampleVariance"], 2500. / 9., 1e-9, 1e-12);
    approximate(&rounds[1]["criticalZ"], 1.914_505_825_055_557, 5e-12, 5e-12);
    assert_eq!(result["preview"]["state"], "degenerate");
}

#[test]
fn the_preview_stays_unexamined_outside_its_count_domain() {
    let result = Command::decode(Method::Factors, request(&vec![100.; 20001]))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    assert_eq!(result["preview"]["state"], "numerically_unavailable");
    assert_eq!(result["preview"]["rounds"][0]["candidate"], Value::Null);
    assert_eq!(result["preview"]["rounds"][0]["criticalZ"], Value::Null);
    assert_eq!(result["preview"]["rounds"][0]["decision"], "not_examined");
}

#[test]
fn tail_underflow_and_subnormal_survival_are_unavailable_without_a_fabricated_zero() {
    for n in [1450, 2000] {
        let mut prices = vec![100.; n];
        prices[n - 1] = 1000.;
        let result = Command::decode(Method::Factors, request(&prices))
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
        let round = &result["preview"]["rounds"][0];
        assert_eq!(result["preview"]["state"], "numerically_unavailable");
        assert_eq!(round["expectedCount"]["state"], "unavailable");
        assert_eq!(round["expectedCount"]["value"], Value::Null);
        assert!(round["expectedCount"]["reason"].as_str().unwrap().contains("underflow/subnormal"));
        assert_eq!(round["decision"], "not_examined");
        assert_eq!(round["inputIds"], round["outputIds"]);
    }
}

#[test]
fn strict_cutoff_keeps_literal_equality_and_separates_neighboring_f64_values() {
    // Decimal90 solves the n6 cutoff at 8.5504984260287926678... . The middle
    // literal was calibrated through the public seam for exact f64 equality;
    // this proves decision semantics, separately from independent quantile accuracy.
    use std::cmp::Ordering::{Equal, Greater, Less};
    for (last, comparison, decision) in [
        (8.550498426028684, Less, "retain"),
        (8.550498426028797, Equal, "retain"),
        (8.550498426028911, Greater, "remove_simulated"),
    ] {
        let result = Command::decode(Method::Factors, request(&[1., 2., 3., 4., 5., last]))
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
        let round = &result["preview"]["rounds"][0];
        let z = round["z"].as_f64().unwrap();
        let critical = round["criticalZ"].as_f64().unwrap();
        assert_eq!(z.partial_cmp(&critical), Some(comparison));
        assert_eq!(round["decision"], decision);
    }
}

#[test]
fn the_round_budget_stops_before_a_sixty_fifth_simulated_removal() {
    let mut prices = vec![100.; 100];
    prices.extend((1..=65).map(|power| 100. * 2_f64.powi(power)));
    let result =
        Command::decode(Method::Factors, request(&prices)).unwrap().execute().unwrap().into_wire();
    let preview = &result["preview"];
    capture_case("operational-limit", &result);
    assert_eq!(preview["state"], "operational_limit");
    assert_eq!(preview["rounds"].as_array().unwrap().len(), 64);
    assert_eq!(preview["finalIds"].as_array().unwrap().len(), 101);
    assert_eq!(preview["finalIds"].as_array().unwrap().last().unwrap(), "E100");
    assert_eq!(preview["rounds"][63]["outputStateHash"], preview["finalStateHash"]);
}

#[test]
fn the_id_entry_budget_keeps_the_last_committed_simulation_state() {
    let mut prices = vec![100.; 19000];
    prices.extend(vec![200.; 1000]);
    let result =
        Command::decode(Method::Factors, request(&prices)).unwrap().execute().unwrap().into_wire();
    let preview = &result["preview"];
    assert_eq!(preview["state"], "operational_limit");
    assert_eq!(preview["rounds"].as_array().unwrap().len(), 2);
    assert_eq!(preview["finalIds"].as_array().unwrap().len(), 19998);
    assert_eq!(preview["rounds"][0]["candidate"]["elementId"], "E19000");
    assert_eq!(preview["rounds"][1]["candidate"]["elementId"], "E19001");
    assert!(preview["finalIds"].as_array().unwrap().contains(&json!("E19002")));
    assert_eq!(preview["rounds"][1]["outputStateHash"], preview["finalStateHash"]);
    let entries: usize = preview["rounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["inputIds"].as_array().unwrap().len() + r["outputIds"].as_array().unwrap().len())
        .sum();
    assert_eq!(entries, 79996);
    approximate(&preview["rounds"][0]["criticalZ"], 4.214799669992513, 5e-12, 5e-12);
}

#[test]
fn unavailable_f2_arithmetic_produces_an_unexamined_preview_without_panicking() {
    let mut wire = request(&[1e-300; 4]);
    wire["preparation"]["elements"][0]["assignment"]["offer"]["value"] = json!(1e-28);
    let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["homogenizationEvidence"]["homogenization"]["state"], "unavailable");
    assert_eq!(result["preview"]["state"], "input_unavailable");
    capture_case("input-unavailable", &result);
    assert_eq!(result["preview"]["rounds"][0]["count"], 0);
    assert_eq!(result["preview"]["rounds"][0]["expectedCount"]["state"], "not_examined");
    assert_eq!(result["preview"]["initialStateHash"], result["preview"]["finalStateHash"]);
}

#[test]
fn independent_quantiles_and_unexamined_floor_components_remain_separate() {
    // Decimal90 rational-tail references preregistered before the implementation.
    // n20000 is separately checked by the public ID-budget case.
    for (n, critical) in [
        (3, 1.3829941271006384),
        (4, 1.5341205443525463),
        (5, 1.6448536269514727),
        (6, 1.731_664_396_122_245),
        (8, 1.8627318674216515),
        (10, 1.9599639845400542),
        (100, 2.807033768343804),
        (1000, 3.480_756_404_346_213),
    ] {
        let result = Command::decode(Method::Factors, request(&vec![100.; n]))
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
        let round = &result["preview"]["rounds"][0];
        approximate(&round["criticalZ"], critical, 5e-12, 5e-12);
        if n == 3 {
            capture_case("floor", &result);
        }
        assert_eq!(round["decision"], "not_examined");
        assert_eq!(round["candidate"], Value::Null);
        assert_eq!(round["expectedCount"]["state"], "not_examined");
        assert_eq!(
            result["preview"]["state"],
            if n == 3 { "operational_floor" } else { "degenerate" }
        );
    }
    for n in [1, 2] {
        let result = Command::decode(Method::Factors, request(&vec![100.; n]))
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
        assert_eq!(result["preview"]["state"], "insufficient");
        if n == 2 {
            capture_case("insufficient", &result);
        }
        assert_eq!(result["preview"]["rounds"][0]["criticalZ"], Value::Null);
    }
}

#[test]
fn lost_or_overflowing_dispersion_never_becomes_a_degenerate_success() {
    for prices in [[1e-200, 2e-200, 3e-200, 4e-200], [1e200, 2e200, 3e200, 4e200]] {
        let result = Command::decode(Method::Factors, request(&prices))
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
        assert_eq!(result["preview"]["state"], "numerically_unavailable");
        if prices[0] == 1e-200 {
            capture_case("numerically-unavailable", &result);
        }
        assert_eq!(result["preview"]["rounds"][0]["sampleVariance"], Value::Null);
        assert_eq!(result["preview"]["rounds"][0]["sampleStandardDeviation"], Value::Null);
        assert_eq!(result["preview"]["rounds"][0]["decision"], "not_examined");
    }
    let result = Command::decode(Method::Factors, request(&[1e-200; 4]))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    assert_eq!(result["preview"]["state"], "degenerate");
    assert_eq!(result["preview"]["rounds"][0]["sampleVariance"], 0.0);
    let result = Command::decode(Method::Factors, request(&[1., 2., 3., 4.]))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    assert_eq!(result["preview"]["state"], "criterion_met");
    capture_case("criterion-met", &result);
    assert_eq!(result["preview"]["rounds"][0]["decision"], "retain");
    assert_eq!(result["eligibility"]["preview"], false);
}

#[test]
fn explicit_identity_and_current_homogenization_are_required_without_a_default_criterion() {
    let original = request(&[100., 100., 100., 100., 100., 200.]);
    for field in ["criterion_ref", "sanitation_preview_contract", "homogenization_contract"] {
        let mut wire = original.clone();
        wire.as_object_mut().unwrap().remove(field);
        assert!(Command::decode(Method::Factors, wire).is_err(), "missing {field}");
    }
    for (field, key) in [
        ("criterion_ref", "criterionId"),
        ("criterion_ref", "criterionVersion"),
        ("criterion_ref", "criterionHash"),
        ("sanitation_preview_contract", "sha256"),
        ("sources_contract", "sha256"),
        ("homogenization_contract", "sha256"),
    ] {
        let mut wire = original.clone();
        wire[field][key] = json!("unknown");
        assert!(Command::decode(Method::Factors, wire).is_err(), "unknown {field}.{key}");
    }
    let mut historical = original.clone();
    historical["homogenization_contract"] =
        json!(aimob_engine::factors::homogenization::contract_for("1.0.0").unwrap());
    assert!(Command::decode(Method::Factors, historical).is_err());
    let mut forged = original.clone();
    forged["preparation"]["canonicalSampleHash"] = json!("0".repeat(64));
    assert!(Command::decode(Method::Factors, forged).is_err());
    let mut unknown = original.clone();
    unknown["criterion_ref"]["confidenceLevel"] = json!(0.95);
    assert!(Command::decode(Method::Factors, unknown).is_err());
    let mut f2 = original;
    f2.as_object_mut().unwrap().remove("sanitation_preview_contract");
    f2.as_object_mut().unwrap().remove("criterion_ref");
    assert_eq!(
        Command::decode(Method::Factors, f2).unwrap().execute().unwrap().into_wire()["engine_version"],
        "2.1.1"
    );
}

#[test]
fn the_trajectory_freezes_full_evidence_and_rejects_forged_readonly_results() {
    let wire = request(&[100., 100., 100., 100., 100., 200.]);
    let result =
        Command::decode(Method::Factors, wire.clone()).unwrap().execute().unwrap().into_wire();
    let initial = &result["preview"]["initialState"];
    assert_eq!(initial["rows"], result["homogenizationEvidence"]["homogenization"]["elements"]);
    assert_eq!(canonical_hash(initial).unwrap(), result["preview"]["initialStateHash"]);
    let mut terminal = initial.clone();
    terminal["rows"].as_array_mut().unwrap().pop();
    assert_eq!(canonical_hash(&terminal).unwrap(), result["preview"]["finalStateHash"]);
    for changed in ["reference", "offer"] {
        let mut other = wire.clone();
        if changed == "reference" {
            other["preparation"]["reference"]["designation"] =
                json!("Referência alternativa explicitamente congelada");
        } else {
            other["preparation"]["elements"][0]["assignment"]["offer"]["justification"] =
                json!("Justificativa alternativa da oferta, mesmo coeficiente e preços.");
        }
        let other = Command::decode(Method::Factors, other).unwrap().execute().unwrap().into_wire();
        assert_eq!(other["preview"]["finalIds"], result["preview"]["finalIds"]);
        assert_ne!(other["preview"]["initialStateHash"], result["preview"]["initialStateHash"]);
    }
    for (pointer, replacement) in [
        ("/engine_version", json!("2.1.1")),
        ("/classification", json!("limited_homogenization")),
        ("/input_hash", json!("0".repeat(64))),
        ("/subject_property_id", json!("87654321-4321-4321-8321-cba987654321")),
        ("/attribute_units/area", json!("cm2")),
        ("/text_keys", json!(["region", "typology", "unknown"])),
        ("/preparation/reference/designation", json!("Referência externa adulterada")),
        ("/sources_contract/sha256", json!("0".repeat(64))),
        ("/homogenization_contract/sha256", json!("0".repeat(64))),
        ("/sanitation_preview_contract/sha256", json!("0".repeat(64))),
        ("/criterion_ref/criterionHash", json!("0".repeat(64))),
        ("/preview/rounds/0/z", json!(0.0)),
        ("/preview/rounds/0/outputStateHash", json!("0".repeat(64))),
        ("/preview/finalStateHash", json!("0".repeat(64))),
        ("/preview/initialState/reference/designation", json!("Referência adulterada")),
        ("/homogenizationEvidence/analysis/homogenized/mean", json!(0.0)),
        ("/scientificQualification/status", json!("established")),
        ("/eligibility/acts", json!(true)),
    ] {
        let mut forged = result.clone();
        *forged.pointer_mut(pointer).unwrap() = replacement;
        assert!(RecognizedResult::decode(Method::Factors, forged).is_err(), "forged {pointer}");
    }
    for pointer in [
        "",
        "/preview",
        "/preview/rounds/0",
        "/preview/initialState",
        "/homogenizationEvidence",
        "/criterion_ref",
        "/sanitation_preview_contract",
        "/scientificQualification",
        "/eligibility",
    ] {
        let mut forged = result.clone();
        forged
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), Value::Null);
        assert!(
            RecognizedResult::decode(Method::Factors, forged).is_err(),
            "unknown field at {pointer}"
        );
    }
    for field in result.as_object().unwrap().keys() {
        let mut missing = result.clone();
        missing.as_object_mut().unwrap().remove(field);
        assert!(RecognizedResult::decode(Method::Factors, missing).is_err(), "missing {field}");
    }
    let mut sequence_wire = wire.clone();
    sequence_wire["preparation"] = json!([
        wire["preparation"]["subjectId"],
        wire["preparation"]["referenceDate"],
        wire["preparation"]["reference"],
        wire["preparation"]["contextKeys"],
        wire["preparation"]["priceBasis"],
        wire["preparation"]["canonicalSampleHash"],
        wire["preparation"]["elements"],
        wire["preparation"]["sourceVersions"]
    ]);
    assert!(
        Command::decode(Method::Factors, sequence_wire).is_err(),
        "sequence is not a Preparation object"
    );
    for field in ["sources_contract", "homogenization_contract", "sanitation_preview_contract"] {
        let mut sequence_wire = wire.clone();
        sequence_wire[field] = json!([wire[field]["version"], wire[field]["sha256"]]);
        assert!(
            Command::decode(Method::Factors, sequence_wire).is_err(),
            "sequence is not a {field} object"
        );
    }
    let mut sequence_wire = wire.clone();
    sequence_wire["criterion_ref"] = json!([
        wire["criterion_ref"]["criterionId"],
        wire["criterion_ref"]["criterionVersion"],
        wire["criterion_ref"]["criterionHash"]
    ]);
    assert!(
        Command::decode(Method::Factors, sequence_wire).is_err(),
        "sequence is not a CriterionRef object"
    );
    // Signed-zero values compare equal, but cannot bind a different canonical input to F2.
    let mut zero_wire = wire;
    zero_wire["attribute_units"]["metadataZero"] = json!("m2");
    zero_wire["preparation"]["reference"]["values"]["metadataZero"] = json!(0.0);
    let mut mixed =
        Command::decode(Method::Factors, zero_wire).unwrap().execute().unwrap().into_wire();
    mixed["preparation"]["reference"]["values"]["metadataZero"] = json!(-0.0);
    assert_eq!(mixed["preparation"], mixed["homogenizationEvidence"]["preparation"]);
    let new_input: serde_json::Map<_, _> = [
        "sources_contract",
        "homogenization_contract",
        "sanitation_preview_contract",
        "criterion_ref",
        "preparation",
        "attribute_units",
        "text_keys",
    ]
    .into_iter()
    .map(|field| (field.into(), mixed[field].clone()))
    .collect();
    mixed["input_hash"] = json!(canonical_hash(&Value::Object(new_input)).unwrap());
    mixed["preview"]["initialState"]["reference"]["values"]["metadataZero"] = json!(-0.0);
    let mut state = mixed["preview"]["initialState"].clone();
    mixed["preview"]["initialStateHash"] = json!(canonical_hash(&state).unwrap());
    for round in mixed["preview"]["rounds"].as_array_mut().unwrap() {
        round["inputStateHash"] = json!(canonical_hash(&state).unwrap());
        let output_ids = round["outputIds"].as_array().unwrap();
        state["rows"].as_array_mut().unwrap().retain(|row| output_ids.contains(&row["elementId"]));
        round["outputStateHash"] = json!(canonical_hash(&state).unwrap());
    }
    mixed["preview"]["finalStateHash"] = json!(canonical_hash(&state).unwrap());
    assert!(RecognizedResult::decode(Method::Factors, mixed).is_err());
    let mut interval = result;
    interval["mean_confidence_interval"] = json!({"low":100,"high":200});
    assert!(RecognizedResult::decode(Method::Factors, interval).is_err());
}
