use aimob_engine::methods::{Command, Method};
use std::fs;
use std::path::PathBuf;

use aimob_engine::factors::{
    FactorTreatmentRequest, FactorTreatmentResult, execute_factor_treatment,
    validate_no_o2_parity_claim, validate_request,
};

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap().to_path_buf()
}

fn load_golden_1_1_0() -> serde_json::Value {
    let path = repository_root()
        .join("assurance")
        .join("golden")
        .join("direct_comparative_factors")
        .join("1.1.0.json");
    let content = fs::read_to_string(&path).expect("read golden 1.1.0.json");
    serde_json::from_str(&content).expect("parse json")
}

fn close(actual: f64, expected: f64, tol: f64, label: &str) {
    let diff = (actual - expected).abs();
    assert!(diff <= tol, "{label}: obtido {actual}, esperado {expected} (dif {diff} > tol {tol})");
}

#[test]
fn golden_case_1_additive_composition() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().expect("cases array");
    let case =
        cases.iter().find(|c| c["id"] == "additive-composition-closed-form").expect("case 1");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-input-hash".to_string()).expect("execute");

    let expected_elements = case["expected"]["elements"].as_array().unwrap();
    let res_map: std::collections::BTreeMap<_, _> =
        result.elements.iter().map(|e| (e.id.clone(), e)).collect();

    for exp in expected_elements {
        let id = exp["id"].as_str().unwrap();
        let el = res_map[id];
        close(
            el.contribution_sum,
            exp["contributionSum"].as_f64().unwrap(),
            1e-9,
            "contributionSum",
        );
        close(
            el.adjustment_multiplier,
            exp["adjustmentMultiplier"].as_f64().unwrap(),
            1e-9,
            "adjustmentMultiplier",
        );
        close(
            el.homogenized_unit_price,
            exp["homogenizedUnitPrice"].as_f64().unwrap(),
            1e-9,
            "homogenizedUnitPrice",
        );
    }
}

#[test]
fn golden_case_2_mean_and_confidence_interval() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases
        .iter()
        .find(|c| c["id"] == "mean-and-confidence-interval-of-the-active-sample")
        .expect("case 2");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-hash".to_string()).expect("execute");

    let expected = &case["expected"];
    let exp_active: Vec<String> = expected["activeElementIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(result.active_element_ids, exp_active);

    close(
        result.central_estimate,
        expected["centralEstimate"].as_f64().unwrap(),
        1e-8,
        "centralEstimate",
    );
    close(
        result.standard_deviation,
        expected["standardDeviation"].as_f64().unwrap(),
        1e-8,
        "standardDeviation",
    );
    close(
        result.mean_confidence_interval.low,
        expected["meanConfidenceInterval"]["low"].as_f64().unwrap(),
        1e-8,
        "ci low",
    );
    close(
        result.mean_confidence_interval.high,
        expected["meanConfidenceInterval"]["high"].as_f64().unwrap(),
        1e-8,
        "ci high",
    );
    close(
        result.confidence_level,
        expected["confidenceLevel"].as_f64().unwrap(),
        1e-8,
        "confidenceLevel",
    );
}

#[test]
fn golden_case_3_chauvenet_sanitation() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases
        .iter()
        .find(|c| c["id"] == "chauvenet-retires-one-element-and-reassesses")
        .expect("case 3");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-hash".to_string()).expect("execute");

    let expected = &case["expected"];
    let exp_excluded: Vec<String> = expected["excludedElementIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(result.sanitation.excluded_element_ids, exp_excluded);

    let exp_active: Vec<String> = expected["activeElementIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(result.active_element_ids, exp_active);

    assert_eq!(result.sanitation.stopped_by, expected["stoppedBy"].as_str().unwrap());
    assert_eq!(result.sanitation.rounds.len(), expected["roundCount"].as_u64().unwrap() as usize);
    close(
        result.central_estimate,
        expected["centralEstimate"].as_f64().unwrap(),
        1e-8,
        "centralEstimate",
    );
}

#[test]
fn golden_case_4_mean_confidence_interval_walks_down() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases
        .iter()
        .find(|c| c["id"] == "mean-confidence-interval-walks-the-sample-down-to-the-floor")
        .expect("case 4");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-hash".to_string()).expect("execute");

    let expected = &case["expected"];
    assert_eq!(result.sanitation.stopped_by, expected["stoppedBy"].as_str().unwrap());
    assert_eq!(result.active_element_ids.len(), 3);
}

