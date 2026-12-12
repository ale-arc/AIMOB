//! #47: professional conclusion in the factor vertical. A qualified IC80 opens central market
//! value adoption through the same sealed decision of the regression, signed by the local
//! profile, and the conclusion enters the case report; outside the studied scope the interval
//! stays evidence with its named reason.

use crate::factor_case;

use aimob_core::{
    Appraisal, DecisionInput, LocalProfileInput,
    adoption::engine_decimal,
    domain::Document,
    factor_documents::{AdoptionIntent, AdoptionKind, Command, Objective},
    factor_mean_interval::Selection,
    factor_sanitation_preview,
    factor_sources::CreateSource,
};
use aimob_engine::factors::{
    mean_interval, sample_judgments, sanitation_preview,
    source_contract::{Origin, Scope},
};
use factor_case::{Service, assignments, grow, library_case_with};
use serde_json::{Value, json};
use uuid::Uuid;

const REASON: &str = "Revisão individual da observação contra o anúncio original arquivado.";

fn selected() -> Selection {
    serde_json::from_value(
        json!({"contract": mean_interval::contract(), "familyRef": mean_interval::family_ref()}),
    )
    .unwrap()
}
fn dispersed(document: &mut Document) {
    grow(document, 6, "FA-CO");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
    }
}
/// Five close prices and one far above them: Chauvenet suggests removing exactly that one.
fn with_outlier(document: &mut Document) {
    grow(document, 6, "FA-CH");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 3.0 * index as f64);
    }
    document.sample[5].values.insert("price".into(), 300.0);
}
fn profile(service: &Service) {
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        })
        .unwrap();
}
fn wire_of(service: &Service, execution: Uuid) -> Value {
    service.frozen_calculation(execution).unwrap().recognized.into_wire()
}
fn decide(execution: Uuid, subject: Uuid, value: &str) -> DecisionInput {
    DecisionInput {
        execution_id: execution,
        subject_id: subject,
        value: value.into(),
        justification: "Adoção central da média homogeneizada pelo IC80 qualificado.".into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        framing_review_id: None,
        arbitration_insufficiency: None,
    }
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
fn report_text(service: &Service, case: Uuid, decision: Uuid) -> String {
    let report = service
        .generate_report_docx(
            case,
            decision,
            aimob_core::report_requirements::ReportModality::Simplified,
        )
        .expect("laudo");
    assert_eq!(report.seal.unwrap().assembly_version, 10);
    let (_, bytes) = service.read_report_docx(report.id).unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}
fn satisfied(readiness: &Value, key: &str) -> Value {
    readiness["checks"].as_array().unwrap().iter().find(|c| c["key"] == key).unwrap()["satisfied"]
        .clone()
}

#[test]
fn external_factors_without_exclusions_conclude_point_and_interval_and_sign_the_report() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    profile(&service);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let wire = wire_of(&service, execution.id);
    assert_eq!(wire["classification"], "qualified_mean_interval");
    assert_eq!(wire["scope"]["sanitation"], json!({"kind": "none"}));
    assert_eq!(wire["scientificQualification"]["coverage"], "nominal");
    let grade = wire["meanInterval"]["precision"]["qualifiedGrade"].clone();
    assert_eq!(grade, wire["meanInterval"]["precision"]["candidateGrade"]);
    let subject = case.document.subjects[0].id;

    // Central market value: the point is C; the requested interval publishes I, B and I∩B.
    let central = intent(execution.id, subject, Objective::MarketValue, AdoptionKind::Central);
    let domain = service.factor_adoption_domain(case.id, central).unwrap();
    assert_eq!((&domain["state"], &domain["eligible"]), (&json!("eligible"), &json!(true)));
    let center = wire["meanInterval"]["center"]["value"].as_f64().unwrap();
    assert_eq!(domain["adoptedValue"], json!(center));
    let evaluation = &domain["evaluationInterval"];
    assert_eq!(evaluation["confidenceInterval"], wire["meanInterval"]["candidateInterval"]);
    assert_eq!(evaluation["profileBand"], wire["meanInterval"]["profileBand"]);
    assert_eq!(evaluation["admissible"], wire["meanInterval"]["intersection"]);
    assert_eq!(evaluation["inheritsCoverage"], false);
    assert_eq!(domain["probabilityAssigned"], false);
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

    // The conclusion state opens the pair; only C itself is adopted.
    let state = service.conclusion_state(case.id).unwrap();
    let pair = state.executions.iter().find(|e| e.execution_id == execution.id).unwrap();
    assert_eq!(pair.subjects[0].refusal, None);
    let c = engine_decimal(center).unwrap().to_string();
    let other = engine_decimal(center * 1.01).unwrap().to_string();
    let refused = service.record_decision(case.id, decide(execution.id, subject, &other));
    assert!(refused.unwrap_err().to_string().contains("adoção é central"));
    let decision = service.record_decision(case.id, decide(execution.id, subject, &c)).unwrap();
    assert_eq!(decision.document["professionalName"], "Avaliadora DEMO");
    assert_eq!(decision.document["professionalRegistration"], "CREA-DEMO 123");

    // The memory stays an evidence draft; readiness no longer asks for independent review.
    let memory = service
        .generate_factor_document(Command {
            execution_id: execution.id,
            subject_id: subject,
            idempotency_key: "m".into(),
        })
        .unwrap();
    assert_eq!(memory.assembly["state"], "evidence_draft");
    let readiness = service.factor_document_readiness(memory.id).unwrap();
    assert!(
        readiness["checks"].as_array().unwrap().iter().all(|c| c["key"] != "independent_review")
    );
    for key in [
        "current_source_head",
        "factor_family_qualification",
        "precision",
        "point_adoption",
        "interval_adoption",
        "professional_responsibility",
    ] {
        assert_eq!(satisfied(&readiness, key), json!(true), "{key}");
    }
    assert_eq!(satisfied(&readiness, "foundation"), json!(false));
    assert_eq!(readiness["decisionId"], json!(decision.id));

    // The memory names the sealed decision and the professional who answers for it (#61).
    assert_eq!(
        memory.assembly["documentaryFacts"]["responsibility"],
        json!({"status": "decision_recorded", "decisionId": decision.id,
            "decisionHash": decision.hash, "professionalName": "Avaliadora DEMO",
            "professionalRegistration": "CREA-DEMO 123", "credentialStatus": "declared"})
    );
    let (_, bytes) = service.read_factor_document_docx(memory.id).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains(&format!("Responsabilidade / decisionId: {}", decision.id)));
    assert!(text.contains("Responsabilidade / professionalName: Avaliadora DEMO"));
    assert!(text.contains("não constitui laudo profissional concluído"));
    assert!(!text.contains("Adoção pontual e intervalar bloqueadas"));

    // The case report carries the conclusion, item-by-item framing and the precision by I.
    let xml = report_text(&service, case.id, decision.id);
    assert!(xml.contains("Conclusão do tratamento por fatores"), "conclusão no laudo");
    assert!(xml.contains("Cobertura nominal de 80%"));
    assert!(xml.contains("Intervalo admissível (I∩B)"));
    assert!(xml.contains("pela amplitude de I"));
    assert!(xml.contains("Enquadramento item a item"));
    assert!(xml.contains("Quantidade de dados efetivamente utilizados"));
    assert!(xml.contains("Avaliadora DEMO"));
}

