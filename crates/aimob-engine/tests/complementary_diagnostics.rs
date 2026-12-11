//! Diagnóstico complementar da regressão (#725) contra o terreno de referência.

use aimob_engine::linear::{RegressionRequest, regression::fit_linear_regression};
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("../../../test/fixtures/terreno-referencia.json");

fn terreno_referencia() -> RegressionRequest {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let document = &fixture["document"];
    let rows: Vec<Value> = document["sample"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["excluded"] != json!(true))
        .map(|item| item["values"].clone())
        .collect();
    serde_json::from_value(json!({
        "rows": rows,
        "dependent_variable": document["dependent"]["key"],
        "dependent_transformation": document["dependentTransformation"],
        "independent_variables": document["independentVariables"],
        "transformations": document["transformations"],
        "confidence_level": 0.8,
    }))
    .unwrap()
}

fn close(actual: Option<f64>, expected: f64, tolerance: f64, what: &str) {
    let actual = actual.unwrap_or_else(|| panic!("{what} ausente"));
    assert!((actual - expected).abs() <= tolerance, "{what}: {actual} × {expected}");
}

#[test]
fn conta_os_residuos_padronizados_por_faixa_como_a_referencia() {
    let result = fit_linear_regression(&terreno_referencia()).unwrap();
    let bands = &result.complementary_diagnostics.as_ref().unwrap()["normality_bands"];
    assert_eq!(bands["available"], true);
    assert_eq!(bands["total"], 34);
    let counts: Vec<u64> =
        bands["bands"].as_array().unwrap().iter().map(|b| b["count"].as_u64().unwrap()).collect();
    assert_eq!(counts, [24, 30, 33]);
    let theoretical: Vec<f64> = bands["bands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["theoretical_percent"].as_f64().unwrap())
        .collect();
    assert_eq!(theoretical, [68.0, 90.0, 95.0]);
    close(bands["bands"][0]["observed_percent"].as_f64(), 70.588_235, 1e-5, "±1");
}

#[test]
fn publica_o_ajuste_descritivo_na_escala_de_y() {
    let result = fit_linear_regression(&terreno_referencia()).unwrap();
    let fit = &result.complementary_diagnostics.as_ref().unwrap()["estimate_scale_fit"];
    assert_eq!(fit["available"], true);
    close(fit["r_squared"].as_f64(), 0.8986, 5e-5, "R² em R$");
    close(fit["correlation"].as_f64(), 0.9479, 5e-5, "correlação em R$");
    close(fit["standard_deviation"].as_f64(), 637_885.23, 0.01, "desvio-padrão em R$");
    // O R² do modelo continua o da escala transformada.
    close(Some(result.r_squared), 0.9086, 5e-5, "R² da regressão");
}

#[test]
fn a_parcial_com_y_reproduz_a_identidade_do_t_de_cada_coeficiente() {
    let request = terreno_referencia();
    let result = fit_linear_regression(&request).unwrap();
    let dependent = &result.partial_correlation_matrix[&request.dependent_variable];
    for name in &request.independent_variables {
        let t = result.coefficient_statistics[name]["t_statistic"].as_f64().unwrap();
        let df = result.degrees_of_freedom;
        let partial = dependent[name].unwrap();
        assert!(partial.signum() == t.signum(), "sinal da parcial de {name}");
        close(
            Some(partial * partial),
            t * t / (t * t + df),
            1e-7,
            &format!("r² parcial de {name}"),
        );
    }
    close(dependent["area_terreno"], 0.9426, 5e-5, "parcial da área");
    assert_eq!(dependent[&request.dependent_variable], Some(1.0));
}

#[test]
fn a_matriz_isolada_inclui_y_e_aponta_pares_acima_de_080() {
    let request = terreno_referencia();
    let result = fit_linear_regression(&request).unwrap();
    let correlations = &result.complementary_diagnostics.as_ref().unwrap()["correlations"];
    assert_eq!(correlations["scale"], "transformed");
    assert_eq!(correlations["variables"][0], "valor_total");
    assert_eq!(correlations["isolated"]["area_terreno"]["area_terreno"], 1.0);
    assert_eq!(correlations["high_threshold"], 0.8);
    assert_eq!(correlations["partial_unavailable_reason"], Value::Null);
    for pair in correlations["high_pairs"].as_array().unwrap() {
        assert!(pair["value"].as_f64().unwrap().abs() > 0.8);
    }
}

#[test]
fn destaca_independentes_colineares() {
    let request: RegressionRequest = serde_json::from_value(json!({
        "rows": [
            {"a": 1, "b": 1.1, "y": 2}, {"a": 2, "b": 1.9, "y": 4}, {"a": 3, "b": 3.2, "y": 5},
            {"a": 4, "b": 4.1, "y": 4}, {"a": 5, "b": 4.8, "y": 6}, {"a": 6, "b": 6.2, "y": 7}
        ],
        "dependent_variable": "y", "independent_variables": ["a", "b"],
    }))
    .unwrap();
    let result = fit_linear_regression(&request).unwrap();
    let pairs = &result.complementary_diagnostics.unwrap()["correlations"]["high_pairs"];
    assert_eq!(pairs.as_array().unwrap().len(), 1);
    assert_eq!(pairs[0]["first"], "a");
    assert_eq!(pairs[0]["second"], "b");
}

#[test]
fn sem_variancia_residual_tudo_fica_indisponivel_com_motivo() {
    let request: RegressionRequest = serde_json::from_value(json!({
        "rows": (1..=10).map(|x| json!({"x": x, "y": 2 * x + 1})).collect::<Vec<_>>(),
        "dependent_variable": "y", "independent_variables": ["x"],
    }))
    .unwrap();
    let result = fit_linear_regression(&request).unwrap();
    let block = result.complementary_diagnostics.unwrap();
    let bands = &block["normality_bands"];
    assert_eq!(bands["available"], false);
    assert!(bands["unavailable_reason"].as_str().unwrap().contains("Variância residual nula"));
    for band in bands["bands"].as_array().unwrap() {
        assert_eq!(band["count"], Value::Null);
        assert_eq!(band["observed_percent"], Value::Null);
    }
    assert_eq!(result.diagnostics["normality"]["statistic"], Value::Null);
    assert!(result.partial_correlation_matrix.is_empty());
    assert!(block["correlations"]["partial_unavailable_reason"].as_str().is_some());
}
