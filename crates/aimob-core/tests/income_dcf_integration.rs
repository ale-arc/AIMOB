//! R3 offline: o encerramento do DCF vive no documento do caso ao lado do cronograma da R1, é
//! selado a cada revisão e conferido pelo núcleo contra a data-base e as evidências do caso. A
//! consulta desconta a revisão selada pedida; nada é gravado e nenhuma revisão anterior é
//! recalculada.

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
    let foreign = Uuid::new_v4();
    wire["incomeDcf"]["residual"]["exitExpenses"][0]["source"]["evidenceIds"] = json!([foreign]);
    let error = service.create_appraisal(parse(wire)).unwrap_err().to_string();
    assert!(error.contains(&format!("A fonte residual:exitExpense:corretagem das premissas de renda cita a evidência {foreign},")), "{error}");

    let mut wire = document();
    wire["incomeDcf"] = sale();
    wire["incomeSchedule"].as_object_mut().unwrap().remove("discountRate");
    let error = service.create_appraisal(parse(wire)).unwrap_err();
    assert!(error.to_string().contains("taxa de desconto"), "{error}");
}

/// Caso com o horizonte máximo do cronograma, descontado a uma taxa anual: o DCF mais caro.
fn longest() -> Value {
    let mut wire = document();
    let schedule = &mut wire["incomeSchedule"];
    schedule["horizonMonths"] = json!(1200);
    schedule["monthlyFlows"] = json!(vec!["1000"; 1200]);
    schedule["discountRate"]["value"] = json!("0.1");
    schedule["discountRate"]["period"] = json!("annual");
    wire["incomeDcf"] = sale();
    wire
}

/// Medida da gravação com 1200 meses (#95), fora da suíte porque o tempo depende da máquina:
/// `cargo test -p aimob-core --test integration saving_the_longest_dcf -- --ignored --nocapture`.
#[test]
#[ignore = "medida de tempo; rode isolada"]
fn saving_the_longest_dcf_takes_less_than_100_ms() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let mut revision = created.revision;
    let times: Vec<_> = (0..5)
        .map(|round| {
            let mut wire = longest();
            wire["title"] = json!(format!("Loja com renda {round}"));
            let document = parse(wire);
            let started = Instant::now();
            revision = service
                .update_appraisal(created.id, revision, document, "Edita o caso.")
                .unwrap()
                .revision;
            started.elapsed()
        })
        .collect();
    eprintln!("gravação com DCF de 1200 meses: {times:?}");
    assert!(times.iter().all(|time| time.as_millis() < 100), "{times:?}");
}