/// The profile transcribed is the one the decision sealed, not the current local profile, and a
/// memory produced before the decision keeps the pending responsibility it was sealed with.
#[test]
fn the_memory_transcribes_the_profile_that_sealed_the_latest_decision() {
    let (_dir, service, case, _) = library_case_with(dispersed);
    profile(&service);
    let execution = service.run_factor_mean_interval(case.id, case.revision, selected()).unwrap();
    let subject = case.document.subjects[0].id;
    let memory = |key: &str| {
        service
            .generate_factor_document(Command {
                execution_id: execution.id,
                subject_id: subject,
                idempotency_key: key.into(),
            })
            .unwrap()
    };
    let before = memory("before");
    let center = wire_of(&service, execution.id)["meanInterval"]["center"]["value"].clone();
    let c = engine_decimal(center.as_f64().unwrap()).unwrap().to_string();
    service.record_decision(case.id, decide(execution.id, subject, &c)).unwrap();
    let latest = service
        .record_decision(
            case.id,
            DecisionInput {
                professional_name: "Segundo Avaliador DEMO".into(),
                professional_registration: "CREA-DEMO 456".into(),
                ..decide(execution.id, subject, &c)
            },
        )
        .unwrap();

    let after = memory("after");
    let responsibility = &after.assembly["documentaryFacts"]["responsibility"];
    assert_eq!(responsibility["decisionId"], json!(latest.id));
    assert_eq!(responsibility["professionalName"], "Segundo Avaliador DEMO");
    assert_eq!(responsibility["professionalRegistration"], "CREA-DEMO 456");
    let readiness = service.factor_document_readiness(after.id).unwrap();
    assert_eq!(readiness["decisionId"], responsibility["decisionId"]);

    assert_eq!(memory("before"), before);
    assert_eq!(before.assembly["documentaryFacts"]["responsibility"]["status"], "pending");
}

struct Chauvenet {
    _dir: tempfile::TempDir,
    service: Service,
    case: Appraisal,
    preview: Value,
    cursor: Value,
}

