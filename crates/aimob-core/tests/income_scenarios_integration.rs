//! R5 offline: os cenários vivem no documento do caso, partem da família declarada nele e são
//! selados a cada revisão. A análise e o laudo resolvem a revisão selada pedida, com os selos do
//! documento e do resultado; nada mais é gravado e nenhuma revisão anterior é recalculada.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::canonical::canonical_hash;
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
    json!({"state": "declared", "statement": "Pesquisa de mercado.", "ascertainedAt": "2026-12-01"})
}

fn document() -> Value {
    json!({
        "title": "Loja locada", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Loja", "values": {"area": 80.0}}],
        "sample": [], "independentVariables": [], "factors": null
    })
}

/// Aluguel 1000, sem perdas, taxa anual de 6%: 12000 / 0,06 = 200000.
fn capitalization(rent: &str, rate: &str) -> Value {
    json!({
        "monetaryBasis": {"currency": "BRL", "baseDate": "2026-12-10", "regime": "real"},
        "income": {
            "rentalBasis": "market", "grossMonthlyRent": rent, "rentSource": declared(),
            "vacancyRate": "0", "vacancySource": declared(),
            "defaultRate": "0", "defaultSource": declared(),
            "expenses": [], "recoveries": []
        },
        "stabilization": declared(),
        "capitalizationRate": {"value": rate, "period": "annual", "regime": "real", "source": declared()}
    })
}

fn scenarios() -> Value {
    json!({
        "family": "capitalization",
        "economicNature": {"kind": "urban_property", "source": declared()},
        "base": {"name": "Base", "justification": "Aluguel de mercado vigente."},
        "adverse": {"name": "Adverso", "justification": "Retração.",
            "premises": {"family": "capitalization", "capitalization": capitalization("900", "0.08")}},
        "favorable": {"name": "Favorável", "justification": "Recuperação.",
            "premises": {"family": "capitalization", "capitalization": capitalization("1100", "0.05")}},
        "sensitivities": [{"id": "taxa", "dimension": "rate", "justification": "Faixa de taxas da pesquisa.",
            "premises": {"family": "capitalization", "capitalization": capitalization("1000", "0.05")}}],
        "choice": {"scenario": "base", "justification": "Condição vigente demonstrada.",
            "professionalName": "Responsável", "professionalRegistration": "CREA 0000"}
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn scenarios_are_sealed_with_the_revision_and_the_report_carries_its_seals() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();

    // Sem a família declarada no caso, não há base para os cenários.
    let mut wire = document();
    wire["incomeScenarios"] = scenarios();
    let error = service
        .update_appraisal(created.id, 1, parse(wire.clone()), "Declara os cenários da renda.")
        .unwrap_err();
    assert!(error.to_string().contains("declare-a primeiro"), "{error}");

    wire["incomeCapitalization"] = capitalization("1000", "0.06");
    let updated = service
        .update_appraisal(created.id, 1, parse(wire), "Declara os cenários da renda.")
        .unwrap();
    let report = service.income_scenarios(created.id, updated.revision).unwrap();
    assert_eq!(report.revision, updated.revision);
    assert_eq!(report.document_hash, updated.document_hash);
    assert_eq!(report.assembly_version, "income-scenarios:1.0.0");
    assert_eq!(report.state, "evidence_draft");
    let analysis = serde_json::to_value(&report.analysis).unwrap();
    assert_eq!(report.result_hash, canonical_hash(&analysis).unwrap());
    let values: Vec<&str> = analysis["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["value"]["amount"].as_str().unwrap())
        .collect();
    assert_eq!(values, ["200000", "135000", "264000"]);
    // Fontes declaradas: a única recusa da escolha é o contrato sem qualificação.
    assert_eq!(analysis["adoption"]["chosenScenarioRefusals"], json!(["contract_not_qualified"]));
    assert_eq!(
        analysis["adoption"]["refusals"],
        json!(["contract_not_qualified", "chosen_scenario_refused"])
    );

    let bytes = service.income_scenarios_docx(created.id, updated.revision).unwrap();
    assert_eq!(bytes, service.income_scenarios_docx(created.id, updated.revision).unwrap());
    assert!(String::from_utf8_lossy(&bytes).contains(&report.result_hash));
    assert!(service.income_scenarios(created.id, 1).is_err(), "revisão anterior intacta");
}

#[test]
fn scenario_sources_must_cite_evidence_of_the_case_and_its_base_date() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let mut wire = document();
    wire["incomeCapitalization"] = capitalization("1000", "0.06");
    wire["incomeScenarios"] = scenarios();
    wire["incomeScenarios"]["economicNature"]["source"]["evidenceIds"] =
        json!([Uuid::new_v4().to_string()]);
    let error = service
        .update_appraisal(created.id, 1, parse(wire.clone()), "Declara os cenários da renda.")
        .unwrap_err();
    assert!(error.to_string().contains("evidência"), "{error}");

    wire["incomeScenarios"] = scenarios();
    wire["incomeScenarios"]["adverse"]["premises"]["capitalization"]["monetaryBasis"]["baseDate"] =
        json!("2026-11-10");
    let error = service
        .update_appraisal(created.id, 1, parse(wire.clone()), "Declara os cenários da renda.")
        .unwrap_err();
    assert!(error.to_string().contains("Cenário adverso “Adverso”"), "{error}");

    // Evidência retirada do caso que só um cenário ainda cita.
    wire["incomeScenarios"] = scenarios();
    wire["incomeScenarios"]["favorable"]["premises"]["capitalization"]["stabilization"]["evidenceIds"] =
        json!([Uuid::new_v4().to_string()]);
    let error = service
        .update_appraisal(created.id, 1, parse(wire), "Declara os cenários da renda.")
        .unwrap_err();
    assert!(error.to_string().contains("Cenário favorável “Favorável”"), "{error}");
    assert!(error.to_string().contains("evidência"), "{error}");
}
