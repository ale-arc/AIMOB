//! Contrato do método evolutivo (C3). Os valores esperados vêm da aritmética à mão e dos oráculos
//! independentes da decisão canônica (#660: VT=300.000, CB=364.000, FC=1,05 → VI=697.200), nunca do
//! próprio motor. Os casos de recusa seguem `aimob-privado@85cf6cf5`
//! (`cost_evolutive_contract.rs` e `cost_evolutive_land_contract.rs`), refeitos sobre o documento do
//! caso em vez de registros de execução.
use aimob_engine::canonical::canonical_hash;
use aimob_engine::financial::cost::Composition;
use aimob_engine::financial::cost::depreciation::Depreciation;
use aimob_engine::financial::cost::evolutive::{
    Analysis, CaseImprovements, Evolutive, contract,
    framing::{FoundationReview, assess},
};
use aimob_engine::report::{cost_evolutive_document as document, validate_docx_invariants};
use serde_json::{Value, json};

const BASE_DATE: &str = "2026-10-07";

fn declared(statement: &str) -> Value {
    json!({"state":"declared","statement":statement})
}

fn pending(statement: &str) -> Value {
    json!({"state":"pending","statement":statement})
}

fn price(value: &str) -> Value {
    json!({"state":"declared","value":value})
}

/// Uma benfeitoria de 1.000 m² ao custo unitário dado.
fn composition(unit_cost: &str) -> Value {
    json!({
        "currency":"BRL","baseDate":BASE_DATE,
        "sources":[{
            "id":"fonte","title":"Publicação sintética","issuer":"Emissor sintético",
            "publication":"DEMO 2026-09","competence":"2026-09","dateStatement":"Competência.",
            "region":{"state":"RS"},"chargeRegime":declared("Desonerado."),
            "conditionsOfUse":"Uso restrito a teste.","coverage":[],
            "data":{"kind":"budget","rows":[{"id":"r1","serviceKey":"alvenaria","code":"1",
                "description":"Alvenaria","unit":"m2","unitCost":price(unit_cost)}]}
        }],
        "components":[{
            "method":"budget","id":"casa","designation":"Casa","scopeKeys":["alvenaria"],
            "lines":[{"id":"l1","serviceKey":"alvenaria","quantity":"1000",
                "quantityBasis":declared("Levantamento."),"unit":"m2","sourceId":"fonte","rowId":"r1"}],
            "incidence":{"state":"not_applicable","statement":"Preço com incidências."},
            "coverage":[]
        }]
    })
}

fn depreciation(rate: &str, residual: &str, grades: [u8; 3]) -> Value {
    let items: Vec<Value> = grades
        .iter()
        .enumerate()
        .map(|(index, grade)| {
            json!({"item":index+1,"state":"declared","proposedGrade":grade,"componentIds":["casa"],
                "statement":"Julgamento sobre o escopo."})
        })
        .collect();
    json!({
        "treatments":[{
            "id":"t-casa","componentIds":["casa"],
            "memory":{
                "homogeneity":{"state":"not_applicable","statement":"Componente único."},
                "cause":declared("Desgaste."),"inspection":declared("Vistoria."),
                "age":{"state":"declared","value":"20","unit":"years","statement":"Habite-se."},
                "usefulLife":{"state":"declared","value":"60","unit":"years","statement":"Tabela."},
                "condition":declared("Reparos simples."),"hypotheses":declared("Nenhuma."),
                "basis":declared("Memória anexa.")
            },
            "approach":{"method":"documented_coefficient",
                "residual":{"amount":price(residual),"basis":declared("Medido.")},
                "coefficient":{"kind":"loss_rate","amount":price(rate),"source":declared("Tabela.")}}
        }],
        "recompositions":[],
        "foundation":{"items":items,"completeReport":declared("Laudo completo."),
            "nonFramingReview":{"state":"not_applicable","statement":"Enquadrado."}}
    })
}

/// R = 1000 × 444; VR = 44.000; d = 0,20 → CB = 364.000.
fn case() -> (Value, Value) {
    (composition("444"), depreciation("0.20", "44000", [3, 3, 3]))
}

const DIMENSIONS: [&str; 6] =
    ["property_identity", "right", "area", "condition", "purpose", "economic_nature"];

