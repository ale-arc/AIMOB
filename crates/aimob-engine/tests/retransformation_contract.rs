use aimob_engine::{
    linear::{least_squares, retransformation as rt, transforms::InverseBranch},
    methods::{Command, Method},
};
use serde_json::{Value, json};
/// The whole shared corpus, including the composite inverses 1/Y² and 1/√Y (#717).
fn corpus() -> Value {
    serde_json::from_str(include_str!("../../../test/fixtures/y-retransformation-v1.json")).unwrap()
}
fn input(case: &Value, method: &str) -> Value {
    let mut value = json!({"rows":case["rows"],"dependent_variable":"y","dependent_transformation":case["scale"],"independent_variables":["x"],"projection":{"x":0.},"projections":[{"subject_property_id":"closed-point","designation":"Ponto fechado","values":{"x":0.}}],"retransformation_contract":rt::contract(),"numerical_contract":least_squares::numerical_contract(),"retransformation_method":method});
    if method == "lognormal_mean" {
        value["retransformation_assumptions"] = json!({"normalErrorJustification":"Hipótese normal condicional explicitamente assumida no exemplo computacional fechado.","constantVarianceJustification":"Variância constante dos erros condicionais assumida para este corpus sintético."});
    }
    value
}
fn execute(value: Value) -> Value {
    Command::decode(Method::Regression, value).unwrap().execute().unwrap().into_wire()
}
fn close(actual: &Value, expected: f64, tolerance: f64) {
    let actual = actual.as_f64().unwrap();
    assert!((actual - expected).abs() <= tolerance, "{actual} vs {expected}");
}
#[test]
fn closed_corpus_identifies_estimands_units_and_inverse_branches() {
    for case in corpus()["cases"].as_array().unwrap() {
        let result = execute(input(case, "inverse_function"));
        close(
            &result["projection"]["point_estimate"],
            case["expected"]["inversePoint"].as_f64().unwrap(),
            1e-6,
        );
        for key in ["intercept", "x"] {
            close(
                &result["coefficients"][key],
                case["expected"]["coefficients"][key].as_f64().unwrap(),
                1e-7,
            );
        }
        assert_eq!(result["engine_version"], "2.10.0");
        assert_eq!(
            result["retransformation_contract"],
            serde_json::to_value(rt::contract()).unwrap()
        );
        assert!(
            result["retransformation_details"]["estimand"].as_str().unwrap().contains(
                if case["scale"] == "identity" { "Média condicional" } else { "Inversa" }
            )
        );
        assert_eq!(
            result["projection"]["retransformation_details"],
            result["retransformation_details"]
        );
        if case["id"].as_str().unwrap().ends_with("negative") && case["scale"] != "inverse" {
            assert_eq!(result["dependent_inverse_branch"], "negative");
            assert!(result["projection"]["confidence_interval"]["high"].as_f64().unwrap() < 0.);
        }
    }
}
#[test]
fn declared_method_changes_point_and_identity_without_changing_individual_prediction_interval() {
    for case in corpus()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["expected"]["lognormalMean"].is_number())
    {
        let inverse = execute(input(case, "inverse_function"));
        let mean = execute(input(case, "lognormal_mean"));
        close(&inverse["projection"]["point_estimate"], 100., 1e-6);
        close(
            &mean["projection"]["point_estimate"],
            case["expected"]["lognormalMean"].as_f64().unwrap(),
            1e-6,
        );
        assert_ne!(inverse["input_hash"], mean["input_hash"]);
        assert_eq!(
            inverse["projection"]["prediction_interval"],
            mean["projection"]["prediction_interval"]
        );
        assert!(mean["projection"]["confidence_interval"].is_null());
        assert!(
            mean["projection"]["interval_unavailable_reason"]
                .as_str()
                .unwrap()
                .contains("variância")
        );
        assert_eq!(mean["projection"]["precision_state"], "unavailable");
        assert!(
            mean["retransformation_details"]["limitations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value.as_str().unwrap().contains("amostra finita"))
        );
        assert_eq!(mean["retransformation_details"]["qualification_status"], "requires_review");
    }
}
#[test]
fn unsupported_or_unqualified_methods_refuse_before_execution() {
    let corpus = corpus();
    let case = &corpus["cases"][1];
    for method in ["lognormal_mode", "heteroscedastic_mean_correction"] {
        assert!(Command::decode(Method::Regression, input(case, method)).is_err());
    }
    let mut missing = input(case, "lognormal_mean");
    missing.as_object_mut().unwrap().remove("retransformation_assumptions");
    assert!(Command::decode(Method::Regression, missing).is_err());
    let mut wrong = input(case, "inverse_function");
    wrong["retransformation_contract"]["sha256"] = json!("wrong");
    assert!(Command::decode(Method::Regression, wrong).is_err());
    let mut null = input(case, "inverse_function");
    null["retransformation_contract"] = Value::Null;
    assert!(Command::decode(Method::Regression, null).is_err());
    let mut numeric = input(case, "inverse_function");
    numeric.as_object_mut().unwrap().remove("numerical_contract");
    assert!(Command::decode(Method::Regression, numeric).is_err());
    for case in corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| !matches!(case["scale"].as_str().unwrap(), "log" | "log10"))
    {
        assert!(Command::decode(Method::Regression, input(case, "lognormal_mean")).is_err());
    }
}
#[test]
fn complete_intervals_preserve_monotone_branch_and_do_not_cross_inverse_domain() {
    assert!(rt::point(4., 0.1, "square", "inverse_function", None, true).is_err());
    assert!(rt::interval(4., 9., "square", None).is_err());
    assert!(rt::point(4., 0.1, "log", "smearing", None, true).is_err());
    assert_eq!(rt::interval(2., 3., "sqrt", None).unwrap(), (4., 9.));
    assert!(rt::interval(-1., 3., "sqrt", None).is_err());
    assert_eq!(rt::interval(4., 9., "square", Some(InverseBranch::Negative)).unwrap(), (-3., -2.));
    assert_eq!(rt::interval(4., 9., "square", Some(InverseBranch::Positive)).unwrap(), (2., 3.));
    assert_eq!(rt::interval(-2., -1., "inverse", None).unwrap(), (-1., -0.5));
    assert!(rt::interval(-1., 1., "inverse", None).is_err());
    assert!(rt::point(-1., 0.1, "sqrt", "inverse_function", None, true).is_err());
    assert!(rt::point(-800., 0.1, "log", "inverse_function", None, true).is_err());
    assert!(rt::point(700., 200., "log", "lognormal_mean", None, true).is_err());
    assert!(rt::interval(-800., -799., "log", None).is_err());
    // 1/Y² has two branches read on the sample; 1/√Y has one and needs a positive mean.
    assert!(rt::point(4., 0.1, "inverse_square", "inverse_function", None, true).is_err());
    assert!(rt::interval(4., 16., "inverse_square", None).is_err());
    assert_eq!(
        rt::interval(4., 16., "inverse_square", Some(InverseBranch::Positive)).unwrap(),
        (0.25, 0.5)
    );
    assert_eq!(
        rt::interval(4., 16., "inverse_square", Some(InverseBranch::Negative)).unwrap(),
        (-0.5, -0.25)
    );
    assert!(rt::interval(-1., 4., "inverse_square", Some(InverseBranch::Positive)).is_err());
    assert_eq!(rt::interval(2., 4., "inverse_sqrt", None).unwrap(), (0.0625, 0.25));
    assert!(rt::interval(-1., 4., "inverse_sqrt", None).is_err());
    assert!(rt::point(-0.5, 0.1, "inverse_sqrt", "inverse_function", None, true).is_err());
    assert_eq!(rt::branch(&[1., 2.], "inverse_square").unwrap(), Some(InverseBranch::Positive));
    assert_eq!(rt::branch(&[-1., -2.], "inverse_square").unwrap(), Some(InverseBranch::Negative));
    assert!(rt::branch(&[-1., 2.], "inverse_square").is_err());
    assert_eq!(rt::branch(&[1., 2.], "inverse_sqrt").unwrap(), None);
}
#[test]
fn detected_heteroscedasticity_is_a_frozen_limitation_not_a_hidden_mean_correction() {
    let corpus = corpus();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == "log-heteroscedastic")
        .unwrap();
    let inverse = execute(input(case, "inverse_function"));
    let mean = execute(input(case, "lognormal_mean"));
    for result in [&inverse, &mean] {
        assert_eq!(result["diagnostics"]["homoscedasticity"]["status"], "warning");
        close(&result["diagnostics"]["homoscedasticity"]["statistic"], 16., 1e-5);
        assert_eq!(result["retransformation_details"]["qualification_status"], "requires_review");
        assert!(
            result["retransformation_details"]["qualification_reasons"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value.as_str().unwrap().contains("Variância constante"))
        );
    }
    close(&inverse["projection"]["point_estimate"], 100., 1e-6);
    close(
        &mean["projection"]["point_estimate"],
        case["expected"]["lognormalMean"].as_f64().unwrap(),
        1e-6,
    );
    assert!(
        mean["retransformation_details"]["limitations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value.as_str().unwrap().contains("heterocedástica não"))
    );
}
#[test]
fn ambiguous_square_and_negative_root_point_refuse_but_historical_wire_keeps_its_semantics() {
    let corpus = corpus();
    let mut mixed = input(&corpus["cases"][6], "inverse_function");
    mixed["rows"][0]["y"] = json!(-mixed["rows"][0]["y"].as_f64().unwrap());
    assert!(Command::decode(Method::Regression, mixed).is_err());
    let mut root = input(&corpus["cases"][5], "inverse_function");
    root["projection"]["x"] = json!(-100.);
    root["projections"] = json!([]);
    assert!(Command::decode(Method::Regression, root.clone()).unwrap().execute().is_err());
    root.as_object_mut().unwrap().remove("retransformation_contract");
    let historical = execute(root);
    // Offline the numerical contract alone already marks the 2.10 producer.
    assert_eq!(historical["engine_version"], "2.10.0");
    assert!(historical.get("retransformation_contract").is_none());
    close(&historical["projection"]["point_estimate"], 100., 1e-5);
}
#[test]
fn changing_confidence_changes_intervals_but_not_estimand_or_point() {
    let corpus = corpus();
    let case = &corpus["cases"][1];
    let low = execute(input(case, "lognormal_mean"));
    let mut high_input = input(case, "lognormal_mean");
    high_input["confidence_level"] = json!(0.9);
    let high = execute(high_input);
    assert_eq!(low["projection"]["point_estimate"], high["projection"]["point_estimate"]);
    assert_ne!(low["projection"]["prediction_interval"], high["projection"]["prediction_interval"]);
    assert_ne!(low["input_hash"], high["input_hash"]);
}
#[test]
fn the_frozen_estimand_of_each_projection_rejects_drift() {
    // The documentary memory in the report belongs to slice I4.
    use aimob_engine::methods::RecognizedResult;
    let corpus = corpus();
    let result = execute(input(&corpus["cases"][1], "lognormal_mean"));
    let recognized = RecognizedResult::decode(Method::Regression, result.clone()).unwrap();
    assert_eq!(
        recognized.regression_retransformation_details(),
        Some(&result["retransformation_details"])
    );
    let mut forged = result;
    forged["projections"][0]["retransformation_details"]["estimand"] = json!("Alvo adulterado");
    assert!(RecognizedResult::decode(Method::Regression, forged).is_err());
}
