use aimob_engine::methods::{Command, Method};
use std::fs;
use std::path::PathBuf;

use aimob_engine::ModelSearchRequest;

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
fn dispatches_model_search_from_compiled_fixture_deterministically() {
    let content = fs::read_to_string(fixture_path()).expect("read engine-request-payloads.json");
    let fixture: serde_json::Value = serde_json::from_str(&content).expect("parse json");
    let payloads = fixture["payloads"].as_array().expect("payloads array");

    let search_payload = payloads
        .iter()
        .find(|p| p["name"] == "busca controlada")
        .expect("busca controlada fixture");

    let job = Command::decode(Method::ModelSearch, search_payload["payload"].clone())
        .expect("typed command");

    let first = job.clone().execute().expect("dispatch first");
    let second = job.clone().execute().expect("dispatch second");

    // Deterministic reproduction
    assert_eq!(first.hash().unwrap(), second.hash().unwrap());
    assert_eq!(first.hash().unwrap().len(), 64);

    let res = &first.clone().into_wire();
    assert_eq!(res["engine_version"], "2.7.0");
    assert_eq!(res["dependent_transform"], "identity");
    assert_eq!(res["total_candidates"], 3);
    assert_eq!(res["evaluated_candidates"], 3);
    assert_eq!(res["accepted_candidates"], 3);
    assert_eq!(res["skipped_invalid_domain"], 0);
    assert_eq!(res["skipped_singular"], 0);
    assert_eq!(res["rejected_by_sign"], 0);

    let candidates = res["candidates"].as_array().expect("candidates array");
    assert_eq!(candidates.len(), 3);
    assert_eq!(candidates[0]["rank"], 1);
    assert!(candidates[0]["candidate_hash"].as_str().unwrap().len() == 64);
    assert_eq!(candidates[0]["candidate_hash"], candidates[0]["candidate_hash"]);
}

#[test]
fn model_search_multi_scale_evaluates_and_ranks_by_corrected_criterion() {
    let rows = (0..12)
        .map(|i| {
            let area = 50.0 + (i as f64) * 5.0;
            let parking = (i / 4) as f64;
            let price = 6000.0 + (i as f64) * 170.0;
            let mut row = std::collections::BTreeMap::new();
            row.insert("area".to_string(), area);
            row.insert("parking".to_string(), parking);
            row.insert("unit_price".to_string(), price);
            row
        })
        .collect();

    let req = ModelSearchRequest {
        rows,
        dependent_variable: "unit_price".to_string(),
        dependent_transformation: "identity".to_string(),
        dependent_transformations: vec!["identity".to_string(), "log".to_string()],
        candidate_variables: vec!["area".to_string(), "parking".to_string()],
        transforms: vec!["identity".to_string(), "log".to_string()],
        transforms_by_variable: std::collections::BTreeMap::new(),
        maximum_variables: 2,
        budget: 12,
        result_limit: 4,
        expected_signs: std::collections::BTreeMap::new(),
        ranking_criterion: None,
        projections: Vec::new(),
        confidence_level: 0.80,
        table_contract: None,
        profile: None,
        profile_document: None,
    };

    let payload = serde_json::to_value(&req).expect("serialize request");
    let job = Command::decode(Method::ModelSearch, payload).expect("typed command");

    let outcome = job.clone().execute().expect("dispatch multi scale");
    let res = &outcome.clone().into_wire();

    assert_eq!(res["ranking_metric"], "aicc_original_scale");
    assert_eq!(res["dependent_transforms"], serde_json::json!(["identity", "log"]));
    let candidates = res["candidates"].as_array().expect("candidates");
    assert!(!candidates.is_empty());
    assert!(candidates[0]["aicc_original_scale"].is_number());
}

#[test]
fn model_search_skips_candidates_with_more_terms_than_observations() {
    // 4 observações e até 4 regressoras: candidatos com p + 1 >= n não têm graus de liberdade
    // para o AICc e devem ser pulados, não estourar a subtração de usize.
    let rows: Vec<std::collections::BTreeMap<String, f64>> = (0..4)
        .map(|i| {
            let x = i as f64;
            let mut row = std::collections::BTreeMap::new();
            row.insert("a".to_string(), 10.0 + x);
            row.insert("b".to_string(), 3.0 + x * x);
            row.insert("c".to_string(), 7.0 - x * 0.5);
            row.insert("d".to_string(), 1.0 + (x * 1.7).sin());
            row.insert("price".to_string(), 100.0 + 3.0 * x + (x * 2.3).cos());
            row
        })
        .collect();
    let payload = serde_json::json!({
        "rows": rows,
        "dependent_variable": "price",
        "candidate_variables": ["a", "b", "c", "d"],
        "transforms": ["identity"],
        "maximum_variables": 4,
        "budget": 100,
        "result_limit": 10,
    });
    let outcome = Command::decode(Method::ModelSearch, payload)
        .expect("typed command")
        .execute()
        .expect("search with few observations");
    let wire = outcome.into_wire();
    // Com 4 observações, só cabem candidatos de 1 regressora (p = 2, n - p - 1 = 1).
    assert_eq!(wire["accepted_candidates"], 4);
    for candidate in wire["candidates"].as_array().expect("candidates") {
        assert_eq!(candidate["variables"].as_array().expect("variables").len(), 1);
    }
}

