//! Catálogo único de transformações (#717): domínio, jacobiano, derivada, sinal na escala
//! original e busca conferidos contra os vetores de conformidade compartilhados.

use aimob_engine::linear::model_search::original_scale_sign;
use aimob_engine::linear::transforms::{
    SUPPORTED_TRANSFORMS, apply_transform, inverse_derivative, log_jacobian_sum,
    transform_derivative,
};
use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};

fn vectors(source: &str) -> Value {
    serde_json::from_str(source).unwrap()
}

fn listed(vector: &Value, key: &str) -> Vec<String> {
    vector[key].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
}

fn values(vector: &Value) -> Vec<f64> {
    vector["values"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
}

#[test]
fn o_catalogo_tem_as_oito_transformacoes_na_ordem_publicada() {
    assert_eq!(
        SUPPORTED_TRANSFORMS,
        &[
            "identity",
            "log",
            "log10",
            "inverse",
            "square",
            "sqrt",
            "inverse_square",
            "inverse_sqrt"
        ]
    );
}

#[test]
fn dominio_da_transformacao_segue_os_vetores_de_conformidade() {
    let corpus =
        vectors(include_str!("../../../test/fixtures/regression-transform-domain-vectors.json"));
    for vector in corpus["vectors"].as_array().unwrap() {
        let admissible = listed(vector, "admissibleTransforms");
        for &kind in SUPPORTED_TRANSFORMS {
            let outcome = apply_transform(&values(vector), kind);
            if admissible.iter().any(|k| k == kind) {
                assert!(outcome.is_ok(), "{kind} em {}: {outcome:?}", vector["shape"]);
            } else {
                assert_eq!(
                    outcome.unwrap_err(),
                    corpus["reasons"][kind].as_str().unwrap(),
                    "{kind} em {}",
                    vector["shape"]
                );
            }
        }
    }
}

#[test]
fn dominio_do_jacobiano_segue_os_vetores_de_conformidade() {
    let corpus =
        vectors(include_str!("../../../test/fixtures/dependent-scale-jacobian-vectors.json"));
    for vector in corpus["vectors"].as_array().unwrap() {
        let comparable = listed(vector, "comparableScales");
        for &kind in SUPPORTED_TRANSFORMS {
            let outcome = log_jacobian_sum(&values(vector), kind);
            if comparable.iter().any(|k| k == kind) {
                assert!(outcome.is_ok(), "{kind} em {}: {outcome:?}", vector["shape"]);
            } else {
                assert_eq!(
                    outcome.unwrap_err(),
                    corpus["reasons"][kind].as_str().unwrap(),
                    "{kind} em {}",
                    vector["shape"]
                );
            }
        }
    }
}

#[test]
fn inversas_compostas_tem_valor_derivada_e_jacobiano_fechados() {
    let ln2 = std::f64::consts::LN_2;
    assert_eq!(apply_transform(&[2.0, -4.0], "inverse_square").unwrap(), vec![0.25, 0.0625]);
    assert_eq!(apply_transform(&[4.0, 16.0], "inverse_sqrt").unwrap(), vec![0.5, 0.25]);
    // g(x) = 1/x² ⇒ g′(x) = −2/x³; g(x) = 1/√x ⇒ g′(x) = −1/(2·x^{3/2}).
    assert_eq!(transform_derivative(2.0, "inverse_square").unwrap(), -0.25);
    assert_eq!(transform_derivative(-2.0, "inverse_square").unwrap(), 0.25);
    assert_eq!(transform_derivative(4.0, "inverse_sqrt").unwrap(), -1.0 / 16.0);
    // Σ log|g′|: log|−2/x³| = ln 2 − 3·ln|x|; log|−1/(2·x^{3/2})| = −ln 2 − 1,5·ln x.
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} × {b}");
    close(log_jacobian_sum(&[2.0], "inverse_square").unwrap(), -2.0 * ln2);
    close(log_jacobian_sum(&[-2.0, -2.0], "inverse_square").unwrap(), -4.0 * ln2);
    close(log_jacobian_sum(&[4.0], "inverse_sqrt").unwrap(), -4.0 * ln2);
    // dY/dz da inversa: 1/g′(Y) no ramo de Y.
    close(inverse_derivative(0.25, "inverse_square", None).unwrap(), -4.0);
    close(
        inverse_derivative(
            0.25,
            "inverse_square",
            Some(aimob_engine::linear::transforms::InverseBranch::Negative),
        )
        .unwrap(),
        4.0,
    );
    close(inverse_derivative(0.5, "inverse_sqrt", None).unwrap(), -16.0);
    assert!(inverse_derivative(-0.5, "inverse_sqrt", None).is_err());
}

