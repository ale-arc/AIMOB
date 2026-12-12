//! Regra de empate nos limites (#53, ADR 0053): o valor que cai no limite, dentro de
//! 64·ε·max(|valor|, |limite|), fica do lado inclusivo, com ou sem política efetiva.

use aimob_engine::linear::sanitation::contract;
use aimob_engine::methods::{Command, Method, RecognizedResult};
use serde_json::{Value, json};

/// O elemento 3 tem resíduo studentizado interno igual a 2 na aritmética exata.
fn request() -> Value {
    json!({"rows":[{"x":0,"y":1},{"x":1,"y":3},{"x":2,"y":6},{"x":3,"y":7},{"x":4,"y":9},{"x":5,"y":11}],
      "dependent_variable":"y","independent_variables":["x"],
      "element_ids":["A","B","C","D","E","F"]})
}

fn with_case_policy(mut wire: Value, limit: f64, comparison: &str) -> Value {
    wire["inference_contract"] =
        serde_json::to_value(aimob_engine::linear::inference_scope::contract()).unwrap();
    let mut policy: Value = serde_json::from_str(include_str!(
        "../../../assurance/policies/statistical-policy/1.2.0.json"
    ))
    .unwrap();
    policy["policyId"] = json!("case-policy");
    policy["classification"] = json!("custom");
    policy["label"] = json!("Política do caso — não normativa");
    policy["thresholds"]["residualOutlier"]["value"] = json!(limit);
    policy["thresholds"]["residualOutlier"]["comparison"] = json!(comparison);
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(aimob_engine::assurance::assurance_hash(&policy).unwrap());
    wire["policy_document"] = policy;
    wire
}

fn with_sanitation_contract(mut wire: Value) -> Value {
    wire["sanitation_contract"] = json!(contract());
    wire
}

fn run(wire: Value) -> Value {
    Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire()
}

fn flagged(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|item| item["element_id"].as_str().unwrap().to_string())
        .collect()
}

fn outliers(result: &Value) -> Vec<String> {
    flagged(&result["diagnostics"]["outliers"]["details"]["occurrences"])
}

fn suggestions(result: &Value) -> Vec<String> {
    flagged(&result["sanitation_suggestions"]["families"][0]["suggestions"])
}

#[test]
fn residual_exactly_two_is_an_outlier_with_and_without_policy() {
    let without = run(request());
    let with = run(with_case_policy(request(), 2.0, "absolute_at_least"));
    assert_eq!(outliers(&without), ["C"]);
    assert_eq!(outliers(&with), ["C"]);
    assert_eq!(suggestions(&without), ["C"]);
    assert_eq!(suggestions(&with), ["C"]);
}

#[test]
fn suggestions_and_plot_band_follow_the_effective_policy() {
    for (limit, comparison) in [(0.5, "absolute_at_least"), (2.0, "absolute_greater_than")] {
        let result = run(with_case_policy(request(), limit, comparison));
        assert_eq!(suggestions(&result), outliers(&result), "{comparison} {limit}");
        let family = &result["sanitation_suggestions"]["families"][0];
        assert_eq!(family["threshold"], json!(limit));
        for suggestion in family["suggestions"].as_array().unwrap() {
            assert_eq!(suggestion["threshold"], json!(limit));
        }
        let band = &result["diagnostic_plots"]["studentized_band"];
        assert_eq!(band["low"], json!(-limit));
        assert_eq!(band["high"], json!(limit));
    }
    let loose = run(with_case_policy(request(), 0.5, "absolute_at_least"));
    assert_eq!(outliers(&loose), ["A", "B", "C"]);
    let strict = run(with_case_policy(request(), 2.0, "absolute_greater_than"));
    assert!(outliers(&strict).is_empty());
}

#[test]
fn a_declared_contract_publishes_the_effective_operator() {
    let without_policy = with_sanitation_contract(request());
    let family = |wire| run(wire)["sanitation_suggestions"]["families"][0].clone();
    assert_eq!(family(without_policy)["operator"], ">=");
    for (comparison, operator, absolute) in [
        ("absolute_at_least", ">=", true),
        ("absolute_greater_than", ">", true),
        ("greater_than", ">", false),
        ("less_than", "<", false),
    ] {
        let wire = with_sanitation_contract(with_case_policy(request(), 2.0, comparison));
        let family = family(wire);
        assert_eq!(family["operator"], operator, "{comparison}");
        assert_eq!(family["absolute"], absolute, "{comparison}");
    }
}

#[test]
fn an_input_sealed_before_the_contract_reproduces_the_block_without_the_operator() {
    let before = run(request());
    let mut after = run(with_sanitation_contract(request()));
    assert!(before["sanitation_suggestions"].get("contract").is_none());
    let block = after["sanitation_suggestions"].as_object_mut().unwrap();
    assert_eq!(block.remove("contract"), Some(json!(contract())));
    let family = block["families"][0].as_object_mut().unwrap();
    assert!(family.remove("operator").is_some() && family.remove("absolute").is_some());
    assert_eq!(before["sanitation_suggestions"], after["sanitation_suggestions"]);
}

#[test]
fn the_contract_and_the_operator_are_recognized_only_together() {
    let recognize = |wire| RecognizedResult::decode(Method::Regression, wire);
    let valid = run(with_sanitation_contract(request()));
    assert!(recognize(valid.clone()).is_ok());
    let mut silent = valid.clone();
    silent["sanitation_suggestions"]["families"][0].as_object_mut().unwrap().remove("operator");
    assert!(recognize(silent).is_err());
    let mut mismatched = valid.clone();
    mismatched["sanitation_suggestions"]["families"][0]["absolute"] = json!(false);
    let error = recognize(mismatched).unwrap_err().to_string();
    assert!(error.contains("studentized_residual"), "{error}");
    let mut undeclared = valid;
    undeclared["sanitation_suggestions"].as_object_mut().unwrap().remove("contract");
    assert!(recognize(undeclared).is_err());
    let mut tampered = with_sanitation_contract(request());
    tampered["sanitation_contract"]["sha256"] = json!("a".repeat(64));
    assert!(Command::decode(Method::Regression, tampered).is_err());
}

#[test]
fn a_standardized_residual_on_the_68_percent_limit_is_inside_the_band() {
    // worked-student da campanha: e = ±1 e s = 1, quatro resíduos no limite da faixa de 68%.
    let result = run(json!({
        "rows":[{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":5},{"x":3,"y":7},{"x":4,"y":8},{"x":5,"y":12}],
        "dependent_variable":"y","independent_variables":["x"]}));
    let bands = &result["complementary_diagnostics"]["normality_bands"]["bands"];
    assert_eq!(bands[0]["limit"], 1.0);
    assert_eq!(bands[0]["count"], 6);
}
