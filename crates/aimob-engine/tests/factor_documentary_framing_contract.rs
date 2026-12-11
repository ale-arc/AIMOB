//! F5 (#707): documentary item plan over the IC80 evidence. Tables 3 and 4 come from the profile
//! the protocol names; professional items stay pending and the ceiling is only a hypothesis.

use aimob_engine::factors::{documentary_framing, mean_interval::DocumentEvidence};
use serde_json::{Value, json};

fn wire() -> Value {
    serde_json::from_str(include_str!(
        "../../../apps/web/src/runtime/fixtures/factor-mean-interval-fa.json"
    ))
    .unwrap()
}

fn project(wire: &Value) -> Result<Value, aimob_engine::EngineError> {
    project_from(wire, json!({"executionId": "fixture"}))
}

fn project_from(wire: &Value, source: Value) -> Result<Value, aimob_engine::EngineError> {
    let evidence = DocumentEvidence {
        status: "evidence_only_unqualified",
        subject_id: wire["subject_property_id"].as_str().unwrap(),
        mean_interval_contract: &wire["mean_interval_contract"],
        family_ref: &wire["family_ref"],
        scope: &wire["scope"],
        preparation: &wire["preparation"],
        homogenization_evidence: &wire["homogenizationEvidence"],
        mean_interval: &wire["meanInterval"],
        scientific_qualification: &wire["scientificQualification"],
        eligibility: &wire["eligibility"],
    };
    documentary_framing::project(&evidence, source)
}

/// The F-A case with every adjustment interval satisfied and a chosen effective count.
fn counted(count: u64, paradigm: bool) -> Value {
    let mut wire = wire();
    wire["homogenizationEvidence"]["normativeComponents"]["adjustmentIntervals"]["III"]["satisfied"] =
        json!(true);
    wire["meanInterval"]["count"] = json!(count);
    if paradigm {
        wire["preparation"]["reference"]["kind"] = json!("paradigm_situation");
    }
    wire
}

#[test]
fn the_contract_is_the_sealed_protocol_identity() {
    assert_eq!(
        documentary_framing::contract().sha256,
        "aabd768b1d31a1eded656fa5422e757b7e75ecacc7668f9115c825f248232347"
    );
}

#[test]
fn the_plan_has_four_items_and_no_fabricated_documentary_points() {
    let wire = wire();
    let plan = project(&wire).unwrap();
    assert_eq!(plan["classification"], "limited_documentary_framing");
    assert_eq!(plan["source"]["executionId"], "fixture");
    assert_eq!(
        plan["source"]["profile"],
        wire["homogenizationEvidence"]["normativeComponents"]["profile"]
    );
    let items = plan["table3"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    for professional in [&items[0], &items[2]] {
        assert_eq!(professional["state"], "pending");
        assert_eq!(professional["points"], Value::Null);
        assert_eq!(professional["evaluation"], "professional");
    }
    assert_eq!(
        (items[1]["candidateGrade"].clone(), items[1]["points"].clone()),
        (json!("II"), json!(2))
    );
    // III violated by one comparable; II satisfied.
    assert_eq!(items[3]["candidateGrade"], "II");
    assert_eq!(plan["table4"]["totalPoints"], Value::Null);
    assert_eq!(plan["table4"]["finalGrade"], Value::Null);
    assert_eq!(plan["table4"]["gradeIIIRequirements"].as_array().unwrap().len(), 3);
    assert_eq!(plan["hypothetical"]["state"], "hypothetical");
    for key in ["foundation", "precision", "pointAdoption", "intervalAdoption", "reportConclusion"]
    {
        assert_eq!(plan["eligibility"][key], false, "{key}");
    }
    assert!(plan.get("adoptedValue").is_none());
}

#[test]
fn mandatory_items_control_the_hypothetical_ceiling_even_when_points_reach_ten() {
    for (count, grade) in [(3, "I"), (4, "I"), (5, "II"), (11, "II"), (12, "III")] {
        let plan = project(&counted(count, false)).unwrap();
        assert_eq!(plan["table3"]["items"][1]["candidateGrade"], grade, "n{count}");
        assert_eq!(plan["hypothetical"]["candidateGrade"], grade, "n{count}");
        assert!(plan["hypothetical"]["assumedPoints"].as_u64().unwrap() >= 10);
        assert_eq!(plan["table4"]["finalGrade"], Value::Null);
    }
    let insufficient = project(&counted(2, false)).unwrap();
    assert_eq!(insufficient["table3"]["items"][1]["state"], "not_enquadrado");
    assert_eq!(insufficient["table3"]["items"][1]["points"], Value::Null);
    assert_eq!(insufficient["hypothetical"]["candidateGrade"], Value::Null);
    assert_eq!(insufficient["hypothetical"]["assumedPoints"], Value::Null);
}

#[test]
fn a_paradigm_caps_item_one_without_a_minimum_grade_shortcut() {
    let plan = project(&counted(12, true)).unwrap();
    let first = &plan["table3"]["items"][0];
    assert_eq!(
        (first["gradeCeiling"].clone(), first["candidateGrade"].clone()),
        (json!("I"), Value::Null)
    );
    // Table 4 allows I in the other items for II; III needs at least II there.
    assert_eq!(plan["hypothetical"]["candidateGrade"], "II");
    assert_eq!(plan["hypothetical"]["assumedPoints"], 10);
}

#[test]
fn components_of_another_profile_are_refused() {
    let mut wire = wire();
    wire["homogenizationEvidence"]["normativeComponents"]["profile"]["profileHash"] =
        json!("0".repeat(64));
    assert!(project(&wire).is_err());
}

/// The web fixture is the plan of the F-A IC80 fixture under a fixed synthetic source.
/// `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change of the projection.
#[test]
fn the_web_fixture_is_the_current_plan() {
    let wire = wire();
    let head = &wire["scope"]["currentHead"];
    let source = json!({
        "executionId": "5d1f9a7e-3c2b-4e8a-9f60-1a2b3c4d5e6f", "appraisalId": head["appraisalId"],
        "revision": head["revision"], "inputHash": wire["input_hash"],
        "resultHash": "0".repeat(64), "snapshotHash": "1".repeat(64),
    });
    let plan = project_from(&wire, source).unwrap();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-documentary-framing-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&plan).unwrap() + "\n").unwrap();
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(fixture, plan);
}
