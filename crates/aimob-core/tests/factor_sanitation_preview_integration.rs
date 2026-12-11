//! F3 (#707): read-only Chauvenet preview over the current homogenization, started explicitly
//! with the contract and criterion the professional names.

use crate::factor_case;

use aimob_core::{
    domain::Document,
    factor_sanitation_preview::{self, Selection},
};
use aimob_engine::factors::sanitation_preview;
use factor_case::{fixture, grow, library_case, library_case_with};
use serde_json::{Value, json};

fn selection() -> Value {
    json!({"contract":sanitation_preview::contract(),"criterion":sanitation_preview::criterion_ref()})
}
fn selected() -> Selection {
    serde_json::from_value(selection()).unwrap()
}
/// Six comparables: five equal prices and one far above them.
fn with_outlier(document: &mut Document) {
    grow(document, 6, "FA-OUT");
    for element in &mut document.sample {
        element.values.insert("price".into(), 100.0);
    }
    document.sample[5].values.insert("price".into(), 200.0);
}

#[test]
fn explicit_selection_roundtrips_without_normalizing_its_references() {
    let wire = selection();
    let selected: Selection = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(selected).unwrap(), wire);
}

#[test]
fn json_sequences_and_unknown_fields_cannot_impersonate_named_selection_objects() {
    let wire = selection();
    let contract = &wire["contract"];
    let criterion = &wire["criterion"];
    for invalid in [
        json!([contract, criterion]),
        json!({"contract":[contract["version"],contract["sha256"]],"criterion":criterion}),
        json!({"contract":contract,"criterion":[criterion["criterionId"],criterion["criterionVersion"],criterion["criterionHash"]]}),
        json!({"contract":contract,"criterion":criterion,"qualified":true}),
    ] {
        assert!(serde_json::from_value::<Selection>(invalid).is_err());
    }
}

#[test]
fn the_preview_simulates_removals_without_touching_the_sample_or_offering_adoption() {
    let (_dir, service, case, _) = library_case_with(with_outlier);
    let execution =
        service.run_factor_sanitation_preview(case.id, case.revision, selected()).expect("prévia");
    assert_eq!((execution.method.as_str(), execution.status.as_str()), ("factors", "completed"));
    let frozen = service.frozen_calculation(execution.id).expect("congelada");
    let wire = frozen.recognized.clone().into_wire();
    assert_eq!(wire["classification"], "sanitation_preview");
    assert_eq!(wire["engine_version"], "3.0.0");
    assert_eq!(wire["homogenization_contract"]["version"], "1.0.1");
    let rounds = wire["preview"]["rounds"].as_array().unwrap();
    assert_eq!(rounds[0]["candidate"]["elementId"], "FA-OUT-5");
    assert_eq!(rounds[0]["decision"], "remove_simulated");
    assert_eq!(wire["eligibility"]["acts"], false);
    assert_eq!(wire["scientificQualification"]["status"], "not_established");

    let current = service.get_appraisal(case.id).unwrap();
    assert_eq!(current.revision, case.revision);
    assert!(current.document.sample.iter().all(|element| !element.excluded));
    let subject = case.document.subjects[0].id.to_string();
    let refused = frozen.recognized.adoption_basis(&subject).unwrap_err().to_string();
    assert!(refused.contains("não produz base elegível para adoção"), "{refused}");
}

#[test]
fn the_preview_has_no_default_and_refuses_another_contract_or_criterion() {
    let (_dir, service, case, _) = library_case();
    let mut other = selected();
    other.criterion.criterion_hash = "0".repeat(64);
    let error = service.run_factor_sanitation_preview(case.id, case.revision, other).unwrap_err();
    assert!(error.to_string().contains("critério explícitos"), "{error}");
    let mut other = selected();
    other.contract.version = "0.9.0".into();
    assert!(service.run_factor_sanitation_preview(case.id, case.revision, other).is_err());
    assert!(service.run_factor_sanitation_preview(case.id, case.revision + 1, selected()).is_err());
}

#[test]
fn three_comparables_stop_at_the_operational_floor_without_examining_a_candidate() {
    let (_dir, service, case, _) = library_case();
    let execution =
        service.run_factor_sanitation_preview(case.id, case.revision, selected()).unwrap();
    let wire = service.frozen_calculation(execution.id).unwrap().recognized.into_wire();
    assert_eq!(wire["preview"]["state"], "operational_floor");
    assert!(
        wire["preview"]["rounds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|round| round["decision"] != "remove_simulated")
    );
}

/// The web fixture is the real wire of the preview over the F-A case with an outlier.
/// `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change of the producer.
#[test]
fn the_web_fixture_is_the_current_wire_of_the_preview() {
    let (mut document, source) = fixture();
    with_outlier(&mut document);
    let wire = factor_sanitation_preview::prepare(&document, &[source], &selected())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-sanitation-preview-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&wire).unwrap() + "\n").unwrap();
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(fixture, wire);
}
