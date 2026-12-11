use aimob_engine::{
    linear::{diagnostics, inference_scope},
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};

fn request(rows: Value, variables: Value) -> Value {
    let count = rows.as_array().unwrap().len();
    json!({
        "rows": rows,
        "dependent_variable": "y",
        "independent_variables": variables,
        "element_ids": (0..count).map(|i| format!("E-{i}")).collect::<Vec<_>>(),
        "diagnostics_contract": diagnostics::contract(),
        "inference_contract": inference_scope::contract()
    })
}

fn execute(request: Value) -> Value {
    Command::decode(Method::Regression, request).unwrap().execute().unwrap().into_wire()
}

fn close(actual: &Value, expected: f64) {
    let actual = actual.as_f64().expect("finite numerical evidence");
    // Pre-registered tolerance for public statistics, before the candidate was run.
    assert!((actual - expected).abs() <= 1e-8 + 1e-10 * expected.abs(), "{actual} != {expected}");
}

#[test]
fn historical_perfect_fit_without_diagnostics_keeps_each_exact_skipped_estimator() {
    let mut input = request(
        json!([{"x":1,"y":5},{"x":2,"y":8},{"x":3,"y":11},{"x":4,"y":14},{"x":5,"y":17},{"x":6,"y":20}]),
        json!(["x"]),
    );
    input.as_object_mut().unwrap().remove("diagnostics_contract");
    let result = execute(input);
    assert_eq!(result["engine_version"], "2.8.0");
    assert!(result.get("diagnostics_contract").is_none());
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        assert_eq!(
            result["robust_inference"]["estimators"][kind],
            json!({"executionStatus":"skipped","reason":"Variância residual nula ou alavancagem unitária."}),
        );
    }
    assert!(result["f_statistic"].is_null());
    assert!(result["model_p_value"].is_null());
}

#[test]
fn one_explanatory_restriction_uses_the_same_covariance_as_individual_student_inference() {
    let result = execute(request(
        json!([{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}]),
        json!(["x"]),
    ));
    // Independent rational HC3 oracle: beta_x=3/5, Var(beta_x)=181/980.
    let reference = &result["robust_inference"]["estimators"]["HC3"]["jointTest"];
    close(&reference["statistic"], 1764.0 / 905.0);
    close(&reference["waldStatistic"], 1764.0 / 905.0);
    close(&reference["pValue"], 0.257051084412134);
    close(&result["f_statistic"], 4.5);
    close(&result["model_p_value"], 0.124027062657555);
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        let estimator = &result["robust_inference"]["estimators"][kind];
        let joint = &estimator["jointTest"];
        assert_eq!(joint["executionStatus"], "completed");
        assert_eq!(joint["method"], "wald_f");
        assert_eq!(joint["covarianceType"], kind);
        assert_eq!(joint["distribution"], "F");
        assert_eq!(joint["testedCoefficients"], json!(["x"]));
        close(&joint["dfNumerator"], 1.0);
        close(&joint["dfDenominator"], 3.0);
        let individual = &estimator["coefficients"]["x"];
        close(&joint["statistic"], individual["tStatistic"].as_f64().unwrap().powi(2));
        close(&joint["pValue"], individual["pValue"].as_f64().unwrap());
        assert_eq!(joint["classification"], "conditional_mathematical");
        assert_eq!(joint["qualification"], "not_established_by_calculation");
        assert!(!joint["hypotheses"].as_array().unwrap().is_empty());
        assert!(!joint["sources"].as_array().unwrap().is_empty());
    }
}

#[test]
fn two_explanatory_restrictions_match_the_independent_hc3_wald_f_oracle() {
    let result = execute(request(
        json!([
            {"x1":-1,"x2":-1,"y":1},{"x1":-1,"x2":-1,"y":-1},
            {"x1":-1,"x2":1,"y":8},{"x1":-1,"x2":1,"y":4},
            {"x1":1,"x2":-1,"y":7},{"x1":1,"x2":-1,"y":1},
            {"x1":1,"x2":1,"y":14},{"x1":1,"x2":1,"y":6}
        ]),
        json!(["x1", "x2"]),
    ));
    // Independent closed design: X'X=8I, beta=[5,2,3], h=3/8.
    let estimator = &result["robust_inference"]["estimators"]["HC3"];
    let covariance = &estimator["covarianceMatrix"];
    for (i, row) in [
        [12.0 / 5.0, 8.0 / 5.0, 4.0 / 5.0],
        [8.0 / 5.0, 12.0 / 5.0, 8.0 / 25.0],
        [4.0 / 5.0, 8.0 / 25.0, 12.0 / 5.0],
    ]
    .iter()
    .enumerate()
    {
        for (j, expected) in row.iter().enumerate() {
            let actual = covariance[i][j].as_f64().unwrap();
            assert!((actual - expected).abs() <= 1e-10 + 1e-10 * expected.abs());
        }
    }
    let joint = &estimator["jointTest"];
    assert_eq!(joint["executionStatus"], "completed");
    assert_eq!(joint["testedCoefficients"], json!(["x1", "x2"]));
    close(&joint["dfNumerator"], 2.0);
    close(&joint["dfDenominator"], 5.0);
    close(&joint["waldStatistic"], 4275.0 / 884.0);
    close(&joint["statistic"], 4275.0 / 1768.0);
    close(&joint["pValue"], 0.18423905930577616);
}

