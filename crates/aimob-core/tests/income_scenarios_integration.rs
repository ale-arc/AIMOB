//! R5 offline: os cenários vivem no documento do caso, partem da família declarada nele e são
//! selados a cada revisão. A análise e o laudo resolvem a revisão selada pedida, com os selos do
//! documento e do resultado; nada mais é gravado e nenhuma revisão anterior é recalculada.

use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::canonical::canonical_hash;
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

/// Premissas da família DCF no horizonte máximo, descontadas a uma taxa anual: o caso mais caro.
fn longest_dcf(flow: &str) -> Value {
    json!({
        "family": "dcf",
        "schedule": {
            "monetaryBasis": {"currency": "BRL", "baseDate": "2026-12-10", "regime": "real"},
            "horizonMonths": 1200, "initialFlow": "-100", "monthlyFlows": vec![flow; 1200],
            "flowsSource": declared(),
            "discountRate": {"value": "0.1", "period": "annual", "regime": "real", "source": declared()}
        },
        "dcf": {"residual": {"kind": "none_justified", "justification": declared()}}
    })
}

/// Medida da gravação com DCF de 1200 meses e três cenários (#149), fora da suíte porque o tempo
/// depende da máquina:
/// `cargo test -p aimob-core --test integration saving_the_longest_scenarios -- --ignored --nocapture`.
#[test]
#[ignore = "medida de tempo; rode isolada"]
fn saving_the_longest_scenarios_takes_less_than_100_ms() {
    let (_dir, service) = new_service();
    let created = service.create_appraisal(parse(document())).unwrap();
    let base = longest_dcf("1000");
    let mut wire = document();
    wire["incomeSchedule"] = base["schedule"].clone();
    wire["incomeDcf"] = base["dcf"].clone();
    wire["incomeScenarios"] = scenarios();
    wire["incomeScenarios"]["family"] = json!("dcf");
    wire["incomeScenarios"]["adverse"]["premises"] = longest_dcf("900");
    wire["incomeScenarios"]["favorable"]["premises"] = longest_dcf("1100");
    wire["incomeScenarios"]["sensitivities"] = json!([]);
    let mut revision = created.revision;
    let times: Vec<_> = (0..5)
        .map(|round| {
            wire["title"] = json!(format!("Loja locada {round}"));
            let document = parse(wire.clone());
            let started = Instant::now();
            revision = service
                .update_appraisal(created.id, revision, document, "Edita o caso.")
                .unwrap()
                .revision;
            started.elapsed()
        })
        .collect();
    eprintln!("gravação com DCF de 1200 meses e três cenários: {times:?}");
    assert!(times.iter().all(|time| time.as_millis() < 100), "{times:?}");
}

/// Caso com a capitalização e os três cenários dela, uma sensibilidade e a escolha, tudo válido.
fn with_scenarios() -> Value {
    let mut wire = document();
    wire["incomeCapitalization"] = capitalization("1000", "0.06");
    wire["incomeScenarios"] = scenarios();
    wire
}

/// Caso da família DCF: cada conjunto de premissas difere só no fluxo do mês 1.
fn with_dcf_scenarios(flow: &str, adverse: &str, favorable: &str) -> Value {
    let premises = |flow: &str| {
        let mut premises = longest_dcf("0");
        premises["schedule"]["horizonMonths"] = json!(1);
        premises["schedule"]["monthlyFlows"] = json!([flow]);
        premises
    };
    let base = premises(flow);
    let mut wire = document();
    wire["incomeSchedule"] = base["schedule"].clone();
    wire["incomeDcf"] = base["dcf"].clone();
    wire["incomeScenarios"] = scenarios();
    wire["incomeScenarios"]["family"] = json!("dcf");
    wire["incomeScenarios"]["adverse"]["premises"] = premises(adverse);
    wire["incomeScenarios"]["favorable"]["premises"] = premises(favorable);
    wire["incomeScenarios"]["sensitivities"] = json!([]);
    wire
}

