//! C1 offline: fontes, áreas e composição do custo vivem no documento do caso, são seladas a cada
//! revisão e conferidas pelo núcleo contra a data-base e as evidências do caso. A consulta compõe
//! a reprodução da revisão selada pedida; nada é gravado e nenhuma revisão anterior é
//! recalculada. A prévia de importação não toca o caso.

use aimob_core::cost_import::{ImportRequest, IssueCode, SourceKind, preview};
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::financial::cost::{ImportLocale, Price, Refusal, SourceData};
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
        "title": "Casa térrea", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área construída", "unit": "m²"}],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Casa", "values": {"area": 100.0}}],
        "sample": [], "independentVariables": [], "factors": null
    })
}

fn declared(statement: &str) -> Value {
    json!({"state": "declared", "statement": statement})
}

fn composition(base_date: &str) -> Value {
    json!({
        "currency": "BRL", "baseDate": base_date,
        "sources": [{
            "id": "sinapi", "title": "Composições sintéticas", "issuer": "Emissor sintético",
            "publication": "DEMO 2026-11", "competence": "2026-11",
            "dateStatement": "Competência mensal da tabela.", "region": {"state": "RS"},
            "chargeRegime": declared("Não desonerado."), "conditionsOfUse": "Referência de teste.",
            "data": {"kind": "budget", "rows": [
                {"id": "r1", "serviceKey": "alvenaria", "code": "87503", "description": "Alvenaria",
                 "unit": "m2", "unitCost": {"state": "declared", "value": "85.50"}}
            ]},
            "coverage": [{"key": "bdi", "state": "excluded", "statement": "A tabela não inclui BDI."}]
        }],
        "components": [{
            "method": "budget", "id": "casa", "designation": "Casa", "scopeKeys": ["alvenaria"],
            "lines": [{"id": "l1", "serviceKey": "alvenaria", "quantity": "120",
                "quantityBasis": declared("Levantamento em projeto."), "unit": "m2",
                "sourceId": "sinapi", "rowId": "r1"}],
            "incidence": {"state": "declared", "rates": [{"role": "bdi", "base": "direct",
                "term": {"state": "declared", "value": "0.25", "coverageKey": "bdi",
                    "statement": "BDI calculado na memória."}}]},
            "coverage": [{"key": "bdi", "treatment": "additional", "statement": "BDI fora da tabela."}]
        }]
    })
}

fn parse(wire: Value) -> Document {
    serde_json::from_value(wire).expect("document")
}

#[test]
fn the_composition_is_sealed_with_the_revision_and_reproduced_from_it() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    assert!(service.cost_reproduction(created.id, 1).is_err(), "caso sem composição");

    let mut wire = document();
    wire["costComposition"] = composition("2026-12-10");
    let updated = service
        .update_appraisal(created.id, 1, parse(wire), "Declara a composição do custo.")
        .unwrap();
    let reproduction = service.cost_reproduction(created.id, updated.revision).unwrap();
    // À mão: 120 × 85,50 = 10 260; BDI 25% sobre o direto: 10 260 + 2 565 = 12 825.
    assert_eq!(reproduction.total.as_ref().unwrap().exact, "12825");
    assert_eq!(reproduction.scope, "improvements_only");
    assert!(reproduction.refusals.contains(&Refusal::SourcesNotQualified));
    assert!(!reproduction.adoption_eligible);
    let stored = serde_json::to_value(&updated.document).unwrap();
    assert_eq!(stored["costComposition"]["sources"][0]["competence"], "2026-11");

    let mut wire = serde_json::to_value(&updated.document).unwrap();
    wire["costComposition"]["components"][0]["lines"][0]["quantity"] = json!("100");
    let next = service
        .update_appraisal(created.id, updated.revision, parse(wire), "Corrige a quantidade.")
        .unwrap();
    let later = service.cost_reproduction(created.id, next.revision).unwrap();
    assert_eq!(later.total.as_ref().unwrap().exact, "10687.5");
    let earlier = service.cost_reproduction(created.id, updated.revision).unwrap();
    assert_eq!(earlier.total.as_ref().unwrap().exact, "12825", "história preservada");
    assert!(service.cost_reproduction(created.id, 1).is_err(), "revisão anterior intacta");
}

#[test]
fn a_case_without_composition_keeps_its_canonical_document() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let wire = serde_json::to_value(&created.document).unwrap();
    assert!(wire.get("costComposition").is_none());
}