fn compatibility() -> Value {
    DIMENSIONS
        .iter()
        .map(|dimension| json!({"dimension":dimension,"state":"compatible","statement":"Conferido."}))
        .collect()
}

fn external(id: &str, amount: &str) -> Value {
    json!({
        "id":id,"designation":"Terreno do avaliando",
        "origin":{"kind":"external","report":{
            "title":"Laudo do terreno","method":"market_comparison","author":"Autor sintético",
            "credential":"CREA 0000","baseDate":BASE_DATE,"area":price("500"),
            "amount":price(amount),"foundationGrade":3,"limitations":"Uso restrito a teste.",
            "evidenceIds":["e1"]}},
        "compatibility":compatibility()
    })
}

fn internal(amount: &str) -> Value {
    let seal = "a".repeat(64);
    json!({
        "id":"interno","designation":"Terreno avaliado no AIMOB",
        "origin":{"kind":"internal","decision":{
            "appraisalId":"caso","appraisalTitle":"Terreno","decisionId":"decisao",
            "decisionHash":seal,"executionId":"execucao","resultHash":seal,"snapshotHash":seal,
            "subjectId":"lote","subjectDesignation":"Lote","baseDate":BASE_DATE,"value":amount,
            "foundationGrade":2,"professionalName":"Responsável",
            "professionalRegistration":"CREA 0000"}},
        "compatibility":compatibility()
    })
}

fn factor(nature: &str, amount: &str) -> Value {
    let mut factor = json!({"nature":nature,"amount":price(amount),"statement":"Mercado local."});
    if nature == "inferred" {
        factor["study"] = json!({
            "market":"Casas do bairro","data":"Doze vendas","method":"Razão entre preço e custo",
            "baseDate":BASE_DATE,"result":price(amount),"limits":"Só o bairro.",
            "author":declared("Responsável técnico.")});
    }
    factor
}

fn foundation(grades: [u8; 3], complete: &str, reviewed: &str) -> Value {
    let items: Vec<Value> = grades
        .iter()
        .enumerate()
        .map(|(index, grade)| {
            json!({"item":index+1,"state":"declared","proposedGrade":grade,"statement":"Julgado."})
        })
        .collect();
    json!({"items":items,"completeReport":{"state":complete,"statement":"Laudo completo."},
        "nonFramingReview":{"state":reviewed,"statement":"Revisão do enquadramento."}})
}

fn scenario(id: &str, land: &str, factor: Value) -> Value {
    json!({"id":id,"name":format!("Cenário {id}"),"justification":"Premissas do mercado.",
        "landId":land,"improvements":{"kind":"case"},"commercialFactor":factor,
        "foundation":foundation([3,3,3],"declared","not_applicable")})
}

fn wire() -> Value {
    json!({
        "target":{"propertyIdentification":declared("Matrícula 1."),
            "evaluatedRight":declared("Propriedade plena."),"area":price("500"),
            "condition":declared("Livre e desocupado."),"purpose":declared("Valor de mercado.")},
        "lands":[external("externo","300000")],
        "scenarios":[scenario("s1","externo",factor("inferred","1.05"))]
    })
}

fn analyze_on(wire: &Value, case: &(Value, Value)) -> Result<Value, String> {
    let evolutive: Evolutive =
        serde_json::from_value(wire.clone()).map_err(|error| error.to_string())?;
    let composition: Composition = serde_json::from_value(case.0.clone()).expect("composição");
    let depreciation: Depreciation = serde_json::from_value(case.1.clone()).expect("depreciação");
    evolutive
        .analyze(
            BASE_DATE,
            Some(CaseImprovements { composition: &composition, depreciation: &depreciation }),
        )
        .map(|analysis| serde_json::to_value(analysis).unwrap())
        .map_err(|error| error.to_string())
}

fn analyze(wire: &Value) -> Value {
    analyze_on(wire, &case()).expect("evolutivo calculável")
}

fn refused(wire: &Value) -> String {
    analyze_on(wire, &case()).expect_err("evolutivo recusado")
}

fn strings(value: &Value) -> Vec<&str> {
    value.as_array().unwrap().iter().map(|item| item.as_str().unwrap()).collect()
}

