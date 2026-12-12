use aimob_engine::methods::{Command, Method};
use std::fs;
use std::path::PathBuf;

use aimob_engine::RegressionRequest;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("test")
        .join("fixtures")
        .join("engine-request-payloads.json")
}

#[test]
fn dispatches_regression_from_compiled_fixture_deterministically() {
    let content = fs::read_to_string(fixture_path()).expect("read engine-request-payloads.json");
    let fixture: serde_json::Value = serde_json::from_str(&content).expect("parse json");
    let payloads = fixture["payloads"].as_array().expect("payloads array");

    let regression_payload =
        payloads.iter().find(|p| p["name"] == "regressão").expect("regressão fixture");

    let job = Command::decode(Method::Regression, regression_payload["payload"].clone())
        .expect("typed command");

    let first = job.clone().execute().expect("dispatch first");
    let second = job.clone().execute().expect("dispatch second");

    // Deterministic reproduction
    assert_eq!(first.hash().unwrap(), second.hash().unwrap());
    assert_eq!(first.hash().unwrap().len(), 64);

    let res = &first.clone().into_wire();
    assert_eq!(res["engine_version"], "2.7.0");
    assert_eq!(res["observation_count"], 6);
    assert_eq!(res["degrees_of_freedom"], 4.0);
    assert_eq!(res["dependent_transformation"], "identity");
    assert_eq!(res["retransformation_method"], "inverse_function");

    let coefs = res["coefficients"].as_object().expect("coefficients object");
    assert!(coefs.contains_key("intercept"));
    assert!(coefs.contains_key("area"));

    let r2 = res["r_squared"].as_f64().expect("r_squared is number");
    assert!(r2 > 0.9);

    let anova = &res["anova"];
    assert_eq!(anova["regression"]["degrees_of_freedom"], 1);
    assert_eq!(anova["residual"]["degrees_of_freedom"], 4);
    assert!(anova["f_statistic"].as_f64().unwrap() > 0.0);

    let fitted = res["fitted_values"].as_array().expect("fitted values");
    assert_eq!(fitted.len(), 6);
    let residuals = res["residuals"].as_array().expect("residuals");
    assert_eq!(residuals.len(), 6);

    let diag = &res["diagnostics"];
    assert!(diag["normality"].is_object());
    assert!(diag["homoscedasticity"].is_object());
    assert!(diag["multicollinearity"].is_object());
}

#[test]
fn dispatches_regression_with_candidate_selection_payload() {
    let content = fs::read_to_string(fixture_path()).expect("read engine-request-payloads.json");
    let fixture: serde_json::Value = serde_json::from_str(&content).expect("parse json");
    let payloads = fixture["payloads"].as_array().expect("payloads array");

    let payload = payloads
        .iter()
        .find(|p| p["name"] == "regressão com seleção de candidato")
        .expect("regressão com seleção de candidato fixture");

    let job =
        Command::decode(Method::Regression, payload["payload"].clone()).expect("typed command");

    let outcome = job.clone().execute().expect("dispatch regression");
    assert_eq!(outcome.hash().unwrap().len(), 64);
    assert_eq!(outcome.clone().into_wire()["engine_version"], "2.7.0");
    assert_eq!(outcome.clone().into_wire()["observation_count"], 6);
}

