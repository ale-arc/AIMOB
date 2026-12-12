//! F5 (#707): the factor evidence memory is produced once per key from a sealed IC80
//! execution, re-verified on every read, and never concludes by itself; readiness and the
//! adoption domain follow the qualification of #47.

use crate::factor_case;

use aimob_core::{
    LocalProfileInput,
    domain::Document,
    factor_documents::{AdoptionIntent, AdoptionKind, Command, Objective},
    factor_mean_interval::Selection,
};
use aimob_engine::factors::{mean_interval, sample_judgments};
use factor_case::{grow, library_case_with};
use serde_json::{Value, json};
use uuid::Uuid;

fn selected() -> Selection {
    serde_json::from_value(
        json!({"contract": mean_interval::contract(), "familyRef": mean_interval::family_ref()}),
    )
    .unwrap()
}
fn dispersed(document: &mut Document) {
    grow(document, 6, "FA-DOC");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
    }
}
/// A forgery applied to a copy of a valid assembly.
type Tamper = fn(&mut Value);

fn document_xml(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    // The deterministic ZIP stores entries uncompressed; the body is readable in place.
    let start = text.find("<w:document").expect("document part");
    text[start..].split("</w:document>").next().unwrap().to_owned()
}
fn intent(
    execution: Uuid,
    subject: Uuid,
    objective: Objective,
    kind: AdoptionKind,
) -> AdoptionIntent {
    AdoptionIntent {
        execution_id: execution,
        subject_id: subject,
        objective,
        kind,
        interval_requested: true,
    }
}

#[test]
fn the_memory_is_produced_once_per_key_and_reread_from_its_seals() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let subject = case.document.subjects[0].id;
    let command =
        Command { execution_id: execution.id, subject_id: subject, idempotency_key: "m-1".into() };
    let produced = service.generate_factor_document(command.clone()).unwrap();
    assert_eq!(produced.assembly["state"], "evidence_draft");
    assert_eq!(produced.assembly["assemblyVersion"], "factor-evidence:1.1.0");
    // No decision recorded: nobody answers for the conclusion yet.
    let responsibility = &produced.assembly["documentaryFacts"]["responsibility"];
    assert_eq!(responsibility["status"], "pending");
    assert_eq!(responsibility.get("decisionId"), None);
    assert_eq!(
        produced.assembly["framing"],
        service.factor_documentary_framing(execution.id).unwrap()
    );
    assert_eq!(
        produced.assembly["conversion"],
        service.factor_value_conversion(execution.id).unwrap()
    );

    let replay = service.generate_factor_document(command.clone()).unwrap();
    assert_eq!(replay, produced);
    let other = Command { idempotency_key: "m-1".into(), subject_id: Uuid::new_v4(), ..command };
    assert!(
        service.generate_factor_document(other).unwrap_err().to_string().contains("outro comando")
    );
    let listed = service.list_factor_documents(case.id).unwrap();
    assert_eq!(listed.iter().map(|item| item.verified()).collect::<Vec<_>>(), [Some(&produced)]);

    let (read, bytes) = service.read_factor_document_docx(produced.id).unwrap();
    assert_eq!(read, produced);
    assert_eq!(aimob_core::blobs::sha256_hex(&bytes), produced.artifact.sha256);
    let xml = document_xml(&bytes);
    assert!(xml.contains("Memória de tratamento por fatores"));
    assert!(xml.contains("não constitui laudo profissional concluído"));
    assert!(xml.contains("Plano documental das Tabelas 3 e 4"));
    // The memory changes nothing in the case.
    assert_eq!(service.get_appraisal(case.id).unwrap().revision, case.revision);
}