#[test]
fn the_core_refuses_a_foreign_base_date_or_evidence_or_land() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire["costComposition"] = composition("2026-12-09");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("data-base"), "{error}");

    let mut wire = document();
    wire["costComposition"] = composition("2026-12-10");
    let foreign = Uuid::new_v4();
    wire["costComposition"]["components"][0]["lines"][0]["quantityBasis"]["evidenceIds"] =
        json!([foreign]);
    let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
    assert!(
        error
            .contains(&format!("A declaração component:casa do custo cita a evidência {foreign},")),
        "{error}"
    );

    let mut wire = document();
    wire["costComposition"] = composition("2026-12-10");
    wire["costComposition"]["landValue"] = json!("300000");
    assert!(serde_json::from_value::<Document>(wire).is_err(), "terreno não entra no custo");
}

fn sheet(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|row| row.iter().map(|cell| cell.to_string()).collect()).collect()
}

fn budget_mapping() -> std::collections::BTreeMap<String, String> {
    [
        ("id", "Código"),
        ("serviceKey", "Serviço"),
        ("description", "Descrição"),
        ("unit", "Unid"),
        ("unitCost", "Custo"),
    ]
    .into_iter()
    .map(|(field, column)| (field.to_string(), column.to_string()))
    .collect()
}

#[test]
fn the_import_preview_reports_every_row_and_never_turns_a_missing_price_into_zero() {
    let request = ImportRequest {
        kind: SourceKind::Budget,
        locale: ImportLocale::PtBr,
        rows: sheet(&[
            &["Código", "Serviço", "Descrição", "Unid", "Custo"],
            &["87503", "alvenaria", "Alvenaria", "m2", "1.085,50"],
            &["", "", "", "", ""],
            &["94570", "esquadrias", "Janela", "un", ""],
            &["87503", "reboco", "Reboco", "m2", "30,00"],
            &["99999", "pintura", "Pintura", "m2", "6.5"],
            &["88888", "piso", "", "m2", "40"],
            &["77777", "forro", "Forro", "m2", "-3"],
        ]),
        mapping: budget_mapping(),
    };
    let result = preview(&request).unwrap();
    let SourceData::Budget { rows } = &result.data else { panic!("orçamento") };
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].unit_cost, Price::Declared { value: "1085.5".into() });
    assert!(matches!(rows[1].unit_cost, Price::Pending { .. }), "ausente não é zero");
    let codes: Vec<_> = result.issues.iter().map(|issue| (issue.row, issue.code)).collect();
    assert_eq!(
        codes,
        [
            (3, IssueCode::BlankRow),
            (4, IssueCode::MissingPrice),
            (5, IssueCode::Duplicate),
            (6, IssueCode::InvalidPrice),
            (7, IssueCode::MissingValue),
            (8, IssueCode::InvalidPrice),
        ]
    );
    assert_eq!(result.totals.read, 7);
    assert_eq!(result.totals.accepted, 2);
    assert_eq!(result.totals.rejected, 4);
    assert_eq!(result.totals.blank, 1);
    assert_eq!(result.totals.pending_prices, 1);
    assert_eq!(result.totals.declared_unit_cost_sum, "1085.5");
}

#[test]
fn the_import_preview_requires_an_explicit_and_unambiguous_mapping() {
    let rows = sheet(&[&["Código", "Serviço", "Descrição", "Unid", "Custo"]]);
    let mut mapping = budget_mapping();
    mapping.remove("unit");
    let request =
        ImportRequest { kind: SourceKind::Budget, locale: ImportLocale::Canonical, rows, mapping };
    assert!(preview(&request).is_err(), "campo obrigatório sem coluna");

    let rows = sheet(&[&["Código", "Serviço", "Descrição", "Unid", "Custo", "Custo"]]);
    let request = ImportRequest {
        kind: SourceKind::Budget,
        locale: ImportLocale::Canonical,
        rows,
        mapping: budget_mapping(),
    };
    assert!(preview(&request).is_err(), "coluna repetida é ambígua");

    let mut mapping = budget_mapping();
    mapping.insert("standardProject".into(), "Código".into());
    let request = ImportRequest {
        kind: SourceKind::Budget,
        locale: ImportLocale::Canonical,
        rows: sheet(&[&["Código", "Serviço", "Descrição", "Unid", "Custo"]]),
        mapping,
    };
    assert!(preview(&request).is_err(), "campo CUB em fonte de orçamento");
}