#[test]
fn inversas_compostas_invertem_o_sinal_na_escala_original() {
    for kind in ["inverse", "inverse_square", "inverse_sqrt"] {
        assert_eq!(original_scale_sign(2.0, "identity", kind), -2.0, "regressora {kind}");
        assert_eq!(original_scale_sign(2.0, kind, "identity"), -2.0, "Y {kind}");
        assert_eq!(original_scale_sign(2.0, kind, kind), 2.0, "ambas {kind}");
    }
    for kind in ["identity", "log", "log10", "square", "sqrt"] {
        assert_eq!(original_scale_sign(2.0, "identity", kind), 2.0, "regressora {kind}");
    }
}

#[test]
fn o_ajuste_nativo_de_1_sobre_x2_reproduz_o_modelo_original_de_referencia() {
    let fixture = vectors(include_str!("../../../test/fixtures/amostra-referencia-30.json"));
    let model = &fixture["models"][0];
    assert_eq!(model["transformations"]["topografia"], "inverse_square");
    let rows: Vec<Value> = fixture["sample"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["excluded"] != true)
        .map(|row| row["values"].clone())
        .collect();
    let result = Command::decode(
        Method::Regression,
        json!({
            "rows": rows,
            "dependent_variable": "valor_total",
            "dependent_transformation": model["dependentTransformation"],
            "independent_variables": ["area", "topografia", "localizacao"],
            "transformations": model["transformations"],
            "confidence_level": fixture["confidenceLevel"],
            "projection": fixture["subject"],
        }),
    )
    .unwrap()
    .execute()
    .unwrap()
    .into_wire();
    let expected = &model["expected"];
    let close = |actual: &Value, expected: &Value, relative: f64| {
        let (a, e) = (actual.as_f64().unwrap(), expected.as_f64().unwrap());
        assert!((a - e).abs() <= relative * e.abs(), "{a} × {e}");
    };
    for (key, reference) in [
        ("intercept", "intercept"),
        ("area", "area"),
        ("topografia", "topografia_inv2"),
        ("localizacao", "localizacao"),
    ] {
        close(
            &result["coefficient_statistics"][key]["estimate"],
            &expected["coefficients"][reference],
            1e-7,
        );
    }
    close(&result["r_squared"], &expected["rSquared"], 1e-7);
    close(&result["projection"]["point_estimate"], &expected["estimate"], 1e-7);
    close(
        &result["projection"]["confidence_interval"]["low"],
        &expected["confidenceInterval"]["low"],
        1e-7,
    );
    close(
        &result["projection"]["confidence_interval"]["high"],
        &expected["confidenceInterval"]["high"],
        1e-7,
    );
}

fn search(transforms: Value, expected_signs: Value) -> Value {
    let rows: Vec<Value> = (1..=10)
        .map(|i| {
            let x = i as f64;
            json!({"x": x, "y": 50.0 + 200.0 / (x * x) + [0.4, -0.3, 0.2, -0.1][i % 4]})
        })
        .collect();
    Command::decode(
        Method::ModelSearch,
        json!({
            "rows": rows,
            "dependent_variable": "y",
            "candidate_variables": ["x"],
            "transforms": transforms,
            "expected_signs": expected_signs,
        }),
    )
    .unwrap()
    .execute()
    .unwrap()
    .into_wire()
}

#[test]
fn a_busca_enumera_as_inversas_compostas_e_o_sinal_as_le_na_escala_original() {
    let result = search(json!(["identity", "inverse_square", "inverse_sqrt"]), json!({}));
    assert_eq!(result["evaluated_candidates"], 3);
    let best = &result["candidates"][0];
    assert_eq!(best["variables"][0]["transform"], "inverse_square");
    assert!(best["coefficients"]["x"].as_f64().unwrap() > 0.0);
    // Y cai com x: o coeficiente positivo sobre 1/x² é efeito negativo na escala original.
    let refused = search(json!(["inverse_square"]), json!({"x": "positive"}));
    assert_eq!(refused["rejected_by_sign"], 1);
    let kept = search(json!(["inverse_square"]), json!({"x": "negative"}));
    assert_eq!(kept["rejected_by_sign"], 0);
    assert_eq!(kept["accepted_candidates"], 1);
}

#[test]
fn a_busca_pula_candidato_fora_do_dominio_da_inversa_composta() {
    let rows: Vec<Value> = (0..8)
        .map(|i| json!({"x": i as f64, "y": 10.0 + i as f64 * 1.5 + (i % 3) as f64}))
        .collect();
    let result = Command::decode(
        Method::ModelSearch,
        json!({"rows": rows, "dependent_variable": "y", "candidate_variables": ["x"],
            "transforms": ["identity", "inverse_square", "inverse_sqrt"]}),
    )
    .unwrap()
    .execute()
    .unwrap()
    .into_wire();
    assert_eq!(result["skipped_invalid_domain"], 2);
    assert_eq!(result["accepted_candidates"], 1);
}