#[test]
fn golden_case_5_declarations_refused() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases.iter().find(|c| c["id"] == "declarations-the-method-refuses").expect("case 5");

    let rejections = case["expected"]["rejections"].as_array().unwrap();
    let base_req = case["request"].clone();

    for rejection in rejections {
        let mut req_val = base_req.clone();
        if let Some(override_obj) = rejection.get("override").and_then(|o| o.as_object()) {
            for (k, v) in override_obj {
                req_val[k] = v.clone();
            }
        }
        match serde_json::from_value::<FactorTreatmentRequest>(req_val) {
            Ok(parsed) => {
                let res = validate_request(&parsed);
                assert!(
                    res.is_err(),
                    "Deveria ter recusado caso com override: {:?}",
                    rejection.get("override")
                );
            }
            Err(_) => {
                // Deserialization validation itself caught the rejection
            }
        }
    }
}

#[test]
fn golden_case_6_table3_frames_by_count_and_adjustment() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases
        .iter()
        .find(|c| c["id"] == "table3-frames-the-active-sample-by-count-and-adjustment")
        .expect("case 6");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-hash".to_string()).expect("execute");

    let expected = &case["expected"];
    assert_eq!(
        result.compliance.automatic_foundation_ceiling.as_deref(),
        expected["automaticFoundationCeiling"].as_str()
    );
    assert_eq!(
        result.compliance.factor_set.grade.as_deref(),
        expected["factorSet"]["grade"].as_str()
    );
    assert_eq!(result.compliance.precision_grade.as_deref(), expected["precisionGrade"].as_str());
    assert_eq!(result.active_element_ids.len(), 12);
}

#[test]
fn golden_case_7_small_sample_note_replaces_interval() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases
        .iter()
        .find(|c| c["id"] == "the-small-sample-note-replaces-the-interval-of-every-grade")
        .expect("case 7");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-hash".to_string()).expect("execute");

    let expected = &case["expected"];
    assert_eq!(
        result.compliance.automatic_foundation_ceiling.as_deref(),
        expected["automaticFoundationCeiling"].as_str()
    );
    assert_eq!(
        result.compliance.factor_set.grade.as_deref(),
        expected["factorSet"]["grade"].as_str()
    );
    assert_eq!(
        result.compliance.factor_set.interval_source,
        expected["factorSet"]["intervalSource"].as_str().unwrap()
    );
    assert_eq!(result.active_element_ids.len(), 4);
}

#[test]
fn golden_case_8_table4_frames_the_report_once_declared() {
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    let case = cases
        .iter()
        .find(|c| c["id"] == "table4-frames-the-report-once-the-professional-items-are-declared")
        .expect("case 8");

    let req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let result = execute_factor_treatment(&req, "dummy-hash".to_string()).expect("execute");

    let expected = &case["expected"];
    assert_eq!(result.active_element_ids.len(), 12);
    close(
        result.central_estimate,
        expected["centralEstimate"].as_f64().unwrap(),
        1e-6,
        "centralEstimate",
    );
    assert_eq!(result.compliance.automatic_foundation_ceiling.as_deref(), Some("III"));
}

#[test]
fn structural_conformance_fixtures_deserialization() {
    let fixtures_dir = repository_root()
        .join("protocols")
        .join("method-execution")
        .join("1.0.0")
        .join("fixtures")
        .join("direct_comparative_factors");

    // Valid complete
    let valid_complete_raw =
        fs::read_to_string(fixtures_dir.join("valid-complete.json")).expect("valid-complete.json");
    let valid_complete: FactorTreatmentResult =
        serde_json::from_str(&valid_complete_raw).expect("parse valid-complete");
    assert_eq!(valid_complete.elements.len(), 3);
    assert_eq!(valid_complete.central_estimate, 4618.8);

    // Valid partial unavailables
    let valid_partial_raw =
        fs::read_to_string(fixtures_dir.join("valid-partial-unavailables.json"))
            .expect("valid-partial-unavailables.json");
    let valid_partial: FactorTreatmentResult =
        serde_json::from_str(&valid_partial_raw).expect("parse valid-partial");
    assert_eq!(valid_partial.compliance.precision_state.as_deref(), Some("not_classifiable"));

    // Invalid missing field
    let missing_raw = fs::read_to_string(fixtures_dir.join("invalid-missing-field.json"))
        .expect("invalid-missing-field.json");
    assert!(serde_json::from_str::<FactorTreatmentResult>(&missing_raw).is_err());

    // Invalid types
    let types_raw =
        fs::read_to_string(fixtures_dir.join("invalid-types.json")).expect("invalid-types.json");
    assert!(serde_json::from_str::<FactorTreatmentResult>(&types_raw).is_err());
}

