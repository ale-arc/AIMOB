use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};

fn request() -> Value {
    json!({"rows":[{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}],
      "dependent_variable":"y","independent_variables":["x"],
      "element_ids":["a","b","c","d","e"],
      "projections":[{"subject_property_id":"subject","designation":"Imóvel","values":{"x":3}}]})
}

#[test]
fn the_inference_contract_identity_matches_the_published_contracts() {
    let contract = aimob_engine::linear::inference_scope::contract();
    assert_eq!(contract.version, "1.0.0");
    // Pinned in packages/contracts/src/runtime-inference-scope.ts.
    assert_eq!(contract.sha256, "a008742781ead8f4554f7a37dbd18a238b1a39aab252a1c9925918392c84a16f");
}

#[test]
fn admission_refuses_an_unrecognized_inference_contract() {
    let mut wire = request();
    wire["inference_contract"] = json!({"version":"1.0.0","sha256":"adulterado"});
    assert!(Command::decode(Method::Regression, wire).is_err());
}

#[test]
fn admission_refuses_policy_content_that_diverges_from_its_seal() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let mut policy: Value = serde_json::from_str(include_str!(
        "../../../assurance/policies/statistical-policy/1.1.0.json"
    ))
    .unwrap();
    policy["thresholds"]["residualOutlier"]["value"] = json!(9);
    wire["policy_document"] = policy;
    assert!(Command::decode(Method::Regression, wire).is_err());
}

#[test]
fn a_sealed_policy_changes_the_alert_and_the_calculation_identity() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let baseline =
        Command::decode(Method::Regression, wire.clone()).unwrap().execute().unwrap().into_wire();
    let mut policy: Value = serde_json::from_str(include_str!(
        "../../../assurance/policies/statistical-policy/1.2.0.json"
    ))
    .unwrap();
    policy["policyId"] = json!("case-policy");
    policy["classification"] = json!("custom");
    policy["label"] = json!("Política do caso — não normativa");
    policy["thresholds"]["residualOutlier"]["value"] = json!(0);
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(aimob_engine::canonical::canonical_hash(&policy).unwrap());
    wire["policy_document"] = policy.clone();
    let revised = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(baseline["diagnostics"]["outliers"]["status"], "met");
    assert_eq!(revised["diagnostics"]["outliers"]["statistic"], 5);
    assert_eq!(revised["policy"]["policyHash"], policy["policyHash"]);
    assert_ne!(revised["input_hash"], baseline["input_hash"]);
}

#[test]
fn regular_serial_scope_is_reconstructed_by_element_id_and_invalid_scope_stays_explicit() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    wire["serial_scope"] = json!({"sequence":"Série declarada","orderingKey":"tempo","positions":{"e":5,"b":2,"d":4,"a":1,"c":3},"containsLaggedDependent":false,
        "assumptions":{"normalErrorJustification":"Normalidade sustentada por evidência independente.","constantVarianceJustification":"Variância constante sustentada no modelo declarado.","independentErrorJustification":"Independência dos erros sustentada pelo desenho."}});
    let result =
        Command::decode(Method::Regression, wire.clone()).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["inference_scope"]["serial"]["status"], "admitted_scope");
    assert_eq!(
        result["inference_scope"]["serial"]["orderedElementIds"],
        json!(["a", "b", "c", "d", "e"])
    );
    wire["serial_scope"]["positions"]["b"] = json!(1);
    let ties = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(ties["inference_scope"]["serial"]["status"], "out_of_scope");
    assert!(ties["inference_scope"]["serial"]["reason"].as_str().unwrap().contains("empate"));
}

#[test]
fn a_pre_specified_declaration_cannot_contradict_known_same_sample_selection() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    wire["selection_provenance"] = json!({"declaration":{"kind":"pre_specified","justification":"Modelo e transformação escolhidos antes de examinar a amostra.","sourceReference":"Projeto de avaliação registrado antes da coleta."},"modelHash":"qualquer","estimationSampleHash":"qualquer","knownSameSampleSelection":true});
    let request: aimob_engine::RegressionRequest = serde_json::from_value(wire.clone()).unwrap();
    wire["selection_provenance"]["modelHash"] =
        json!(aimob_engine::linear::inference_scope::model_hash(&request).unwrap());
    wire["selection_provenance"]["estimationSampleHash"] =
        json!(aimob_engine::linear::inference_scope::sample_hash(&request).unwrap());
    assert!(
        Command::decode(Method::Regression, wire)
            .unwrap_err()
            .to_string()
            .contains("mesma amostra")
    );
}

