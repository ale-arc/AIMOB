//! C3 offline: o evolutivo vive no documento do caso, ao lado da composição e da depreciação que
//! ele usa, e é selado a cada revisão. O terreno interno é conferido com a decisão selada que
//! cita; nada é gravado além da revisão, e nenhuma revisão, decisão ou execução anterior muda.

use crate::conclusion_docx_integration::{
    attach_photo_and_update, grade_iii_document, new_service, valid_grade_iii_framing_input,
};
use crate::cost_depreciation_integration::{depreciation, document};
use aimob_core::{
    AppraisalService, DecisionInput, LocalFsBlobStore, LocalProfileInput, SqliteStore,
    cost_evolutive::AdoptedDecision, domain::Document, models::ExecutionMethod,
};
use aimob_engine::canonical::canonical_hash;
use serde_json::{Value, json};
use uuid::Uuid;

type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

fn declared(statement: &str) -> Value {
    json!({"state": "declared", "statement": statement})
}

fn price(value: &str) -> Value {
    json!({"state": "declared", "value": value})
}

fn land(origin: Value) -> Value {
    let compatibility: Vec<Value> =
        ["property_identity", "right", "area", "condition", "purpose", "economic_nature"]
            .iter()
            .map(|dimension| {
                json!({"dimension": dimension, "state": "compatible", "statement": "Conferido."})
            })
            .collect();
    json!({"id": "terreno", "designation": "Terreno do avaliando", "origin": origin,
        "compatibility": compatibility})
}

fn external(amount: &str) -> Value {
    json!({"kind": "external", "report": {
        "title": "Laudo do terreno", "method": "market_comparison", "author": "Autor sintético",
        "credential": "CREA 0000", "baseDate": "2026-12-10", "area": price("500"),
        "amount": price(amount), "foundationGrade": 2, "limitations": "Uso restrito a teste."}})
}

fn internal(decision: &AdoptedDecision) -> Value {
    json!({"kind": "internal", "decision": decision})
}

fn evolutive(land: Value, factor: &str) -> Value {
    let items: Vec<Value> = [2, 2, 2]
        .iter()
        .enumerate()
        .map(|(index, grade)| {
            json!({"item": index + 1, "state": "declared", "proposedGrade": grade,
                "statement": "Julgado."})
        })
        .collect();
    json!({
        "target": {"propertyIdentification": declared("Matrícula 1."),
            "evaluatedRight": declared("Propriedade plena."), "area": price("500"),
            "condition": declared("Livre."), "purpose": declared("Valor de mercado.")},
        "lands": [land],
        "scenarios": [{
            "id": "s1", "name": "Referência", "justification": "Premissas do mercado.",
            "landId": "terreno", "improvements": {"kind": "case"},
            "commercialFactor": {"nature": "justified", "amount": price(factor),
                "statement": "Mercado local."},
            "foundation": {"items": items, "completeReport": declared("Laudo completo."),
                "nonFramingReview": {"state": "not_applicable", "statement": "Enquadrado."}}
        }],
        "choice": {"scenarioId": "s1", "justification": "Premissas demonstradas.",
            "professionalName": "Responsável", "professionalRegistration": "CREA 0000"}
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

/// O caso da C2 (CB = 364.000) com o evolutivo declarado.
fn house(land: Value, factor: &str) -> Value {
    let mut wire = document();
    wire["costDepreciation"] = depreciation("0.20");
    wire["costEvolutive"] = evolutive(land, factor);
    wire
}

/// Avaliação comparativa adotada sobre valor total em R$; devolve o caso e a decisão.
fn adopted_land(service: &Service) -> (Uuid, AdoptedDecision) {
    let subject_id = Uuid::new_v4();
    let mut document = grade_iii_document(subject_id);
    document.dependent.unit = "R$".into();
    document.dependent_category = Some("total".into());
    adopt(service, subject_id, document);
    let lands = service.land_decisions().unwrap();
    let land = lands.into_iter().find(|land| land.subject_id == subject_id.to_string());
    let land = land.expect("decisão de terreno");
    (Uuid::parse_str(&land.appraisal_id).unwrap(), land)
}

fn adopt(service: &Service, subject_id: Uuid, document: Document) -> Uuid {
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Responsável".into(),
            professional_registration: "CREA 0000".into(),
            office_name: "Escritório".into(),
            city: "Brasília".into(),
        })
        .unwrap();
    let created = service.create_appraisal(document).unwrap();
    let (updated, evidence) =
        attach_photo_and_update(service, created.id, subject_id, created.document);
    let execution =
        service.run_method(updated.id, ExecutionMethod::Regression, updated.revision).unwrap();
    let frozen = service.frozen_calculation(execution.id).unwrap();
    let basis = frozen.recognized.adoption_basis(&subject_id.to_string()).unwrap();
    let review = service
        .record_framing_review(
            updated.id,
            valid_grade_iii_framing_input(&execution, subject_id, evidence),
        )
        .unwrap();
    service
        .record_decision(
            updated.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: format!("{:.8}", basis.point_estimate),
                justification: "Adoção da estimativa central do terreno.".into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
        .unwrap();
    updated.id
}

#[test]
fn the_evolutive_is_sealed_with_the_revision_and_the_report_carries_its_seals() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.cost_evolutive(created.id, 1).is_err(), "caso sem evolutivo");

    let wire = house(land(external("300000")), "1.05");
    let updated =
        service.update_appraisal(created.id, 1, parse(wire), "Declara o evolutivo.").unwrap();
    let report = service.cost_evolutive(created.id, updated.revision).unwrap();
    assert_eq!(report.revision, updated.revision);
    assert_eq!(report.document_hash, updated.document_hash);
    assert_eq!(report.assembly_version, "cost-evolutive:1.0.0");
    assert_eq!(report.state, "evidence_draft");
    let analysis = serde_json::to_value(&report.analysis).unwrap();
    assert_eq!(report.result_hash, canonical_hash(&analysis).unwrap());
    // (300.000 + 364.000) × 1,05.
    assert_eq!(analysis["adoption"]["chosenValue"]["exact"], "697200");
    assert_eq!(analysis["adoption"]["adoptionEligible"], false);
    assert_eq!(
        analysis["scenarios"][0]["refusals"],
        json!(["contract_not_qualified", "sources_not_qualified", "land_not_documented"])
    );

    let mut wire = serde_json::to_value(&updated.document).unwrap();
    wire["costEvolutive"]["scenarios"][0]["commercialFactor"]["amount"]["value"] = json!("0.9");
    let next = service
        .update_appraisal(created.id, updated.revision, parse(wire), "Revê o fator.")
        .unwrap();
    let value = |revision: i32| {
        let report = service.cost_evolutive(created.id, revision).unwrap();
        report.analysis.scenarios[0].value.clone().unwrap().exact
    };
    assert_eq!(value(next.revision), "597600");
    assert_eq!(value(updated.revision), "697200", "história preservada");

    let bytes = service.cost_evolutive_docx(created.id, updated.revision).unwrap();
    assert_eq!(bytes, service.cost_evolutive_docx(created.id, updated.revision).unwrap());
    assert!(String::from_utf8_lossy(&bytes).contains(&report.result_hash));
    let memory = service.cost_reedition_docx(created.id, updated.revision).unwrap();
    assert_eq!(memory, service.cost_reedition_docx(created.id, updated.revision).unwrap());
    let memory = String::from_utf8_lossy(&memory);
    assert!(memory.contains("Custo de reedição total: R$ 364.000,00"));
    assert!(memory.contains(&updated.document_hash));
    assert!(service.cost_reedition_docx(created.id, 1).is_err(), "revisão sem depreciação");
}