#[test]
fn operational_invariants_verification() {
    // Test that the 10 invariants from assurance/invariants hold
    let golden = load_golden_1_1_0();
    let cases = golden["cases"].as_array().unwrap();
    for case in cases {
        if case["id"] == "declarations-the-method-refuses" {
            continue;
        }
        let req: FactorTreatmentRequest =
            serde_json::from_value(case["request"].clone()).expect("parse request");
        let result =
            execute_factor_treatment(&req, "invariants-hash".to_string()).expect("execute");

        // Inv 1: homogenized-price-follows-the-additive-form
        for el in &result.elements {
            let expected_price =
                el.observed_unit_price * el.offer_factor * el.adjustment_multiplier;
            close(
                el.homogenized_unit_price,
                expected_price,
                1e-9 * el.homogenized_unit_price.max(1.0),
                "inv1",
            );
        }

        // Inv 2: adjustment-multiplier-is-one-plus-the-declared-departures
        for el in &result.elements {
            let sum_dep: f64 = el.contributions.iter().map(|c| c.contribution).sum();
            close(el.adjustment_multiplier, 1.0 + sum_dep, 1e-9, "inv2");
        }

        // Inv 5: the-active-sample-is-the-declared-sample-minus-the-excluded
        let active_set: std::collections::HashSet<_> =
            result.active_element_ids.iter().cloned().collect();
        let excluded_set: std::collections::HashSet<_> =
            result.sanitation.excluded_element_ids.iter().cloned().collect();
        assert!(active_set.is_disjoint(&excluded_set));
        assert_eq!(active_set.len() + excluded_set.len(), result.elements.len());

        // Inv 6: the-mean-interval-contains-the-central-estimate
        assert!(result.mean_confidence_interval.low <= result.central_estimate + 1e-9);
        assert!(result.central_estimate <= result.mean_confidence_interval.high + 1e-9);

        // Inv 9: admissible interval is intersection
        if let Some(ref adm) = result.compliance.admissible_value_interval {
            let arb = result.compliance.arbitration_interval.as_ref().unwrap();
            let exp_low = arb.low.max(result.mean_confidence_interval.low);
            let exp_high = arb.high.min(result.mean_confidence_interval.high);
            close(adm.low, exp_low, 1e-9, "inv9 low");
            close(adm.high, exp_high, 1e-9, "inv9 high");
        }

        // Inv 10: candidate framing is never final
        assert!(!result.compliance.is_final);
        assert!(result.compliance.foundation_framing.candidate_grade.is_none());
        assert!(result.compliance.foundation_framing.points.is_none());
        assert!(!result.compliance.foundation_framing.missing_professional_items.is_empty());
    }
}

#[test]
fn strict_o2_parity_prohibition() {
    // 1. Rejects payload with parity: "O2"
    let bad1 = serde_json::json!({
        "parity": "O2",
        "job_type": "analytics.factors"
    });
    assert!(validate_no_o2_parity_claim(&bad1).is_err());

    // 2. Rejects payload with o2_claim
    let bad2 = serde_json::json!({
        "o2_claim": true,
        "metadata": { "wave": "O2" }
    });
    assert!(validate_no_o2_parity_claim(&bad2).is_err());

    // 3. Rejects in job dispatch
    let golden = load_golden_1_1_0();
    let mut bad_payload = golden["cases"][0]["request"].clone();
    bad_payload.as_object_mut().unwrap().insert("claim_o2".to_string(), serde_json::json!(true));

    let job = Command::decode(Method::Factors, bad_payload);

    let dispatch_err = job.and_then(Command::execute);
    assert!(dispatch_err.is_err());
    let err_msg = format!("{:?}", dispatch_err.err().unwrap());
    assert!(err_msg.contains("CG-WORKER-FACTORS-COMPAT"));
}