#[test]
fn a_custom_policy_without_identity_is_refused_even_when_sealed() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let mut policy: Value = serde_json::from_str(include_str!(
        "../../../assurance/policies/statistical-policy/1.2.0.json"
    ))
    .unwrap();
    policy["policyId"] = Value::Null;
    policy["classification"] = json!("custom");
    policy["label"] = json!("Política do caso — não normativa");
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(aimob_engine::canonical::canonical_hash(&policy).unwrap());
    wire["policy_document"] = policy;
    assert!(Command::decode(Method::Regression, wire).is_err());
}

#[test]
fn serial_regularity_does_not_depend_on_the_units_of_the_ordering_key() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    wire["serial_scope"] = json!({"sequence":"Série declarada","orderingKey":"tempo","positions":{"a":0.0,"b":1e-20,"c":3e-20,"d":4e-20,"e":5e-20},"containsLaggedDependent":false,
        "assumptions":{"normalErrorJustification":"Normalidade sustentada por evidência independente.","constantVarianceJustification":"Variância constante sustentada no modelo declarado.","independentErrorJustification":"Independência dos erros sustentada pelo desenho."}});
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["inference_scope"]["serial"]["status"], "out_of_scope");
    assert!(result["inference_scope"]["serial"]["reason"].as_str().unwrap().contains("irregular"));
}

#[test]
fn residual_equal_to_two_is_an_outlier_under_the_reference_operator() {
    // A single perturbed observation gives internal residual sqrt(n-p)=2 at that observation.
    let mut wire = json!({"rows":[{"x":0,"y":1},{"x":1,"y":3},{"x":2,"y":6},{"x":3,"y":7},{"x":4,"y":9},{"x":5,"y":11}],"dependent_variable":"y","independent_variables":["x"]});
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["observations"][2]["studentized_internal"], 2.0);
    assert!(
        result["diagnostics"]["outliers"]["details"]["occurrences"]
            .as_array()
            .unwrap()
            .iter()
            .any(|occurrence| occurrence["position"] == 3)
    );
}

#[test]
fn a_current_producer_cannot_be_reinterpreted_as_a_historical_result() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let mut result =
        Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    for field in ["inference_contract", "inference_scope", "policy_document"] {
        result.as_object_mut().unwrap().remove(field);
    }
    assert!(aimob_engine::methods::RecognizedResult::decode(Method::Regression, result).is_err());
}

#[test]
fn serial_order_survives_joint_permutation_and_lagged_y_remains_out_of_scope() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    wire["serial_scope"] = json!({"sequence":"Série declarada","orderingKey":"tempo","positions":{"e":5,"b":2,"d":4,"a":1,"c":3},"containsLaggedDependent":false,
      "assumptions":{"normalErrorJustification":"Normalidade sustentada por evidência independente.","constantVarianceJustification":"Variância constante sustentada no modelo declarado.","independentErrorJustification":"Independência dos erros sustentada pelo desenho."}});
    let baseline =
        Command::decode(Method::Regression, wire.clone()).unwrap().execute().unwrap().into_wire();
    wire["rows"].as_array_mut().unwrap().reverse();
    wire["element_ids"].as_array_mut().unwrap().reverse();
    let permuted =
        Command::decode(Method::Regression, wire.clone()).unwrap().execute().unwrap().into_wire();
    assert_eq!(baseline["inference_scope"], permuted["inference_scope"]);
    wire["serial_scope"]["containsLaggedDependent"] = json!(true);
    let lagged = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(lagged["inference_scope"]["serial"]["status"], "out_of_scope");
    assert!(lagged["inference_scope"]["serial"]["reason"].as_str().unwrap().contains("defasada"));
    assert_eq!(
        lagged["inference_scope"]["serial"]["orderedElementIds"],
        json!(["a", "b", "c", "d", "e"])
    );
}

