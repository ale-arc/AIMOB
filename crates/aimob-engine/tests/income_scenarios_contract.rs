//! Contrato `urban-income-scenarios@1.0.0` (R5): cenários base, adverso e favorável,
//! sensibilidades individuais e escolha justificada, sem média nem probabilidade.
//!
//! Os valores esperados são contas à mão indicadas em cada teste, sobre os casos trabalhados das
//! famílias (R2 e Q2 do corpus independente da R4), nunca o próprio motor.
use aimob_engine::canonical::canonical_hash;
use aimob_engine::financial::income::scenarios::{Analysis, Premises, Scenarios};
use aimob_engine::report::{income_scenarios_document as document, validate_docx_invariants};
use serde_json::{Value, json};

fn pending() -> Value {
    json!({"state":"pending","statement":"DEMO aritmético sintético, sem fonte qualificada."})
}

/// R2: aluguel 1000, sem perdas, taxa anual 6% → 12 × 1000 / 0,06 = 200000.
fn capitalization(rent: &str, vacancy: &str, rate: &str) -> Value {
    json!({"family":"capitalization","capitalization":{
        "monetaryBasis":{"currency":"BRL","baseDate":"2026-10-07","regime":"real"},
        "income":{
            "rentalBasis":"market","grossMonthlyRent":rent,"rentSource":pending(),
            "vacancyRate":vacancy,"vacancySource":pending(),"defaultRate":"0","defaultSource":pending(),
            "expenses":[],"recoveries":[]
        },
        "stabilization":pending(),
        "capitalizationRate":{"value":rate,"period":"annual","regime":"real","source":pending()}
    }})
}

/// Q2 do corpus da R4: venda de 1070 na data-base, α0 = 0,02, α1 = 0,0505, desconto 1% → V0 = 1000.
fn involutive(price: &str, alpha1: &str) -> Value {
    json!({"family":"involutive","involutive":{
        "monetaryBasis":{"currency":"BRL","baseDate":"2026-10-07","regime":"real"},
        "horizonMonths":1,
        "discountRate":{"value":"0.01","period":"monthly","regime":"real","source":pending()},
        "project":{
            "declaration":"Aproveitamento hipotético DEMO.","source":pending(),
            "products":[{"id":"unit","designation":"Produto DEMO","unit":"un",
                "totalQuantity":"1","unitPrice":price,"source":pending()}],
            "budgets":[{"id":"obra","kind":"construction","description":"Orçamento DEMO.",
                "scopeKeys":["estrutura"],"amount":"0","source":pending()}]
        },
        "sales":[{"id":"venda-0","month":0,"productId":"unit","quantity":"1","source":pending()}],
        "payments":[{"id":"parcela-0","month":0,"budgetId":"obra","amount":"0","source":pending()}],
        "residual":{"kind":"none_justified","justification":pending()},
        "acquisitionCharges":[
            {"id":"itbi","month":0,"coefficient":"0.02","source":pending()},
            {"id":"registro","month":1,"coefficient":alpha1,"source":pending()}
        ]
    }})
}

/// Q1 do corpus da R3: −100, 101 e 102,01 a 1% ao mês, sem residual → 100.
fn dcf(flows: &[&str]) -> Value {
    json!({"family":"dcf",
        "schedule":{
            "monetaryBasis":{"currency":"BRL","baseDate":"2026-10-07","regime":"real"},
            "horizonMonths":flows.len(),"initialFlow":"-100","monthlyFlows":flows,
            "flowsSource":pending(),
            "discountRate":{"value":"0.01","period":"monthly","regime":"real","source":pending()}
        },
        "dcf":{"residual":{"kind":"none_justified","justification":pending()}}
    })
}