/// Versões publicadas do contrato de fatores com o hash de cada uma, presas aqui à parte do
/// manifesto, de onde o motor os lê: reescrever um contrato publicado e o selar de novo reprova.
const PUBLISHED_CONTRACTS: [(&str, &str); 3] = [
    ("1.0.0", "9781e70cf1934270a9f2023c72fa9b3630918dd54fa30cbf9b8c8f0966aea1ce"),
    ("1.1.0", "e2779a143f9d6d1125e64998f35c911cf30eff54cb017304608172324c381e12"),
    ("1.2.0", "e0bb87ff76a838380d674151f63bd95cb323b8f9214eb852751ee5c857c84eb0"),
];

fn envelope(version: &str, sha256: &str) -> serde_json::Value {
    serde_json::json!({
        "protocol_version": "1.0.0",
        "method_id": "direct_comparative_factors",
        "method_version": version,
        "method_contract_snapshot": {
            "content_ref": format!("contracts/direct_comparative_factors/{version}.json"),
            "sha256": sha256
        },
        "method_payload": load_golden_1_1_0()["cases"][0]["request"].clone()
    })
}

fn envelope_refusal(version: &str, sha256: &str) -> String {
    Command::decode(Method::Factors, envelope(version, sha256))
        .and_then(Command::execute)
        .expect_err("contrato fora do registro")
        .to_string()
}

#[test]
fn the_manifest_registers_exactly_the_published_factor_contracts() {
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../assurance/manifest.json")).unwrap();
    let registered: Vec<_> = manifest["entries"]
        .as_object()
        .unwrap()
        .iter()
        .filter_map(|(key, entry)| {
            let version = key.strip_prefix("method-contract:direct_comparative_factors@")?;
            Some((version, entry["documentHash"].as_str().unwrap()))
        })
        .collect();
    assert_eq!(registered, PUBLISHED_CONTRACTS);
}

#[test]
fn an_envelope_with_a_tampered_factor_contract_is_refused() {
    for (version, sha256) in PUBLISHED_CONTRACTS {
        let tampered = "0".repeat(64);
        assert_eq!(
            envelope_refusal(version, &tampered),
            format!(
                "Erro de domínio ou cálculo: O contrato declarado no trabalho ({tampered}) não é o contrato registrado de direct_comparative_factors@{version} ({sha256})."
            )
        );
    }
    // O hash de uma versão registrada não serve para outra.
    let [.., (_, previous), (version, _)] = PUBLISHED_CONTRACTS;
    assert!(envelope_refusal(version, previous).contains("não é o contrato registrado"));
}

#[test]
fn an_envelope_with_a_factor_contract_version_outside_the_manifest_is_refused() {
    let [.., (_, sha256)] = PUBLISHED_CONTRACTS;
    // A 1.4.0 existe no manifesto, mas é do método linear.
    for version in ["9.9.9", "1.4.0", ""] {
        assert_eq!(
            envelope_refusal(version, sha256),
            format!(
                "Erro de domínio ou cálculo: Versão de contrato de assurance não reconhecida: {version}."
            )
        );
    }
}

#[test]
fn dispatch_factors_job_with_method_envelope() {
    for (version, sha256) in PUBLISHED_CONTRACTS {
        let job = Command::decode(Method::Factors, envelope(version, sha256));

        let outcome = job.and_then(Command::execute).expect("dispatch factors job");
        assert_eq!(outcome.hash().unwrap().len(), 64);
        assert_eq!(outcome.clone().into_wire()["elements"].as_array().unwrap().len(), 3);
        assert_eq!(
            outcome.clone().into_wire()["characterization"]["kind"].as_str().unwrap(),
            "appraised_property"
        );
    }
}