#[test]
fn an_internal_land_must_match_the_sealed_decision_it_cites() {
    let (_dir, service) = new_service();
    let (_, adopted) = adopted_land(&service);
    assert_eq!(adopted.foundation_grade, Some(3));
    assert_eq!(adopted.base_date, "2026-11-21");
    assert_eq!(adopted.decision_hash.len(), 64);

    let mut source = land(internal(&adopted));
    source["update"] = json!({"indexOrResearch": "Índice local", "period": "2026-11 a 2026-12",
        "formula": "Valor declarado pelo índice", "limits": "Só o bairro.",
        "updatedValue": price("8000")});
    let created = service.create_appraisal(parse(house(source.clone(), "1"))).unwrap();
    let report = service.cost_evolutive(created.id, 1).unwrap();
    assert_eq!(report.analysis.scenarios[0].value.as_ref().unwrap().exact, "372000");

    for (field, value) in [
        ("value", json!("999999")),
        ("decisionHash", json!("a".repeat(64))),
        ("foundationGrade", json!(2)),
        ("professionalName", json!("Outra pessoa")),
    ] {
        let mut forged = source.clone();
        forged["origin"]["decision"][field] = value;
        let error = service.create_appraisal(parse(house(forged, "1"))).unwrap_err();
        assert!(error.to_string().contains("divergem da decisão"), "{field}: {error}");
    }
    let mut unknown = source;
    unknown["origin"]["decision"]["decisionId"] = json!(Uuid::new_v4());
    assert!(service.create_appraisal(parse(house(unknown, "1"))).is_err());
}

#[test]
fn a_frozen_land_outlives_the_appraisal_it_came_from() {
    let (_dir, service) = new_service();
    let (source_id, adopted) = adopted_land(&service);
    let created = service.create_appraisal(parse(house(land(internal(&adopted)), "1"))).unwrap();
    service.delete_appraisal(source_id).unwrap();
    assert!(service.land_decisions().unwrap().is_empty());

    // O vínculo já selado continua; um novo, com a mesma decisão apagada, é recusado.
    let mut wire = serde_json::to_value(&created.document).unwrap();
    wire["title"] = json!("Casa térrea revista");
    service.update_appraisal(created.id, 1, parse(wire), "Corrige o título.").unwrap();
    assert!(service.create_appraisal(parse(house(land(internal(&adopted)), "1"))).is_err());
}

#[test]
fn a_unit_value_decision_is_not_a_land_source() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let case = adopt(&service, subject_id, grade_iii_document(subject_id));
    assert_eq!(service.list_decisions(case).unwrap().len(), 1);
    assert!(service.land_decisions().unwrap().is_empty());
}

#[test]
fn the_core_refuses_foreign_evidence_and_missing_improvements() {
    let (_dir, service) = new_service();
    let mut foreign = land(external("300000"));
    foreign["origin"]["report"]["evidenceIds"] = json!([Uuid::new_v4()]);
    let error = service.create_appraisal(parse(house(foreign, "1"))).unwrap_err();
    assert!(error.to_string().contains("evidência"), "{error}");

    let mut wire = house(land(external("300000")), "1");
    wire.as_object_mut().unwrap().remove("costDepreciation");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("benfeitorias do caso"), "{error}");

    let created = service.create_appraisal(parse(document())).unwrap();
    let wire = serde_json::to_value(&created.document).unwrap();
    assert!(wire.get("costEvolutive").is_none(), "o documento sem evolutivo não muda");
}