#[test]
fn inclusive_resolution_does_not_round_a_material_gap_or_change_the_strict_operator() {
    for (operator, limit, expected) in [
        ("absolute_at_least", 2.0001, false),
        ("absolute_at_least", 1.9999, true),
        ("absolute_greater_than", 2.0, false),
    ] {
        let mut wire = json!({"rows":[{"x":0,"y":1},{"x":1,"y":3},{"x":2,"y":6},{"x":3,"y":7},{"x":4,"y":9},{"x":5,"y":11}],"dependent_variable":"y","independent_variables":["x"]});
        wire["inference_contract"] =
            serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
        let mut policy: Value = serde_json::from_str(include_str!(
            "../../../assurance/policies/statistical-policy/1.2.0.json"
        ))
        .unwrap();
        policy["policyId"] = json!("case-policy");
        policy["classification"] = json!("custom");
        policy["label"] = json!("Política do caso — não normativa");
        policy["thresholds"]["residualOutlier"]["value"] = json!(limit);
        policy["thresholds"]["residualOutlier"]["comparison"] = json!(operator);
        policy.as_object_mut().unwrap().remove("policyHash");
        policy["policyHash"] = json!(aimob_engine::canonical::canonical_hash(&policy).unwrap());
        wire["policy_document"] = policy;
        let result =
            Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
        assert_eq!(
            result["diagnostics"]["outliers"]["details"]["occurrences"]
                .as_array()
                .unwrap()
                .iter()
                .any(|occurrence| occurrence["position"] == 3),
            expected
        );
    }
}

#[test]
fn an_effective_threshold_requires_its_source_even_in_a_custom_sealed_policy() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let mut policy: Value = serde_json::from_str(include_str!(
        "../../../assurance/policies/statistical-policy/1.2.0.json"
    ))
    .unwrap();
    policy["policyId"] = json!("case-policy");
    policy["classification"] = json!("custom");
    policy["label"] = json!("Política do caso — não normativa");
    policy["thresholds"]["residualOutlier"].as_object_mut().unwrap().remove("sourceId");
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(aimob_engine::canonical::canonical_hash(&policy).unwrap());
    wire["policy_document"] = policy;
    assert!(Command::decode(Method::Regression, wire).is_err());
}

fn custom_policy(change: impl FnOnce(&mut Value)) -> Value {
    let mut policy: Value = serde_json::from_str(include_str!(
        "../../../assurance/policies/statistical-policy/1.2.0.json"
    ))
    .unwrap();
    policy["policyId"] = json!("case-policy");
    policy["classification"] = json!("custom");
    policy["label"] = json!("Política do caso — não normativa");
    change(&mut policy);
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(aimob_engine::canonical::canonical_hash(&policy).unwrap());
    policy
}

#[test]
fn significance_vif_and_influence_limits_come_from_the_effective_policy() {
    let mut wire = request();
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    wire["policy_document"] = custom_policy(|policy| {
        policy["thresholds"]["diagnosticSignificanceLevel"]["value"] = json!(0.2);
        policy["thresholds"]["multicollinearity"]["value"] = json!(0.5);
        policy["thresholds"]["multicollinearity"]["attentionValue"] = json!(0.25);
        policy["thresholds"]["influentialPoint"]["numerator"] = json!(0);
    });
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let diagnostics = &result["diagnostics"];
    assert_eq!(diagnostics["homoscedasticity"]["details"]["significance_level"], 0.2);
    assert_eq!(diagnostics["multicollinearity"]["details"]["vif_threshold"], 0.5);
    assert_eq!(diagnostics["multicollinearity"]["status"], "warning");
    assert_eq!(diagnostics["influence"]["details"]["threshold"], 0.0);
    assert_eq!(result["engine_version"], "2.8.0");
    assert_eq!(result["policy"]["policyId"], "case-policy");
}

#[test]
fn a_request_without_the_contract_keeps_the_earlier_producer_literal() {
    let result =
        Command::decode(Method::Regression, request()).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["engine_version"], "2.7.0");
    assert_eq!(result["policy"]["policyVersion"], "1.1.0");
    for field in ["inference_contract", "inference_scope", "policy_document"] {
        assert!(result.get(field).is_none(), "{field}");
    }
    assert!(aimob_engine::methods::RecognizedResult::decode(Method::Regression, result).is_ok());
    let mut orphan = request();
    orphan["serial_scope"] =
        json!({"sequence":"s","orderingKey":"k","positions":{},"containsLaggedDependent":false});
    assert!(Command::decode(Method::Regression, orphan).is_err());
}