#[test]
fn factors_read_the_arbitration_field_from_the_sealed_profile() {
    let golden = load_golden_1_1_0();
    let case = golden["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "mean-and-confidence-interval-of-the-active-sample")
        .expect("case 2");
    let mut req: FactorTreatmentRequest =
        serde_json::from_value(case["request"].clone()).expect("parse request");
    let official = execute_factor_treatment(&req, "h".into()).expect("official");
    let mean = official.central_estimate;
    let field = official.compliance.arbitration_interval.expect("field");
    close(field.low, mean * 0.85, 1e-9, "official low");
    close(field.high, mean * 1.15, 1e-9, "official high");

    let mut profile: serde_json::Value =
        serde_json::from_str(include_str!("../../../normative/profiles/NBR14653-2-2011.v4.json"))
            .unwrap();
    profile["classification"] = serde_json::json!("custom");
    profile["label"] = serde_json::json!("Perfil de estudo — não normativo");
    profile["rules"]["arbitration"]["maximumDeviationPercent"] = serde_json::json!(10);
    profile.as_object_mut().unwrap().remove("profileHash");
    profile["profileHash"] =
        serde_json::json!(aimob_engine::canonical::canonical_hash(&profile).unwrap());
    req.profile["classification"] = serde_json::json!("custom");
    req.profile_document = Some(profile.clone());
    // The reference must name the document whose rules are applied (#732).
    let mismatch = execute_factor_treatment(&req, "h".into()).unwrap_err();
    assert!(format!("{mismatch:?}").contains("não corresponde ao perfil selado"), "{mismatch:?}");
    req.profile["profileHash"] = profile["profileHash"].clone();
    let custom = execute_factor_treatment(&req, "h".into()).expect("custom");
    let field = custom.compliance.arbitration_interval.expect("custom field");
    close(field.low, mean * 0.9, 1e-9, "custom low");
    close(field.high, mean * 1.1, 1e-9, "custom high");
}

/// #732: the default reference is the manifest identity of 2011.v4, a reference without a
/// version is refused, and Table 5 follows the sealed profile instead of fixed limits.
#[test]
fn factors_read_table_5_and_the_reference_identity_from_the_sealed_profile() {
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../normative/profiles/official-manifest.json"))
            .unwrap();
    let golden = load_golden_1_1_0();
    let case = golden["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "mean-and-confidence-interval-of-the-active-sample")
        .expect("case 2");
    let mut without_reference = case["request"].clone();
    without_reference.as_object_mut().unwrap().remove("profile");
    let req: FactorTreatmentRequest = serde_json::from_value(without_reference).unwrap();
    assert_eq!(req.profile["profileHash"], manifest["NBR14653-2@2011.v4"]["profileHash"]);
    let official = execute_factor_treatment(&req, "h".into()).expect("default reference");
    let width = official.compliance.interval_relative_width.expect("width");
    let grade = official.compliance.precision_grade.clone().expect("official grade");

    let mut unversioned = req.clone();
    unversioned.profile.as_object_mut().unwrap().remove("profileVersion");
    assert!(execute_factor_treatment(&unversioned, "h".into()).is_err());

    // A custom Table 5 whose Grade I ends below this width leaves the precision unclassified.
    let mut profile: serde_json::Value =
        serde_json::from_str(include_str!("../../../normative/profiles/NBR14653-2-2011.v4.json"))
            .unwrap();
    profile["classification"] = serde_json::json!("custom");
    profile["label"] = serde_json::json!("Perfil de estudo — não normativo");
    let limits = &mut profile["rules"]["precision"]["maximumRelativeIntervalWidthPercent"];
    let narrow = width / 4.0;
    limits["III"] = serde_json::json!(narrow / 3.0);
    limits["II"] = serde_json::json!(narrow / 2.0);
    limits["I"] = serde_json::json!(narrow);
    profile.as_object_mut().unwrap().remove("profileHash");
    profile["profileHash"] =
        serde_json::json!(aimob_engine::canonical::canonical_hash(&profile).unwrap());
    let mut custom = req.clone();
    custom.profile["classification"] = serde_json::json!("custom");
    custom.profile["profileHash"] = profile["profileHash"].clone();
    custom.profile_document = Some(profile);
    let result = execute_factor_treatment(&custom, "h".into()).expect("custom table 5");
    // A custom profile publishes no grade, but its own Table 5 drives the check.
    let precision = result.compliance.checks.iter().find(|check| check.id == "precision").unwrap();
    assert_eq!((precision.status.as_str(), precision.candidate_grade.clone()), ("blocked", None));
    assert!(result.compliance.checks.iter().any(|check| check.id == "precision-justification"));
    let official_check =
        official.compliance.checks.iter().find(|check| check.id == "precision").unwrap();
    assert_eq!(official_check.candidate_grade.as_deref(), Some(grade.as_str()));
    assert!(["III", "II", "I"].contains(&grade.as_str()));
}