#[test]
fn singular_restricted_covariance_preserves_both_restrictions_without_pseudoinverse() {
    let result = execute(request(
        json!([
            {"x1":-1,"x2":-1,"y":1},{"x1":-1,"x2":-1,"y":-1},
            {"x1":-1,"x2":1,"y":6},{"x1":-1,"x2":1,"y":6},
            {"x1":1,"x2":-1,"y":4},{"x1":1,"x2":-1,"y":4},
            {"x1":1,"x2":1,"y":10},{"x1":1,"x2":1,"y":10}
        ]),
        json!(["x1", "x2"]),
    ));
    // X has rank three. Residuals [1,-1,0,0,0,0,0,0] make R V R' rank one.
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        let estimator = &result["robust_inference"]["estimators"][kind];
        assert_eq!(estimator["executionStatus"], "completed");
        let joint = &estimator["jointTest"];
        assert_eq!(joint["executionStatus"], "skipped");
        assert_eq!(joint["reasonCode"], "singular_restricted_covariance");
        assert!(joint["reason"].as_str().unwrap().contains("hipótese conjunta preservada"));
        assert_eq!(joint["testedCoefficients"], json!(["x1", "x2"]));
        close(&joint["dfNumerator"], 2.0);
        close(&joint["dfDenominator"], 5.0);
        for field in ["statistic", "waldStatistic", "pValue"] {
            assert!(joint[field].is_null());
        }
    }
}

#[test]
fn zero_residual_variance_publishes_the_joint_unavailability_instead_of_zero_significance() {
    let result = execute(request(
        json!([{"x":1,"y":5},{"x":2,"y":7},{"x":3,"y":9},{"x":4,"y":11},{"x":5,"y":13}]),
        json!(["x"]),
    ));
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        let estimator = &result["robust_inference"]["estimators"][kind];
        assert_eq!(estimator["executionStatus"], "skipped");
        assert!(estimator["coefficients"]["x"]["standardError"].is_null());
        let joint = &estimator["jointTest"];
        assert_eq!(joint["executionStatus"], "skipped");
        assert_eq!(joint["reasonCode"], "residual_variance_unavailable");
        assert!(joint["reason"].as_str().unwrap().contains("Variância residual"));
        close(&joint["dfNumerator"], 1.0);
        close(&joint["dfDenominator"], 3.0);
        for field in ["statistic", "waldStatistic", "pValue"] {
            assert!(joint[field].is_null());
        }
    }
}

#[test]
fn unit_leverage_keeps_hc2_and_hc3_joint_tests_unavailable_without_claiming_concordance() {
    let result = execute(request(
        json!([{"x":0,"y":1},{"x":0,"y":2},{"x":0,"y":3},{"x":0,"y":4},{"x":1,"y":7}]),
        json!(["x"]),
    ));
    for kind in ["HC0", "HC1"] {
        assert_eq!(
            result["robust_inference"]["estimators"][kind]["jointTest"]["executionStatus"],
            "completed"
        );
    }
    for kind in ["HC2", "HC3"] {
        let joint = &result["robust_inference"]["estimators"][kind]["jointTest"];
        assert_eq!(joint["executionStatus"], "skipped");
        assert_eq!(joint["reasonCode"], "unit_leverage");
        assert!(joint["reason"].as_str().unwrap().contains("Alavancagem unitária"));
        assert!(joint["pValue"].is_null());
    }
}

#[test]
fn wald_reference_is_invariant_to_explanatory_and_dependent_units() {
    let scaled_request = |x1_scale: f64, x2_scale: f64, y_scale: f64| {
        let rows: Vec<_> = [
            (-1.0, -1.0, 1.0),
            (-1.0, -1.0, -1.0),
            (-1.0, 1.0, 8.0),
            (-1.0, 1.0, 4.0),
            (1.0, -1.0, 7.0),
            (1.0, -1.0, 1.0),
            (1.0, 1.0, 14.0),
            (1.0, 1.0, 6.0),
        ]
        .into_iter()
        .map(|(x1, x2, y)| json!({"x1": x1*x1_scale,"x2": x2*x2_scale,"y": y*y_scale}))
        .collect();
        request(json!(rows), json!(["x1", "x2"]))
    };
    let baseline = execute(scaled_request(1.0, 1.0, 1.0));
    for (x1, x2, y) in [(1e6, 1e-6, 1.0), (1.0, 1.0, 1e-8), (1e6, 1e-6, 1e-8)] {
        let scaled = execute(scaled_request(x1, x2, y));
        let reference = &scaled["robust_inference"]["estimators"]["HC3"]["jointTest"];
        close(&reference["statistic"], 4275.0 / 1768.0);
        close(&reference["pValue"], 0.18423905930577616);
        for kind in ["HC0", "HC1", "HC2", "HC3"] {
            let original = &baseline["robust_inference"]["estimators"][kind]["jointTest"];
            let joint = &scaled["robust_inference"]["estimators"][kind]["jointTest"];
            assert_eq!(joint["executionStatus"], "completed");
            assert_eq!(joint["testedCoefficients"], original["testedCoefficients"]);
            for field in ["statistic", "waldStatistic", "pValue", "dfNumerator", "dfDenominator"] {
                close(&joint[field], original[field].as_f64().unwrap());
            }
        }
    }
}

#[test]
fn a_historical_execution_without_the_diagnostics_leaf_acquires_no_joint_test() {
    let mut value = request(
        json!([{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}]),
        json!(["x"]),
    );
    value.as_object_mut().unwrap().remove("diagnostics_contract");
    let result = execute(value);
    assert_eq!(result["engine_version"], "2.8.0");
    assert!(result.get("diagnostics_contract").is_none());
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        assert!(result["robust_inference"]["estimators"][kind].get("jointTest").is_none());
    }
    RecognizedResult::decode(Method::Regression, result).unwrap();
}
