//! I4 offline-first: review requirements by relevance are frozen in the result and cannot be
//! dropped or rewritten; a professional act never qualifies a statistical family.

use aimob_engine::canonical::canonical_hash;
use aimob_engine::linear::review_requirements;
use aimob_engine::methods::{Command, Method, RecognizedResult};
use serde_json::{Value, json};

fn request() -> Value {
    json!({"rows":[{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":5},{"x":3,"y":7},{"x":4,"y":8},{"x":5,"y":12}],"element_ids":["a","b","c","d","e","f"],"dependent_variable":"y","independent_variables":["x"],
      "inference_contract":aimob_engine::linear::inference_scope::contract(),"diagnostics_contract":aimob_engine::linear::diagnostics::contract(),"numerical_contract":aimob_engine::linear::least_squares::numerical_contract()})
}

fn serial_scope() -> Value {
    json!({"sequence":"Sequência sintética pré-especificada","orderingKey":"tempo","positions":{"a":0,"b":1,"c":2,"d":3,"e":4,"f":5},"containsLaggedDependent":false,
      "assumptions":{"normalErrorJustification":"Hipótese normal condicionada no caso.","constantVarianceJustification":"Variância constante condicionada no caso.","independentErrorJustification":"Independência condicionada pelo desenho do caso."}})
}

/// Result under the given review contract, with the BG LM(1) qualified only when `serial`.
fn reviewed(contract: review_requirements::Contract, serial: bool) -> Value {
    let mut wire = request();
    wire["review_contract"] = json!(contract);
    if serial {
        wire["serial_scope"] = serial_scope();
    }
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let recognized =
        RecognizedResult::decode(Method::Regression, result.clone()).expect("reconhecido");
    assert_eq!(recognized.regression_review_requirements(), Some(&result["review_requirements"]));
    result
}

/// Rewrites the frozen requirements and seals them again: only the planted defect is left.
fn resealed(mut result: Value, change: impl FnOnce(&mut Value)) -> Value {
    let requirements = &mut result["review_requirements"];
    change(requirements);
    requirements.as_object_mut().unwrap().remove("requirementsHash");
    let hash = canonical_hash(requirements).unwrap();
    requirements["requirementsHash"] = json!(hash);
    result
}

#[test]
fn autocorrelation_admits_the_statistical_procedure_only_over_the_qualified_bg() {
    let result = reviewed(review_requirements::contract(), true);
    for family in result["review_requirements"]["families"].as_array().unwrap() {
        let serial = family["key"] == "autocorrelation";
        let procedures = if serial {
            json!(["graphical", "manual", "statistical"])
        } else {
            json!(["graphical", "manual"])
        };
        assert_eq!(family["allowedProcedures"], procedures, "{}", family["key"]);
        assert_eq!(family["evidenceRefs"].as_array().unwrap().len(), if serial { 2 } else { 1 });
    }
    let family = &result["review_requirements"]["families"][3];
    let (frozen, test) = (&family["evidenceRefs"][0], &family["evidenceRefs"][1]);
    // The family output stays not established; only the executed test carries the qualification.
    assert_eq!(frozen["id"], "autocorrelation:frozen_output");
    assert_eq!(frozen["qualificationStatus"], "not_established");
    assert_eq!(frozen["allowedProcedures"], json!(["graphical", "manual"]));
    assert_eq!(test["id"], "autocorrelation:breusch_godfrey_lm_1");
    assert_eq!(test["qualificationStatus"], "qualified");
    assert_eq!(test["inferentialStatus"], "qualified");
    assert_eq!(test["allowedProcedures"], json!(["statistical"]));
    assert_eq!(test["sha256"], family["signals"][1]["evidenceRefs"][0]["sha256"]);

    let outside = reviewed(review_requirements::contract(), false);
    let family = &outside["review_requirements"]["families"][3];
    assert_eq!(family["allowedProcedures"], json!(["graphical", "manual"]));
    assert_eq!(family["evidenceRefs"].as_array().unwrap().len(), 1);
}

#[test]
fn requirements_sealed_by_1_0_0_are_reproduced_without_the_statistical_procedure() {
    let historical = reviewed(review_requirements::historical_contract(), true);
    assert_eq!(historical["review_contract"]["version"], "1.0.0");
    // The versions differ only in what the current one adds to the autocorrelation family.
    let mut expected = reviewed(review_requirements::contract(), true);
    let requirements = &mut expected["review_requirements"];
    requirements["contract"] = historical["review_contract"].clone();
    requirements["families"][3]["allowedProcedures"].as_array_mut().unwrap().pop();
    requirements["families"][3]["evidenceRefs"].as_array_mut().unwrap().pop();
    let hash = historical["review_requirements"]["requirementsHash"].clone();
    requirements["requirementsHash"] = hash;
    assert_eq!(historical["review_requirements"], *requirements);
}

#[test]
fn a_statistical_procedure_without_the_contract_or_the_qualified_test_is_not_recognized() {
    let current = reviewed(review_requirements::contract(), true);
    let admitted = current["review_requirements"]["families"][3].clone();
    for result in [
        reviewed(review_requirements::historical_contract(), true),
        reviewed(review_requirements::contract(), false),
    ] {
        let intact = resealed(result.clone(), |_| {});
        assert_eq!(intact, result);
        let forged = resealed(result, |requirements| {
            for field in ["allowedProcedures", "evidenceRefs"] {
                requirements["families"][3][field] = admitted[field].clone();
            }
        });
        let error = RecognizedResult::decode(Method::Regression, forged).unwrap_err().to_string();
        assert!(error.contains("procedimento de revisão divergente"), "{error}");
    }
    // Dropping the admitted test is refused as well: the requirements are what the result carries.
    let dropped = resealed(current, |requirements| {
        requirements["families"][3]["evidenceRefs"].as_array_mut().unwrap().pop();
    });
    assert!(RecognizedResult::decode(Method::Regression, dropped).is_err());
}

#[test]
fn a_current_result_cannot_lose_or_rewrite_its_frozen_requirements() {
    let mut wire = request();
    wire["review_contract"] = json!(review_requirements::contract());
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let mut stripped = result.clone();
    stripped.as_object_mut().unwrap().remove("review_requirements");
    assert!(RecognizedResult::decode(Method::Regression, stripped).is_err());
    let mut adulterated = result;
    adulterated["review_requirements"]["families"][0]["required"] = json!(false);
    assert!(RecognizedResult::decode(Method::Regression, adulterated).is_err());
}

#[test]
fn the_qualified_bg_signal_is_qualified_only_with_its_p_value_and_history_keeps_the_candidate() {
    let signal = |diagnostics: Value, serial: bool| {
        let mut wire = request();
        wire["review_contract"] = json!(review_requirements::contract());
        wire["diagnostics_contract"] = diagnostics;
        if serial {
            wire["serial_scope"] = serial_scope();
        }
        let result =
            Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
        assert!(RecognizedResult::decode(Method::Regression, result.clone()).is_ok());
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
    wire["review_contract"] = json!(review_requirements::contract());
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
    for version in ["1.0.0", "1.1.0"] {
        wire["review_contract"] = json!({"version":version,"sha256":"adulterado"});
        assert!(Command::decode(Method::Regression, wire.clone()).is_err());
    }
}

#[test]
fn frozen_requirements_preserve_normative_review_without_turning_white_absence_into_an_extra_obligation()
 {
    let mut wire = request();
    // Adding 8*x leaves the residual covariance unchanged and separates both tests from the III limits.
    wire["rows"] = json!([{ "x":0,"y":2},{"x":1,"y":10},{"x":2,"y":21},{"x":3,"y":31},{"x":4,"y":40},{"x":5,"y":52}]);
    wire["review_contract"] = json!(review_requirements::contract());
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
