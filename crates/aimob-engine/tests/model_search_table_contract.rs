//! Mesa da busca (#717, fatia 3) e sinal na escala original lido pela amostra (#799).

use aimob_engine::linear::{least_squares, retransformation as rt, search_table};
use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};

fn rows() -> Vec<Value> {
    (1..=14)
        .map(|i| {
            let x = 40.0 + 5.0 * i as f64;
            let z = ((i * 7) % 5) as f64 + 1.0;
            let wobble = [0.9, -0.6, 0.4, -0.8, 0.2][i % 5];
            json!({"x": x, "z": z, "y": 400.0 + 3.0 * x + 60.0 / z + wobble})
        })
        .collect()
}

fn subjects() -> Value {
    json!([
        {"subject_property_id": "a", "designation": "Avaliando A", "values": {"x": 72.0, "z": 2.0}},
        {"subject_property_id": "b", "designation": "Avaliando B", "values": {"x": 95.0, "z": 4.0}},
    ])
}

fn search(contract: bool, extra: Value) -> Value {
    let mut input = json!({
        "rows": rows(),
        "dependent_variable": "y",
        "dependent_transformations": ["identity", "log"],
        "candidate_variables": ["x", "z"],
        "transforms": ["identity", "log", "inverse"],
        "maximum_variables": 2,
        "budget": 100,
        "result_limit": 5,
        "confidence_level": 0.8,
        "projections": subjects(),
    });
    if contract {
        input["table_contract"] = json!(search_table::contract());
    }
    for (key, value) in extra.as_object().unwrap() {
        input[key] = value.clone();
    }
    Command::decode(Method::ModelSearch, input).unwrap().execute().unwrap().into_wire()
}

