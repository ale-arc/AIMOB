use aimob_engine::{
    canonical::canonical_hash,
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};
fn vectors() -> Vec<Value> {
    serde_json::from_str::<Value>(include_str!(
        "../../../protocols/method-execution/runtime-0.1.0/result-conformance.json"
    ))
    .unwrap()["cases"]
        .as_array()
        .unwrap()
        .clone()
}
fn regression() -> Value {
    vectors().into_iter().find(|case| case["method"] == "regression").unwrap()["result"].clone()
}

#[test]
fn persisted_results_keep_their_wire_content_and_original_hashes() {
    for case in vectors() {
        let method = Method::try_from(case["method"].as_str().unwrap()).unwrap();
        let recognized = RecognizedResult::decode(method, case["result"].clone()).unwrap();
        assert_eq!(recognized.hash().unwrap(), case["resultHash"].as_str().unwrap());
        assert_eq!(recognized.into_wire(), case["result"]);
    }
}
#[test]
fn each_method_recognizes_only_its_own_result_and_subject() {
    for case in vectors() {
        let kind = Method::try_from(case["method"].as_str().unwrap()).unwrap();
        let result = RecognizedResult::decode(kind, case["result"].clone()).unwrap();
        if kind == Method::ModelSearch {
            assert!(result.search_result().is_some());
            assert!(result.adoption_basis("any-subject").is_err());
        } else {
            let subject = if kind == Method::Regression {
                case["result"]["projections"][0]["subject_property_id"].as_str().unwrap()
            } else {
                case["result"]["subject_property_id"].as_str().unwrap()
            };
            let basis = result.adoption_basis(subject).unwrap();
            assert_eq!(basis.subject_id, subject);
            assert!(basis.point_estimate.is_finite());
            assert!(basis.sample_count > 0);
            assert!(result.adoption_basis("foreign-subject").is_err());
        }
        for other in [Method::Regression, Method::ModelSearch, Method::Factors] {
            if other != kind {
                assert!(RecognizedResult::decode(other, case["result"].clone()).is_err());
            }
        }
    }
}
#[test]
fn regression_evidence_is_read_in_place_and_only_from_a_regression() {
    for case in vectors() {
        let kind = Method::try_from(case["method"].as_str().unwrap()).unwrap();
        let result = RecognizedResult::decode(kind, case["result"].clone()).unwrap();
        // The published vectors predate the review regime and the estimator of Y.
        assert!(result.regression_review_requirements().is_none());
        let absent = (kind == Method::Regression).then_some(&Value::Null);
        assert_eq!(result.regression_retransformation_details(), absent);
    }
}
#[test]
fn ambiguous_identity_and_unavailable_interval_without_reason_are_refused() {
    let mut duplicate = regression();
    duplicate["projections"][1]["subject_property_id"] =
        duplicate["projections"][0]["subject_property_id"].clone();
    assert!(RecognizedResult::decode(Method::Regression, duplicate).is_err());
    let mut malformed = regression();
    malformed["projections"][0]["confidence_interval"] = Value::Null;
    malformed["projections"][0]["interval_unavailable_reason"] = Value::Null;
    assert!(RecognizedResult::decode(Method::Regression, malformed).is_err());
}
#[test]
fn legitimate_absence_is_preserved_without_normalizing_extra_evidence() {
    let mut wire = regression();
    wire["projections"][0]["confidence_interval"] = Value::Null;
    wire["projections"][0]["interval_unavailable_reason"] =
        json!("Intervalo cruza domínio inválido.");
    wire["evidence_extension"] = json!({"why":"future evidence","value":null});
    let id = wire["projections"][0]["subject_property_id"].as_str().unwrap();
    let result = RecognizedResult::decode(Method::Regression, wire.clone()).unwrap();
    assert!(result.adoption_basis(id).unwrap().confidence_interval.is_none());
    assert_eq!(result.hash().unwrap(), canonical_hash(&wire).unwrap());
    assert_eq!(result.into_wire(), wire);
}
#[test]
fn commands_hide_queue_state_and_keep_the_original_input() {
    let payload = json!({"rows":[{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}],
        "dependent_variable":"y","independent_variables":["x"],"projections":[{"subject_property_id":"subject-a","designation":"A","values":{"x":3}}]});
    let command = Command::decode(Method::Regression, payload.clone()).unwrap();
    assert_eq!(command.clone().into_wire(), payload);
    let output = command.execute().unwrap();
    assert!((output.adoption_basis("subject-a").unwrap().point_estimate - 4.).abs() < 1e-8);
}

#[test]
fn new_regression_results_do_not_lose_their_hash_when_jsonb_removes_signed_zero() {
    let payload = json!({"rows":[{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":5},{"x":3,"y":7},{"x":4,"y":8},{"x":5,"y":12}],
        "dependent_variable":"y","independent_variables":["x"],"confidence_level":0.8,
        "projections":[{"subject_property_id":"center","designation":"Centro","values":{"x":2.5}}]});
    let result = Command::decode(Method::Regression, payload).unwrap().execute().unwrap();
    let original_hash = result.hash().unwrap();
    let wire = result.into_wire();
    // PostgreSQL numeric/JSONB retains the value of zero, but not its IEEE sign.
    fn stored(value: Value) -> Value {
        match value {
            Value::Number(ref number) if number.is_f64() && number.as_f64() == Some(0.0) => {
                json!(0.0)
            }
            Value::Array(values) => Value::Array(values.into_iter().map(stored).collect()),
            Value::Object(values) => {
                Value::Object(values.into_iter().map(|(key, value)| (key, stored(value))).collect())
            }
            value => value,
        }
    }
    assert_eq!(canonical_hash(&stored(wire)).unwrap(), original_hash);
}

#[test]
fn perfect_fit_keeps_legitimately_unavailable_inference_through_the_method_seam() {
    let input = json!({"rows":[{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":6},{"x":4,"y":8},{"x":5,"y":10}],
        "dependent_variable":"y","independent_variables":["x"],"projections":[{"subject_property_id":"subject-a","designation":"A","values":{"x":3}}]});
    let recognized = Command::decode(Method::Regression, input).unwrap().execute().unwrap();
    let basis = recognized.adoption_basis("subject-a").unwrap();
    assert!((basis.point_estimate - 6.).abs() < 1e-8);
    assert!(basis.statistics.f_statistic.is_none());
    let wire = recognized.into_wire();
    assert!(wire["model_p_value"].is_null());
    assert!(wire["p_values"]["x"].is_null());
}