#[test]
fn saving_refuses_every_malformed_premise_without_discounting() {
    let (_dir, service) = new_service();
    let schedule = |key: &str, value: Value| {
        let mut wire = document();
        wire["incomeDcf"] = sale();
        wire["incomeSchedule"][key] = value;
        wire
    };
    let rate = |value: &str, regime: &str| {
        schedule(
            "discountRate",
            json!({"value": value, "period": "monthly", "regime": regime, "source": declared()}),
        )
    };
    let residual = |residual: Value| {
        let mut wire = document();
        wire["incomeDcf"] = json!({ "residual": residual });
        wire
    };
    let sale_with = |key: &str, value: Value| {
        let mut closing = sale()["residual"].clone();
        closing[key] = value;
        residual(closing)
    };
    let capitalization = |months: usize, rate: &str, period: &str| {
        residual(json!({"kind": "post_horizon_capitalization",
            "monthlyNetIncome": vec!["1"; months], "incomeSource": declared(),
            "stabilization": declared(),
            "exitCapitalizationRate":
                {"value": rate, "period": period, "regime": "real", "source": declared()}}))
    };
    let discount = |rate: Value| schedule("discountRate", rate);
    let exit_in_nominal = residual(json!({"kind": "post_horizon_capitalization",
        "monthlyNetIncome": vec!["1"; 12], "incomeSource": declared(), "stabilization": declared(),
        "exitCapitalizationRate":
            {"value": "0.08", "period": "annual", "regime": "nominal", "source": declared()}}));
    let expense = sale()["residual"]["exitExpenses"][0].clone();
    let unnamed = json!({"id": " ", "amount": "10", "source": declared()});
    let negative = json!({"id": "corretagem", "amount": "-1", "source": declared()});
    let blank = json!({"state": "declared", "statement": " ", "ascertainedAt": "2026-12-01"});

    let too_many: Vec<Value> = (0..1001)
        .map(|index| json!({"id": format!("d{index}"), "amount": "0", "source": declared()}))
        .collect();

    let mut other_date = document();
    other_date["incomeDcf"] = sale();
    other_date["incomeSchedule"]["monetaryBasis"]["baseDate"] = json!("2026-12-09");

    for (case, wire, reason) in [
        ("data-base alheia", other_date, "data-base do caso"),
        ("horizonte zero", schedule("horizonMonths", json!(0)), "1 a 1200 meses"),
        ("horizonte acima do limite", schedule("horizonMonths", json!(1201)), "1 a 1200 meses"),
        ("fluxos fora do horizonte", schedule("horizonMonths", json!(3)), "um fluxo"),
        ("taxa em outro regime", rate("0.01", "nominal"), "real/nominal"),
        ("taxa de −100%", rate("-1", "real"), "100%"),
        ("taxa nula sem fundamentação", rate("0", "real"), "exige fundamentação"),
        (
            "fundamentação em taxa positiva",
            discount(json!({"value": "0.01", "period": "monthly", "regime": "real",
                "source": declared(), "nonpositiveJustification": declared()})),
            "não se aplica",
        ),
        (
            "taxa com fonte em branco",
            discount(json!({"value": "0.01", "period": "monthly", "regime": "real",
                "source": blank.clone()})),
            "fonte",
        ),
        ("fluxos com fonte em branco", schedule("flowsSource", blank.clone()), "fonte"),
        ("fluxo malformado", schedule("initialFlow", json!("1e3")), "string canônica"),
        ("preço malformado", sale_with("grossSalePrice", json!("1,5")), "string canônica"),
        (
            "ausência sem justificativa",
            residual(json!({"kind": "none_justified", "justification": blank.clone()})),
            "fonte",
        ),
        ("despesas demais", sale_with("exitExpenses", json!(too_many)), "no máximo 1000"),
        ("taxa de saída em outro regime", exit_in_nominal, "real/nominal"),
        ("preço negativo", sale_with("grossSalePrice", json!("-1")), "preço de venda"),
        ("fonte em branco", sale_with("saleSource", blank), "fonte"),
        (
            "despesa repetida",
            sale_with("exitExpenses", json!([expense.clone(), expense])),
            "repetida",
        ),
        ("despesa sem nome", sale_with("exitExpenses", json!([unnamed])), "identificador"),
        ("despesa negativa", sale_with("exitExpenses", json!([negative])), "despesa de saída"),
        ("renda de 11 meses", capitalization(11, "0.08", "annual"), "12 meses"),
        ("taxa de saída mensal", capitalization(12, "0.08", "monthly"), "anual"),
        ("taxa de saída nula", capitalization(12, "0", "annual"), "capitalização"),
    ] {
        let error = service.create_appraisal(parse(wire)).expect_err(case).to_string();
        assert!(error.contains(reason), "{case}: {error}");
    }
    let mut two_closings = sale();
    two_closings["residual"]["justification"] = declared();
    assert!(serde_json::from_value::<aimob_core::income_dcf::Dcf>(two_closings).is_err());
}

/// A recusa que depende do valor presente sai só na consulta; gravar não desconta (#95).
#[test]
fn a_line_that_rounds_to_zero_is_saved_and_refused_by_the_query() {
    let (_dir, service) = new_service();
    let mut wire = document();
    wire["incomeSchedule"]["monthlyFlows"][0] = json!("0.000000001");
    wire["incomeDcf"] = sale();
    let created = service.create_appraisal(parse(wire)).unwrap();
    let error = service.income_dcf(created.id, created.revision).unwrap_err().to_string();
    assert!(error.contains("publicado como zero"), "{error}");
}
