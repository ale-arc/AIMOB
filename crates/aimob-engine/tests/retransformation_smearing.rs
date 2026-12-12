//! Smearing de Duan (`y-retransformation/1.1.0`) contra formas fechadas derivadas fora do motor.
use aimob_engine::{
    linear::{
        diagnostics, inference_scope, least_squares, retransformation as rt, review_requirements,
    },
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};

const VARIANCE: &str = "Variância constante dos erros assumida no caso sintético.";

fn cases() -> Vec<Value> {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../test/fixtures/y-retransformation-smearing-v1.json"
    ))
    .unwrap();
    corpus["cases"].as_array().unwrap().clone()
}
fn case(id: &str) -> Value {
    cases().into_iter().find(|case| case["id"] == id).unwrap()
}
fn request(scale: &str, rows: &Value, method: &str) -> Value {
    let mut wire = json!({
        "rows": rows, "dependent_variable": "y", "dependent_transformation": scale,
        "independent_variables": ["x"],
        "projections": [{"subject_property_id": "s", "designation": "Ponto", "values": {"x": 0.0}}],
        "retransformation_contract": rt::contract(), "retransformation_method": method,
        "numerical_contract": least_squares::numerical_contract(),
        "inference_contract": inference_scope::contract(),
        "diagnostics_contract": diagnostics::contract(),
        "review_contract": review_requirements::contract(),
    });
    match method {
        "smearing" => {
            wire["retransformation_assumptions"] =
                json!({"constantVarianceJustification": VARIANCE});
        }
        "lognormal_mean" => {
            wire["retransformation_assumptions"] = json!({
                "normalErrorJustification": "Normalidade dos erros assumida no caso sintético.",
                "constantVarianceJustification": VARIANCE});
        }
        _ => {}
    }
    wire
}
fn of(case: &Value, method: &str) -> Value {
    request(case["scale"].as_str().unwrap(), &case["rows"], method)
}
fn refusal(wire: Value) -> String {
    match Command::decode(Method::Regression, wire) {
        Err(error) => error.to_string(),
        Ok(command) => match command.execute() {
            Err(error) => error.to_string(),
            Ok(_) => panic!("esperava recusa"),
        },
    }
}
fn execute(wire: Value) -> Value {
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert!(RecognizedResult::decode(Method::Regression, result.clone()).is_ok());
    result
}
fn point(result: &Value) -> f64 {
    result["projections"][0]["point_estimate"].as_f64().unwrap()
}
fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1e-7 * expected.abs(), "{actual} vs {expected}");
}

#[test]
fn the_point_matches_the_closed_form_in_every_scale_and_branch() {
    let cases = cases();
    for scale in ["log", "log10", "inverse", "square", "sqrt", "inverse_square", "inverse_sqrt"] {
        assert!(cases.iter().any(|case| case["scale"] == scale), "sem caso dourado em {scale}");
    }
    for case in &cases {
        let result = execute(of(case, "smearing"));
        close(point(&result), case["expected"]["smearing"].as_f64().unwrap());
        assert_eq!(result["retransformation_method"], "smearing");
        assert_eq!(result["retransformation_contract"]["version"], "1.1.0");
    }
}

#[test]
fn small_symmetric_residuals_agree_with_the_lognormal_mean_and_skewed_ones_do_not() {
    for (id, agrees) in [("log-small-symmetric", true), ("log-skewed", false)] {
        let case = case(id);
        let smearing = point(&execute(of(&case, "smearing")));
        let lognormal = point(&execute(of(&case, "lognormal_mean")));
        close(smearing, case["expected"]["smearing"].as_f64().unwrap());
        close(lognormal, case["expected"]["lognormalMean"].as_f64().unwrap());
        let difference = (smearing / lognormal - 1.).abs();
        assert_eq!(difference < 1e-3, agrees, "{id}: {smearing} vs {lognormal}");
        assert!(agrees || difference > 0.05, "{id}: {smearing} vs {lognormal}");
    }
}

#[test]
fn the_confidence_interval_is_unavailable_and_the_prediction_interval_is_the_plain_inverse() {
    for case in cases() {
        let smearing = execute(of(&case, "smearing"));
        let inverse = execute(of(&case, "inverse_function"));
        let projection = &smearing["projections"][0];
        assert!(projection["confidence_interval"].is_null());
        assert!(
            projection["interval_unavailable_reason"].as_str().unwrap().contains("smearing"),
            "{projection}"
        );
        assert_eq!(
            projection["prediction_interval"],
            inverse["projections"][0]["prediction_interval"]
        );
        assert_ne!(smearing["input_hash"], inverse["input_hash"]);
    }
    // Um IC clássico colado depois no resultado não é reconhecido.
    let mut forged = execute(of(&case("log-symmetric"), "smearing"));
    forged["projections"][0]["confidence_interval"] = json!({"low": 1.0, "high": 2.0});
    assert!(RecognizedResult::decode(Method::Regression, forged).is_err());
}

