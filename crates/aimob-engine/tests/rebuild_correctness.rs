use aimob_engine::linear::{
    models::RegressionRequest, regression::fit_linear_regression, transforms::apply_transform,
};
use serde_json::json;

fn request() -> RegressionRequest {
    serde_json::from_value(json!({"rows":[{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}],
        "dependent_variable":"y","independent_variables":["x"],"confidence_level":0.8,"projection":{"x":3},
        "projections":[{"subject_property_id":"subject-1","designation":"Primeiro","values":{"x":3}},
                       {"subject_property_id":"subject-2","designation":"Segundo","values":{"x":4}}]})).unwrap()
}
#[test]
fn worked_ols_case_preserves_subject_identity_and_mean_confidence() {
    // Closed-form sums: n=5, sumX=15, sumY=20, sumXX=55, sumXY=66, SSE=2.4.
    let result = fit_linear_regression(&request()).unwrap();
    assert!((result.coefficients["intercept"] - 2.2).abs() < 1e-8);
    assert!((result.coefficients["x"] - 0.6).abs() < 1e-8);
    assert_eq!(result.projections[0]["subject_property_id"], "subject-1");
    assert_eq!(result.projections[1]["point_estimate"], 4.6);
    let mean = &result.projection.unwrap();
    assert!((mean["confidence_interval"]["low"].as_f64().unwrap() - 3.34490226).abs() < 1e-6);
    assert!(
        mean["prediction_interval"]["low"].as_f64().unwrap()
            < mean["confidence_interval"]["low"].as_f64().unwrap()
    );
    assert_eq!(result.compliance.unwrap()["overall_grade"], serde_json::Value::Null);
}
#[test]
fn rejects_nonfinite_transforms_and_invalid_subject_domains() {
    assert!(apply_transform(&[1e200], "square").is_err());
    let mut request = request();
    request.transformations.insert("x".into(), "log".into());
    request.projection = Some([(String::from("x"), -1.0)].into());
    assert!(fit_linear_regression(&request).is_err());
}
#[test]
fn short_sample_does_not_claim_a_normality_test_was_executed() {
    let result = fit_linear_regression(&request()).unwrap();
    assert_eq!(result.diagnostics["normality"]["execution_status"], "skipped");
    assert_eq!(result.diagnostics["normality"]["p_value"], serde_json::Value::Null);
}
#[test]
fn perfect_fit_does_not_fabricate_p_values_or_zero_f_statistics() {
    let mut request = request();
    for row in &mut request.rows {
        row.insert("y".into(), 2.0 + 3.0 * row["x"]);
    }
    let result = fit_linear_regression(&request).unwrap();
    assert_eq!(result.f_statistic, None);
    assert_eq!(result.model_p_value, None);
    assert_eq!(result.p_values["x"], None);
}
#[test]
fn unsupported_retransformation_is_explicitly_refused() {
    let mut request = request();
    request.retransformation_method = "duan_smearing".into();
    assert!(fit_linear_regression(&request).is_err());
}
#[test]
fn white_covariance_and_elasticity_match_independent_fraction_case() {
    let result = fit_linear_regression(&request()).unwrap();
    assert!((result.elasticities["x"].unwrap() - 0.45).abs() < 1e-8);
    let robust = result.robust_inference.unwrap();
    let hc0 = &robust["estimators"]["HC0"]["covarianceMatrix"];
    let hc3 = &robust["estimators"]["HC3"]["covarianceMatrix"];
    assert!((hc0[0][0].as_f64().unwrap() - 0.5496).abs() < 1e-10);
    assert!((hc0[1][1].as_f64().unwrap() - 0.0344).abs() < 1e-10);
    assert!((hc3[0][0].as_f64().unwrap() - 2.85352040816327).abs() < 1e-10);
    assert!((hc3[1][1].as_f64().unwrap() - 0.184693877551021).abs() < 1e-10);
}