fn declaration(family: &str, adverse: Value, favorable: Value) -> Value {
    json!({
        "family":family,
        "economicNature":{"kind":"urban_property","source":pending()},
        "base":{"name":"Base","justification":"Condição de mercado vigente."},
        "adverse":{"name":"Adverso","justification":"Retração de demanda.","premises":adverse},
        "favorable":{"name":"Favorável","justification":"Recuperação de demanda.","premises":favorable},
        "sensitivities":[]
    })
}

fn sensitivity(id: &str, dimension: &str, premises: Value) -> Value {
    json!({"id":id,"dimension":dimension,"justification":"Faixa fundamentada pelo avaliador.","premises":premises})
}

fn analyze(declared: &Value, base: &Value) -> Result<Analysis, String> {
    let scenarios: Scenarios =
        serde_json::from_value(declared.clone()).map_err(|e| e.to_string())?;
    let base: Premises = serde_json::from_value(base.clone()).map_err(|e| e.to_string())?;
    scenarios.analyze(&base).map_err(|error| error.to_string())
}

fn wire(declared: &Value, base: &Value) -> Value {
    serde_json::to_value(analyze(declared, base).unwrap()).unwrap()
}

fn strings(value: &Value) -> Vec<&str> {
    value.as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect()
}

fn cap_case() -> Value {
    let mut declared = declaration(
        "capitalization",
        capitalization("900", "0", "0.08"),
        capitalization("1100", "0", "0.05"),
    );
    declared["sensitivities"] = json!([
        sensitivity("taxa", "rate", capitalization("1000", "0", "0.05")),
        sensitivity("vacancia", "vacancy", capitalization("1000", "0.1", "0.06")),
    ]);
    declared
}

#[test]
fn three_scenarios_and_individual_sensitivities_come_from_the_family_contract() {
    let result = wire(&cap_case(), &capitalization("1000", "0", "0.06"));
    let scenarios = result["scenarios"].as_array().unwrap();
    assert_eq!(
        scenarios.iter().map(|s| s["role"].as_str().unwrap()).collect::<Vec<_>>(),
        ["base", "adverse", "favorable"]
    );
    // À mão: base 12000/0,06 = 200000; adverso 10800/0,08 = 135000; favorável 13200/0,05 = 264000.
    assert_eq!(scenarios[0]["value"]["amount"], "200000");
    assert_eq!(scenarios[1]["value"]["amount"], "135000");
    assert_eq!(scenarios[2]["value"]["amount"], "264000");
    assert_eq!(scenarios[1]["differenceFromBase"]["amount"], "-65000");
    assert_eq!(scenarios[1]["differenceFromBase"]["display2"], "-65000.00");
    assert_eq!(scenarios[1]["differenceFromBase"]["sign"], "negative");
    assert_eq!(scenarios[2]["differenceFromBase"]["amount"], "64000");
    assert_eq!(scenarios[2]["differenceFromBase"]["absoluteErrorBound"], "0");
    assert!(scenarios[0].get("differenceFromBase").is_none());
    assert_eq!(
        strings(&scenarios[1]["changedPremises"]),
        ["/capitalization/capitalizationRate/value", "/capitalization/income/grossMonthlyRent"]
    );
    // A memória é a da família, inteira.
    assert_eq!(scenarios[1]["memory"]["temporalBasis"]["capitalizedIncome"]["exact"], "10800");

    // Sensibilidades: só a taxa (12000/0,05 = 240000) e só a vacância (10800/0,06 = 180000).
    let sensitivities = result["sensitivities"].as_array().unwrap();
    assert_eq!(sensitivities[0]["value"]["amount"], "240000");
    assert_eq!(sensitivities[0]["differenceFromBase"]["amount"], "40000");
    assert_eq!(
        strings(&sensitivities[0]["changedPremises"]),
        ["/capitalization/capitalizationRate/value"]
    );
    assert_eq!(sensitivities[1]["value"]["amount"], "180000");
    assert_eq!(sensitivities[1]["differenceFromBase"]["amount"], "-20000");
    assert_eq!(strings(&result["examinedDimensions"]), ["rate", "vacancy"]);
    assert_eq!(
        strings(&result["pendingDimensions"]),
        ["rent_or_price", "default", "cost", "recovery"]
    );
    assert_eq!(result["familyContract"]["version"], "1.0.0");
    assert_eq!(result["contract"]["version"], "1.0.0");
    assert_eq!(result["inputHash"].as_str().unwrap().len(), 64);
}