#[test]
fn a_point_outside_the_inverse_domain_is_refused_naming_the_element() {
    // μ̂ = 10 − 17·0,5 = 1,5 é admissível na inversa simples; com e = −2 o ponto seria −0,5.
    let mut root = of(&case("sqrt"), "smearing");
    root["element_ids"] = json!(["a", "b", "c", "d", "e", "f", "g", "h"]);
    root["projections"][0]["values"]["x"] = json!(-17.0);
    let reason = refusal(root);
    for expected in [
        "Avaliando Ponto: ",
        "elemento a ",
        "μ̂ = 1,500000",
        "-0,500000",
        "nenhum resíduo é descartado",
        "raiz",
    ] {
        assert!(reason.contains(expected), "{reason}");
    }
    let mut simple = of(&case("sqrt"), "inverse_function");
    simple["projections"][0]["values"]["x"] = json!(-17.0);
    close(point(&execute(simple)), 2.25);
    // 1/Y: μ̂ = 3/8 − 20/64 = 1/16 e e = −1/8 cruzam o polo em zero.
    let mut pole = of(&case("inverse"), "smearing");
    pole["projections"][0]["values"]["x"] = json!(-20.0);
    assert!(refusal(pole).contains("mesmo lado de zero"));
    // O ponto também pode ser o valor ajustado de um elemento: μ̂ = 1 em x = −1 com e = −3 de x = 1.
    let rows: Vec<Value> = [(-1., 1., 0.5), (1., 5., 3.)]
        .iter()
        .flat_map(|(x, fit, c): &(f64, f64, f64)| {
            [-c, *c, -c, *c].map(|e| json!({"x": x, "y": (fit + e).powi(2)}))
        })
        .collect();
    let reason = refusal(request("sqrt", &json!(rows), "smearing"));
    assert!(reason.contains("Valor ajustado do elemento #1: "), "{reason}");
    // Amostra de sinal misto não fixa o lado do polo.
    let mut mixed = of(&case("inverse"), "smearing");
    mixed["rows"][0]["y"] = json!(-4.0);
    assert!(refusal(mixed).contains("sinal único"));
}

#[test]
fn only_the_constant_variance_is_declared() {
    let root = case("sqrt");
    let mut missing = of(&root, "smearing");
    missing.as_object_mut().unwrap().remove("retransformation_assumptions");
    assert!(refusal(missing).contains("variância constante"));
    for (text, accepted) in [
        ("curta    !", false),
        ("dez letras!", true),
        (&"a".repeat(4000), true),
        (&"a".repeat(4001), false),
    ] {
        let mut wire = of(&root, "smearing");
        wire["retransformation_assumptions"]["constantVarianceJustification"] = json!(text);
        assert_eq!(Command::decode(Method::Regression, wire).is_ok(), accepted, "{}", text.len());
    }
    let mut normal = of(&root, "smearing");
    normal["retransformation_assumptions"]["normalErrorJustification"] =
        json!("Normalidade declarada sem necessidade.");
    assert!(refusal(normal).contains("não supõe normalidade"));
    // A média lognormal continua exigindo as duas.
    let mut lognormal = of(&case("log-symmetric"), "lognormal_mean");
    lognormal["retransformation_assumptions"]
        .as_object_mut()
        .unwrap()
        .remove("normalErrorJustification");
    assert!(refusal(lognormal).contains("normalidade e variância constante"));
    let direct = json!((0..8).map(|i| json!({"x": i, "y": 10 + i * i})).collect::<Vec<_>>());
    assert!(refusal(request("identity", &direct, "smearing")).contains("Y transformada"));
}

#[test]
fn the_memory_states_estimand_formula_assumption_and_limitations() {
    let result = execute(of(&case("sqrt"), "smearing"));
    let details = &result["retransformation_details"];
    assert_eq!(details["estimand"], "Média condicional de Y por smearing de Duan.");
    assert!(details["formula"].as_str().unwrap().starts_with("(1/n) Σ g⁻¹(μ̂ + eᵢ)"));
    let memory = details["memory"].as_array().unwrap();
    let line = |label: &str| memory.iter().find(|line| line["label"] == label);
    assert_eq!(line("Método de retransformação").unwrap()["text"], "Smearing de Duan");
    assert_eq!(line("Pressuposto de variância constante").unwrap()["text"], VARIANCE);
    assert!(line("Pressuposto de normalidade").is_none());
    let limitations = line("Limitações").unwrap()["text"].as_str().unwrap();
    assert!(limitations.contains("correção heterocedástica da média não está implementada"));
    assert!(details["assumptions"].get("normalErrorJustification").is_none());
}

