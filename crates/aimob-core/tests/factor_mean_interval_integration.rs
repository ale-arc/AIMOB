//! F5 (#707): explicit IC80 of the mean over the current homogenization. The scope is compiled
//! from the current head and the sealed F4 facts; #47 qualifies it inside the studied scope.

use crate::factor_case;

use aimob_core::{
    Appraisal, LocalProfileInput,
    domain::Document,
    factor_mean_interval::{self, SealedFacts, Selection},
};
use aimob_engine::{
    canonical::canonical_hash,
    factors::{mean_interval, sample_judgments},
};
use factor_case::{fixture, grow, library_case_with};
use serde_json::{Value, json};
use uuid::Uuid;

fn selection() -> Value {
    json!({"contract": mean_interval::contract(), "familyRef": mean_interval::family_ref()})
}
fn selected() -> Selection {
    serde_json::from_value(selection()).unwrap()
}
/// Six comparables with dispersed prices, so the interval is computed.
fn dispersed(document: &mut Document) {
    grow(document, 6, "FA-MI");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
    }
}

#[test]
fn explicit_selection_roundtrips_and_refuses_sequences_or_unknown_fields() {
    let wire = selection();
    let parsed: Selection = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), wire);
    for invalid in [
        json!([wire["contract"], wire["familyRef"]]),
        json!({"contract": wire["contract"], "familyRef": wire["familyRef"], "qualified": true}),
        json!({"contract": wire["contract"], "familyRef": [wire["familyRef"]["familyId"]]}),
    ] {
        assert!(serde_json::from_value::<Selection>(invalid).is_err());
    }
}

#[test]
fn the_interval_over_the_current_head_without_exclusions_is_qualified() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    assert_eq!((execution.method.as_str(), execution.status.as_str()), ("factors", "completed"));
    let frozen = service.frozen_calculation(execution.id).unwrap();
    let wire = frozen.recognized.clone().into_wire();
    assert_eq!(wire["classification"], "qualified_mean_interval");
    assert_eq!(wire["engine_version"], "4.1.0");
    assert_eq!(wire["meanInterval"]["state"], "computed_limited");
    assert_eq!(wire["meanInterval"]["count"], 6);
    assert_eq!(
        wire["meanInterval"]["precision"]["qualifiedGrade"],
        wire["meanInterval"]["precision"]["candidateGrade"]
    );
    assert_eq!(wire["eligibility"]["pointAdoption"], true);
    assert_eq!(wire["scope"]["sanitation"], json!({"kind": "none"}));
    let head = &wire["scope"]["currentHead"];
    assert_eq!(head["appraisalId"], case.id.to_string());
    assert_eq!(head["revision"], case.revision);
    assert_eq!(head["documentHash"], case.document_hash);
    assert_eq!(wire["scope"]["actRefs"], json!([]));

    let subject = case.document.subjects[0].id.to_string();
    let basis = frozen.recognized.adoption_basis(&subject).unwrap();
    assert!(basis.central_only && basis.prediction_interval.is_none());
    let evidence = frozen.recognized.factor_document_evidence(&subject).unwrap();
    assert_eq!(evidence.status, "qualified_in_scope");
    assert_eq!(service.get_appraisal(case.id).unwrap().revision, case.revision);
}

#[test]
fn there_is_no_default_family_and_a_stale_revision_is_refused() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let mut other = selected();
    other.family_ref.family_hash = "0".repeat(64);
    let error = service.run_factor_mean_interval(case.id, case.revision, other).unwrap_err();
    assert!(error.to_string().contains("família explícitos"), "{error}");
    assert!(service.run_factor_mean_interval(case.id, case.revision + 1, selected()).is_err());
}

#[test]
fn the_scope_carries_the_sealed_f4_facts_and_the_current_sample() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        })
        .unwrap();
    // An audited exclusion followed by an F4 reintroduction leaves one act and one receipt.
    let element = case.document.sample[5].id.clone();
    let professional = service.factor_professional_declaration().unwrap();
    let excluded = service
        .update_appraisal(
            case.id,
            case.revision,
            {
                let mut document = case.document.clone();
                document.sample[5].excluded = true;
                document.sample[5].justification =
                    "Anúncio retirado do portal, conferido na visita.".into();
                document
            },
            "Exclusão registrada fora da trajetória.",
        )
        .unwrap();
    let wire = json!({"contract": sample_judgments::contract(), "idempotencyKey": Uuid::new_v4(),
        "subjectId": case.document.subjects[0].id,
        "expectedHead": {"revision": excluded.revision, "documentHash": excluded.document_hash},
        "professional": {"credentialId": professional.credential_id,
            "credentialHash": professional.credential_hash},
        "kind": "reintroduce", "elementId": element,
        "priorExclusion": {"kind": "audited_revision", "revision": excluded.revision,
            "documentHash": excluded.document_hash},
        "basis": {"kind": "observation_review", "evidenceRefs": []},
        "justification": "Anúncio reativado e confirmado com o corretor responsável."});
    let outcome = service.confirm_factor_sample_judgments(case.id, wire).unwrap();

    let execution =
        service.run_factor_mean_interval(case.id, outcome.appraisal.revision, selected()).unwrap();
    let wire = service.frozen_calculation(execution.id).unwrap().recognized.into_wire();
    let scope = &wire["scope"];
    assert_eq!(scope["currentHead"]["revision"], outcome.appraisal.revision);
    assert_eq!(scope["actRefs"], json!([{"id": outcome.acts[0].id, "hash": outcome.acts[0].hash}]));
    assert_eq!(
        scope["receiptRefs"],
        json!([{"id": outcome.receipt.id, "hash": outcome.receipt.hash}])
    );
    assert_eq!(wire["meanInterval"]["count"], 6);
}

/// The web fixture is the real wire of the IC80 candidate over the F-A case with dispersed
/// prices, under a fixed synthetic head. `AIMOB_WRITE_FIXTURES=1` rewrites it after a
/// deliberate change of the producer.
#[test]
fn the_web_fixture_is_the_current_wire_of_the_interval() {
    let (mut document, source) = fixture();
    dispersed(&mut document);
    let document_hash = canonical_hash(&serde_json::to_value(&document).unwrap()).unwrap();
    let appraisal = Appraisal {
        id: Uuid::parse_str("7a0c6c1e-2f4b-4c3d-8e5f-6a7b8c9d0e1f").unwrap(),
        sample_hash: document.active_sample_hash(),
        document,
        revision: 3,
        document_hash,
        created_at: "2026-12-10T00:00:00Z".into(),
        updated_at: "2026-12-10T00:00:00Z".into(),
    };
    let facts = SealedFacts { acts: Vec::new(), receipts: Vec::new() };
    let sanitation = factor_mean_interval::sanitation(&appraisal, &facts, |_| {
        unreachable!("sem exclusões, nenhuma revisão é lida")
    })
    .unwrap();
    let wire =
        factor_mean_interval::prepare(&appraisal, &[source], &facts, sanitation, &selected())
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-mean-interval-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&wire).unwrap() + "\n").unwrap();
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(fixture, wire);
}
