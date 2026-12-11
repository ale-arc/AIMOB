//! Grandezas que deixam de existir numericamente saem indisponíveis, com motivo, e não saturadas
//! (#54): o VIF com regressão auxiliar de R² unitário e o resíduo studentizado, Cook e DFFITS com
//! alavancagem unitária ou variância residual nula sem a observação.
use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};

fn run(rows: Value, independent: &[&str]) -> Value {
    let count = rows.as_array().unwrap().len();
    let ids: Vec<String> = (1..=count).map(|i| format!("E-{i}")).collect();
    let wire = json!({"rows": rows, "dependent_variable": "y",
        "independent_variables": independent, "element_ids": ids});
    Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire()
}

fn reason(value: &Value) -> &str {
    value.as_str().filter(|text| !text.trim().is_empty()).expect("motivo legível")
}

#[test]
fn vif_with_near_exact_collinearity_is_unavailable_instead_of_capped() {
    // x2 = x1 + ruído de 1e-6: o R² auxiliar fica a ~1e-13 de 1, muito além do teto antigo.
    let rows: Vec<Value> = (1..=10)
        .map(|i| {
            let x1 = f64::from(i);
            let noise = if i % 2 == 0 { 1e-6 } else { -1e-6 };
            json!({"x1": x1, "x2": x1 + noise, "x3": f64::from((i * 7) % 5), "y": 3.0 + 2.0 * x1 + f64::from(i % 3)})
        })
        .collect();
    let result = run(json!(rows), &["x1", "x2", "x3"]);
    let diagnostic = &result["diagnostics"]["multicollinearity"];
    for variable in ["x1", "x2"] {
        let vif = &diagnostic["details"]["vif"][variable];
        assert_eq!(vif["value"], Value::Null, "{variable}: {vif}");
        assert_eq!(vif["execution_status"], "skipped");
        reason(&vif["unavailable_reason"]);
    }
    let measured = &diagnostic["details"]["vif"]["x3"];
    assert_eq!(measured["execution_status"], "completed");
    assert!(measured["value"].as_f64().unwrap() < 10.0);
    assert!(measured.get("unavailable_reason").is_none());
    // O diagnóstico não publica um máximo que parece medido nem sai concluído sem ressalva.
    assert_eq!(diagnostic["statistic"], Value::Null);
    assert_eq!(diagnostic["status"], "warning");
    reason(&diagnostic["unavailable_reason"]);
}

#[test]
fn vif_without_collinearity_keeps_its_published_shape() {
    let rows = json!([{"x1":1,"x2":3,"y":2},{"x1":2,"x2":1,"y":4},{"x1":3,"x2":4,"y":5},
        {"x1":4,"x2":2,"y":4},{"x1":5,"x2":5,"y":6},{"x1":6,"x2":1,"y":7}]);
    let diagnostic = &run(rows, &["x1", "x2"])["diagnostics"]["multicollinearity"];
    assert_eq!(diagnostic["execution_status"], "completed");
    assert!(diagnostic["statistic"].as_f64().is_some());
    assert!(diagnostic.get("unavailable_reason").is_none());
    for variable in ["x1", "x2"] {
        let vif = &diagnostic["details"]["vif"][variable];
        assert_eq!(vif["execution_status"], "completed");
        assert!(vif.get("unavailable_reason").is_none());
    }
}

#[test]
fn unit_leverage_makes_only_that_observation_unavailable() {
    // A indicadora d isola o elemento 6: alavancagem 1 e resíduo nulo.
    let rows = json!([{"x":1,"d":0,"y":2.0},{"x":2,"d":0,"y":4.5},{"x":3,"d":0,"y":5.0},
        {"x":4,"d":0,"y":4.0},{"x":5,"d":0,"y":6.5},{"x":6,"d":1,"y":20.0}]);
    let result = run(rows, &["x", "d"]);
    let observations = result["observations"].as_array().unwrap();
    let isolated = &observations[5];
    assert!((isolated["leverage"].as_f64().unwrap() - 1.0).abs() < 1e-8);
    for field in ["studentized_internal", "studentized_external", "cooks_distance", "dffits"] {
        assert_eq!(isolated[field], Value::Null, "{field}: {isolated}");
    }
    reason(&isolated["influence_unavailable_reason"]);
    for observation in &observations[..5] {
        for field in ["studentized_internal", "studentized_external", "cooks_distance", "dffits"] {
            assert!(observation[field].as_f64().unwrap().is_finite(), "{field}: {observation}");
        }
        assert!(observation.get("influence_unavailable_reason").is_none());
    }

    // As triagens nomeiam o elemento não examinado em vez de concluir sobre ele.
    for key in ["outliers", "influence"] {
        let diagnostic = &result["diagnostics"][key];
        let skipped = diagnostic["details"]["not_examined"].as_array().unwrap();
        assert_eq!(skipped.len(), 1, "{key}: {diagnostic}");
        assert_eq!(skipped[0]["element_id"], "E-6");
        reason(&skipped[0]["reason"]);
        assert_ne!(diagnostic["status"], "met", "{key}: {diagnostic}");
    }
    let plots = &result["diagnostic_plots"];
    assert_eq!(plots["residual_vs_fitted"][5]["studentized_internal"], Value::Null);
    let quantiles = plots["normal_qq"].as_array().unwrap();
    assert_eq!(quantiles.len(), 5);
    assert!(quantiles.iter().all(|point| point["element_id"] != "E-6"));
    let family = &result["sanitation_suggestions"]["families"][0];
    assert_eq!(family["status"], "examined");
    assert_eq!(family["not_examined"][0]["element_id"], "E-6");
}

#[test]
fn zero_deleted_residual_variance_leaves_the_internal_residual_and_cook() {
    // Sem o elemento 4, os demais caem sobre a reta: s(i)² = 0.
    let rows = json!([{"x":1,"y":1.0},{"x":2,"y":2.0},{"x":3,"y":3.0},{"x":4,"y":5.0}]);
    let result = run(rows, &["x"]);
    let outlier = &result["observations"][3];
    assert!(outlier["leverage"].as_f64().unwrap() < 1.0 - 1e-6);
    assert_eq!(outlier["studentized_external"], Value::Null, "{outlier}");
    assert_eq!(outlier["dffits"], Value::Null, "{outlier}");
    assert!(outlier["studentized_internal"].as_f64().unwrap().is_finite());
    assert!(outlier["cooks_distance"].as_f64().unwrap().is_finite());
    reason(&outlier["influence_unavailable_reason"]);
}

#[test]
fn observations_without_saturation_keep_their_published_shape() {
    let rows = json!([{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}]);
    let result = run(rows, &["x"]);
    for observation in result["observations"].as_array().unwrap() {
        assert!(observation.get("influence_unavailable_reason").is_none());
        assert!(observation["dffits"].as_f64().is_some());
    }
    for key in ["outliers", "influence"] {
        assert!(result["diagnostics"][key]["details"].get("not_examined").is_none());
    }
    assert!(result["sanitation_suggestions"]["families"][0].get("not_examined").is_none());
}
