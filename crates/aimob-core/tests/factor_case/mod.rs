//! Public F-A factor case shared by the factor integration tests (#707).
#![allow(dead_code)]

use aimob_core::{
    AppraisalService, AttachEvidenceInput, LocalFsBlobStore, SqliteStore,
    domain::Document,
    factor_sources::{CreateSource, Publication},
};
use aimob_engine::factors::source_contract::{Assignment, SourceVersion};
use serde_json::{Value, json};
use tempfile::tempdir;

pub fn fixture() -> (Document, SourceVersion) {
    let fixture: Value =
        serde_json::from_str(include_str!("../fixtures/factor-fa-public.json")).unwrap();
    (
        serde_json::from_value(fixture["document"].clone()).unwrap(),
        serde_json::from_value(fixture["sourceVersion"].clone()).unwrap(),
    )
}
pub fn assignments(document: &mut Document) -> &mut Vec<Assignment> {
    &mut document.factor_preparation.as_mut().unwrap().assignments
}
/// Adds copies of the first element and of its assignment until the sample has `count` items.
pub fn grow(document: &mut Document, count: usize, prefix: &str) {
    for position in document.sample.len()..count {
        let mut element = document.sample[0].clone();
        element.id = format!("{prefix}-{position}");
        let mut assignment = assignments(document)[0].clone();
        assignment.element_id = element.id.clone();
        document.sample.push(element);
        assignments(document).push(assignment);
    }
}
pub type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

/// Case with the public F-A fixture; its source is published in the local library citing
/// evidence attached to the case, so the documentary assessment comes out documented.
pub fn library_case() -> (tempfile::TempDir, Service, aimob_core::Appraisal, Publication) {
    library_case_with(|_| {})
}

/// Same case after `edit` changes the fixture document (for example, a larger sample).
pub fn library_case_with(
    edit: impl FnOnce(&mut Document),
) -> (tempfile::TempDir, Service, aimob_core::Appraisal, Publication) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    let service = AppraisalService::new(store, blobs);
    let (mut document, source) = fixture();
    edit(&mut document);
    let mut preparation = document.factor_preparation.take().expect("configuração");
    let created = service.create_appraisal(document).expect("caso");
    let evidence = service
        .attach_evidence(
            created.id,
            AttachEvidenceInput {
                expected_revision: created.revision,
                subject_ids: vec![created.document.subjects[0].id],
                origin: "Relatório metodológico DEMO da fonte de fatores".into(),
                original_name: "fonte.png".into(),
                media_type: "image/png".into(),
                bytes: b"\x89PNG\r\n\x1a\nfonte-f2".to_vec(),
            },
        )
        .expect("evidência");
    let mut with_evidence = created.document.clone();
    with_evidence.evidence.push(evidence.clone());
    let created = service
        .update_appraisal(created.id, created.revision, with_evidence, "Evidência da fonte.")
        .expect("revisão");
    let mut library_document = source.document.clone();
    library_document.evidence_refs = serde_json::from_value(json!([
        {"appraisalId": created.id.to_string(), "evidenceId": evidence.id.to_string()}
    ]))
    .unwrap();
    let published = service
        .create_factor_source(CreateSource {
            scope: aimob_engine::factors::source_contract::Scope::Organization,
            appraisal_id: None,
            document: library_document,
        })
        .expect("fonte")
        .versions
        .remove(0);
    for assignment in &mut preparation.assignments {
        for factor in &mut assignment.factors {
            factor.source_ref.source_id = published.source_id.clone();
            factor.source_ref.version = published.version;
            factor.source_ref.hash = published.hash.clone();
        }
    }
    let mut document = created.document.clone();
    document.factor_preparation = Some(preparation);
    let case = service
        .update_appraisal(created.id, created.revision, document, "Fatores preparados.")
        .expect("configuração");
    (dir, service, case, published)
}
