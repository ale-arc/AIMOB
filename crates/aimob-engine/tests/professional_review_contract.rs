//! I4 offline-first: review requirements by relevance are frozen in the result and cannot be
//! dropped or rewritten; a professional act never qualifies a statistical family.

use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};

fn request() -> Value {
    json!({"rows":[{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":5},{"x":3,"y":7},{"x":4,"y":8},{"x":5,"y":12}],"element_ids":["a","b","c","d","e","f"],"dependent_variable":"y","independent_variables":["x"],
      "inference_contract":aimob_engine::linear::inference_scope::contract(),"diagnostics_contract":aimob_engine::linear::diagnostics::contract(),"numerical_contract":aimob_engine::linear::least_squares::numerical_contract()})
}

#[test]
fn a_current_result_cannot_lose_or_rewrite_its_frozen_requirements() {
    let mut wire = request();
    wire["review_contract"] = json!(aimob_engine::linear::review_requirements::contract());
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let mut stripped = result.clone();
    stripped.as_object_mut().unwrap().remove("review_requirements");
    assert!(aimob_engine::methods::RecognizedResult::decode(Method::Regression, stripped).is_err());
    let mut adulterated = result;
    adulterated["review_requirements"]["families"][0]["required"] = json!(false);
    assert!(
        aimob_engine::methods::RecognizedResult::decode(Method::Regression, adulterated).is_err()
    );
}

#[test]
fn the_qualified_bg_signal_is_qualified_only_with_its_p_value_and_history_keeps_the_candidate() {
    let signal = |diagnostics: Value, serial: bool| {
        let mut wire = request();
        wire["review_contract"] = json!(aimob_engine::linear::review_requirements::contract());
        wire["diagnostics_contract"] = diagnostics;
        if serial {
            wire["serial_scope"] = json!({"sequence":"Sequência sintética pré-especificada","orderingKey":"tempo","positions":{"a":0,"b":1,"c":2,"d":3,"e":4,"f":5},"containsLaggedDependent":false,
              "assumptions":{"normalErrorJustification":"Hipótese normal condicionada no caso.","constantVarianceJustification":"Variância constante condicionada no caso.","independentErrorJustification":"Independência condicionada pelo desenho do caso."}});
        }
        let result =
            Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
        assert!(
            aimob_engine::methods::RecognizedResult::decode(Method::Regression, result.clone())
                .is_ok()
        );
        let family = &result["review_requirements"]["families"][3];
        assert_eq!(family["key"], "autocorrelation");
        assert_eq!(family["evidenceRefs"][0]["qualificationStatus"], "not_established");
        family["signals"][1].clone()
    };
    let current = json!(aimob_engine::linear::diagnostics::contract());
    let qualified = signal(current.clone(), true);
    assert_eq!(qualified["key"], "breusch_godfrey_lm1");
    assert_eq!(qualified["classification"], "conditional_hypothesis");
    assert_eq!(qualified["status"], "not_rejected");
    assert_eq!(qualified["evidenceRefs"][0]["inferentialStatus"], "qualified");
    assert_eq!(qualified["evidenceRefs"][0]["qualificationStatus"], "qualified");
    let outside = signal(current, false);
    assert_eq!(outside["key"], "breusch_godfrey_lm1");
    assert_eq!(outside["status"], "unavailable");
    assert_eq!(outside["evidenceRefs"][0]["inferentialStatus"], "unqualified");
    assert_eq!(outside["evidenceRefs"][0]["qualificationStatus"], "not_established");
    let historical = signal(json!(aimob_engine::linear::diagnostics::historical_contract()), true);
    assert_eq!(historical["key"], "breusch_godfrey_candidate");
    assert_eq!(historical["classification"], "candidate_mathematical");
    assert_eq!(historical["evidenceRefs"][0]["qualificationStatus"], "not_established");
}

#[test]
fn complementary_signals_explain_white_absence_and_conditional_discordance_without_qualification() {
    let mut wire = request();
    wire["review_contract"] = json!(aimob_engine::linear::review_requirements::contract());
    // Independent reference: beta=[50,10,5], residual=[2,-2,-1,1]. e²=4-3*z.
    // Koenker LM=4, df=2, p=exp(-2); White rank=n=4 has no residual df.
    wire["rows"] = json!([{"x":0,"z":0,"y":52},{"x":1,"z":0,"y":58},{"x":2,"z":1,"y":74},{"x":4,"z":1,"y":96}]);
    wire["independent_variables"] = json!(["x", "z"]);
    wire["element_ids"] = json!(["a", "b", "c", "d"]);
    let result =
        Command::decode(Method::Regression, wire.clone()).unwrap().execute().unwrap().into_wire();
    let homogeneity = &result["review_requirements"]["families"][1];
    let signals = homogeneity["signals"].as_array().unwrap();
    assert_eq!(
        signals.iter().find(|signal| signal["key"] == "white").unwrap()["status"],
        "unavailable"
    );
    assert_eq!(
        signals.iter().find(|signal| signal["key"] == "koenker").unwrap()["status"],
        "not_rejected"
    );
    assert_eq!(homogeneity["relevance"], "normative_requirement");
    // Symmetric residuals [3,4,-7,-7,4,3] at x=[-sqrt40,-sqrt33,0,0,sqrt33,sqrt40].
    // beta=[50,10], e²=49-x². BP LM=0,p=1; White LM=6,df=2,p=exp(-3)<.05.
    let xs = [-40f64.sqrt(), -33f64.sqrt(), 0., 0., 33f64.sqrt(), 40f64.sqrt()];
    let residuals = [3., 4., -7., -7., 4., 3.];
    wire["rows"] = json!(
        xs.iter().zip(residuals).map(|(x, e)| json!({"x":x,"y":50.+10.*x+e})).collect::<Vec<_>>()
    );
    wire["independent_variables"] = json!(["x"]);
    wire["element_ids"] = json!(["a", "b", "c", "d", "e", "f"]);
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let family = &result["review_requirements"]["families"][1];
    assert!(family["reason"].as_str().unwrap().contains("discordância"));
    let signals = family["signals"].as_array().unwrap();
    let discordance =
        signals.iter().find(|signal| signal["key"] == "koenker_white_discordance").unwrap();
    assert_eq!(discordance["status"], "discordance");
    assert_eq!(discordance["classification"], "conditional_comparison");
    assert!(
        discordance["evidenceRefs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|reference| reference["qualificationStatus"] == "not_established")
    );
}

#[test]
fn an_unknown_review_regime_is_refused_before_calculation() {
    let mut wire = request();
    wire["review_contract"] = json!({"version":"1.0.0","sha256":"adulterado"});
    assert!(Command::decode(Method::Regression, wire).is_err());
}

#[test]
fn frozen_requirements_preserve_normative_review_without_turning_white_absence_into_an_extra_obligation()
 {
    let mut wire = request();
    // Adding 8*x leaves the residual covariance unchanged and separates both tests from the III limits.
    wire["rows"] = json!([{ "x":0,"y":2},{"x":1,"y":10},{"x":2,"y":21},{"x":3,"y":31},{"x":4,"y":40},{"x":5,"y":52}]);
    wire["review_contract"] = json!(aimob_engine::linear::review_requirements::contract());
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["engine_version"], "2.11.0");
    let requirements = &result["review_requirements"];
    assert_eq!(requirements["contract"], result["review_contract"]);
    let families = requirements["families"].as_array().unwrap();
    let homogeneity = families.iter().find(|family| family["key"] == "homoscedasticity").unwrap();
    assert_eq!(homogeneity["required"], true);
    assert_eq!(homogeneity["relevance"], "normative_requirement");
    assert!(!families.iter().any(|family| family["key"] == "white"));
    let robust = families.iter().find(|family| family["key"] == "robust_comparison").unwrap();
    assert_eq!(robust["required"], false);
    assert_eq!(robust["relevance"], "optional_complement");
    assert_eq!(homogeneity["allowedProcedures"], json!(["graphical", "manual"]));
    assert!(requirements["requirementsHash"].as_str().is_some_and(|hash| hash.len() == 64));
}
