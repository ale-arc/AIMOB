//! I3 offline-first: the estimator of Y declared in the SQLite document reaches the sealed
//! regression, which fits under the numerical contract and publishes the conservative
//! lognormal-mean region as complementary evidence, never as a qualified CI.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn document(scale: &str) -> Value {
    let sample = [(60.0, 6000.0), (65.0, 6337.0), (70.0, 6674.0), (75.0, 6600.0), (80.0, 6937.0)]
        .iter()
        .enumerate()
        .map(|(index, (area, price))| {
            json!({"id": format!("E-{}", index + 1), "values": {"area": area, "unit_price": price},
                "source": "Caso sintético de teste"})
        })
        .collect::<Vec<_>>();
    json!({
        "title": "Retransformação", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "dependentTransformation": scale,
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Avaliando", "values": {"area": 72.0}}],
        "sample": sample, "independentVariables": ["area"], "factors": null
    })
}

fn lognormal() -> Value {
    json!({"method": "lognormal_mean", "assumptions": {
        "normalErrorJustification": "Resíduos em log examinados no gráfico de probabilidade normal.",
        "constantVarianceJustification": "Dispersão dos resíduos em log sem tendência com o ajustado."}})
}

fn run(service: &AppraisalService<SqliteStore, LocalFsBlobStore>, wire: Value) -> Value {
    let document: Document = serde_json::from_value(wire).unwrap();
    let appraisal = service.create_appraisal(document).unwrap();
    let run = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("regression");
    assert_eq!(run.status, ExecutionStatus::Completed, "{:?}", run.error);
    run.result.expect("result")
}

#[test]
fn every_new_regression_fits_under_the_numerical_contract_with_the_simple_inverse() {
    let (_dir, service) = new_service();
    let result = run(&service, document("log"));
    assert_eq!(result["engine_version"], "2.11.0");
    assert_eq!(result["numerical_contract"]["version"], "1.0.0");
    assert_eq!(result["retransformation_method"], "inverse_function");
    assert!(result["lognormal_interval_contract"].is_null());
    let stability = &result["diagnostics"]["numerical_stability"];
    assert_eq!(stability["solver"], "centered_scaled_column_pivoted_householder_qr");
    let projection = &result["projections"][0];
    assert!(projection["confidence_interval"].is_object());
    assert!(projection.get("lognormal_mean_interval").is_none());
}

#[test]
fn a_declared_lognormal_mean_publishes_the_candidate_region_without_a_qualified_ci() {
    let (_dir, service) = new_service();
    let simple = run(&service, document("log"));
    let mut wire = document("log");
    wire["retransformation"] = lognormal();
    let result = run(&service, wire);
    assert_eq!(result["retransformation_method"], "lognormal_mean");
    assert_eq!(result["lognormal_interval_contract"]["version"], "1.0.0");
    let projection = &result["projections"][0];
    // exp(μ̂ + s²/2) lies above the simple inverse exp(μ̂) of the same fit.
    let mean = projection["point_estimate"].as_f64().unwrap();
    let inverse = simple["projections"][0]["point_estimate"].as_f64().unwrap();
    assert!(mean > inverse, "{mean} <= {inverse}");
    assert!(projection["confidence_interval"].is_null());
    assert!(projection["prediction_interval"].is_object());
    let evidence = &projection["lognormal_mean_interval"];
    assert_eq!(evidence["target"], "original_conditional_arithmetic_mean");
    assert_eq!(evidence["eligibility"]["adoption"], false);
    // The default confidence is 80%, so the conservative region is computed.
    assert_eq!(evidence["mathematical_status"], "completed");
    assert_eq!(projection["retransformation_details"], result["retransformation_details"]);
}

#[test]
fn a_lognormal_declaration_outside_a_log_scale_is_refused_before_persistence() {
    let (_dir, service) = new_service();
    let mut wire = document("identity");
    wire["retransformation"] = lognormal();
    let document: Document = serde_json::from_value(wire).unwrap();
    let error = service.create_appraisal(document).unwrap_err().to_string();
    assert!(error.contains("log"), "{error}");
}

#[test]
fn a_declared_smearing_estimates_the_mean_without_normality_or_a_qualified_ci() {
    let (_dir, service) = new_service();
    let simple = run(&service, document("sqrt"));
    let mut wire = document("sqrt");
    wire["retransformation"] = json!({"method": "smearing", "assumptions": {
        "constantVarianceJustification": "Dispersão dos resíduos em raiz sem tendência com o ajustado."}});
    let result = run(&service, wire);
    assert_eq!(result["retransformation_method"], "smearing");
    assert_eq!(result["retransformation_contract"]["version"], "1.1.0");
    assert!(result.get("lognormal_interval_contract").is_none());
    let (projection, inverse) = (&result["projections"][0], &simple["projections"][0]);
    // Em raiz, E[(μ̂ + e)²] = μ̂² + SSE/n.
    let residuals = result["transformed_residuals"].as_array().unwrap();
    let sse: f64 = residuals.iter().map(|e| e.as_f64().unwrap().powi(2)).sum();
    let expected = inverse["point_estimate"].as_f64().unwrap() + sse / residuals.len() as f64;
    let mean = projection["point_estimate"].as_f64().unwrap();
    assert!((mean - expected).abs() < 1e-5, "{mean} vs {expected}");
    assert!(projection["confidence_interval"].is_null());
    assert_eq!(projection["prediction_interval"], inverse["prediction_interval"]);
}

#[test]
fn a_smearing_without_its_constant_variance_is_refused_before_persistence() {
    let (_dir, service) = new_service();
    let mut wire = document("log");
    wire["retransformation"] = json!({"method": "smearing"});
    let document: Document = serde_json::from_value(wire).unwrap();
    let error = service.create_appraisal(document).unwrap_err().to_string();
    assert!(error.contains("variância constante"), "{error}");
}
