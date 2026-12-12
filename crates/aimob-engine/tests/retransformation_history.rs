//! Execuções que referenciam `y-retransformation/1.0.0` reproduzem a saída e o hash de quando essa
//! era a única versão. A fixture foi gravada pelo motor anterior à 1.1.0 (commit 7c123537) e não se
//! regenera: uma diferença aqui é mudança de semântica de resultado já selado.
use aimob_engine::{
    canonical::canonical_hash,
    linear::{
        diagnostics, inference_scope, least_squares, lognormal_interval, review_requirements,
    },
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};

const SHA256: &str = "98a9d99336fd9dc8523039d80dedae753b3ffa227fe7a6dde2b5ea29ee9b517f";

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../test/fixtures/y-retransformation-1.0.0-history.json"
    ))
    .unwrap()
}

/// O regime completo com que o núcleo compila cada regressão, sob a retransformação 1.0.0.
fn request(case: &Value, method: &str) -> Value {
    let mut wire = json!({
        "rows": case["rows"], "dependent_variable": "y", "dependent_transformation": case["scale"],
        "independent_variables": ["x"],
        "projections": [{"subject_property_id": "s", "designation": "Ponto", "values": {"x": 0.25}}],
        "retransformation_contract": {"version": "1.0.0", "sha256": SHA256},
        "retransformation_method": method,
        "numerical_contract": least_squares::numerical_contract(),
        "inference_contract": inference_scope::contract(),
        "diagnostics_contract": diagnostics::contract(),
        "review_contract": review_requirements::historical_contract(),
    });
    if method == "lognormal_mean" {
        wire["retransformation_assumptions"] = json!({
            "normalErrorJustification": "Normalidade declarada no caso sintético.",
            "constantVarianceJustification": "Variância constante declarada no caso sintético."});
        wire["lognormal_interval_contract"] = json!(lognormal_interval::contract());
    }
    wire
}

#[test]
fn executions_under_the_1_0_0_contract_reproduce_output_and_hash() {
    let corpus: Value =
        serde_json::from_str(include_str!("../../../test/fixtures/y-retransformation-v1.json"))
            .unwrap();
    let mut actual = serde_json::Map::new();
    for case in corpus["cases"].as_array().unwrap() {
        let mut methods = vec!["inverse_function"];
        if case["expected"]["lognormalMean"].is_number() {
            methods.push("lognormal_mean");
        }
        for method in methods {
            let result = Command::decode(Method::Regression, request(case, method))
                .unwrap()
                .execute()
                .unwrap()
                .into_wire();
            assert!(RecognizedResult::decode(Method::Regression, result.clone()).is_ok());
            actual.insert(
                format!("{}:{method}", case["id"].as_str().unwrap()),
                json!({"inputHash": result["input_hash"],
                    "outputHash": canonical_hash(&result).unwrap()}),
            );
        }
    }
    let actual = Value::Object(actual);
    assert_eq!(actual, recorded()["executions"], "ACTUAL={actual}=");
}
