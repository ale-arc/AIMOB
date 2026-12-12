//! R4 offline: o involutivo vive no documento do caso, é selado a cada revisão e conferido pelo
//! núcleo contra a data-base e as evidências do caso. A consulta resolve a revisão selada
//! pedida; nada é gravado e nenhuma revisão anterior é recalculada.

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
    json!({"state": "declared", "statement": "Orçamento do projeto.", "ascertainedAt": "2026-12-01"})
}

fn document() -> Value {
    json!({
        "title": "Terreno para incorporação", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área do terreno", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Terreno", "values": {"area": 500.0}}],
        "sample": [], "independentVariables": [], "factors": null
    })
}

/// Q2 do corpus independente: P = 1070, Σ αt·DFt = 0,07, V0 = 1000.
fn involutive() -> Value {
    json!({
        "monetaryBasis": {"currency": "BRL", "baseDate": "2026-12-10", "regime": "real"},
        "horizonMonths": 1,
        "discountRate": {"value": "0.01", "period": "monthly", "regime": "real", "source": declared()},
        "project": {
            "declaration": "Aproveitamento hipotético de uma unidade.", "source": declared(),
            "products": [{"id": "apto", "designation": "Apartamento", "unit": "un",
                "totalQuantity": "1", "unitPrice": "1070", "source": declared()}],
            "budgets": [{"id": "obra", "kind": "construction", "description": "Obra.",
                "scopeKeys": ["estrutura"], "amount": "0", "source": declared()}]
        },
        "sales": [{"id": "v0", "month": 0, "productId": "apto", "quantity": "1", "source": declared()}],
        "payments": [{"id": "p0", "month": 0, "budgetId": "obra", "amount": "0", "source": declared()}],
        "residual": {"kind": "none_justified", "justification": declared()},
        "acquisitionCharges": [
            {"id": "itbi", "month": 0, "coefficient": "0.02", "source": declared()},
            {"id": "registro", "month": 1, "coefficient": "0.0505", "source": declared()}
        ]
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn the_involutive_is_sealed_with_the_revision_and_solves_the_land() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.involutive(created.id, 1).is_err(), "caso sem involutivo");

    let mut wire = document();
    wire["involutive"] = involutive();
    let updated =
        service.update_appraisal(created.id, 1, parse(wire), "Declara o involutivo.").unwrap();
    let valuation = service.involutive(created.id, updated.revision).unwrap();
    assert_eq!(valuation.value.amount, "1000");
    assert_eq!(valuation.development.present_value.amount, "1070");
    assert_eq!(valuation.acquisition.reconciliation.amount, "1070");
    assert!(valuation.pending_premises.is_empty());
    assert_eq!(valuation.refusals, [Refusal::ContractNotQualified]);
    assert!(!valuation.adoption_eligible);
    let stored = serde_json::to_value(&updated.document).unwrap();
    assert_eq!(stored["involutive"]["acquisitionCharges"][1]["coefficient"], "0.0505");
    assert!(service.involutive(created.id, 1).is_err(), "revisão anterior intacta");
}

#[test]
fn the_core_refuses_another_base_date_or_foreign_evidence() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire["involutive"] = involutive();
    wire["involutive"]["monetaryBasis"]["baseDate"] = json!("2026-12-01");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("data-base"), "{error}");

    let mut wire = document();
    wire["involutive"] = involutive();
    wire["involutive"]["acquisitionCharges"][0]["source"]["evidenceIds"] = json!([Uuid::new_v4()]);
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("evidência"), "{error}");

    let mut wire = document();
    wire["involutive"] = involutive();
    wire["involutive"]["project"]["budgets"][0]["amount"] = json!("5");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("não conciliam o orçamento obra"), "{error}");

    let mut wire = document();
    wire["involutive"] = involutive();
    wire["involutive"]["sales"][0]["productId"] = json!("retirado");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("Venda v0: o produto retirado"), "{error}");
}