#[test]
fn readiness_lists_what_is_missing_and_adoption_follows_the_current_qualified_head() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let subject = case.document.subjects[0].id;
    let produced = service
        .generate_factor_document(Command {
            execution_id: execution.id,
            subject_id: subject,
            idempotency_key: "m-2".into(),
        })
        .unwrap();
    let readiness = service.factor_document_readiness(produced.id).unwrap();
    assert_eq!(
        (&readiness["state"], &readiness["canSubmit"], &readiness["canApprove"]),
        (&json!("blocked"), &json!(false), &json!(false))
    );
    let satisfied = |value: &Value, key: &str| {
        value["checks"].as_array().unwrap().iter().find(|c| c["key"] == key).unwrap()["satisfied"]
            .clone()
    };
    assert_eq!(satisfied(&readiness, "current_source_head"), json!(true));
    assert_eq!(satisfied(&readiness, "factor_family_qualification"), json!(true));
    // No decision sealed by the local profile yet, and foundation stays item-by-item pending.
    assert_eq!(satisfied(&readiness, "professional_responsibility"), json!(false));
    assert_eq!(satisfied(&readiness, "foundation"), json!(false));
    let keys: Vec<&str> = readiness["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["key"].as_str().unwrap())
        .collect();
    assert!(!keys.contains(&"independent_review") && !keys.contains(&"signatures"), "{keys:?}");

    for (objective, kind) in [
        (Objective::Price, AdoptionKind::Central),
        (Objective::MarketValue, AdoptionKind::Arbitrated),
    ] {
        assert!(
            service
                .factor_adoption_domain(case.id, intent(execution.id, subject, objective, kind))
                .is_err()
        );
    }
    let central = intent(execution.id, subject, Objective::MarketValue, AdoptionKind::Central);
    let domain = service.factor_adoption_domain(case.id, central.clone()).unwrap();
    assert_eq!((&domain["state"], &domain["eligible"]), (&json!("eligible"), &json!(true)));
    assert!(domain["adoptedValue"].is_number());
    assert_eq!(domain["evaluationInterval"]["inheritsCoverage"], false);
    assert!(service.factor_adoption_domain(Uuid::new_v4(), central.clone()).is_err());

    // A later revision keeps the memory historical and adds the stale-head reason.
    let current = service.get_appraisal(case.id).unwrap();
    service
        .update_appraisal(case.id, current.revision, current.document.clone(), "Revisão posterior.")
        .unwrap();
    let stale = service.factor_document_readiness(produced.id).unwrap();
    assert_eq!(satisfied(&stale, "current_source_head"), json!(false));
    let domain = service.factor_adoption_domain(case.id, central).unwrap();
    assert_eq!((&domain["state"], &domain["adoptedValue"]), (&json!("blocked"), &Value::Null));
    let reasons = domain["reasons"].as_array().unwrap();
    assert!(reasons.iter().any(|r| r.as_str().unwrap().contains("O caso mudou")));
}

#[test]
fn a_blocked_domain_transcribes_why_the_engine_left_the_limits_out() {
    let (_dir, service, case, _) = library_case_with(|document| {
        document.sample.truncate(2);
        document.factor_preparation.as_mut().unwrap().assignments.truncate(2);
    });
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let subject = case.document.subjects[0].id;
    let central = intent(execution.id, subject, Objective::MarketValue, AdoptionKind::Central);
    let domain = service.factor_adoption_domain(case.id, central).unwrap();
    assert_eq!(
        (&domain["state"], &domain["evaluationInterval"]),
        (&json!("blocked"), &Value::Null)
    );
    for field in ["candidateInterval", "intersection"] {
        let limits = &domain["evidence"][field];
        assert_eq!((&limits["lower"], &limits["upper"]), (&Value::Null, &Value::Null));
        assert!(limits["reason"].as_str().unwrap().contains("exige n3..20000"), "{limits}");
    }
}

#[test]
fn other_producers_and_subjects_are_refused() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let homogenization = service.run_factor_homogenization(case.id, case.revision).unwrap();
    let subject = case.document.subjects[0].id;
    let command =
        |execution_id| Command { execution_id, subject_id: subject, idempotency_key: "k".into() };
    assert!(service.generate_factor_document(command(homogenization.id)).is_err());
    let appraisal = service.get_appraisal(case.id).unwrap();
    let execution =
        service.run_factor_mean_interval(case.id, appraisal.revision, selected()).unwrap();
    let foreign = Command {
        execution_id: execution.id,
        subject_id: Uuid::new_v4(),
        idempotency_key: "f".into(),
    };
    assert!(service.generate_factor_document(foreign).is_err());
    assert!(service.list_factor_documents(case.id).unwrap().is_empty());
}

#[test]
fn the_renderer_is_deterministic_and_refuses_a_tampered_assembly() {
    use aimob_engine::report::factor_document::render;
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let produced = service
        .generate_factor_document(Command {
            execution_id: execution.id,
            subject_id: case.document.subjects[0].id,
            idempotency_key: "m-3".into(),
        })
        .unwrap();
    let assembly = produced.assembly;
    assert_eq!(render(&assembly).unwrap(), render(&assembly).unwrap());
    let tampers: [(&str, Tamper); 10] = [
        ("concluded", |a| a["state"] = json!("approved")),
        ("responsibility", |a| a["documentaryFacts"]["responsibility"]["status"] = json!("signed")),
        ("decision without its seal", |a| {
            a["documentaryFacts"]["responsibility"] = json!({"status": "decision_recorded",
                "decisionId": Uuid::nil(), "professionalName": "Outra pessoa",
                "professionalRegistration": "CREA-DEMO 999", "credentialStatus": "declared"})
        }),
        ("calculation", |a| a["calculation"]["meanInterval"]["count"] = json!(99)),
        ("revision", |a| a["revision"] = json!(a["revision"].as_i64().unwrap() + 1)),
        ("acts", |a| {
            a["documentaryFacts"]["sampleActs"] =
                json!([{"id": Uuid::nil(), "hash": "0".repeat(64), "document": {}}])
        }),
        ("framing origin", |a| a["framing"]["source"]["executionId"] = json!(Uuid::nil())),
        ("unknown field", |a| a["conclusion"] = json!("adopted")),
        ("framing content", |a| a["framing"]["hypothetical"] = json!("forjado")),
        ("conversion content", |a| a["conversion"]["state"] = json!("unavailable")),
    ];
    for (label, tamper) in tampers {
        let mut forged = assembly.clone();
        tamper(&mut forged);
        assert!(render(&forged).is_err(), "{label} was accepted");
    }
}