#[test]
fn the_value_adds_land_and_reedition_once_and_applies_the_factor() {
    let result = analyze(&wire());
    let scenario = &result["scenarios"][0];
    assert_eq!(scenario["landValue"]["exact"], "300000");
    assert_eq!(scenario["reeditionValue"]["exact"], "364000");
    assert_eq!(scenario["base"]["exact"], "664000");
    assert_eq!(scenario["baseRoundingAdjustment"], "0.00");
    assert_eq!(scenario["value"]["exact"], "697200");
    assert_eq!(scenario["value"]["display2"], "697200.00");
    assert_eq!(scenario["refusals"], json!(["contract_not_qualified", "sources_not_qualified"]));
    assert_eq!(scenario["pendingPremises"], json!([]));
    assert_eq!(scenario["memory"]["reedition"]["total"]["exact"], "364000");
    assert_eq!(scenario["memory"]["land"]["origin"]["kind"], "external");
    assert_eq!(result["contract"]["sha256"], json!(contract().sha256));
    assert_eq!(result["adoption"]["adoptionEligible"], false);
    assert_eq!(result["adoption"]["refusals"], json!(["contract_not_qualified", "no_choice"]));
    let typed: Analysis = serde_json::from_value(result.clone()).unwrap();
    assert_eq!(serde_json::to_value(typed).unwrap(), result, "o fio faz ida e volta sem perda");
}