fn regression(candidate: &Value) -> Value {
    let variables: Vec<&str> = candidate["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["key"].as_str().unwrap())
        .collect();
    let transformations: serde_json::Map<String, Value> = candidate["variables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["key"].as_str().unwrap().to_string(), v["transform"].clone()))
        .collect();
    let input = json!({
        "rows": rows(), "dependent_variable": "y",
        "dependent_transformation": candidate["dependent_transform"],
        "independent_variables": variables, "transformations": transformations,
        "confidence_level": 0.8, "projections": subjects(),
        "numerical_contract": least_squares::numerical_contract(),
        "retransformation_contract": rt::contract(),
        "retransformation_method": "inverse_function",
    });
    Command::decode(Method::Regression, input).unwrap().execute().unwrap().into_wire()
}

fn close(actual: &Value, expected: &Value) {
    let (a, e) = (actual.as_f64().unwrap(), expected.as_f64().unwrap());
    assert!((a - e).abs() <= 1e-7 * e.abs().max(1.0), "{a} × {e}");
}

#[test]
fn sem_o_contrato_a_busca_historica_nao_muda() {
    let result = search(false, json!({}));
    assert_eq!(result["engine_version"], "2.7.0");
    assert!(result.get("table_contract").is_none());
    for candidate in result["candidates"].as_array().unwrap() {
        assert!(candidate.get("projections").is_none());
        assert!(candidate.get("original_scale_signs").is_none());
        assert!(candidate.get("intercept").is_none());
    }
}

#[test]
fn cada_candidato_da_mesa_traz_a_projecao_da_regressao_do_mesmo_modelo() {
    let result = search(true, json!({}));
    let legacy = search(false, json!({}));
    assert_eq!(result["engine_version"], search_table::PRODUCER);
    assert_eq!(result["table_contract"], json!(search_table::contract()));
    // O orçamento conta ajustes, não projeções; a mesa é a mesma.
    assert_eq!(result["evaluated_candidates"], legacy["evaluated_candidates"]);
    let hashes = |r: &Value| -> Vec<Value> {
        r["candidates"].as_array().unwrap().iter().map(|c| c["candidate_hash"].clone()).collect()
    };
    assert_eq!(hashes(&result), hashes(&legacy));
    for candidate in result["candidates"].as_array().unwrap() {
        let reference = regression(candidate);
        let projections = candidate["projections"].as_array().unwrap();
        assert_eq!(projections.len(), 2);
        for (projection, expected) in
            projections.iter().zip(reference["projections"].as_array().unwrap())
        {
            assert_eq!(projection["subject_property_id"], expected["subject_property_id"]);
            assert_eq!(projection["designation"], expected["designation"]);
            close(&projection["point_estimate"], &expected["point_estimate"]);
            close(
                &projection["confidence_interval"]["low"],
                &expected["confidence_interval"]["low"],
            );
            close(
                &projection["confidence_interval"]["high"],
                &expected["confidence_interval"]["high"],
            );
        }
        for variable in candidate["variables"].as_array().unwrap() {
            let key = variable["key"].as_str().unwrap();
            let reading = &candidate["original_scale_signs"][key];
            let coefficient = candidate["coefficients"][key].as_f64().unwrap();
            let flips = variable["transform"] == "inverse";
            let expected = if (coefficient > 0.0) != flips { "positive" } else { "negative" };
            assert_eq!(reading["sign"], expected, "{key}: {reading}");
            assert_eq!(reading["contrary_to_expected"], false);
        }
    }
}

#[test]
fn o_intercepto_e_publicado_com_o_motivo_de_nao_ter_sinal() {
    let result = search(true, json!({}));
    for candidate in result["candidates"].as_array().unwrap() {
        let intercept = &candidate["intercept"];
        close(&intercept["coefficient"], &regression(candidate)["coefficients"]["intercept"]);
        let reason = intercept["sign_not_applicable_reason"].as_str().unwrap();
        assert!(reason.contains("não multiplica regressora"), "{reason}");
        // Fora dos coeficientes e dos sinais das regressoras: o `candidate_hash` não muda.
        assert!(candidate["coefficients"].get("intercept").is_none());
        assert!(candidate["original_scale_signs"].get("intercept").is_none());
    }
}

#[test]
fn o_contrato_1_0_0_se_reproduz_sem_o_intercepto() {
    let historical = search(true, json!({"table_contract": search_table::historical_contract()}));
    assert_eq!(historical["engine_version"], "2.12.0");
    assert_eq!(historical["table_contract"], json!(search_table::historical_contract()));
    assert!(
        aimob_engine::methods::RecognizedResult::decode(Method::ModelSearch, historical.clone())
            .is_ok()
    );
    let mut current = search(true, json!({}));
    current["engine_version"] = historical["engine_version"].clone();
    current["table_contract"] = historical["table_contract"].clone();
    for candidate in current["candidates"].as_array_mut().unwrap() {
        candidate.as_object_mut().unwrap().remove("intercept").expect("intercepto da 1.1.0");
    }
    assert_eq!(current, historical);
}

#[test]
fn avaliando_fora_do_dominio_fica_indisponivel_com_o_motivo() {
    let mut out = subjects();
    out[0]["values"]["z"] = json!(0.0);
    let result = search(
        true,
        json!({"projections": out, "dependent_transformations": ["identity"],
        "transforms_by_variable": {"x": ["identity"], "z": ["inverse"]}}),
    );
    let candidate = result["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["variables"].as_array().unwrap().iter().any(|v| v["key"] == "z"))
        .unwrap();
    let first = &candidate["projections"][0];
    assert!(first["point_estimate"].is_null());
    assert!(first["unavailable_reason"].as_str().unwrap().contains("inversa"), "{first}");
    assert!(candidate["projections"][1]["point_estimate"].is_number());
}

#[test]
fn resultado_com_contrato_adulterado_nao_e_reconhecido() {
    use aimob_engine::methods::RecognizedResult;
    let result = search(true, json!({}));
    assert!(RecognizedResult::decode(Method::ModelSearch, result.clone()).is_ok());
    let mut forged = result;
    forged["table_contract"]["sha256"] = json!("0".repeat(64));
    assert!(RecognizedResult::decode(Method::ModelSearch, forged).is_err());
}

#[test]
fn contrato_divergente_e_recusado_na_requisicao() {
    let mut input = json!({"rows": rows(), "dependent_variable": "y", "candidate_variables": ["x"],
        "table_contract": {"version": "1.0.0", "sha256": "0".repeat(64)}});
    assert!(Command::decode(Method::ModelSearch, input.clone()).is_err());
    input["table_contract"] = json!(search_table::contract());
    assert!(Command::decode(Method::ModelSearch, input).is_ok());
}

/// Regressora negativa com x²: y = 500 − 2·x², x ∈ [−14, −1]. O coeficiente de x² é
/// negativo, mas, com x < 0, y cresce com x: o efeito na escala original é positivo.
fn negative_square(contract: bool, values: impl Fn(f64) -> f64) -> Value {
    let rows: Vec<Value> = (1..=14)
        .map(|i| {
            let x = values(i as f64);
            json!({"x": x, "y": 500.0 - 2.0 * x * x + [0.5, -0.4, 0.3, -0.2][i % 4]})
        })
        .collect();
    let mut input = json!({"rows": rows, "dependent_variable": "y", "candidate_variables": ["x"],
        "transforms": ["square"], "expected_signs": {"x": "positive"}});
    if contract {
        input["table_contract"] = json!(search_table::contract());
    }
    Command::decode(Method::ModelSearch, input).unwrap().execute().unwrap().into_wire()
}

#[test]
fn sinal_de_regressora_negativa_e_lido_na_regiao_da_amostra() {
    let legacy = negative_square(false, |i| -i);
    assert_eq!(legacy["rejected_by_sign"], 1, "a regra histórica presume x positivo");
    let read = negative_square(true, |i| -i);
    assert_eq!(read["rejected_by_sign"], 0);
    let candidate = &read["candidates"][0];
    assert!(candidate["coefficients"]["x"].as_f64().unwrap() < 0.0);
    assert_eq!(candidate["original_scale_signs"]["x"]["sign"], "positive");
}

#[test]
fn sinal_sobre_amostra_mista_nao_monotona_fica_indisponivel_e_nao_recusa() {
    let result = negative_square(true, |i| i - 7.5);
    assert_eq!(result["rejected_by_sign"], 0);
    let reading = &result["candidates"][0]["original_scale_signs"]["x"];
    assert!(reading["sign"].is_null());
    assert!(reading["unavailable_reason"].as_str().unwrap().contains("monótona"), "{reading}");
    assert_eq!(reading["contrary_to_expected"], false);
}

#[test]
fn regra_do_sinal_combina_as_derivadas_de_x_e_de_y() {
    use search_table::original_scale_sign as sign;
    let positive = [1.0, 2.0, 3.0];
    let negative = [-1.0, -2.0, -3.0];
    assert_eq!(sign(2.0, "identity", &positive, "log", &positive), Ok(1.0));
    assert_eq!(sign(2.0, "identity", &positive, "inverse_sqrt", &positive), Ok(-1.0));
    assert_eq!(sign(2.0, "identity", &positive, "square", &negative), Ok(-1.0));
    assert_eq!(sign(2.0, "identity", &positive, "inverse_square", &negative), Ok(1.0));
    // Y² no ramo negativo: dY/dz = 1/(2Y) < 0.
    assert_eq!(sign(2.0, "square", &negative, "identity", &positive), Ok(-1.0));
    assert_eq!(sign(-2.0, "inverse", &positive, "inverse", &negative), Ok(-1.0));
    assert!(sign(2.0, "identity", &positive, "square", &[-1.0, 2.0]).is_err());
    assert!(sign(2.0, "square", &[-1.0, 2.0], "identity", &positive).is_err());
    // Zero sob x² não decide a direção.
    assert_eq!(sign(2.0, "identity", &positive, "square", &[0.0, 1.0, 2.0]), Ok(1.0));
}
