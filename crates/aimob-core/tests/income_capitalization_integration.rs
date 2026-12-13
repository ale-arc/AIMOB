//! R2 offline: as premissas da capitalização direta vivem no documento do caso, são seladas a
//! cada revisão e conferidas pelo núcleo contra a data-base e as evidências do caso. A consulta
//! capitaliza a revisão selada pedida; nada é gravado e nenhuma revisão anterior é recalculada.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::financial::income::capitalization::Refusal;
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

fn declared() -> Value {
    json!({"state": "declared", "statement": "Contrato de locação.", "ascertainedAt": "2026-12-01"})
}

fn capitalization(base_date: &str) -> Value {
    json!({
        "monetaryBasis": {"currency": "BRL", "baseDate": base_date, "regime": "real"},
        "income": {
            "rentalBasis": "contract", "grossMonthlyRent": "5000.00", "rentSource": declared(),
            "vacancyRate": "0.05", "vacancySource": declared(),
            "defaultRate": "0", "defaultSource": declared(),
            "expenses": [{"id": "iptu", "kind": "operation_tax", "amount": "350", "payer": "owner",
                "includedInNetIncome": true, "source": declared()}],
            "recoveries": []
        },
        "stabilization": {"state": "pending", "statement": "Ocupação estável a demonstrar."},
        "capitalizationRate": {"value": "0.08", "period": "annual", "regime": "real", "source": declared()}
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn the_capitalization_is_sealed_with_the_revision_and_computed_from_it() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.income_capitalization(created.id, 1).is_err(), "caso sem capitalização");

    let mut wire = document();
    wire["incomeCapitalization"] = capitalization("2026-12-10");
    let updated = service
        .update_appraisal(created.id, 1, parse(wire), "Declara a capitalização da renda.")
        .unwrap();
    let valuation = service.income_capitalization(created.id, updated.revision).unwrap();
    // À mão: 5000 − 250 de vacância − 350 de IPTU = 4400; 12 × 4400 / 0,08 = 660000.
    assert_eq!(valuation.formation.net_monthly_income.exact, "4400");
    assert_eq!(valuation.value.amount, "660000");
    assert_eq!(valuation.pending_premises, ["stabilization"]);
    assert!(valuation.refusals.contains(&Refusal::StabilizationNotDemonstrated));
    assert!(!valuation.adoption_eligible);
    let stored = serde_json::to_value(&updated.document).unwrap();
    assert_eq!(stored["incomeCapitalization"]["income"]["grossMonthlyRent"], "5000.00");

    let history = service.list_appraisal_history(created.id).unwrap();
    assert_eq!(history.len(), 2);
    assert!(service.income_capitalization(created.id, 1).is_err(), "revisão anterior intacta");
}

#[test]
fn a_case_without_capitalization_keeps_its_canonical_document() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let wire = serde_json::to_value(&created.document).unwrap();
    assert!(wire.get("incomeCapitalization").is_none());
}

#[test]
fn the_core_refuses_a_foreign_base_date_or_evidence() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire["incomeCapitalization"] = capitalization("2026-12-09");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("data-base"), "{error}");

    let mut wire = document();
    wire["incomeCapitalization"] = capitalization("2026-12-10");
    let foreign = Uuid::new_v4();
    wire["incomeCapitalization"]["income"]["expenses"][0]["source"]["evidenceIds"] =
        json!([foreign]);
    let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
    assert!(
        error.contains(&format!(
            "A fonte expense:iptu das premissas de renda cita a evidência {foreign},"
        )),
        "{error}"
    );

    let mut wire = document();
    wire["incomeCapitalization"] = capitalization("2026-12-10");
    wire["incomeCapitalization"]["income"]["vacancyRate"] = json!("1.5");
    assert!(service.create_appraisal(parse(wire)).is_err(), "premissa inválida não é gravada");
}

#[test]
fn an_orphan_recovery_is_refused_naming_the_recovery_and_the_expense() {
    let iptu = |payer: &str| {
        json!([{"id": "iptu", "kind": "operation_tax", "amount": "350", "payer": payer,
            "includedInNetIncome": false, "source": declared()}])
    };
    for (expenses, reason) in [
        (iptu("tenant"), "não abate a renda líquida"),
        (iptu("owner"), "não abate a renda líquida"),
        (json!([]), "não está declarada"),
    ] {
        let (_dir, service) = new_service();
        let mut wire = document();
        wire["incomeCapitalization"] = capitalization("2026-12-10");
        let income = &mut wire["incomeCapitalization"]["income"];
        income["expenses"] = expenses;
        income["recoveries"] = json!([
            {"id": "reembolso", "expenseId": "iptu", "amount": "100", "source": declared()}
        ]);
        let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
        assert!(error.contains("recuperação reembolso"), "{error}");
        assert!(error.contains("despesa iptu"), "{error}");
        assert!(error.contains(reason), "{error}");
    }
}
