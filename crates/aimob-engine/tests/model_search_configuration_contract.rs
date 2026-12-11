//! Busca configurável (#717, fatia 2): critério de ordenação rotulado e recusas na requisição.

use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};

fn rows() -> Vec<Value> {
    (1..=14)
        .map(|i| {
            let x = i as f64;
            let z = ((i * 7) % 5) as f64 + 1.0;
            let wobble = [0.9, -0.6, 0.4, -0.8, 0.2][i % 5];
            json!({"x": x, "z": z, "w": (i % 3) as f64 + 1.0, "y": 40.0 + 3.0 * x + 4.0 / z + wobble})
        })
        .collect()
}

fn request(extra: Value) -> Value {
    let mut input = json!({
        "rows": rows(),
        "dependent_variable": "y",
        "candidate_variables": ["x", "z", "w"],
        "transforms": ["identity", "log", "inverse"],
        "maximum_variables": 2,
        "budget": 200,
        "result_limit": 4,
    });
    for (key, value) in extra.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

fn run(input: Value) -> Value {
    Command::decode(Method::ModelSearch, input).unwrap().execute().unwrap().into_wire()
}

fn refusal(input: Value) -> String {
    match Command::decode(Method::ModelSearch, input) {
        Ok(_) => panic!("recusa na requisição"),
        Err(error) => error.to_string(),
    }
}

fn column(result: &Value, key: &str) -> Vec<f64> {
    result["candidates"].as_array().unwrap().iter().map(|c| c[key].as_f64().unwrap()).collect()
}

#[test]
fn sem_criterio_a_busca_e_a_mesma_de_sempre() {
    let default = run(request(json!({})));
    let explicit = run(request(json!({"ranking_criterion": "aicc"})));
    assert_eq!(default["ranking_metric"], "aicc");
    assert_eq!(default["candidates"], explicit["candidates"]);
    assert_eq!(default["engine_version"], "2.7.0");
}

#[test]
fn r2_ajustado_e_f_ordenam_e_recortam_a_mesa_com_delta_e_peso_sobre_o_aicc() {
    let aicc = run(request(json!({})));
    for (criterion, key) in
        [("adjusted_r_squared", "adjusted_r_squared"), ("f_statistic", "f_statistic")]
    {
        let result = run(request(json!({"ranking_criterion": criterion})));
        assert_eq!(result["ranking_metric"], criterion);
        let values = column(&result, key);
        assert_eq!(values.len(), 4);
        assert!(values.windows(2).all(|pair| pair[0] >= pair[1]), "{criterion}: {values:?}");
        assert_eq!(result["accepted_candidates"], aicc["accepted_candidates"]);
        // ΔAICc e peso continuam sobre o AICc de todos os aceitos, não sobre a mesa recortada.
        let best_aicc = aicc["candidates"][0]["aicc"].as_f64().unwrap();
        for candidate in result["candidates"].as_array().unwrap() {
            let delta = candidate["aicc"].as_f64().unwrap() - best_aicc;
            assert!((candidate["delta_aicc"].as_f64().unwrap() - delta).abs() < 1e-8);
        }
        let same = aicc["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["candidate_hash"] == result["candidates"][0]["candidate_hash"]);
        if let Some(same) = same {
            assert_eq!(same["akaike_weight"], result["candidates"][0]["akaike_weight"]);
        }
    }
    let by_f = run(request(json!({"ranking_criterion": "f_statistic"})));
    let hashes = |result: &Value| -> Vec<Value> {
        result["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["candidate_hash"].clone())
            .collect()
    };
    assert_ne!(hashes(&by_f), hashes(&aicc), "o critério muda a mesa");
}

#[test]
fn criterio_desconhecido_ou_entre_escalas_e_recusado_antes_de_executar() {
    assert!(refusal(request(json!({"ranking_criterion": "r_squared"}))).contains("Critério"));
    for criterion in ["adjusted_r_squared", "f_statistic"] {
        let message = refusal(request(json!({
            "ranking_criterion": criterion,
            "dependent_transformations": ["identity", "log"],
        })));
        assert!(message.contains("uma escala de Y"), "{message}");
    }
    let between = run(request(json!({
        "ranking_criterion": "aicc",
        "dependent_transformations": ["identity", "log"],
    })));
    assert_eq!(between["ranking_metric"], "aicc_original_scale");
}

#[test]
fn escala_incomparavel_e_orcamento_sem_candidato_por_escala_sao_recusados_na_requisicao() {
    let mut zero = request(json!({"dependent_transformations": ["identity", "square"]}));
    zero["rows"][0]["y"] = json!(0.0);
    let message = refusal(zero);
    assert!(message.contains("jacobiano"), "{message}");
    let message = refusal(request(
        json!({"dependent_transformations": ["identity", "log", "sqrt"], "budget": 2}),
    ));
    assert!(message.contains("Orçamento"), "{message}");
    let mut negative = request(json!({"dependent_transformations": ["log"]}));
    negative["rows"][0]["y"] = json!(-1.0);
    assert!(refusal(negative).contains("logarítmicas"));
    assert!(
        refusal(request(json!({"transforms_by_variable": {"x": ["cubic"]}}))).contains("cubic")
    );
    assert!(refusal(request(json!({"dependent_transformations": ["cubic"]}))).contains("cubic"));
    assert!(refusal(request(json!({"result_limit": 0}))).contains("mesa"));
    assert!(refusal(request(json!({"maximum_variables": 0}))).contains("regressoras"));
}