#[test]
fn no_average_probability_or_confidence_interval_is_ever_published() {
    let text = wire(&cap_case(), &capitalization("1000", "0", "0.06")).to_string().to_lowercase();
    for word in ["average", "mean", "probability", "confidence", "weight", "expected"] {
        assert!(!text.contains(&format!("\"{word}")), "campo proibido: {word}");
    }
}

#[test]
fn the_choice_points_to_a_calculated_scenario_and_keeps_every_refusal() {
    let base = capitalization("1000", "0", "0.06");
    let result = wire(&cap_case(), &base);
    // Sem escolha: nada é adotado, e não há média para preencher a falta.
    assert_eq!(result["adoption"]["adoptionEligible"], false);
    assert_eq!(strings(&result["adoption"]["refusals"]), ["contract_not_qualified", "no_choice"]);
    assert!(result["adoption"].get("chosenValue").is_none());

    let mut declared = cap_case();
    declared["choice"] = json!({"scenario":"adverse","justification":"Prudência diante da retração.",
        "professionalName":"Responsável DEMO","professionalRegistration":"CREA 0000"});
    let adoption = &wire(&declared, &base)["adoption"];
    assert_eq!(adoption["chosenValue"]["amount"], "135000");
    assert_eq!(adoption["choice"]["scenario"], "adverse");
    assert_eq!(
        strings(&adoption["chosenScenarioRefusals"]),
        ["contract_not_qualified", "stabilization_not_demonstrated", "pending_premises"]
    );
    assert_eq!(
        strings(&adoption["refusals"]),
        ["contract_not_qualified", "chosen_scenario_refused"]
    );

    // Sem sensibilidade, a decisão não tem evidência de variação.
    declared["sensitivities"] = json!([]);
    assert!(strings(&wire(&declared, &base)["adoption"]["refusals"]).contains(&"no_sensitivity"));

    // Escolha sem justificativa ou sem responsável é recusada.
    declared["choice"]["justification"] = json!(" ");
    assert!(analyze(&declared, &base).unwrap_err().contains("Justifique a escolha"));
    declared["choice"]["justification"] = json!("Prudência.");
    declared["choice"]["professionalRegistration"] = json!("");
    assert!(analyze(&declared, &base).unwrap_err().contains("registro profissional"));
    // Valor livre não existe no contrato.
    declared["choice"]["professionalRegistration"] = json!("CREA 0000");
    declared["choice"]["value"] = json!("150000");
    assert!(analyze(&declared, &base).is_err());
}

#[test]
fn autonomous_enterprise_is_refused_by_part_four() {
    let mut declared = cap_case();
    declared["economicNature"]["kind"] = json!("autonomous_enterprise");
    let result = wire(&declared, &capitalization("1000", "0", "0.06"));
    assert!(strings(&result["adoption"]["refusals"]).contains(&"part4_required"));
    assert_eq!(result["economicNature"]["kind"], "autonomous_enterprise");
    // O valor continua visível: a recusa não apaga o cálculo.
    assert_eq!(result["scenarios"][0]["value"]["amount"], "200000");
    declared["economicNature"]["kind"] = json!("shopping_center");
    assert!(analyze(&declared, &capitalization("1000", "0", "0.06")).is_err());
}

