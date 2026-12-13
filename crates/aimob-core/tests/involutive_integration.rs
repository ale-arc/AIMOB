//! R4 offline: o involutivo vive no documento do caso, é selado a cada revisão e conferido pelo
//! núcleo contra a data-base e as evidências do caso. A consulta resolve a revisão selada
//! pedida; nada é gravado e nenhuma revisão anterior é recalculada.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::financial::income::dcf::Refusal;
use serde_json::{Value, json};
use std::time::Instant;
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
    let foreign = Uuid::new_v4();
    wire["involutive"]["acquisitionCharges"][0]["source"]["evidenceIds"] = json!([foreign]);
    let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
    assert!(
        error.contains(&format!(
            "A fonte acquisitionCharge:itbi das premissas de renda cita a evidência {foreign},"
        )),
        "{error}"
    );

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

/// Medida da gravação com involutivo de 1200 meses a taxa anual (#149), fora da suíte porque o
/// tempo depende da máquina:
/// `cargo test -p aimob-core --test integration saving_the_longest_involutive -- --ignored --nocapture`.
#[test]
#[ignore = "medida de tempo; rode isolada"]
fn saving_the_longest_involutive_takes_less_than_100_ms() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let mut wire = document();
    wire["involutive"] = involutive();
    wire["involutive"]["horizonMonths"] = json!(1200);
    wire["involutive"]["discountRate"]["value"] = json!("0.1");
    wire["involutive"]["discountRate"]["period"] = json!("annual");
    let mut revision = created.revision;
    let times: Vec<_> = (0..5)
        .map(|round| {
            wire["title"] = json!(format!("Terreno para incorporação {round}"));
            let document = parse(wire.clone());
            let started = Instant::now();
            revision = service
                .update_appraisal(created.id, revision, document, "Edita o caso.")
                .unwrap()
                .revision;
            started.elapsed()
        })
        .collect();
    eprintln!("gravação com involutivo de 1200 meses: {times:?}");
    assert!(times.iter().all(|time| time.as_millis() < 100), "{times:?}");
}

/// A recusa que depende do valor presente sai só na consulta; gravar não desconta (#149).
#[test]
fn a_line_that_rounds_to_zero_is_saved_and_refused_by_the_query() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire["involutive"] = involutive();
    wire["involutive"]["project"]["products"][0]["unitPrice"] = json!("0.000000001");
    let created = service.create_appraisal(parse(wire)).unwrap();
    let error = service.involutive(created.id, created.revision).unwrap_err().to_string();
    assert!(error.contains("publicado como zero"), "{error}");
}

#[test]
fn saving_refuses_every_malformed_premise_without_discounting() {
    let (_dir, service) = new_service();
    let set = |pointer: &str, value: Value| {
        let mut wire = document();
        wire["involutive"] = involutive();
        *wire.pointer_mut(&format!("/involutive{pointer}")).expect(pointer) = value;
        wire
    };
    let charge = involutive()["acquisitionCharges"][0].clone();
    let blank = json!({"state": "declared", "statement": " ", "ascertainedAt": "2026-12-01"});
    for (case, wire, reason) in [
        ("horizonte zero", set("/horizonMonths", json!(0)), "1 a 1200 meses"),
        ("projeto sem declaração", set("/project/declaration", json!(" ")), "aproveitamento"),
        ("sem produto", set("/project/products", json!([])), "1 a 1000 produtos"),
        ("estoque fracionado", set("/project/products/0/totalQuantity", json!("1.5")), "inteiro"),
        ("orçamento sem cobertura", set("/project/budgets/0/scopeKeys", json!([])), "coberturas"),
        ("venda fora do horizonte", set("/sales/0/month", json!(2)), "fora do horizonte"),
        ("absorção acima do estoque", set("/sales/0/quantity", json!("2")), "excede o estoque"),
        ("orçamento alheio", set("/payments/0/budgetId", json!("outro")), "orçamento outro"),
        ("residual sem fonte", set("/residual/justification", blank), "fonte"),
        (
            "renda de estoque já vendido",
            set(
                "/residual",
                json!({"kind": "post_horizon_capitalization", "retainedProductIds": ["apto"],
                    "monthlyNetIncome": vec!["1"; 12], "incomeSource": declared(),
                    "stabilization": declared(), "exitCapitalizationRate":
                        {"value": "0.08", "period": "annual", "regime": "real", "source": declared()}}),
            ),
            "não tem estoque",
        ),
        (
            "encargo repetido",
            set("/acquisitionCharges", json!([charge.clone(), charge])),
            "identificador único",
        ),
        ("encargo negativo", set("/acquisitionCharges/0/coefficient", json!("-1")), "negativo"),
        ("taxa de −100%", set("/discountRate/value", json!("-1")), "100%"),
        ("taxa em outro regime", set("/discountRate/regime", json!("nominal")), "real/nominal"),
    ] {
        let error = service.create_appraisal(parse(wire)).expect_err(case).to_string();
        assert!(error.contains(reason), "{case}: {error}");
    }
}