fn chauvenet() -> Chauvenet {
    let (dir, service, case, _) = library_case_with(with_outlier);
    profile(&service);
    let selection: factor_sanitation_preview::Selection = serde_json::from_value(json!({
        "contract": sanitation_preview::contract(), "criterion": sanitation_preview::criterion_ref()
    }))
    .unwrap();
    let execution =
        service.run_factor_sanitation_preview(case.id, case.revision, selection).unwrap();
    let preview = wire_of(&service, execution.id);
    let cursor = json!({"preview": {
        "executionId": execution.id, "inputHash": execution.input_hash,
        "snapshotHash": execution.snapshot_hash, "resultHash": execution.result_hash,
        "sanitationPreviewContract": preview["sanitation_preview_contract"],
        "criterionRef": preview["criterion_ref"],
        "initialStateHash": preview["preview"]["initialStateHash"]},
        "continuedFrom": null, "confirmedPrefixCount": 0});
    Chauvenet { _dir: dir, service, case, preview, cursor }
}

fn common(service: &Service, head: &Appraisal, kind: &str) -> Value {
    let professional = service.factor_professional_declaration().unwrap();
    json!({"contract": sample_judgments::contract(), "idempotencyKey": Uuid::new_v4(),
        "subjectId": head.document.subjects[0].id,
        "expectedHead": {"revision": head.revision, "documentHash": head.document_hash},
        "professional": {"credentialId": professional.credential_id,
            "credentialHash": professional.credential_hash},
        "kind": kind})
}

fn basis(head: &Appraisal) -> Value {
    let evidence = &head.document.evidence[0];
    json!({"kind": "observation_review",
        "evidenceRefs": [{"evidenceId": evidence.id, "sha256": evidence.artifact.sha256}]})
}

/// Confirms the first round of the Chauvenet trajectory as one individual exclusion act.
fn exclude_first(setup: &Chauvenet) -> Appraisal {
    let round = &setup.preview["preview"]["rounds"][0];
    assert_eq!(round["candidate"]["elementId"], setup.case.document.sample[5].id.as_str());
    let mut wire = common(&setup.service, &setup.case, "apply_prefix");
    wire["cursor"] = setup.cursor.clone();
    wire["decisions"] = json!([{"roundIndex": round["index"], "elementId": round["candidate"]["elementId"],
        "inputStateHash": round["inputStateHash"], "outputStateHash": round["outputStateHash"],
        "basis": basis(&setup.case), "justification": REASON}]);
    setup.service.confirm_factor_sample_judgments(setup.case.id, wire).unwrap().appraisal
}

#[test]
fn chauvenet_confirmed_exclusions_conclude_with_the_conditional_coverage_limitation() {
    let setup = chauvenet();
    let head = exclude_first(&setup);
    let service = &setup.service;
    let execution = service.run_factor_mean_interval(head.id, head.revision, selected()).unwrap();
    let wire = wire_of(service, execution.id);
    assert_eq!(wire["scope"]["sanitation"]["kind"], "chauvenet_confirmed_prefix");
    assert_eq!(wire["scientificQualification"]["status"], "qualified_in_scope");
    assert_eq!(wire["scientificQualification"]["coverage"], "conditional");
    let subject = head.document.subjects[0].id;
    let center = wire["meanInterval"]["center"]["value"].as_f64().unwrap();
    let c = engine_decimal(center).unwrap().to_string();
    let decision = service.record_decision(head.id, decide(execution.id, subject, &c)).unwrap();
    let xml = report_text(service, head.id, decision.id);
    assert!(xml.contains("afastam a cobertura nominal"), "limitação de cobertura condicional");
}

