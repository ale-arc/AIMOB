//! F5 (#707): the documentary plan is read from a sealed IC80 execution only. It binds to that
//! execution, its revision and its subject, is never stored and never changes the case.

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
    grow(document, 6, "FA-DF");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
    }
}

#[test]
fn the_plan_binds_to_the_sealed_execution_and_changes_nothing() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let plan = service.factor_documentary_framing(execution.id).unwrap();
    let source = &plan["source"];
    assert_eq!(source["executionId"], execution.id.to_string());
    assert_eq!(source["appraisalId"], case.id.to_string());
    assert_eq!(source["revision"], case.revision);
    assert_eq!(source["inputHash"], execution.input_hash);
    assert_eq!(source["resultHash"], json!(execution.result_hash));
    assert_eq!(source["documentHash"], case.document_hash);
    assert_eq!(source["subjectId"], case.document.subjects[0].id.to_string());
    assert_eq!(plan["table3"]["items"][1]["candidateGrade"], "II");
    assert_eq!(plan["table4"]["finalGrade"], serde_json::Value::Null);
    assert_eq!(plan["eligibility"]["reportConclusion"], false);
    // Reading again is the same plan; the case and its executions stay as they were.
    assert_eq!(service.factor_documentary_framing(execution.id).unwrap(), plan);
    assert_eq!(service.get_appraisal(case.id).unwrap().revision, case.revision);
    assert_eq!(service.list_executions(case.id).unwrap().len(), 1);
}

#[test]
fn other_producers_and_unknown_executions_are_refused() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let homogenization = service.run_factor_homogenization(case.id, case.revision).unwrap();
    let error = service.factor_documentary_framing(homogenization.id).unwrap_err();
    assert!(error.to_string().contains("F5"), "{error}");
    assert!(service.factor_documentary_framing(uuid::Uuid::new_v4()).is_err());
}

/// A later revision does not replace the origin: the plan still reads the sealed revision.
#[test]
fn a_later_revision_does_not_replace_the_origin() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let mut document = case.document.clone();
    document.title = "Título revisado".into();
    let revised =
        service.update_appraisal(case.id, case.revision, document, "Revisão do título.").unwrap();
    let plan = service.factor_documentary_framing(execution.id).unwrap();
    assert_eq!(plan["source"]["revision"], case.revision);
    assert_ne!(plan["source"]["documentHash"], json!(revised.document_hash));
}