#[test]
fn a_sensitivity_must_change_only_its_own_dimension() {
    let base = capitalization("1000", "0", "0.06");
    let mut declared = cap_case();
    // Rotulada como taxa, mas muda também o aluguel.
    declared["sensitivities"] =
        json!([sensitivity("x", "rate", capitalization("900", "0", "0.05"))]);
    assert!(analyze(&declared, &base).unwrap_err().contains("só premissas da dimensão"));
    // Rótulo errado para uma mudança individual.
    declared["sensitivities"] =
        json!([sensitivity("x", "cost", capitalization("1000", "0", "0.05"))]);
    assert!(analyze(&declared, &base).unwrap_err().contains("só premissas da dimensão"));
    // Só a fonte muda: não há variação de premissa.
    let mut only_source = base.clone();
    only_source["capitalization"]["capitalizationRate"]["source"]["statement"] =
        json!("Outra fonte.");
    declared["sensitivities"] = json!([sensitivity("x", "rate", only_source)]);
    assert!(analyze(&declared, &base).is_err());
    // A fonte pode mudar junto com a premissa da dimensão.
    let mut with_source = capitalization("1000", "0", "0.05");
    with_source["capitalization"]["capitalizationRate"]["source"]["statement"] =
        json!("Outra fonte.");
    declared["sensitivities"] = json!([sensitivity("x", "rate", with_source)]);
    assert!(analyze(&declared, &base).is_ok());
    // Mudar a estrutura (base de aluguel) não é premissa individual de dimensão alguma.
    let mut structural = base.clone();
    structural["capitalization"]["income"]["rentalBasis"] = json!("contract");
    declared["sensitivities"] = json!([sensitivity("x", "rent_or_price", structural)]);
    assert!(analyze(&declared, &base).unwrap_err().contains("rentalBasis"));
    // Dimensão impertinente à família.
    declared["sensitivities"] =
        json!([sensitivity("x", "absorption", capitalization("1000", "0", "0.05"))]);
    assert!(analyze(&declared, &base).unwrap_err().contains("não pertence à família"));
    // Identificadores únicos.
    let rate = sensitivity("x", "rate", capitalization("1000", "0", "0.05"));
    declared["sensitivities"] = json!([rate.clone(), rate]);
    assert!(analyze(&declared, &base).unwrap_err().contains("único"));
}

#[test]
fn alternatives_share_family_and_monetary_basis_and_differ_from_the_base() {
    let base = capitalization("1000", "0", "0.06");
    let mut declared = cap_case();
    declared["adverse"]["premises"] = base.clone();
    assert!(analyze(&declared, &base).unwrap_err().contains("não altera premissa"));
    let mut shifted = capitalization("900", "0", "0.08");
    shifted["capitalization"]["monetaryBasis"]["baseDate"] = json!("2026-11-07");
    declared["adverse"]["premises"] = shifted;
    assert!(analyze(&declared, &base).unwrap_err().contains("data-base"));
    declared = cap_case();
    declared["adverse"]["premises"] = involutive("1070", "0.0505");
    assert!(analyze(&declared, &base).unwrap_err().contains("família"));
    declared = cap_case();
    declared["favorable"]["name"] = json!("Base");
    assert!(analyze(&declared, &base).unwrap_err().contains("nomes distintos"));
    declared = cap_case();
    declared["family"] = json!("dcf");
    assert!(analyze(&declared, &base).is_err());
}