/// A memory stored by the 1.0.0 assembly keeps rendering the bytes it was sealed with. The fixture
/// was written by the code that published 1.0.0 and is never regenerated.
#[test]
fn a_memory_of_the_first_assembly_still_renders_its_sealed_bytes() {
    use aimob_engine::report::factor_document::render;
    let stored: Value =
        serde_json::from_str(include_str!("fixtures/factor-evidence-1.0.0.json")).unwrap();
    let mut assembly = stored["assembly"].clone();
    assert_eq!(assembly["assemblyVersion"], "factor-evidence:1.0.0");
    let bytes = render(&assembly).unwrap();
    assert_eq!(stored["documentSha256"], aimob_core::blobs::sha256_hex(&bytes));

    // A recorded decision only exists from 1.1.0 on.
    assembly["documentaryFacts"]["responsibility"] = json!({"status": "decision_recorded",
        "decisionId": Uuid::nil(), "decisionHash": "0".repeat(64),
        "professionalName": "Avaliadora DEMO", "professionalRegistration": "CREA-DEMO 123",
        "credentialStatus": "declared"});
    assert!(render(&assembly).is_err());
    assembly["assemblyVersion"] = json!("factor-evidence:1.1.0");
    assert!(render(&assembly).is_ok());
}

/// The memory transcribes exactly the sealed F4 act and receipt the IC80 scope cites.
#[test]
fn the_memory_carries_the_sealed_f4_facts_of_the_scope() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        })
        .unwrap();
    let element = case.document.sample[5].id.clone();
    let professional = service.factor_professional_declaration().unwrap();
    let mut document = case.document.clone();
    document.sample[5].excluded = true;
    document.sample[5].justification = "Anúncio retirado do portal, conferido na visita.".into();
    let excluded =
        service.update_appraisal(case.id, case.revision, document, "Exclusão registrada.").unwrap();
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
    let produced = service
        .generate_factor_document(Command {
            execution_id: execution.id,
            subject_id: case.document.subjects[0].id,
            idempotency_key: "m-f4".into(),
        })
        .unwrap();
    let facts = &produced.assembly["documentaryFacts"];
    assert_eq!(facts["sampleActs"][0]["id"], json!(outcome.acts[0].id));
    assert_eq!(facts["sampleReceipts"][0]["hash"], json!(outcome.receipt.hash));
    let mut forged = produced.assembly.clone();
    forged["documentaryFacts"]["sampleActs"][0]["document"]["justification"] = json!("Outra.");
    assert!(aimob_engine::report::factor_document::render(&forged).is_err());
    assert!(service.read_factor_document_docx(produced.id).is_ok());
}

/// Leaves replaced by their JSON type: ids and timestamps vary, the published shape does not.
fn shape(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), shape(v))).collect())
        }
        Value::Array(rows) => Value::Array(rows.iter().map(shape).collect()),
        Value::Null => json!("null"),
        Value::Bool(_) => json!("boolean"),
        Value::Number(_) => json!("number"),
        Value::String(_) => json!("string"),
    }
}

/// The web fixture is a real memory, readiness and adoption domain of the F-A case with
/// dispersed prices. `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change.
#[test]
fn the_web_fixture_has_the_current_wire_shape() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let subject = case.document.subjects[0].id;
    let produced = service
        .generate_factor_document(Command {
            execution_id: execution.id,
            subject_id: subject,
            idempotency_key: "fixture".into(),
        })
        .unwrap();
    let wire = json!({
        "document": produced,
        "readiness": service.factor_document_readiness(produced.id).unwrap(),
        "adoption": service.factor_adoption_domain(
            case.id,
            intent(execution.id, subject, Objective::MarketValue, AdoptionKind::Central),
        )
        .unwrap(),
    });
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-document-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&wire).unwrap() + "\n").unwrap();
    }
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(shape(&stored), shape(&wire));
}
