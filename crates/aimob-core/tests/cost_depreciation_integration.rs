//! C2 offline: a depreciação vive no documento do caso ao lado da composição do custo que ela
//! deprecia, é selada a cada revisão e conferida pelo núcleo contra as evidências do caso. A
//! consulta compõe o custo de reedição da revisão selada pedida; nada é gravado e nenhuma revisão
//! anterior é recalculada.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::financial::cost::depreciation::Refusal;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn declared(statement: &str) -> Value {
    json!({"state": "declared", "statement": statement})
}

/// R = 1000 × 444 = 444 000, sem incidência.
pub fn document() -> Value {
    json!({
        "title": "Casa térrea", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área construída", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Casa", "values": {"area": 100.0}}],
        "sample": [], "independentVariables": [], "factors": null,
        "costComposition": {
            "currency": "BRL", "baseDate": "2026-12-10",
            "sources": [{
                "id": "fonte", "title": "Composições sintéticas", "issuer": "Emissor sintético",
                "publication": "DEMO 2026-11", "competence": "2026-11",
                "dateStatement": "Competência mensal.", "region": {"state": "RS"},
                "chargeRegime": declared("Não desonerado."), "conditionsOfUse": "Teste.",
                "data": {"kind": "budget", "rows": [
                    {"id": "r1", "serviceKey": "alvenaria", "code": "1", "description": "Alvenaria",
                     "unit": "m2", "unitCost": {"state": "declared", "value": "444"}}
                ]},
                "coverage": []
            }],
            "components": [{
                "method": "budget", "id": "casa", "designation": "Casa", "scopeKeys": ["alvenaria"],
                "lines": [{"id": "l1", "serviceKey": "alvenaria", "quantity": "1000",
                    "quantityBasis": declared("Levantamento."), "unit": "m2",
                    "sourceId": "fonte", "rowId": "r1"}],
                "incidence": {"state": "not_applicable", "statement": "Preço com incidências."},
                "coverage": []
            }]
        }
    })
}

pub fn depreciation(rate: &str) -> Value {
    let item = |item: u8, grade: u8| {
        json!({"item": item, "state": "declared", "proposedGrade": grade,
            "componentIds": ["casa"], "statement": "Julgamento sobre o escopo."})
    };
    json!({
        "treatments": [{
            "id": "t-casa", "componentIds": ["casa"],
            "memory": {
                "homogeneity": {"state": "not_applicable", "statement": "Componente único."},
                "cause": declared("Desgaste."), "inspection": declared("Vistoria."),
                "age": {"state": "declared", "value": "20", "unit": "years", "statement": "Habite-se."},
                "usefulLife": {"state": "declared", "value": "60", "unit": "years", "statement": "Tabela."},
                "condition": declared("Reparos simples."), "hypotheses": declared("Sem obsolescência."),
                "basis": declared("Memória anexa.")
            },
            "approach": {"method": "documented_coefficient",
                "residual": {"amount": {"state": "declared", "value": "44000"}, "basis": declared("Medido.")},
                "coefficient": {"kind": "loss_rate", "amount": {"state": "declared", "value": rate},
                    "source": declared("Tabela documentada.")}}
        }],
        "recompositions": [],
        "foundation": {"items": [item(1, 3), item(2, 2), item(3, 2)],
            "completeReport": declared("Laudo completo."),
            "nonFramingReview": {"state": "not_applicable", "statement": "Enquadrado."}}
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn the_depreciation_is_sealed_with_the_revision_and_reedited_from_it() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.cost_reedition(created.id, 1).is_err(), "caso sem depreciação");

    let mut wire = document();
    wire["costDepreciation"] = depreciation("0.20");
    let updated =
        service.update_appraisal(created.id, 1, parse(wire), "Declara a depreciação.").unwrap();
    let reedition = service.cost_reedition(created.id, updated.revision).unwrap();
    // Exemplo da decisão canônica: D = 444 000 − 44 000; P = 0,20 × D = 80 000; CB = 364 000.
    assert_eq!(reedition.total.as_ref().unwrap().exact, "364000");
    assert_eq!(reedition.scope, "improvements_only");
    assert!(reedition.refusals.contains(&Refusal::ContractNotQualified));
    assert!(!reedition.adoption_eligible);

    let mut wire = serde_json::to_value(&updated.document).unwrap();
    wire["costDepreciation"]["treatments"][0]["approach"]["coefficient"]["amount"]["value"] =
        json!("0.25");
    let next = service
        .update_appraisal(created.id, updated.revision, parse(wire), "Revê a taxa.")
        .unwrap();
    let later = service.cost_reedition(created.id, next.revision).unwrap();
    assert_eq!(later.total.as_ref().unwrap().exact, "344000");
    let earlier = service.cost_reedition(created.id, updated.revision).unwrap();
    assert_eq!(earlier.total.as_ref().unwrap().exact, "364000", "história preservada");
}

#[test]
fn the_core_refuses_a_depreciation_without_composition_or_with_foreign_evidence() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire.as_object_mut().unwrap().remove("costComposition");
    wire["costDepreciation"] = depreciation("0.20");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("composição"), "{error}");

    let mut wire = document();
    wire["costDepreciation"] = depreciation("0.20");
    let foreign = Uuid::new_v4();
    wire["costDepreciation"]["treatments"][0]["memory"]["cause"]["evidenceIds"] = json!([foreign]);
    let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
    assert!(
        error.contains(&format!(
            "A declaração treatment:t-casa do custo cita a evidência {foreign},"
        )),
        "{error}"
    );

    let mut wire = document();
    wire["costDepreciation"] = depreciation("1.2");
    assert!(service.create_appraisal(parse(wire)).is_err(), "taxa fora de [0;1]");
}

#[test]
fn a_case_without_depreciation_keeps_its_canonical_document() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let wire = serde_json::to_value(&created.document).unwrap();
    assert!(wire.get("costDepreciation").is_none());
}
