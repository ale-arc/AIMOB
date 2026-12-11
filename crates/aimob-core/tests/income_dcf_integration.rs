//! R3 offline: o encerramento do DCF vive no documento do caso ao lado do cronograma da R1, é
//! selado a cada revisão e conferido pelo núcleo contra a data-base e as evidências do caso. A
//! consulta desconta a revisão selada pedida; nada é gravado e nenhuma revisão anterior é
//! recalculada.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::financial::income::dcf::Refusal;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn declared() -> Value {
    json!({"state": "declared", "statement": "Contrato de locação.", "ascertainedAt": "2026-12-01"})
}

fn document() -> Value {
    json!({
        "title": "Loja com renda", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Loja", "values": {"area": 72.0}}],
        "sample": [], "independentVariables": [], "factors": null,
        "incomeSchedule": {
            "monetaryBasis": {"currency": "BRL", "baseDate": "2026-12-10", "regime": "real"},
            "horizonMonths": 2, "initialFlow": "-100", "monthlyFlows": ["101", "102.01"],
            "flowsSource": declared(),
            "discountRate": {"value": "0.01", "period": "monthly", "regime": "real", "source": declared()}
        }
    })
}

fn sale() -> Value {
    json!({"residual": {"kind": "sale", "grossSalePrice": "214.02", "saleSource": declared(),
        "exitExpenses": [{"id": "corretagem", "amount": "10", "source": declared()}]}})
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn the_dcf_is_sealed_with_the_revision_and_discounts_its_schedule() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.income_dcf(created.id, 1).is_err(), "caso sem DCF");

    let mut wire = document();
    wire["incomeDcf"] = sale();
    let updated =
        service.update_appraisal(created.id, 1, parse(wire), "Declara o encerramento.").unwrap();
    let valuation = service.income_dcf(created.id, updated.revision).unwrap();
    // Q1 do corpus independente: −100 + 100 + 100 + 200 de venda líquida descontada = 300.
    assert_eq!(valuation.value.amount, "300");
    assert_eq!(valuation.residual.present_value.amount, "200");
    assert!(valuation.pending_premises.is_empty());
    assert_eq!(valuation.refusals, [Refusal::ContractNotQualified]);
    assert!(!valuation.adoption_eligible);
    let stored = serde_json::to_value(&updated.document).unwrap();
    assert_eq!(stored["incomeDcf"]["residual"]["grossSalePrice"], "214.02");
    assert!(service.income_dcf(created.id, 1).is_err(), "revisão anterior intacta");
}

#[test]
fn the_core_refuses_a_dcf_without_schedule_or_with_foreign_evidence() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire.as_object_mut().unwrap().remove("incomeSchedule");
    wire["incomeDcf"] = sale();
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("cronograma"), "{error}");

    let mut wire = document();
    wire["incomeDcf"] = sale();
    wire["incomeDcf"]["residual"]["exitExpenses"][0]["source"]["evidenceIds"] =
        json!([Uuid::new_v4()]);
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("evidência"), "{error}");

    let mut wire = document();
    wire["incomeDcf"] = sale();
    wire["incomeSchedule"].as_object_mut().unwrap().remove("discountRate");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("taxa de desconto"), "{error}");
}