fn reference_search(budget: usize) -> serde_json::Value {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../test/fixtures/amostra-referencia-30.json"))
            .unwrap();
    serde_json::json!({"rows":fixture["sample"].as_array().unwrap().iter().filter(|row|row["excluded"]!=true).map(|row|row["values"].clone()).collect::<Vec<_>>(),
        "dependent_variable":"valor_total","candidate_variables":["area","topografia","localizacao"],"transforms":["identity","log","inverse","sqrt"],
        "maximum_variables":3,"budget":budget,"result_limit":10})
}

#[test]
fn coverage_of_reference_is_one_hundred_of_one_hundred_twenty_four_and_freezes_effective_configuration()
 {
    let mut input = reference_search(100);
    let outcome = Command::decode(Method::ModelSearch, input.clone()).unwrap().execute().unwrap();
    let wire = outcome.into_wire();
    assert_eq!(wire["total_candidates"], 124);
    assert_eq!(wire["evaluated_candidates"], 100);
    assert_eq!(wire["truncated"], true);
    assert_eq!(wire["search_configuration"]["observation_count"], 28);
    assert_eq!(wire["search_configuration"]["maximum_variables"], 3);
    assert_eq!(wire["search_configuration"]["result_limit"], 10);
    assert_eq!(
        wire["search_configuration"]["transforms_by_variable"]["topografia"],
        serde_json::json!(["identity", "log", "inverse", "sqrt"])
    );
    assert_eq!(
        wire["search_configuration"]["scale_budgets"],
        serde_json::json!([{ "transform":"identity","budget":100 }])
    );
    input["transforms"] = serde_json::json!(["square"]);
    assert_eq!(
        wire["search_configuration"]["transforms_by_variable"]["area"],
        serde_json::json!(["identity", "log", "inverse", "sqrt"])
    );
    let full = Command::decode(Method::ModelSearch, reference_search(124))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    assert_eq!(full["total_candidates"], 124);
    assert_eq!(full["evaluated_candidates"], 124);
    assert_eq!(full["truncated"], false);
}

#[test]
fn discard_counters_distinguish_invalid_domain_singularity_and_expected_sign() {
    let input = serde_json::json!({"rows":[{"x":-1,"y":2},{"x":-2,"y":4},{"x":-3,"y":5},{"x":-4,"y":4},{"x":-5,"y":5},{"x":-6,"y":7}],
        "dependent_variable":"y","candidate_variables":["x"],"transforms":["log"],"maximum_variables":1,"budget":10});
    let invalid =
        Command::decode(Method::ModelSearch, input).unwrap().execute().unwrap().into_wire();
    assert_eq!(invalid["evaluated_candidates"], 1);
    assert_eq!(invalid["skipped_invalid_domain"], 1);
    assert_eq!(invalid["accepted_candidates"], 0);
    let constant = serde_json::json!({"rows":[{"x":2,"y":2},{"x":2,"y":4},{"x":2,"y":5},{"x":2,"y":4},{"x":2,"y":5}],"dependent_variable":"y","candidate_variables":["x"],"budget":10});
    let singular =
        Command::decode(Method::ModelSearch, constant).unwrap().execute().unwrap().into_wire();
    assert_eq!(singular["skipped_singular"], 1);
    assert_eq!(singular["accepted_candidates"], 0);
    assert_eq!(singular["truncated"], false);
    let sign = serde_json::json!({"rows":[{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}],"dependent_variable":"y","candidate_variables":["x"],"expected_signs":{"x":"negative"},"budget":10});
    let rejected =
        Command::decode(Method::ModelSearch, sign).unwrap().execute().unwrap().into_wire();
    assert_eq!(rejected["rejected_by_sign"], 1);
    assert_eq!(rejected["accepted_candidates"], 0);
}
