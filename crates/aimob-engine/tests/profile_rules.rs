//! Profile rules applied by the regression: micronumerosity (A.2 a), arbitration field
//! (8.2.1.5) and admissible value interval (A.10), all read from the sealed profile.
use aimob_engine::linear::{RegressionRequest, regression::fit_linear_regression};
use serde_json::{Value, json};

fn official() -> Value {
    serde_json::from_str(include_str!("../../../normative/profiles/NBR14653-2-2011.v5.json"))
        .unwrap()
}

/// Twenty data; `d` is dichotomous with `ones` elements in category 1.
fn request(ones: usize, representation: &str) -> RegressionRequest {
    let noise = [0.3, -0.2, 0.1, -0.4, 0.2, 0.0, -0.1, 0.4, -0.3, 0.1];
    let rows: Vec<_> = (0..20)
        .map(|i| {
            let x = 1.0 + i as f64;
            let d = if i < ones { 1.0 } else { 0.0 };
            json!({"x":x,"d":d,"y":10.0 + 2.0 * x + 5.0 * d + noise[i % 10]})
        })
        .collect();
    serde_json::from_value(json!({
        "rows":rows,"dependent_variable":"y","independent_variables":["x","d"],"confidence_level":0.8,
        "variable_definitions":[{"key":"x","representation":"quantitative"},{"key":"d","representation":representation}],
        "projections":[{"subject_property_id":"s","designation":"Avaliando","values":{"x":10,"d":0}}],
        "profile_document":official()
    }))
    .unwrap()
}

fn subject(input: &RegressionRequest) -> Value {
    fit_linear_regression(input).unwrap().compliance.unwrap()["subjects"][0].clone()
}

#[test]
fn a_dichotomous_category_with_two_data_withdraws_the_candidate() {
    let framed = subject(&request(2, "dichotomous"));
    let evidence = &framed["micronumerosity"];
    assert_eq!(evidence["status"], "not_met");
    assert_eq!(evidence["reference_id"], "NBR2-A.2");
    assert_eq!(evidence["minimum_data"], json!({"required":9,"observed":20,"status":"met"}));
    let check = &evidence["variables"][0];
    assert_eq!(check["variable"], "d");
    assert_eq!(check["minimum"], 3);
    assert_eq!(
        check["categories"],
        json!([{"category":0.0,"count":18,"status":"met"},{"category":1.0,"count":2,"status":"not_met"}])
    );
    assert_eq!(framed["candidate_grade"], Value::Null);
    assert_eq!(framed["automatic_foundation_ceiling"], Value::Null);
    assert!(framed["candidate_unavailable_reason"].as_str().unwrap().contains("d = 1 com 2"));

    let control = subject(&request(3, "dichotomous"));
    assert_eq!(control["micronumerosity"]["status"], "met");
    assert!(control["automatic_foundation_ceiling"].is_string());
    assert!(control.get("candidate_unavailable_reason").is_none());
}

#[test]
fn only_code_representations_are_counted_by_distinct_value() {
    for representation in ["quantitative", "proxy"] {
        let evidence = &subject(&request(2, representation))["micronumerosity"];
        assert_eq!(evidence["status"], "met", "{representation}");
        assert_eq!(evidence["variables"], json!([]));
    }
    for representation in ["allocated_code", "adjusted_code"] {
        let mut input = request(2, representation);
        for (i, row) in input.rows.iter_mut().enumerate() {
            row.insert("d".into(), [1.0, 2.0, 3.0][i % 3] + if i == 0 { 0.5 } else { 0.0 });
        }
        let evidence = &subject(&input)["micronumerosity"];
        let counts: Vec<_> = evidence["variables"][0]["categories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["category"].as_f64().unwrap(), c["count"].as_u64().unwrap()))
            .collect();
        assert_eq!(counts, [(1.0, 6), (1.5, 1), (2.0, 7), (3.0, 6)], "{representation}");
        assert_eq!(evidence["status"], "not_met");
    }
}

#[test]
fn each_projection_publishes_the_field_and_both_admissible_intervals() {
    let result = fit_linear_regression(&request(5, "dichotomous")).unwrap();
    let projection = &result.projections[0];
    let estimate = projection["point_estimate"].as_f64().unwrap();
    let field = &projection["arbitration_interval"];
    assert!((field["low"].as_f64().unwrap() - 0.85 * estimate).abs() < 1e-9);
    assert!((field["high"].as_f64().unwrap() - 1.15 * estimate).abs() < 1e-9);
    let ci = &projection["confidence_interval"];
    let pi = &projection["prediction_interval"];
    let admissible = &projection["admissible_value_interval"];
    // Narrow intervals sit inside the field: the intersection is the statistical interval.
    assert_eq!(admissible["market_value"], *ci);
    assert_eq!(admissible["price"], *pi);
    assert_eq!(projection["arbitration"]["maximum_deviation_percent"], 15.0);
    assert_eq!(projection["arbitration"]["reference_id"], "NBR2-8.2.1.5");
    assert_eq!(projection["arbitration"]["admissible_reference_id"], "NBR2-A.10");
}

#[test]
fn a_custom_profile_changes_the_field_without_code_changes() {
    let mut input = request(5, "dichotomous");
    let mut profile = input.profile_document.take().unwrap();
    profile["classification"] = json!("custom");
    profile["label"] = json!("Perfil de estudo — não normativo");
    profile["rules"]["arbitration"]["maximumDeviationPercent"] = json!(10);
    profile.as_object_mut().unwrap().remove("profileHash");
    profile["profileHash"] = json!(aimob_engine::canonical::canonical_hash(&profile).unwrap());
    input.profile_document = Some(profile);
    let projection = &fit_linear_regression(&input).unwrap().projections[0];
    let estimate = projection["point_estimate"].as_f64().unwrap();
    assert!(
        (projection["arbitration_interval"]["high"].as_f64().unwrap() - 1.1 * estimate).abs()
            < 1e-9
    );
}

#[test]
fn unavailable_statistical_intervals_and_empty_intersections_carry_reasons() {
    let mut input = request(5, "dichotomous");
    input.confidence_level = 0.9;
    let projection = &fit_linear_regression(&input).unwrap().projections[0];
    assert!(projection["arbitration_interval"].is_object());
    assert_eq!(projection["admissible_value_interval"]["market_value"], Value::Null);
    let reasons = &projection["arbitration"]["unavailable_reasons"];
    assert!(reasons["market_value"].as_str().unwrap().contains("IC de 80%"));
    assert!(reasons["price"].as_str().unwrap().contains("IP de 80%"));

    // A perfect fit has no residual variance: IC and IP are unavailable, the field is not.
    let mut exact = request(5, "dichotomous");
    for row in &mut exact.rows {
        let value = 10.0 + 2.0 * row["x"] + 5.0 * row["d"];
        row.insert("y".into(), value);
    }
    let projection = &fit_linear_regression(&exact).unwrap().projections[0];
    assert!(projection["arbitration_interval"].is_object());
    assert_eq!(projection["admissible_value_interval"], json!({"market_value":null,"price":null}));
    assert!(
        projection["arbitration"]["unavailable_reasons"]["price"]
            .as_str()
            .unwrap()
            .contains("IP indisponível")
    );
}