/// A família mudou depois de declarados os cenários: cada recusa diz qual deles ficou para trás.
#[test]
fn an_outdated_premise_is_refused_by_the_name_of_its_scenario() {
    let nominal = |mut premises: Value| {
        premises["capitalization"]["monetaryBasis"]["regime"] = json!("nominal");
        premises["capitalization"]["capitalizationRate"]["regime"] = json!("nominal");
        premises
    };
    // O base passou a nominal; o primeiro que ficou em regime real é o citado.
    let base = nominal(capitalization("1000", "0", "0.06"));
    let mut declared = cap_case();
    declared["adverse"]["name"] = json!("Retração forte");
    let error = analyze(&declared, &base).unwrap_err();
    assert!(error.contains("Cenário adverso “Retração forte”"), "{error}");
    declared["adverse"]["premises"] = nominal(declared["adverse"]["premises"].clone());
    let error = analyze(&declared, &base).unwrap_err();
    assert!(error.contains("Cenário favorável “Favorável”"), "{error}");
    declared["favorable"]["premises"] = nominal(declared["favorable"]["premises"].clone());
    let error = analyze(&declared, &base).unwrap_err();
    assert!(error.contains("Sensibilidade “taxa”"), "{error}");

    // O base mudou a base do aluguel: a sensibilidade passa a diferir fora da sua dimensão.
    let mut contract = capitalization("1000", "0", "0.06");
    contract["capitalization"]["income"]["rentalBasis"] = json!("contract");
    let error = analyze(&cap_case(), &contract).unwrap_err();
    assert!(error.contains("Sensibilidade “taxa”") && error.contains("rentalBasis"), "{error}");

    // Recusa da própria família dentro do cenário.
    let mut declared = cap_case();
    declared["favorable"]["premises"] = capitalization("1100", "2", "0.05");
    let error = analyze(&declared, &capitalization("1000", "0", "0.06")).unwrap_err();
    assert!(error.contains("Cenário favorável “Favorável”: "), "{error}");
    assert_eq!(error.matches("Erro de domínio").count(), 1, "{error}");
}

#[test]
fn involutive_zero_land_stays_visible_and_blocks_the_choice() {
    let base = involutive("1070", "0.0505");
    let mut declared =
        declaration("involutive", involutive("0", "0.0505"), involutive("1177", "0.0505"));
    declared["sensitivities"] =
        json!([sensitivity("registro", "acquisition", involutive("1070", "0"))]);
    declared["choice"] = json!({"scenario":"adverse","justification":"Cenário de demanda nula.",
        "professionalName":"Responsável DEMO","professionalRegistration":"CREA 0000"});
    let result = wire(&declared, &base);
    let scenarios = result["scenarios"].as_array().unwrap();
    // Q2: V0 = 1070 / 1,07 = 1000. Preço zero: P = 0, V0 = 0 — nunca omitido nem convertido.
    assert_eq!(scenarios[0]["value"]["amount"], "1000");
    assert_eq!(scenarios[1]["value"]["amount"], "0");
    assert_eq!(scenarios[1]["value"]["sign"], "zero");
    assert!(strings(&scenarios[1]["refusals"]).contains(&"nonpositive_value"));
    // Favorável: 1177 / 1,07 = 1100.
    assert_eq!(scenarios[2]["value"]["amount"], "1100");
    assert_eq!(scenarios[2]["differenceFromBase"]["amount"], "100");
    // Sem o encargo do mês 1: V0 = 1070 / 1,02 = 1049,0196…; diferença 49,02 no centavo.
    let sensitivity = &result["sensitivities"][0];
    assert_eq!(sensitivity["value"]["display2"], "1049.02");
    assert_eq!(sensitivity["value"]["representation"], "rounded_decimal");
    assert_eq!(sensitivity["differenceFromBase"]["display2"], "49.02");
    assert_eq!(sensitivity["differenceFromBase"]["absoluteErrorBound"], "0.000000005");
    assert_eq!(sensitivity["differenceFromBase"]["sign"], "positive");
    let adoption = &result["adoption"];
    assert_eq!(adoption["chosenValue"]["amount"], "0");
    assert!(strings(&adoption["refusals"]).contains(&"chosen_scenario_refused"));
    assert_eq!(adoption["adoptionEligible"], false);
    assert_eq!(
        strings(&result["pendingDimensions"]),
        ["rate", "rent_or_price", "cost", "absorption", "timing", "residual"]
    );
}