#[test]
fn neighbouring_factors_keep_the_exact_value_and_the_difference_from_the_reference() {
    // Oráculos em frações: 664000 × 0,9; × 1; × 1,1; × 0,0051.
    let mut wire = wire();
    wire["scenarios"] = json!([
        scenario("a", "externo", factor("justified", "0.9")),
        scenario("b", "externo", factor("justified", "1")),
        scenario("c", "externo", factor("justified", "1.1")),
        scenario("d", "externo", factor("justified", "0.0051"))
    ]);
    let result = analyze(&wire);
    let column = |path: &str| -> Vec<Value> {
        result["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.pointer(path).cloned().unwrap_or(Value::Null))
            .collect()
    };
    assert_eq!(column("/value/exact"), ["597600", "664000", "730400", "3386.4"]);
    assert_eq!(
        column("/differenceFromReference/exact"),
        [Value::Null, json!("66400"), json!("132800"), json!("-594213.6")]
    );
    assert_eq!(result["scenarios"][0]["changedPremises"], json!([]));
    assert_eq!(result["scenarios"][1]["changedPremises"], json!(["commercial_factor"]));

    for value in ["0", "-0.01"] {
        wire["scenarios"] = json!([scenario("a", "externo", factor("justified", value))]);
        refused(&wire);
    }
}

#[test]
fn scenarios_vary_land_and_improvements_and_name_what_changed() {
    let mut wire = wire();
    let mut other = scenario("s2", "interno", factor("inferred", "1.05"));
    // CB próprio: R = 1000 × 500 = 500.000, sem residual, d = 0,10 → 450.000.
    other["improvements"] = json!({"kind":"own","composition":composition("500"),
        "depreciation":depreciation("0.10","0",[3,3,3])});
    other["foundation"] = foundation([2, 3, 3], "declared", "not_applicable");
    wire["lands"] = json!([external("externo", "300000"), internal("250000")]);
    wire["scenarios"].as_array_mut().unwrap().push(other.clone());
    wire["choice"] = json!({"scenarioId":"s2","justification":"Terreno avaliado no AIMOB.",
        "professionalName":"Responsável","professionalRegistration":"CREA 0000"});
    let result = analyze(&wire);
    let second = &result["scenarios"][1];
    // (250.000 + 450.000) × 1,05 = 735.000.
    assert_eq!(second["value"]["exact"], "735000");
    assert_eq!(second["differenceFromReference"]["exact"], "37800");
    assert_eq!(second["changedPremises"], json!(["land", "reproduction", "depreciation"]));
    assert_eq!(second["foundation"]["table11"]["candidateGrade"], "II");
    assert_eq!(result["adoption"]["chosenValue"]["exact"], "735000");
    assert_eq!(
        result["adoption"]["refusals"],
        json!(["contract_not_qualified", "chosen_scenario_refused"])
    );

    wire["choice"]["scenarioId"] = json!("ausente");
    assert!(refused(&wire).contains("cenário ausente"));
    wire["choice"]["scenarioId"] = json!("s2");
    wire["choice"]["value"] = json!("700000");
    assert!(refused(&wire).contains("unknown field"), "não há valor livre");
    wire.as_object_mut().unwrap().remove("choice");

    other["improvements"]["composition"]["baseDate"] = json!("2026-10-08");
    wire["scenarios"][1] = other;
    assert!(refused(&wire).contains("data-base"));
    wire["scenarios"][1] = scenario("s2", "externo", factor("inferred", "1.05"));
    assert!(refused(&wire).contains("repete as premissas"));
}

#[test]
fn a_pending_basis_leaves_the_value_unavailable_without_zero_or_one() {
    let unavailable = |wire: &Value, case: &(Value, Value), refusal: &str, absent: &str| {
        let result = analyze_on(wire, case).unwrap();
        let scenario = &result["scenarios"][0];
        assert_eq!(scenario[absent], Value::Null);
        assert_eq!(scenario["value"], Value::Null);
        let refusals = strings(&scenario["refusals"]);
        assert!(refusals.contains(&refusal), "{refusal} em {refusals:?}");
        assert!(refusals.contains(&"foundation_not_established"));
        assert!(refusals.contains(&"pending_premises"));
        assert_eq!(scenario["foundation"]["table11"]["state"], "pending");
        assert_eq!(scenario["foundation"]["table11"]["declaredTotalPoints"], Value::Null);
    };
    let missing = json!({"state":"pending","reason":"Pesquisa em curso."});
    let mut land = wire();
    land["lands"][0]["origin"]["report"]["amount"] = missing.clone();
    unavailable(&land, &case(), "land_unavailable", "landValue");
    let mut rate = wire();
    rate["scenarios"][0]["commercialFactor"] =
        json!({"nature":"justified","amount":missing,"statement":"Em estudo."});
    unavailable(&rate, &case(), "factor_unavailable", "commercialFactor");
    let (reproduction, mut reedition) = case();
    reedition["treatments"][0]["approach"]["coefficient"]["amount"] = missing;
    unavailable(&wire(), &(reproduction, reedition), "reedition_unavailable", "reeditionValue");
}

#[test]
fn incompatible_undocumented_or_outdated_land_is_refused() {
    // Cada dimensão incompatível, e só ela, torna o terreno indisponível.
    for index in 0..DIMENSIONS.len() {
        let mut wire = wire();
        wire["lands"][0]["compatibility"][index]["state"] = json!("mismatch");
        let result = analyze(&wire);
        assert_eq!(result["scenarios"][0]["value"], Value::Null);
        assert!(strings(&result["scenarios"][0]["refusals"]).contains(&"land_mismatch"));
    }
    // Pendente, o número aparece e o cenário é recusado.
    let mut open = wire();
    open["lands"][0]["compatibility"][1]["state"] = json!("pending");
    let result = analyze(&open);
    assert_eq!(result["scenarios"][0]["value"]["exact"], "697200");
    assert_eq!(
        result["scenarios"][0]["pendingPremises"],
        json!(["land:externo:compatibility:right"])
    );
    // Cinco dimensões, ou uma repetida, não são a conferência.
    let mut short = wire();
    short["lands"][0]["compatibility"].as_array_mut().unwrap().pop();
    refused(&short);
    let mut repeated = wire();
    repeated["lands"][0]["compatibility"][1]["dimension"] = json!("area");
    refused(&repeated);

    let mut undocumented = wire();
    undocumented["lands"][0]["origin"]["report"]["evidenceIds"] = json!([]);
    assert!(
        strings(&analyze(&undocumented)["scenarios"][0]["refusals"])
            .contains(&"land_not_documented")
    );

    // Outra data-base: só com o procedimento declarado, e o valor é o que ele produziu.
    let mut outdated = wire();
    outdated["lands"][0]["origin"]["report"]["baseDate"] = json!("2026-04-07");
    let result = analyze(&outdated);
    assert_eq!(result["scenarios"][0]["value"], Value::Null);
    assert!(strings(&result["scenarios"][0]["refusals"]).contains(&"land_date_not_reconciled"));
    let update = json!({"indexOrResearch":"Índice local","period":"2026-04 a 2026-10",
        "formula":"300000 × 1,03","limits":"Só o bairro.","updatedValue":price("309000")});
    outdated["lands"][0]["update"] = update.clone();
    // (309.000 + 364.000) × 1,05 = 706.650.
    assert_eq!(analyze(&outdated)["scenarios"][0]["value"]["exact"], "706650");
    let mut current = wire();
    current["lands"][0]["update"] = update;
    assert!(refused(&current).contains("já está na data-base"));
}

#[test]
fn involutive_land_demonstrates_that_comparison_was_impossible() {
    let mut wire = wire();
    let report = "/lands/0/origin/report";
    wire.pointer_mut(report).unwrap()["method"] = json!("involutive");
    assert!(refused(&wire).contains("impossibilidade"));
    wire.pointer_mut(report).unwrap()["comparativeImpossibility"] = pending("Em exame.");
    assert_eq!(
        analyze(&wire)["scenarios"][0]["pendingPremises"],
        json!(["land:externo:comparativeImpossibility"])
    );
    wire.pointer_mut(report).unwrap()["comparativeImpossibility"] =
        declared("Sem terrenos à venda na região.");
    assert_eq!(analyze(&wire)["scenarios"][0]["pendingPremises"], json!([]));
    wire.pointer_mut(report).unwrap()["method"] = json!("market_comparison");
    refused(&wire);
}

#[test]
fn an_internal_land_keeps_its_seals_and_never_becomes_external() {
    let mut wire = wire();
    wire["lands"] = json!([internal("300000")]);
    wire["scenarios"][0]["landId"] = json!("interno");
    let result = analyze(&wire);
    assert_eq!(result["scenarios"][0]["value"]["exact"], "697200");
    assert_eq!(result["scenarios"][0]["memory"]["land"]["origin"]["kind"], "internal");
    for (field, value) in
        [("decisionHash", json!("f")), ("decisionId", json!(" ")), ("value", json!("-1"))]
    {
        let mut forged = wire.clone();
        forged["lands"][0]["origin"]["decision"][field] = value;
        refused(&forged);
    }
    let mut ceiling = wire.clone();
    ceiling["lands"][0]["origin"]["decision"]["foundationGrade"] = json!(4);
    refused(&ceiling);
}

#[test]
fn an_inferred_factor_is_the_result_of_its_study() {
    let study = "/scenarios/0/commercialFactor/study";
    let base = wire();
    for change in 0..4 {
        let mut wire = base.clone();
        match change {
            0 => {
                wire["scenarios"][0]["commercialFactor"].as_object_mut().unwrap().remove("study");
            }
            1 => wire.pointer_mut(study).unwrap()["baseDate"] = json!("2026-10-08"),
            2 => wire.pointer_mut(study).unwrap()["result"] = price("1.1"),
            _ => wire["scenarios"][0]["commercialFactor"]["nature"] = json!("justified"),
        }
        refused(&wire);
    }
}

#[test]
fn the_decimal_domain_refuses_instead_of_rounding() {
    for value in ["79228162514264337593543950335", "0.1234567890123456789012345678"] {
        let mut wire = wire();
        wire["scenarios"][0]["commercialFactor"] = factor("justified", value);
        refused(&wire);
    }
    let mut wire = wire();
    wire["scenarios"][0]["commercialFactor"] =
        factor("justified", "0.0000000000000000000000000001");
    let result = analyze(&wire);
    assert_eq!(result["scenarios"][0]["value"]["exact"], "0.0000000000000000000000664");
    assert_eq!(result["scenarios"][0]["value"]["display2"], "0.00");
}

#[test]
fn the_displayed_base_is_reconciled_without_changing_the_authoritative_one() {
    // money2(VT+CB) − money2(VT) − money2(CB), com 1.000 unidades da benfeitoria.
    for (land, unit_cost, base, adjustment) in [
        ("0.005", "0.000005", "0.01", "-0.01"),
        ("0.004", "0.000004", "0.008", "0.01"),
        ("0.005", "0.000004", "0.009", "0.00"),
    ] {
        let mut wire = wire();
        wire["lands"][0]["origin"]["report"]["amount"] = price(land);
        wire["scenarios"][0]["commercialFactor"] = factor("justified", "1");
        let case = (composition(unit_cost), depreciation("0", "0", [3, 3, 3]));
        let result = analyze_on(&wire, &case).unwrap();
        assert_eq!(result["scenarios"][0]["base"]["exact"], base);
        assert_eq!(result["scenarios"][0]["baseRoundingAdjustment"], adjustment);
        assert_eq!(result["scenarios"][0]["value"]["exact"], base);
    }
}

#[test]
fn table_11_follows_its_rules_over_every_combination() {
    // Regra reescrita aqui, a partir da Tabela 11: 27 combinações com e sem laudo completo.
    for land in 1..=3_u8 {
        for reedition in 1..=3_u8 {
            for commercial in 1..=3_u8 {
                for complete in ["declared", "pending"] {
                    let levels = [land, reedition, commercial];
                    let review: FoundationReview =
                        serde_json::from_value(foundation(levels, complete, "not_applicable"))
                            .unwrap();
                    let result =
                        serde_json::to_value(assess(&review, [Some(3); 3], true).unwrap()).unwrap();
                    let bases = land.min(reedition);
                    let expected = match (bases, commercial, complete) {
                        (3, 2.., "declared") => "III",
                        (2.., _, _) => "II",
                        _ => "I",
                    };
                    assert_eq!(
                        result["table11"]["candidateGrade"], expected,
                        "{levels:?} {complete}"
                    );
                    assert_eq!(
                        result["table11"]["declaredTotalPoints"],
                        land + reedition + commercial
                    );
                    assert_eq!(result["qualified"], false);
                }
            }
        }
    }
}

#[test]
fn table_10_states_stay_distinct_and_unsupported_levels_have_no_points() {
    let run = |wire: Value, supported: [Option<u8>; 3], complete: bool| {
        let review: FoundationReview = serde_json::from_value(wire).unwrap();
        serde_json::to_value(assess(&review, supported, complete).unwrap()).unwrap()
    };
    let full = || foundation([3, 3, 3], "declared", "not_applicable");
    for (state, expected) in [
        ("pending", "pending"),
        ("not_applicable", "unsupported_not_applicable"),
        ("not_met", "not_enquadrado_candidate"),
    ] {
        let mut wire = full();
        wire["items"][0]["state"] = json!(state);
        wire["items"][0]["proposedGrade"] = Value::Null;
        let result = run(wire, [Some(3); 3], true);
        assert_eq!(result["table11"]["state"], expected);
        assert_eq!(result["table11"]["candidateGrade"], Value::Null);
        assert_eq!(result["items"][0]["declaredPoints"], Value::Null);
    }
    for supported in [[Some(2), Some(3), Some(3)], [None, Some(3), Some(3)]] {
        let result = run(full(), supported, true);
        assert_eq!(result["table11"]["state"], "exceeds_sources");
        assert_eq!(result["table11"]["candidateGrade"], Value::Null);
    }
    assert_eq!(run(full(), [Some(3); 3], false)["table11"]["state"], "pending");

    let mut graded_pending = full();
    graded_pending["items"][0]["state"] = json!("pending");
    let review: FoundationReview = serde_json::from_value(graded_pending).unwrap();
    assert!(assess(&review, [Some(3); 3], true).is_err());
}

#[test]
fn a_non_framing_needs_its_own_professional_review() {
    let mut wire = wire();
    wire["scenarios"][0]["foundation"] = foundation([3, 3, 3], "declared", "pending");
    wire["scenarios"][0]["foundation"]["items"][2] =
        json!({"item":3,"state":"not_met","statement":"FC sem base."});
    let refusals = |wire: &Value| analyze(wire)["scenarios"][0]["refusals"].clone();
    assert!(strings(&refusals(&wire)).contains(&"non_framing_not_reviewed"));
    wire["scenarios"][0]["foundation"]["nonFramingReview"] =
        declared("Não enquadramento revisado.");
    assert_eq!(refusals(&wire), json!(["contract_not_qualified", "sources_not_qualified"]));
    // Arbitrado sustenta só o nível I; propor III não pontua.
    wire["scenarios"][0]["foundation"] = foundation([3, 3, 3], "declared", "not_applicable");
    wire["scenarios"][0]["commercialFactor"] = factor("arbitrated", "1.05");
    assert!(strings(&refusals(&wire)).contains(&"foundation_not_established"));
}

#[test]
fn the_declaration_refuses_free_scalars_and_broken_references() {
    let base = wire();
    let mut free = base.clone();
    free["scenarios"][0]["reeditionValue"] = json!("364000");
    assert!(refused(&free).contains("unknown field"));
    let mut float = base.clone();
    float["lands"][0]["origin"]["report"]["amount"]["value"] = json!(300000.0);
    refused(&float);
    let mut dangling = base.clone();
    dangling["scenarios"][0]["landId"] = json!("outro");
    assert!(refused(&dangling).contains("terreno ausente"));
    let mut repeated = base.clone();
    repeated["lands"] = json!([external("externo", "1"), external("externo", "2")]);
    refused(&repeated);
    let mut empty = base.clone();
    empty["scenarios"] = json!([]);
    refused(&empty);
    let evolutive: Evolutive = serde_json::from_value(base).unwrap();
    let error = evolutive.analyze(BASE_DATE, None).unwrap_err().to_string();
    assert!(error.contains("benfeitorias do caso"), "{error}");
    let cited: Vec<_> =
        evolutive.citations().map(|item| (item.by, item.evidence_id.to_string())).collect();
    assert_eq!(cited, [("land:externo".to_string(), "e1".to_string())]);
}

fn envelope(analysis: Value) -> Value {
    json!({
        "assemblyVersion":"cost-evolutive:1.0.0","state":"evidence_draft",
        "appraisalId":"0b6c2a4e-8f6d-4c1e-9a3b-2d5f7e9c1a20","revision":3,
        "documentHash":"a".repeat(64),"engineVersion":"5.0.0",
        "resultHash":canonical_hash(&analysis).unwrap(),"analysis":analysis
    })
}

#[test]
fn the_report_transcribes_the_analysis_and_checks_its_seals() {
    let mut declared = wire();
    declared["lands"] = json!([external("externo", "300000"), internal("250000")]);
    let mut second = scenario("s2", "interno", factor("arbitrated", "0.9"));
    second["foundation"] = foundation([2, 3, 1], "declared", "not_applicable");
    declared["scenarios"].as_array_mut().unwrap().push(second);
    declared["choice"] = json!({"scenarioId":"s1","justification":"Terreno documentado.",
        "professionalName":"Responsável DEMO","professionalRegistration":"CREA 0000"});
    let wire = envelope(analyze(&declared));
    let bytes = document::render(&wire).unwrap();
    validate_docx_invariants(&bytes).unwrap();
    assert_eq!(bytes, document::render(&wire).unwrap(), "mesmos fatos, mesmos bytes");
    let text = String::from_utf8_lossy(&bytes);
    for expected in [
        "Laudo do método evolutivo",
        "Rascunho de evidências",
        "VI = (VT + CB) × FC",
        "Valor (VI): R$ 697.200,00 (exato: 697.200)",
        "laudo externo “Laudo do terreno”",
        "decisão adotada no AIMOB em “Terreno”",
        "arbitrado",
        // (250.000 + 364.000) × 0,9 = 552.600; menos 697.200.
        "Diferença para o primeiro cenário: R$ -144.600,00",
        "Premissas alteradas: terreno; fator de comercialização.",
        "Tabela 11: grau candidato declarado; grau candidato III; pontos 9",
        "Tabela 6, item 1 (custo direto)",
        "Responsável: Responsável DEMO, registro CREA 0000.",
        "Cenário Cenário s1 / improvements / composition / sources / 1 / title",
    ] {
        assert!(text.contains(expected), "falta no laudo: {expected}");
    }

    let mut tampered = wire.clone();
    tampered["analysis"]["scenarios"][0]["value"]["exact"] = json!("1");
    assert!(document::render(&tampered).is_err());
    let mut promoted = wire.clone();
    promoted["state"] = json!("adoption_record");
    assert!(document::render(&promoted).is_err());
    let mut extra = wire.clone();
    extra["adoptedValue"] = json!("697200");
    assert!(document::render(&extra).is_err());
    let mut other = wire;
    other["assemblyVersion"] = json!("income-scenarios:1.0.0");
    assert!(document::render(&other).is_err());
}