#[test]
fn equation_and_elasticity_describe_the_smeared_estimate() {
    let mut wire = of(&case("sqrt"), "smearing");
    wire["projections"][0]["values"]["x"] = json!(2.0);
    let result = execute(wire);
    // Y = μ² + c², μ = 10 + x/2: em x = 2, Y = 125 e ε = 2μ·β·x/Y = 22/125.
    close(point(&result), 125.);
    let behavior = &result["model_behavior"];
    let equation = behavior["estimating_function"]["dependent_scale"].as_str().unwrap();
    assert!(equation.starts_with("y = (1/n)·Σ (") && equation.ends_with(" + eᵢ)²"), "{equation}");
    let reading = &behavior["elasticity"]["points"][0];
    close(reading["estimate"].as_f64().unwrap(), 125.);
    close(reading["elasticities"]["x"]["value"].as_f64().unwrap(), 22. / 125.);
}

/// Resíduos ±grande e ±pequeno em log, com média zero em cada x: soma zero contra 1 e x.
fn spread(amplitudes: [(f64, f64); 3]) -> Value {
    let rows: Vec<Value> = amplitudes
        .iter()
        .flat_map(|&(x, c)| {
            [-c, c, -c, c].map(|e| json!({"x": x, "y": (100_f64.ln() + 0.2 * x + e).exp()}))
        })
        .collect();
    json!(rows)
}

#[test]
fn heteroscedasticity_by_either_test_is_the_pending_of_both_mean_estimators() {
    // e² linear em x: Breusch-Pagan rejeita. e² só em x²: LM de White = n = 12 e o de BP é zero.
    let linear = spread([(-1., 0.1), (0., 0.1 * 2.5_f64.sqrt()), (1., 0.2)]);
    let quadratic = spread([(-1., 0.2), (0., 0.1), (1., 0.2)]);
    for (rows, tests) in [(&linear, "Breusch-Pagan"), (&quadratic, "White rejeita")] {
        for method in ["smearing", "lognormal_mean"] {
            let result = execute(request("log", rows, method));
            let details = &result["retransformation_details"];
            let pending = &details["pending"];
            assert_eq!(pending["key"], "run.retransformation", "{method} {tests}");
            assert_eq!(pending["status"], "manual");
            assert_eq!(pending["evidence"], json!(["diagnostic:retransformation:heteroscedastic"]));
            let reason = pending["reason"].as_str().unwrap();
            assert!(reason.contains(tests), "{reason}");
            assert_eq!(details["qualification_status"], "requires_review");
            assert!(
                details["memory"].as_array().unwrap().iter().any(|line| line["text"] == reason)
            );
            assert_eq!(result["projections"][0]["retransformation_details"], *details);
            // A revisão da homocedasticidade continua obrigatória antes da adoção.
            let family = &result["review_requirements"]["families"][1];
            assert_eq!(family["key"], "homoscedasticity");
            assert_eq!(family["required"], true);
        }
        let inverse = execute(request("log", rows, "inverse_function"));
        assert!(inverse["retransformation_details"].get("pending").is_none());
        // Sob a 1.0.0 a média lognormal não publicava a pendência, e continua sem publicar.
        let mut historical = request("log", rows, "lognormal_mean");
        historical["retransformation_contract"] = json!(rt::historical_contract());
        assert!(execute(historical)["retransformation_details"].get("pending").is_none());
    }
    let steady = execute(of(&case("log-symmetric"), "smearing"));
    assert!(steady["retransformation_details"].get("pending").is_none());
}

#[test]
fn the_smearing_exists_only_in_the_current_contract() {
    let mut wire = of(&case("log-symmetric"), "smearing");
    wire["retransformation_contract"] = json!(rt::historical_contract());
    assert!(refusal(wire).contains("não implementa"));
    let mut result = execute(of(&case("log-symmetric"), "smearing"));
    result["retransformation_contract"] = json!(rt::historical_contract());
    assert!(RecognizedResult::decode(Method::Regression, result).is_err());
    // Os dois selos que packages/contracts aceita.
    assert_eq!(
        rt::historical_contract().sha256,
        "98a9d99336fd9dc8523039d80dedae753b3ffa227fe7a6dde2b5ea29ee9b517f"
    );
    let protocol: Value =
        serde_json::from_str(include_str!("../../../protocols/y-retransformation/1.1.0.json"))
            .unwrap();
    assert_eq!(protocol["version"], rt::contract().version);
    let unimplemented = protocol["unimplemented"].as_array().unwrap();
    assert!(!unimplemented.contains(&json!("smearing")));
    assert!(unimplemented.contains(&json!("heteroscedastic_mean_correction")));
}