/// Projeto de uma unidade, vendida no fim do mês 1.
fn involutive(price: &str) -> Value {
    json!({
        "monetaryBasis": {"currency": "BRL", "baseDate": "2026-12-10", "regime": "real"},
        "horizonMonths": 1,
        "discountRate": {"value": "0.01", "period": "monthly", "regime": "real", "source": declared()},
        "project": {
            "declaration": "Aproveitamento hipotético de uma unidade.", "source": declared(),
            "products": [{"id": "apto", "designation": "Apartamento", "unit": "un",
                "totalQuantity": "1", "unitPrice": price, "source": declared()}],
            "budgets": [{"id": "obra", "kind": "construction", "description": "Obra.",
                "scopeKeys": ["estrutura"], "amount": "0", "source": declared()}]
        },
        "sales": [{"id": "v0", "month": 1, "productId": "apto", "quantity": "1", "source": declared()}],
        "payments": [{"id": "p0", "month": 0, "budgetId": "obra", "amount": "0", "source": declared()}],
        "residual": {"kind": "none_justified", "justification": declared()},
        "acquisitionCharges": []
    })
}

fn with_involutive_scenarios(base: &str, adverse: &str, favorable: &str) -> Value {
    let mut wire = document();
    wire["involutive"] = involutive(base);
    wire["incomeScenarios"] = scenarios();
    wire["incomeScenarios"]["family"] = json!("involutive");
    for (role, price) in [("adverse", adverse), ("favorable", favorable)] {
        wire["incomeScenarios"][role]["premises"] =
            json!({"family": "involutive", "involutive": involutive(price)});
    }
    wire["incomeScenarios"]["sensitivities"] = json!([]);
    wire
}

/// Gravar não calcula a análise, mas toda recusa de forma continua na gravação (#149).
#[test]
fn saving_refuses_every_malformed_declaration() {
    let (_dir, service) = new_service();
    service.create_appraisal(parse(with_scenarios())).expect("o caso de partida é válido");
    service
        .create_appraisal(parse(with_dcf_scenarios("101", "91", "111")))
        .expect("o caso de partida do DCF é válido");
    let set = |pointer: &str, value: Value| {
        let mut wire = with_scenarios();
        *wire.pointer_mut(&format!("/incomeScenarios{pointer}")).expect(pointer) = value;
        wire
    };
    let dcf = |pointer: &str, value: Value| {
        let mut wire = with_dcf_scenarios("101", "91", "111");
        *wire.pointer_mut(&format!("/incomeScenarios{pointer}")).expect(pointer) = value;
        wire
    };
    let premises = |rent: &str, rate: &str| json!({"family": "capitalization", "capitalization": capitalization(rent, rate)});
    let blank = json!({"state": "declared", "statement": " ", "ascertainedAt": "2026-12-01"});
    let rate = scenarios()["sensitivities"][0].clone();
    let numbered: Vec<Value> = (0..101)
        .map(|index| {
            let mut sensitivity = rate.clone();
            sensitivity["id"] = json!(format!("s{index}"));
            sensitivity
        })
        .collect();
    let mut dcf_without_rate = with_dcf_scenarios("101", "91", "111");
    dcf_without_rate["incomeScenarios"]["adverse"]["premises"]["schedule"]
        .as_object_mut()
        .unwrap()
        .remove("discountRate");
    let mut dcf_declared = with_scenarios();
    dcf_declared["incomeScenarios"]["family"] = json!("dcf");
    dcf_declared["incomeSchedule"] = longest_dcf("1000")["schedule"].clone();
    dcf_declared["incomeDcf"] = longest_dcf("1000")["dcf"].clone();
    // A família mudou no caso depois de declarados os cenários, que ficaram com as premissas antigas.
    let mut outdated_basis = with_scenarios();
    outdated_basis["incomeCapitalization"]["monetaryBasis"]["regime"] = json!("nominal");
    outdated_basis["incomeCapitalization"]["capitalizationRate"]["regime"] = json!("nominal");
    let mut outdated_sensitivity = with_scenarios();
    outdated_sensitivity["incomeCapitalization"]["income"]["rentalBasis"] = json!("contract");

    let adverse = "Cenário adverso “Adverso”";
    let favorable = "Cenário favorável “Favorável”";
    let sensitivity = "Sensibilidade “taxa”";
    for (case, wire, reasons) in [
        ("família dos cenários", dcf_declared, [adverse, "a família do base"]),
        ("cenário desatualizado", outdated_basis, [adverse, "readote as premissas do base"]),
        ("sensibilidade desatualizada", outdated_sensitivity, [sensitivity, "rentalBasis"]),
        ("natureza sem fonte", set("/economicNature/source", blank.clone()), ["fonte", ""]),
        ("base sem nome", set("/base/name", json!(" ")), ["nome ao cenário base", ""]),
        ("base sem justificativa", set("/base/justification", json!("")), ["cenário base", ""]),
        ("nomes iguais", set("/favorable/name", json!("Base")), ["nomes distintos", ""]),
        ("adverso sem nome", set("/adverse/name", json!("")), ["Cenário adverso", "dê nome"]),
        (
            "favorável sem justificativa",
            set("/favorable/justification", json!(" ")),
            [favorable, "justifique o cenário"],
        ),
        (
            "adverso igual ao base",
            set("/adverse/premises", premises("1000", "0.06")),
            [adverse, "não altera premissa"],
        ),
        (
            "favorável com premissa inválida",
            set("/favorable/premises", premises("-1", "0.05")),
            [favorable, "aluguel bruto"],
        ),
        ("sensibilidades demais", set("/sensitivities", json!(numbered)), ["no máximo 100", ""]),
        ("sensibilidade sem nome", set("/sensitivities/0/id", json!("")), ["Identifique", ""]),
        (
            "sensibilidade repetida",
            set("/sensitivities", json!([rate.clone(), rate])),
            [sensitivity, "identificador único"],
        ),
        (
            "faixa sem justificativa",
            set("/sensitivities/0/justification", json!("")),
            [sensitivity, "justifique a faixa"],
        ),
        (
            "dimensão de outra família",
            set("/sensitivities/0/dimension", json!("absorption")),
            [sensitivity, "não pertence à família"],
        ),
        (
            "sensibilidade em duas dimensões",
            set("/sensitivities/0/premises", premises("900", "0.05")),
            [sensitivity, "só premissas da dimensão"],
        ),
        (
            "sensibilidade com premissa inválida",
            set("/sensitivities/0/premises", premises("1000", "0")),
            [sensitivity, "capitalização"],
        ),
        (
            "escolha sem justificativa",
            set("/choice/justification", json!(" ")),
            ["Justifique a escolha", ""],
        ),
        (
            "escolha sem responsável",
            set("/choice/professionalName", json!("")),
            ["responsável pela escolha", ""],
        ),
        (
            "escolha sem registro",
            set("/choice/professionalRegistration", json!("")),
            ["registro profissional", ""],
        ),
        (
            "DCF com taxa de −100%",
            dcf("/adverse/premises/schedule/discountRate/value", json!("-1")),
            [adverse, "100%"],
        ),
        ("DCF sem taxa", dcf_without_rate, [adverse, "taxa de desconto"]),
        (
            "involutivo com preço negativo",
            with_involutive_scenarios("1000", "900", "-1"),
            [favorable, "preço unitário"],
        ),
        (
            "DCF com fluxos fora do horizonte",
            dcf("/favorable/premises/schedule/monthlyFlows", json!(["111", "1"])),
            [favorable, "um fluxo"],
        ),
        (
            "DCF com ausência sem justificativa",
            dcf("/adverse/premises/dcf/residual/justification", blank),
            [adverse, "fonte"],
        ),
    ] {
        let error = service.create_appraisal(parse(wire)).expect_err(case).to_string();
        for reason in reasons {
            assert!(error.contains(reason), "{case}: {error}");
        }
    }
}