#[test]
fn out_of_scope_cases_stay_evidence_with_their_named_reason() {
    // An exclusion recorded outside the F4 trajectory.
    let (_dir, service, case, _) = library_case_with(dispersed);
    profile(&service);
    let mut document = case.document.clone();
    document.sample[5].excluded = true;
    document.sample[5].justification = "Anúncio retirado do portal, conferido na visita.".into();
    let head =
        service.update_appraisal(case.id, case.revision, document, "Exclusão auditada.").unwrap();
    let execution = service.run_factor_mean_interval(head.id, head.revision, selected()).unwrap();
    let wire = wire_of(&service, execution.id);
    assert_eq!(wire["scope"]["sanitation"]["reason"], "exclusion_without_act");
    assert_eq!(wire["classification"], "limited_mean_interval");
    let subject = head.document.subjects[0].id;
    let refused = service.record_decision(head.id, decide(execution.id, subject, "100"));
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("sem ato F4"), "{refused}");

    // A Chauvenet exclusion followed by a later change of the sample: the preview is stale.
    let setup = chauvenet();
    let head = exclude_first(&setup);
    let mut document = head.document.clone();
    document.sample[0].values.insert("price".into(), 101.0);
    let head = setup
        .service
        .update_appraisal(head.id, head.revision, document, "Preço corrigido.")
        .unwrap();
    let execution =
        setup.service.run_factor_mean_interval(head.id, head.revision, selected()).unwrap();
    let wire = wire_of(&setup.service, execution.id);
    assert_eq!(wire["scientificQualification"]["outOfScope"], json!(["stale_preview"]));

    // Reintroduction with no new analysis after it.
    let setup = chauvenet();
    let head = exclude_first(&setup);
    let acts = setup.service.list_factor_sample_acts(head.id).unwrap();
    let mut wire = common(&setup.service, &head, "reintroduce");
    wire["elementId"] = json!(head.document.sample[5].id);
    wire["priorExclusion"] = json!({"kind": "f4_act", "actId": acts[0].id, "hash": acts[0].hash});
    wire["basis"] = basis(&head);
    wire["justification"] = json!("Anúncio reativado e confirmado com o corretor responsável.");
    let head = setup.service.confirm_factor_sample_judgments(head.id, wire).unwrap().appraisal;
    let execution =
        setup.service.run_factor_mean_interval(head.id, head.revision, selected()).unwrap();
    let wire = wire_of(&setup.service, execution.id);
    assert_eq!(
        wire["scientificQualification"]["outOfScope"],
        json!(["reintroduction_without_new_analysis"])
    );

    // Factors estimated in the case sample: an author study of the case itself.
    let (_dir, service, case, published) = library_case_with(dispersed);
    let mut study = published.document.clone();
    study.origin = Origin::AuthorStudy;
    let own = service
        .create_factor_source(CreateSource {
            scope: Scope::Case,
            appraisal_id: Some(case.id),
            document: study,
        })
        .unwrap()
        .versions
        .remove(0);
    let mut document = case.document.clone();
    for assignment in assignments(&mut document) {
        for factor in &mut assignment.factors {
            factor.source_ref.source_id = own.source_id.clone();
            factor.source_ref.version = own.version;
            factor.source_ref.hash = own.hash.clone();
        }
    }
    let head =
        service.update_appraisal(case.id, case.revision, document, "Estudo próprio.").unwrap();
    let execution = service.run_factor_mean_interval(head.id, head.revision, selected()).unwrap();
    let wire = wire_of(&service, execution.id);
    assert_eq!(
        wire["scientificQualification"]["outOfScope"],
        json!(["factors_estimated_in_sample"])
    );
    assert_eq!(wire["eligibility"]["pointAdoption"], false);
}

#[test]
fn results_sealed_before_the_qualification_are_read_as_prior_to_it() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-mean-interval-fa-1.0.0.json"
    );
    let historical: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(historical["mean_interval_contract"], json!(mean_interval::historical_contract()));
    let recognized = aimob_engine::methods::RecognizedResult::decode(
        aimob_engine::methods::Method::Factors,
        historical.clone(),
    )
    .unwrap();
    let subject = historical["subject_property_id"].as_str().unwrap();
    let refusal = recognized.adoption_basis(subject).unwrap_err().to_string();
    assert!(refusal.contains("não qualificado"), "{refusal}");
    assert_eq!(
        recognized.factor_document_evidence(subject).unwrap().status,
        "evidence_only_unqualified"
    );
    assert_eq!(recognized.into_wire(), historical, "nada é recalculado ou promovido");
}

#[test]
fn an_exclusion_from_the_legacy_ic_criterion_is_named_as_such() {
    let (mut document, _) = factor_case::fixture();
    dispersed(&mut document);
    document.sample[5].excluded = true;
    document.sample[5].justification = "Excluído pela banda do IC da média (histórico).".into();
    document.sample[5].sanitation = Some(
        serde_json::from_value(json!({"executionId": Uuid::new_v4(), "sampleHash": "a".repeat(64),
            "criterion": "Intervalo de confiança da média (critério legado)"}))
        .unwrap(),
    );
    let appraisal = Appraisal {
        id: Uuid::new_v4(),
        sample_hash: document.active_sample_hash(),
        document_hash: "b".repeat(64),
        document,
        revision: 2,
        created_at: "2026-12-11T00:00:00Z".into(),
        updated_at: "2026-12-11T00:00:00Z".into(),
    };
    let facts =
        aimob_core::factor_mean_interval::SealedFacts { acts: Vec::new(), receipts: Vec::new() };
    let sanitation = aimob_core::factor_mean_interval::sanitation(&appraisal, &facts, |_| {
        unreachable!("sem atos, nenhuma revisão é lida")
    })
    .unwrap();
    let element = appraisal.document.sample[5].id.clone();
    assert_eq!(
        serde_json::to_value(sanitation).unwrap(),
        json!({"kind": "out_of_scope", "reason": "legacy_ic_criterion", "elementIds": [element]})
    );
}