#[test]
fn every_diagnostic_and_series_names_the_element() {
    let content = fs::read_to_string(fixture_path()).expect("read engine-request-payloads.json");
    let fixture: serde_json::Value = serde_json::from_str(&content).expect("parse json");
    let mut payload = fixture["payloads"]
        .as_array()
        .expect("payloads array")
        .iter()
        .find(|p| p["name"] == "regressão")
        .expect("regressão fixture")["payload"]
        .clone();
    let rows = payload["rows"].as_array().unwrap().len();
    // Um elemento fora da curva garante ocorrências de atípico e de influência.
    payload["rows"][rows - 1]["unit_price"] =
        serde_json::json!(payload["rows"][rows - 1]["unit_price"].as_f64().unwrap() * 3.0);
    let ids: Vec<String> = (0..rows).map(|i| format!("E-{}", 100 + i)).collect();
    payload["element_ids"] = serde_json::json!(ids);
    let res = Command::decode(Method::Regression, payload)
        .expect("typed command")
        .execute()
        .expect("dispatch")
        .into_wire();

    let named = |value: &serde_json::Value| {
        let id = value["element_id"].as_str().expect("element_id");
        assert!(ids.iter().any(|known| known == id), "{id} desconhecido");
    };
    for series in ["residual_vs_fitted", "normal_qq", "adherence", "ordered_residuals"] {
        let points = res["diagnostic_plots"][series].as_array().expect(series);
        assert_eq!(points.len(), rows, "{series}");
        points.iter().for_each(named);
    }
    let outliers = res["diagnostics"]["outliers"]["details"]["occurrences"].as_array().unwrap();
    let influence = res["diagnostics"]["influence"]["details"]["occurrences"].as_array().unwrap();
    assert!(!outliers.is_empty() || !influence.is_empty());
    outliers.iter().chain(influence).for_each(named);
    assert!(res["diagnostics"]["outliers"]["details"].get("positions").is_none());

    // ADR 0029: observado na abscissa, estimado na ordenada; o ponto é o mesmo elemento da tabela.
    assert_eq!(res["diagnostic_plots"]["adherence_axes"]["abscissa"], "observed");
    assert_eq!(res["diagnostic_plots"]["adherence_axes"]["ordinate"], "estimated");
    let point = &res["diagnostic_plots"]["adherence"][rows - 1];
    let row = &res["observations"][rows - 1];
    assert_eq!(point["element_id"], row["element_id"]);
    assert_eq!(point["observed"], row["observed_original"]);
    assert_eq!(point["estimated"], row["fitted_original"]);

    // Q-Q: cada ponto mantém o elemento cujo resíduo studentizado ele carrega.
    for point in res["diagnostic_plots"]["normal_qq"].as_array().unwrap() {
        let row = res["observations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["element_id"] == point["element_id"])
            .unwrap();
        assert_eq!(point["sample_quantile"], row["studentized_internal"]);
    }
    let family = &res["sanitation_suggestions"]["families"][0];
    assert_eq!(family["status"], "examined");
    assert_eq!(res["sanitation_suggestions"]["sample_hash"].as_str().unwrap().len(), 64);
    family["suggestions"].as_array().unwrap().iter().for_each(named);
}

#[test]
fn rejects_zero_variance_dependent_variable() {
    let rows = (0..6)
        .map(|i| {
            let mut row = std::collections::BTreeMap::new();
            row.insert("area".to_string(), 50.0 + (i as f64) * 5.0);
            row.insert("unit_price".to_string(), 5000.0); // Constant price
            row
        })
        .collect();

    let req = RegressionRequest {
        rows,
        dependent_variable: "unit_price".to_string(),
        dependent_transformation: "identity".to_string(),
        independent_variables: vec!["area".to_string()],
        transformations: std::collections::BTreeMap::new(),
        confidence_level: 0.80,
        projection: None,
        projections: vec![],
        element_ids: None,
        variable_definitions: vec![],
        dependent_variable_definition: None,
        autocorrelation_ordering: None,
        retransformation_method: "inverse_function".to_string(),
        profile: None,
        profile_document: None,
        policy: None,
        inference_contract: None,
        policy_document: None,
        serial_scope: None,
        selection_provenance: None,
        diagnostics_contract: None,
        numerical_contract: None,
        retransformation_contract: None,
        retransformation_assumptions: None,
        lognormal_interval_contract: None,
        review_contract: None,
        support_contract: None,
        sanitation_contract: None,
    };

    let payload = serde_json::to_value(&req).unwrap();
    let job = Command::decode(Method::Regression, payload).expect("typed command");

    let err = job.clone().execute().unwrap_err();
    assert!(err.to_string().contains("não apresenta variação"));
}