#[test]
fn dcf_scenarios_vary_the_schedule_and_refuse_a_horizon_change_as_individual() {
    let base = dcf(&["101", "102.01"]);
    let mut declared = declaration("dcf", dcf(&["91", "92.01"]), dcf(&["111", "112.01"]));
    // Sensibilidade: só o fluxo do mês 1, 10 menor.
    declared["sensitivities"] =
        json!([sensitivity("fluxos", "cash_flows", dcf(&["91", "102.01"]))]);
    let result = wire(&declared, &base);
    assert_eq!(result["scenarios"][0]["value"]["amount"], "100");
    // Adverso e favorável movem os dois fluxos em ∓10: ∓(10/1,01 + 10/1,0201) = ∓19,70.
    assert_eq!(result["scenarios"][1]["differenceFromBase"]["display2"], "-19.70");
    assert_eq!(result["scenarios"][2]["differenceFromBase"]["display2"], "19.70");
    // Só o mês 1: 10/1,01 = 9,90.
    assert_eq!(result["sensitivities"][0]["differenceFromBase"]["display2"], "-9.90");
    assert_eq!(strings(&result["supportedDimensions"]), ["rate", "cash_flows", "residual"]);

    // Mudar o horizonte muda também os fluxos: não é variação individual.
    declared["sensitivities"] =
        json!([sensitivity("h", "cash_flows", dcf(&["101", "102.01", "0"]))]);
    assert!(analyze(&declared, &base).unwrap_err().contains("horizonMonths"));
}

#[test]
fn money_crosses_the_wire_as_decimal_strings() {
    let result = wire(&cap_case(), &capitalization("1000", "0", "0.06"));
    assert!(result["scenarios"][1]["value"]["amount"].is_string());
    assert!(result["scenarios"][1]["differenceFromBase"]["amount"].is_string());
    let typed: Analysis = serde_json::from_value(result.clone()).unwrap();
    assert_eq!(serde_json::to_value(typed).unwrap(), result, "o fio faz ida e volta sem perda");
}

fn envelope(analysis: Value) -> Value {
    json!({
        "assemblyVersion":"income-scenarios:1.0.0","state":"evidence_draft",
        "appraisalId":"0b6c2a4e-8f6d-4c1e-9a3b-2d5f7e9c1a20","revision":3,
        "documentHash":"a".repeat(64),"engineVersion":"5.0.0",
        "resultHash":canonical_hash(&analysis).unwrap(),"analysis":analysis
    })
}

#[test]
fn the_scenario_report_transcribes_the_analysis_and_checks_its_seals() {
    let mut declared = cap_case();
    declared["choice"] = json!({"scenario":"base","justification":"Condição vigente demonstrada.",
        "professionalName":"Responsável DEMO","professionalRegistration":"CREA 0000"});
    let wire = envelope(wire(&declared, &capitalization("1000", "0", "0.06")));
    let bytes = document::render(&wire).unwrap();
    validate_docx_invariants(&bytes).unwrap();
    assert_eq!(bytes, document::render(&wire).unwrap(), "mesmos fatos, mesmos bytes");
    let text = String::from_utf8_lossy(&bytes);
    for expected in [
        "Laudo de cenários — capitalização direta da renda",
        "Rascunho de evidências",
        "Cenário adverso — Adverso",
        "R$ 135.000",
        "Diferença para o base: R$ -65.000,00",
        "taxa (",
        "Responsável: Responsável DEMO, registro CREA 0000.",
        "não expressam probabilidade de ocorrência",
    ] {
        assert!(text.contains(expected), "falta no laudo: {expected}");
    }
    assert!(!text.contains("nenhuma sensibilidade acompanha"), "há sensibilidades declaradas");

    // Selo do resultado que não confere, estado incoerente ou campo a mais: recusa.
    let mut tampered = wire.clone();
    tampered["analysis"]["scenarios"][1]["value"]["amount"] = json!("1");
    assert!(document::render(&tampered).is_err());
    let mut promoted = wire.clone();
    promoted["state"] = json!("adoption_record");
    assert!(document::render(&promoted).is_err());
    let mut extra = wire.clone();
    extra["adoptedValue"] = json!("135000");
    assert!(document::render(&extra).is_err());
}
