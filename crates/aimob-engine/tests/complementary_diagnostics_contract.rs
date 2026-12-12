use aimob_engine::methods::{Command, Method, RecognizedResult};
use serde_json::{Value, json};

fn request() -> Value {
    json!({"rows":[{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":5},{"x":3,"y":7},{"x":4,"y":8},{"x":5,"y":12}],
      "dependent_variable":"y","independent_variables":["x"],
      "element_ids":["a","b","c","d","e","f"]})
}
fn current() -> Value {
    let mut wire = request();
    wire["inference_contract"] = json!(aimob_engine::linear::inference_scope::contract());
    wire["diagnostics_contract"] = json!(aimob_engine::linear::diagnostics::contract());
    wire["serial_scope"] = json!({"sequence":"Sequência sintética pré-especificada","orderingKey":"tempo","positions":{"f":5,"c":2,"a":0,"e":4,"b":1,"d":3},"containsLaggedDependent":false,
      "assumptions":{"normalErrorJustification":"Hipótese normal explicitamente condicionada no caso matemático.","constantVarianceJustification":"Variância constante condicionada no exemplo independente.","independentErrorJustification":"Independência condicionada pelo desenho sintético declarado."}});
    wire
}
fn execute(wire: Value) -> Value {
    Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire()
}
fn close(actual: &Value, expected: f64) {
    let actual = actual
        .as_f64()
        .unwrap_or_else(|| panic!("Número indisponível: {actual}; esperado {expected}"));
    assert!((actual - expected).abs() <= 1e-8 + 1e-10 * expected.abs(), "{actual} vs {expected}");
}

#[test]
fn the_diagnostics_contract_identity_matches_the_published_contracts() {
    // Pinned in packages/contracts/src/runtime-diagnostics.ts; both must move together.
    let contract = aimob_engine::linear::diagnostics::contract();
    assert_eq!(contract.version, "1.1.0");
    assert_eq!(contract.sha256, "494ca230e2bfb4b0b2b3afdec1490fc5e3087351744371dfa11e0c76cb8138ab");
    let historical = aimob_engine::linear::diagnostics::historical_contract();
    assert_eq!(historical.version, "1.0.0");
    assert_eq!(
        historical.sha256,
        "cbc7b635a69b6c6c7aa6c8d391e9e776017316e7f6fbfb26286b4c1eaeae43cb"
    );
}

fn historical() -> Value {
    let mut wire = current();
    wire["diagnostics_contract"] = json!(aimob_engine::linear::diagnostics::historical_contract());
    wire
}

#[test]
fn the_qualification_names_the_serial_oracle_sealed_by_the_reference_campaign() {
    let protocol: Value = serde_json::from_str(include_str!(
        "../../../protocols/urban-linear-diagnostics/1.1.0.json"
    ))
    .unwrap();
    let policy: Value =
        serde_json::from_str(include_str!("../../../test/reference/linear-policy.v1.json"))
            .unwrap();
    let qualification = &protocol["breuschGodfreyQualification"];
    assert_eq!(qualification["campaignPolicyVersion"], policy["version"]);
    assert_eq!(qualification["serialOracle"], policy["serialOracle"]);
    assert_eq!(qualification["serialOracleSha256"], policy["serialOracleSha256"]);
}

#[test]
fn bg_lag_one_zero_fill_is_a_qualified_test_in_the_admitted_serial_scope() {
    let wire = execute(current());
    let auto = &wire["diagnostics"]["autocorrelation"];
    let bg = &auto["details"]["tests"]["breusch_godfrey"];
    // Independent rational auxiliary: beta=[5/16,-3/16,-15/16], SSE=17/8, R²=15/32.
    close(&bg["statistic"], 2.8125);
    close(&bg["p_value"], 0.09353251268909311);
    assert!(bg.get("candidate_p_value").is_none());
    assert_eq!(bg["lag"], 1);
    assert_eq!(bg["initial_fill"], 0);
    assert_eq!(bg["auxiliary_rank"], 3);
    assert_eq!(bg["degrees_of_freedom"], 1);
    assert_eq!(bg["classification"], "inferential");
    assert_eq!(bg["qualification"], "established_by_reference_campaign");
    assert_eq!(bg["inferential_execution_status"], "completed");
    assert_eq!(bg["comparison"], "p_value < alpha");
    close(&bg["significance_level"], 0.05);
    assert_eq!(bg["conditional_hypothesis_result"], "not_rejected");
    // The family stays under professional review and the DW stays descriptive.
    assert!(auto["p_value"].is_null());
    assert_eq!(auto["execution_status"], "skipped");
    assert_eq!(auto["status"], "manual");
    let dw = &auto["details"]["tests"]["durbin_watson"];
    assert!(dw["p_value"].is_null());
    assert_eq!(dw["classification"], "descriptive");
    assert_eq!(dw["screening_minimum"], 1.5);
    assert_eq!(dw["screening_maximum"], 2.5);
    assert!(RecognizedResult::decode(Method::Regression, wire).is_ok());
}

#[test]
fn a_historical_contract_replays_the_bg_candidate_unchanged() {
    let wire = execute(historical());
    assert_eq!(wire["diagnostics_contract"]["version"], "1.0.0");
    let auto = &wire["diagnostics"]["autocorrelation"];
    let bg = &auto["details"]["tests"]["breusch_godfrey"];
    close(&bg["statistic"], 2.8125);
    close(&bg["candidate_p_value"], 0.09353251268909311);
    assert_eq!(bg["auxiliary_observations"], 6);
    assert_eq!(bg["auxiliary_residual_df"], 3);
    assert_eq!(bg["classification"], "conditional_mathematical");
    assert_eq!(bg["qualification"], "not_established_by_declaration");
    assert_eq!(bg["inferential_execution_status"], "skipped");
    assert!(bg["p_value"].is_null());
    assert!(bg.get("inferential_execution_status").is_some());
    assert!(RecognizedResult::decode(Method::Regression, wire.clone()).is_ok());
    // A historical result can never borrow the current qualification.
    let mut promoted = wire;
    promoted["diagnostics"]["autocorrelation"]["details"]["tests"]["breusch_godfrey"]["p_value"] =
        json!(0.09353251268909311);
    assert!(RecognizedResult::decode(Method::Regression, promoted).is_err());
}

#[test]
fn a_diagnostics_leaf_cannot_be_an_unknown_or_unsealed_contract() {
    let mut wire = request();
    wire["diagnostics_contract"] = json!({"version":"1.0.0","sha256":"adulterado"});
    assert!(Command::decode(Method::Regression, wire).is_err());
}

#[test]
fn declared_serial_order_has_descriptive_dw_without_a_qualified_p_or_completed_test() {
    let wire = execute(current());
    assert_eq!(wire["engine_version"], "2.9.0");
    let auto = &wire["diagnostics"]["autocorrelation"];
    let dw = &auto["details"]["tests"]["durbin_watson"];
    close(&dw["statistic"], 2.5);
    assert_eq!(dw["ordering"], "declared_serial_key");
    assert_eq!(dw["ordered_element_ids"], json!(["a", "b", "c", "d", "e", "f"]));
    assert!(dw["p_value"].is_null());
    assert_eq!(dw["screening_status"], "no_alert");
    assert_eq!(auto["execution_status"], "skipped");
    assert_eq!(auto["status"], "manual");
    assert!(auto["p_value"].is_null());
    assert!(dw["inferential_unavailable_reason"].as_str().unwrap().contains("qualificado"));
}

#[test]
fn white_uses_the_full_quadratic_auxiliary_and_names_the_existing_koenker_variant() {
    let wire = execute(current());
    let tests = &wire["diagnostics"]["homoscedasticity"]["details"]["tests"];
    assert_eq!(tests["breusch_pagan"]["variant"], "studentized_koenker");
    close(&tests["breusch_pagan"]["statistic"], 0.);
    // The legacy BP path keeps its own normal-equation fit; a statistic at rounding noise
    // (~1e-15) puts its chi² survival a few 1e-8 below 1, so only that leaf is looser.
    let bp_p = tests["breusch_pagan"]["p_value"].as_f64().unwrap();
    assert!((bp_p - 1.).abs() <= 1e-7, "{bp_p} vs 1");
    let white = &tests["white"];
    // Independent quadratic auxiliary: R²=4/7, nR²=24/7, chi2(df2) SF=exp(-12/7).
    close(&white["statistic"], 3.4285714285714286);
    close(&white["p_value"], 0.1800923121479524);
    assert_eq!(white["auxiliary_rank"], 3);
    assert_eq!(white["degrees_of_freedom"], 2);
    assert_eq!(white["auxiliary_residual_df"], 3);
    assert_eq!(white["execution_status"], "completed");
    assert_eq!(white["classification"], "conditional_mathematical");
}

#[test]
fn white_counts_effective_rank_when_squares_duplicate_the_intercept() {
    let mut input = current();
    input["independent_variables"] = json!(["x", "z"]);
    input["rows"] = json!([
      {"x":-1,"z":-1,"y":1},{"x":-1,"z":-1,"y":-1},{"x":-1,"z":1,"y":8},{"x":-1,"z":1,"y":4},
      {"x":1,"z":-1,"y":7},{"x":1,"z":-1,"y":1},{"x":1,"z":1,"y":14},{"x":1,"z":1,"y":6}]);
    input["element_ids"] = json!(["a", "b", "c", "d", "e", "f", "g", "h"]);
    input.as_object_mut().unwrap().remove("serial_scope");
    let wire = execute(input);
    let white = &wire["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    // e² is represented exactly by the 2x2 factorial auxiliary, including the cross product.
    assert_eq!(white["raw_terms_count"], 6);
    assert_eq!(white["auxiliary_rank"], 4);
    assert_eq!(white["degrees_of_freedom"], 3);
    assert_eq!(white["auxiliary_residual_df"], 4);
    close(&white["statistic"], 8.);
    close(&white["p_value"], 0.04601170568923137);
}

#[test]
fn a_saturated_white_auxiliary_preserves_its_rank_and_reason_without_a_p_value() {
    let mut input = current();
    input["independent_variables"] = json!(["x", "z"]);
    input["rows"] = json!([{"x":0,"z":0,"y":1},{"x":1,"z":1,"y":3},{"x":2,"z":4,"y":2},{"x":3,"z":9,"y":5},{"x":4,"z":16,"y":4}]);
    input["element_ids"] = json!(["a", "b", "c", "d", "e"]);
    input.as_object_mut().unwrap().remove("serial_scope");
    let wire = execute(input);
    let white = &wire["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    assert_eq!(white["auxiliary_rank"], 5);
    assert_eq!(white["degrees_of_freedom"], 4);
    assert_eq!(white["auxiliary_residual_df"], 0);
    assert_eq!(white["execution_status"], "skipped");
    assert!(white["p_value"].is_null());
    assert!(white["unavailable_reason"].as_str().unwrap().contains("saturada"));
}

#[test]
fn global_and_individual_robust_comparisons_use_their_own_normative_grade_limits() {
    let mut input = current();
    input["rows"] = json!([{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}]);
    input["element_ids"] = json!(["a", "b", "c", "d", "e"]);
    input.as_object_mut().unwrap().remove("serial_scope");
    let wire = execute(input);
    let comparison = &wire["compliance"]["robust_comparison"];
    assert_eq!(comparison["model_status"], "agreement");
    close(&comparison["model"]["classical_p_value"], 0.124027062657555);
    close(&comparison["model"]["robust_p_value"], 0.257051084412134);
    assert!(comparison["model"]["classical_grade"].is_null());
    assert!(comparison["model"]["robust_grade"].is_null());
    assert_eq!(comparison["items"][0]["classical_grade"], "II");
    assert_eq!(comparison["items"][0]["robust_grade"], "I");
    assert_eq!(comparison["items"][0]["status"], "divergence");
    assert_eq!(comparison["status"], "divergence");
}

#[test]
fn frozen_diagnostics_cannot_lose_the_leaf_or_promote_a_candidate_to_qualified_inference() {
    let baseline = execute(current());
    assert!(RecognizedResult::decode(Method::Regression, baseline.clone()).is_ok());
    let mut missing = baseline.clone();
    missing.as_object_mut().unwrap().remove("diagnostics_contract");
    assert!(RecognizedResult::decode(Method::Regression, missing).is_err());
    let mut forged = baseline.clone();
    forged["diagnostics_contract"]["sha256"] = json!("a".repeat(64));
    assert!(RecognizedResult::decode(Method::Regression, forged).is_err());
    let mut promoted = baseline.clone();
    promoted["diagnostics"]["autocorrelation"]["execution_status"] = json!("completed");
    promoted["diagnostics"]["autocorrelation"]["p_value"] = json!(0.09353251268909311);
    assert!(RecognizedResult::decode(Method::Regression, promoted).is_err());
    let bg = "/diagnostics/autocorrelation/details/tests/breusch_godfrey";
    let tamper = |field: &str, value: Value| {
        let mut forged = baseline.clone();
        *forged.pointer_mut(bg).unwrap().get_mut(field).unwrap() = value;
        RecognizedResult::decode(Method::Regression, forged).is_err()
    };
    assert!(tamper("conditional_hypothesis_result", json!("rejected")), "decision vs alpha");
    assert!(tamper("p_value", json!(1.5)), "p outside [0, 1]");
    assert!(tamper("qualification", json!("not_established_by_declaration")));
    let mut dw = baseline.clone();
    dw["diagnostics"]["autocorrelation"]["details"]["tests"]["durbin_watson"]["p_value"] =
        json!(0.2);
    assert!(RecognizedResult::decode(Method::Regression, dw).is_err(), "DW stays descriptive");
    let mut out = baseline;
    out["diagnostics"]["autocorrelation"]["details"]["serial_scope"]["status"] =
        json!("out_of_scope");
    assert!(RecognizedResult::decode(Method::Regression, out).is_err(), "p only when admitted");
}

#[test]
fn residual_graphs_publish_the_regressor_scale_and_preserve_ids_under_joint_permutation() {
    let input = current();
    let baseline = execute(input.clone());
    let graph =
        &baseline["diagnostics"]["autocorrelation"]["details"]["regressor_ordered_residuals"]["x"];
    assert_eq!(graph["transformation"], "identity");
    assert_eq!(graph["points"][0]["element_id"], "a");
    close(&graph["points"][0]["x"], 0.);
    close(&graph["points"][0]["residual"], 1.);
    let mut permuted = input;
    permuted["rows"].as_array_mut().unwrap().reverse();
    permuted["element_ids"].as_array_mut().unwrap().reverse();
    let revised = execute(permuted);
    let revised_auto = &revised["diagnostics"]["autocorrelation"];
    close(&revised_auto["details"]["tests"]["durbin_watson"]["statistic"], 2.5);
    close(&revised_auto["details"]["tests"]["breusch_godfrey"]["statistic"], 2.8125);
    assert_eq!(
        revised_auto["details"]["tests"]["durbin_watson"]["ordered_element_ids"],
        json!(["a", "b", "c", "d", "e", "f"])
    );
    assert_eq!(
        revised_auto["details"]["regressor_ordered_residuals"]["x"]["points"][0]["element_id"],
        "a"
    );
}

#[test]
fn inadmissible_serial_scopes_never_receive_a_bg_statistic_or_p_value() {
    for case in ["undeclared", "tie", "irregular", "lagged", "unsupported", "few", "perfect"] {
        let mut input = current();
        match case {
            "undeclared" => {
                input.as_object_mut().unwrap().remove("serial_scope");
            }
            // n = 4 leaves the auxiliary [1, x, z, lag e] without residual degrees of freedom.
            "few" => {
                input["independent_variables"] = json!(["x", "z"]);
                input["rows"] = json!([{"x":0,"z":1,"y":2},{"x":1,"z":0,"y":3},{"x":2,"z":2,"y":7},{"x":3,"z":1,"y":6}]);
                input["element_ids"] = json!(["a", "b", "c", "d"]);
                input["serial_scope"]["positions"] = json!({"a":0,"b":1,"c":2,"d":3});
            }
            // Zero residual variance: nothing to test, never a p-value of zero.
            "perfect" => {
                for (i, row) in input["rows"].as_array_mut().unwrap().iter_mut().enumerate() {
                    row["y"] = json!(1 + 2 * i);
                }
            }
            "tie" => input["serial_scope"]["positions"]["b"] = json!(0),
            "irregular" => input["serial_scope"]["positions"]["d"] = json!(3.25),
            "lagged" => input["serial_scope"]["containsLaggedDependent"] = json!(true),
            _ => {
                input["serial_scope"].as_object_mut().unwrap().remove("assumptions");
            }
        }
        let wire = execute(input);
        let auto = &wire["diagnostics"]["autocorrelation"];
        let bg = &auto["details"]["tests"]["breusch_godfrey"];
        assert!(bg["p_value"].is_null(), "{case}");
        assert_eq!(bg["inferential_execution_status"], "skipped", "{case}");
        assert!(bg["conditional_hypothesis_result"].is_null(), "{case}");
        assert!(RecognizedResult::decode(Method::Regression, wire.clone()).is_ok(), "{case}");
        assert!(bg["statistic"].is_null(), "{case}");
        assert!(
            bg["unavailable_reason"].as_str().is_some_and(|reason| !reason.is_empty()),
            "{case}"
        );
        assert!(auto["p_value"].is_null(), "{case}");
        assert_eq!(auto["execution_status"], "skipped", "{case}");
    }
}

#[test]
fn zero_sse_and_constant_squared_residuals_keep_unavailable_diagnostics_distinct_from_zero() {
    let mut zero = current();
    for (i, row) in zero["rows"].as_array_mut().unwrap().iter_mut().enumerate() {
        row["y"] = json!(1 + 2 * i);
    }
    let zero = execute(zero);
    assert!(
        zero["diagnostics"]["autocorrelation"]["details"]["tests"]["durbin_watson"]["statistic"]
            .is_null()
    );
    assert!(
        zero["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"]["p_value"].is_null()
    );
    let mut constant = current();
    constant["rows"] = json!([{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":8}]);
    constant["element_ids"] = json!(["a", "b", "c", "d"]);
    constant.as_object_mut().unwrap().remove("serial_scope");
    let constant = execute(constant);
    let white = &constant["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    assert!(white["statistic"].is_null());
    assert!(white["p_value"].is_null());
    assert!(white["unavailable_reason"].as_str().unwrap().contains("resíduos quadrados"));
}

#[test]
fn sealed_policy_changes_serial_alpha_screening_and_robust_reference() {
    let input = current();
    let baseline = execute(input.clone());
    let mut policy = aimob_engine::linear::policy::reference_document();
    policy["policyId"] = json!("diagnostics-case-policy");
    policy["classification"] = json!("custom");
    policy["label"] = json!("Política sintética — não normativa");
    policy["thresholds"]["diagnosticSignificanceLevel"]["value"] = json!(0.2);
    policy["thresholds"]["serialSignificanceLevel"]["value"] = json!(0.1);
    policy["thresholds"]["autocorrelationScreening"]["noAlertMinimum"] = json!(2.6);
    policy["thresholds"]["autocorrelationScreening"]["noAlertMaximum"] = json!(2.7);
    policy["thresholds"]["robustInferenceReference"]["referenceCovarianceType"] = json!("HC1");
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(aimob_engine::assurance::canonical_hash(&policy).unwrap());
    let mut revised = input;
    revised["policy_document"] = policy.clone();
    let revised = execute(revised);
    let tests = &revised["diagnostics"]["autocorrelation"]["details"]["tests"];
    close(&tests["breusch_godfrey"]["p_value"], 0.09353251268909311);
    assert_eq!(tests["breusch_godfrey"]["conditional_hypothesis_result"], "rejected");
    assert_eq!(tests["durbin_watson"]["screening_status"], "alert");
    assert_eq!(
        revised["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"]["conditional_hypothesis_result"],
        "rejected"
    );
    assert_eq!(revised["compliance"]["robust_comparison"]["estimator"], "HC1");
    assert!(revised["diagnostics"]["autocorrelation"]["p_value"].is_null());
    assert_eq!(revised["policy"]["policyHash"], policy["policyHash"]);
    assert_ne!(revised["input_hash"], baseline["input_hash"]);
}

#[test]
fn historical_inference_without_the_diagnostics_leaf_keeps_the_old_producer_and_absence() {
    let mut input = current();
    input.as_object_mut().unwrap().remove("diagnostics_contract");
    let wire = execute(input);
    assert_eq!(wire["engine_version"], "2.8.0");
    assert!(wire.get("diagnostics_contract").is_none());
    assert!(wire["diagnostics"]["autocorrelation"]["details"].get("tests").is_none());
    assert!(wire["robust_inference"]["estimators"]["HC3"].get("jointTest").is_none());
}

#[test]
fn white_handles_general_polynomial_dependencies_and_preserves_the_span_under_units() {
    let mut input = current();
    input["independent_variables"] = json!(["x", "z"]);
    input["rows"] = json!([{"x":-3,"z":9,"y":0.5},{"x":-2,"z":4,"y":4},{"x":-1,"z":1,"y":-1.5},{"x":0,"z":0,"y":3},{"x":1,"z":1,"y":8.5},{"x":2,"z":4,"y":6},{"x":3,"z":9,"y":14.5}]);
    input["element_ids"] = json!(["a", "b", "c", "d", "e", "f", "g"]);
    input.as_object_mut().unwrap().remove("serial_scope");
    let original = execute(input.clone());
    let white = &original["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    assert_eq!(white["auxiliary_rank"], 5); // Span 1,x,x²,x³,x⁴, not all six raw columns.
    assert_eq!(white["degrees_of_freedom"], 4);
    for row in input["rows"].as_array_mut().unwrap() {
        row["x"] = json!(row["x"].as_f64().unwrap() * 1e6);
        row["z"] = json!(row["z"].as_f64().unwrap() * 1e-3);
    }
    let revised = execute(input);
    let revised = &revised["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    assert_eq!(revised["auxiliary_rank"], 5);
    close(&revised["statistic"], white["statistic"].as_f64().unwrap());
    close(&revised["p_value"], white["p_value"].as_f64().unwrap());
}

#[test]
fn the_declared_white_computational_limit_has_an_explicit_unavailability() {
    let mut input = current();
    let variables: Vec<_> = (1..=23).map(|i| format!("x{i}")).collect();
    let walsh = |row: usize, column: usize| {
        if (row & column).count_ones().is_multiple_of(2) { 1. } else { -1. }
    };
    let rows: Vec<_> = (0..32)
        .map(|row| {
            let mut values = serde_json::Map::new();
            for (column, key) in variables.iter().enumerate() {
                values.insert(key.clone(), json!(walsh(row, column + 1)));
            }
            values.insert("y".into(), json!(10. + walsh(row, 1) + 0.2 * walsh(row, 24)));
            Value::Object(values)
        })
        .collect();
    input["rows"] = json!(rows);
    input["independent_variables"] = json!(variables);
    input["element_ids"] = json!((0..32).map(|i| format!("E{i}")).collect::<Vec<_>>());
    input.as_object_mut().unwrap().remove("serial_scope");
    let result = execute(input);
    let white = &result["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    assert_eq!(white["raw_terms_count"], 300);
    assert_eq!(white["maximum_raw_terms"], 256);
    assert_eq!(white["execution_status"], "skipped");
    assert!(white["p_value"].is_null());
    assert!(white["unavailable_reason"].as_str().unwrap().contains("Limite computacional"));
}

#[test]
fn a_lag_in_the_model_span_does_not_silently_reduce_the_bg_hypothesis() {
    let mut input = current();
    input["rows"] = json!([{"x":0,"y":4},{"x":1,"y":5},{"x":0,"y":2},{"x":-1,"y":1},{"x":0,"y":3},{"x":0,"y":3}]);
    let result = execute(input);
    let tests = &result["diagnostics"]["autocorrelation"]["details"]["tests"];
    // e=[1,0,-1,0,0,0], lag(e) is exactly x; q=1 is unavailable, never dropped.
    close(&tests["durbin_watson"]["statistic"], 1.5);
    assert_eq!(tests["durbin_watson"]["screening_status"], "no_alert");
    let bg = &tests["breusch_godfrey"];
    assert_eq!(bg["degrees_of_freedom"], 1);
    assert_eq!(bg["expected_auxiliary_rank"], 3);
    assert!(bg["statistic"].is_null());
    assert!(bg["p_value"].is_null());
    assert!(bg["unavailable_reason"].as_str().unwrap().contains("singular"));
}

#[test]
fn a_reserved_parameter_label_cannot_hide_an_explanatory_restriction_in_the_new_leaf() {
    let mut input = current();
    input["independent_variables"] = json!(["intercept"]);
    for row in input["rows"].as_array_mut().unwrap() {
        let value = row.as_object_mut().unwrap().remove("x").unwrap();
        row["intercept"] = value;
    }
    assert!(Command::decode(Method::Regression, input.clone()).is_err());
    input.as_object_mut().unwrap().remove("diagnostics_contract");
    assert!(Command::decode(Method::Regression, input).is_ok());
}

#[test]
fn the_preregistered_reserved_case_matches_independent_auxiliaries_after_the_code_checkpoint() {
    // Reserved before implementation; applied only after fc25b1c froze the candidate.
    let mut input = current();
    input["rows"] = json!([{"x":0,"y":4},{"x":1,"y":3},{"x":2,"y":8},{"x":3,"y":9},{"x":4,"y":11},{"x":5,"y":14},{"x":6,"y":13},{"x":7,"y":18}]);
    input["element_ids"] = json!(["a", "b", "c", "d", "e", "f", "g", "h"]);
    input["serial_scope"]["positions"]["g"] = json!(6);
    input["serial_scope"]["positions"]["h"] = json!(7);
    let wire = execute(input);
    let serial = &wire["diagnostics"]["autocorrelation"]["details"]["tests"];
    close(&serial["durbin_watson"]["statistic"], 3.1666666666666665);
    close(&serial["breusch_godfrey"]["statistic"], 4.105383734249714);
    close(&serial["breusch_godfrey"]["p_value"], 0.042746889870117856);
    assert_eq!(serial["breusch_godfrey"]["conditional_hypothesis_result"], "rejected");
    assert_eq!(serial["breusch_godfrey"]["classification"], "inferential");
    let white = &wire["diagnostics"]["homoscedasticity"]["details"]["tests"]["white"];
    close(&white["statistic"], 0.6772486772486772);
    close(&white["p_value"], 0.7127501515057321);
    assert_eq!(white["conditional_hypothesis_result"], "not_rejected");
}
