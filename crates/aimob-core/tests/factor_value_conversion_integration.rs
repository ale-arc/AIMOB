//! F5 (#707): candidate magnitudes are read from a sealed IC80 execution only, with the origin
//! verified by the documentary plan. Nothing is stored and the case does not change.

use crate::factor_case;

use aimob_core::{domain::Document, factor_mean_interval::Selection};
use aimob_engine::factors::mean_interval;
use factor_case::{grow, library_case_with};
use serde_json::json;

fn selected() -> Selection {
    serde_json::from_value(
        json!({"contract": mean_interval::contract(), "familyRef": mean_interval::family_ref()}),
    )
    .unwrap()
}
fn dispersed(document: &mut Document) {
    grow(document, 6, "FA-VC");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
    }
}

#[test]
fn the_conversion_shares_the_verified_origin_and_changes_nothing() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let conversion = service.factor_value_conversion(execution.id).unwrap();
    let plan = service.factor_documentary_framing(execution.id).unwrap();
    assert_eq!(conversion["source"], plan["source"]);
    assert_eq!(conversion["classification"], "limited_reference_value_conversion");
    assert_eq!(conversion["state"], "computed_limited");
    let frozen = service.frozen_calculation(execution.id).unwrap().recognized.into_wire();
    let base = conversion["base"]["value"].as_f64().unwrap();
    let center = frozen["meanInterval"]["center"]["value"].as_f64().unwrap();
    let expected =
        if conversion["operation"] == "multiply_by_base" { center * base } else { center / base };
    assert!((conversion["converted"]["center"]["value"].as_f64().unwrap() - expected).abs() < 1e-9);
    assert_eq!(frozen["meanInterval"]["target"]["conversion"], "not_performed");
    assert_eq!(service.factor_value_conversion(execution.id).unwrap(), conversion);
    assert_eq!(service.get_appraisal(case.id).unwrap().revision, case.revision);
    assert_eq!(service.list_executions(case.id).unwrap().len(), 1);
}

#[test]
fn other_producers_are_refused() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let homogenization = service.run_factor_homogenization(case.id, case.revision).unwrap();
    assert!(service.factor_value_conversion(homogenization.id).is_err());
    assert!(service.factor_value_conversion(uuid::Uuid::new_v4()).is_err());
}