/// A recusa que depende do valor calculado sai só na consulta e no laudo, citando o cenário.
#[test]
fn a_scenario_that_cannot_be_calculated_is_saved_and_refused_by_the_query() {
    let (_dir, service) = new_service();
    let mut far_apart = with_scenarios();
    far_apart["incomeScenarios"]["adverse"]["premises"]["capitalization"] =
        capitalization("0.0000000000000000000000001", "0.08");
    let zero = "publicado como zero";
    for (wire, scenario, reason) in [
        (with_dcf_scenarios("0.000000001", "91", "111"), "Cenário base “Base”", zero),
        (with_dcf_scenarios("101", "0.000000001", "111"), "Cenário adverso “Adverso”", zero),
        (
            with_involutive_scenarios("1000", "900", "0.000000001"),
            "Cenário favorável “Favorável”",
            zero,
        ),
        // Os dois valores saem; só a diferença entre eles não cabe no decimal exato.
        (far_apart, "Cenário adverso “Adverso”", "96 bits"),
    ] {
        let created = service.create_appraisal(parse(wire)).unwrap();
        for error in [
            service.income_scenarios(created.id, created.revision).unwrap_err(),
            service.income_scenarios_docx(created.id, created.revision).unwrap_err(),
        ] {
            let error = error.to_string();
            assert!(error.contains(scenario), "{error}");
            assert!(error.contains(reason), "{error}");
        }
    }
}
