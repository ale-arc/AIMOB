//! #59: foundation of the factor treatment by Tables 3 and 4 of NBR 14653-2:2011. The engine grades
//! items 2 and 4; items 1 and 3 only count with the grade the appraiser recorded.

use aimob_engine::factors::{foundation, mean_interval::DocumentEvidence};
use serde_json::{Value, json};

fn wire(count: u64, adjustment: &str) -> Value {
    let mut wire: Value = serde_json::from_str(include_str!(
        "../../../apps/web/src/runtime/fixtures/factor-mean-interval-fa.json"
    ))
    .unwrap();
    wire["meanInterval"]["count"] = json!(count);
    for (index, grade) in ["III", "II", "I"].into_iter().enumerate() {
        let reached = ["III", "II", "I"].iter().position(|g| *g == adjustment).unwrap();
        wire["homogenizationEvidence"]["normativeComponents"]["adjustmentIntervals"][grade]["satisfied"] =
            json!(index >= reached);
    }
    wire
}

fn basis(wire: &Value) -> foundation::Basis {
    foundation::basis(&DocumentEvidence {
        status: "qualified_in_scope",
        subject_id: wire["subject_property_id"].as_str().unwrap(),
        mean_interval_contract: &wire["mean_interval_contract"],
        family_ref: &wire["family_ref"],
        scope: &wire["scope"],
        preparation: &wire["preparation"],
        homogenization_evidence: &wire["homogenizationEvidence"],
        mean_interval: &wire["meanInterval"],
        scientific_qualification: &wire["scientificQualification"],
        eligibility: &wire["eligibility"],
    })
    .unwrap()
}

/// Foundation with the grades the appraiser gave to items 1 and 3.
fn assessed(count: u64, adjustment: &str, first: Option<&str>, third: Option<&str>) -> Value {
    let mut basis = basis(&wire(count, adjustment));
    basis.items[0]["candidate_grade"] = json!(first);
    basis.items[2]["candidate_grade"] = json!(third);
    foundation::assess(&basis.profile, &basis.items)
}

#[test]
fn judged_items_one_and_three_give_the_grade_of_table_four() {
    // (n, adjustment interval, item 1, item 3) → (points, grade), read from the standard: III asks
    // 10 points, items 2 and 4 at III and the others at II; II asks 6 points, items 2 and 4 at II;
    // I asks 4 points and every item at I.
    for (count, adjustment, first, third, points, grade) in [
        (12, "III", "III", "III", 12, "III"),
        (12, "III", "II", "II", 10, "III"),
        // Ten points, but item 1 at I: the paradigm situation never reaches III.
        (12, "III", "I", "III", 10, "II"),
        (12, "II", "III", "III", 11, "II"),
        (5, "II", "I", "I", 6, "II"),
        // Enough points for II, held at I by the mandatory item 2 or 4.
        (3, "III", "III", "III", 10, "I"),
        (5, "I", "II", "II", 7, "I"),
        (3, "III", "I", "I", 6, "I"),
        (5, "I", "I", "I", 5, "I"),
    ] {
        let result = assessed(count, adjustment, Some(first), Some(third));
        assert_eq!(
            (&result["points"], &result["candidate_grade"]),
            (&json!(points), &json!(grade)),
            "n={count}, ajuste {adjustment}, item 1 {first}, item 3 {third}"
        );
        assert_eq!(result["missing_professional_items"], json!([]));
    }
}

#[test]
fn an_item_without_grade_leaves_the_foundation_without_grade() {
    for (first, third, missing) in [
        (None, Some("III"), json!(["1"])),
        (Some("III"), None, json!(["3"])),
        (None, None, json!(["1", "3"])),
    ] {
        let result = assessed(12, "III", first, third);
        assert_eq!(result["candidate_grade"], Value::Null);
        assert_eq!(result["missing_professional_items"], missing);
    }
    // Two elements do not reach the minimum of item 2, whatever the appraiser records.
    assert_eq!(assessed(2, "III", Some("III"), Some("III"))["candidate_grade"], Value::Null);
}

#[test]
fn the_engine_never_grades_the_professional_items_and_keeps_the_published_precision() {
    let wire = wire(12, "III");
    let basis = basis(&wire);
    let state = |index: usize| {
        (basis.items[index]["status"].clone(), basis.items[index]["candidate_grade"].clone())
    };
    assert_eq!(state(0), (json!("professional"), Value::Null));
    assert_eq!(state(1), (json!("met"), json!("III")));
    assert_eq!(state(2), (json!("professional"), Value::Null));
    assert_eq!(state(3), (json!("met"), json!("III")));
    assert_eq!(basis.items[0]["criteria"]["II"], "complete_used_factors");
    assert_eq!(basis.precision["state"], "classified");
    assert_eq!(basis.precision["grade"], wire["meanInterval"]["precision"]["qualifiedGrade"]);
    assert_eq!(basis.precision["confidence_level"], 0.8);

    // A qualified IC80 wider than the last limit of Table 5, and one outside the studied scope.
    for (state, expected) in [("qualified", "not_classifiable"), ("not_qualified", "not_qualified")]
    {
        let mut wire = wire.clone();
        let grade = if state == "qualified" { json!("not_enquadrado") } else { Value::Null };
        wire["meanInterval"]["precision"]["state"] = json!(state);
        wire["meanInterval"]["precision"]["qualifiedGrade"] = grade;
        let precision = self::basis(&wire).precision;
        assert_eq!((&precision["state"], &precision["grade"]), (&json!(expected), &Value::Null));
    }
}
