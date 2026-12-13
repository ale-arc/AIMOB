//! R1 offline: as premissas monetárias e o cronograma de renda vivem no documento do caso, são
//! seladas a cada revisão e conferidas pelo núcleo contra a data-base e as evidências do caso.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn document() -> Value {
    json!({
        "title": "Loja com renda", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Loja", "values": {"area": 72.0}}],
        "sample": [], "independentVariables": [], "factors": null
    })
}

fn schedule(base_date: &str) -> Value {
    json!({
        "monetaryBasis": {"currency": "BRL", "baseDate": base_date, "regime": "real"},
        "horizonMonths": 3,
        "initialFlow": "0",
        "monthlyFlows": ["1000", "1000", "1000.005"],
        "flowsSource": {"state": "pending", "statement": "Contrato a anexar."},
        "discountRate": {"value": "0.0075", "period": "monthly", "regime": "real",
            "source": {"state": "declared", "statement": "Pesquisa de taxas.", "ascertainedAt": "2026-12-01"}}
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn the_schedule_is_sealed_with_the_revision_and_projected_from_it() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.income_schedule(created.id, 1).is_err(), "caso sem cronograma");

    let mut wire = document();
    wire["incomeSchedule"] = schedule("2026-12-10");
    let updated = service
        .update_appraisal(created.id, 1, parse(wire), "Declara as premissas de renda.")
        .unwrap();
    let projection = service.income_schedule(created.id, updated.revision).unwrap();
    assert_eq!(projection.periods[3].instant, "2027-03-10");
    assert_eq!(projection.totals.monthly.exact, "3000.005");
    assert_eq!(projection.pending_premises, vec!["flows"]);
    assert!(!projection.adoption_eligible);
    let stored = serde_json::to_value(&updated.document).unwrap();
    assert_eq!(stored["incomeSchedule"]["monthlyFlows"][2], "1000.005", "texto decimal intacto");

    // A revisão anterior continua como foi selada, sem cronograma nem recálculo.
    let history = service.list_appraisal_history(created.id).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(service.get_appraisal(created.id).unwrap().revision, 2);
    assert!(service.income_schedule(created.id, 1).is_err());
}

#[test]
fn a_case_without_income_keeps_its_canonical_document_and_hash() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let wire = serde_json::to_value(&created.document).unwrap();
    assert!(wire.get("incomeSchedule").is_none(), "campo ausente não entra no documento");
    assert_eq!(service.get_appraisal(created.id).unwrap().document_hash, created.document_hash);
}

#[test]
fn the_core_refuses_a_foreign_base_date_or_evidence() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire["incomeSchedule"] = schedule("2026-12-09");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("data-base"), "{error}");

    let mut wire = document();
    wire["incomeSchedule"] = schedule("2026-12-10");
    let (foreign, second, later) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    wire["incomeSchedule"]["discountRate"]["source"]["evidenceIds"] = json!([later]);
    wire["incomeSchedule"]["flowsSource"]["evidenceIds"] = json!([foreign, second]);
    let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
    assert!(
        error
            .contains(&format!("A fonte flows das premissas de renda cita a evidência {foreign},")),
        "{error}"
    );
    for skipped in [second, later] {
        assert!(!error.contains(&skipped.to_string()), "só a primeira ausente: {error}");
    }

    let mut wire = document();
    wire["incomeSchedule"] = schedule("2026-12-10");
    wire["incomeSchedule"]["discountRate"]["regime"] = json!("nominal");
    assert!(service.create_appraisal(parse(wire)).is_err(), "taxa fora do regime dos valores");
}
