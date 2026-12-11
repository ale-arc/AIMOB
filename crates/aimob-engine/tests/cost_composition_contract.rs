//! Contrato da composição do custo de reprodução (C1). Os valores esperados vêm da aritmética à
//! mão e do oráculo CUB independente de `aimob-privado@85cf6cf5`
//! (`cost_composition_v2_contract.rs`), nunca do próprio motor.
use aimob_engine::financial::cost::{Composition, Refusal, contract};
use serde_json::{Value, json};

fn declared(statement: &str) -> Value {
    json!({"state":"declared","statement":statement})
}

fn not_applicable(statement: &str) -> Value {
    json!({"state":"not_applicable","statement":statement})
}

fn price(value: &str) -> Value {
    json!({"state":"declared","value":value})
}

fn term(value: &str, key: &str) -> Value {
    json!({"state":"declared","value":value,"coverageKey":key,"statement":"Parcela sintética de referência."})
}

fn absent(key: &str) -> Value {
    json!({"state":"not_applicable","coverageKey":key,"statement":"Não há a parcela nesta benfeitoria."})
}

fn item(key: &str, treatment: &str) -> Value {
    json!({"key":key,"treatment":treatment,"statement":"Mapa de cobertura sintético."})
}

fn source_meta(id: &str, data: Value, coverage: Value) -> Value {
    json!({
        "id":id,"title":"Publicação sintética","issuer":"Emissor sintético",
        "publication":"DEMO 2026-09","competence":"2026-09",
        "dateStatement":"Competência da publicação.","region":{"state":"RS","municipality":"Porto Alegre"},
        "chargeRegime":declared("Desonerado."),"conditionsOfUse":"Uso restrito a teste.",
        "data":data,"coverage":coverage
    })
}

fn budget_source() -> Value {
    source_meta(
        "fonte-orcamento",
        json!({"kind":"budget","rows":[
            {"id":"r1","serviceKey":"alvenaria","code":"87503","description":"Alvenaria","unit":"m2","unitCost":price("85.50")},
            {"id":"r2","serviceKey":"esquadrias","code":"94570","description":"Janela","unit":"un","unitCost":price("410.20")}
        ]}),
        json!([{"key":"bdi","state":"excluded","statement":"A referência não inclui BDI."}]),
    )
}

fn cub_source(foundations: &str) -> Value {
    source_meta(
        "fonte-cub",
        json!({"kind":"cub","rows":[
            {"id":"cub-r8n","standardProject":"R8-N","constructionStandard":"normal","series":"2026-09","unitCost":price("2000")}
        ]}),
        json!([
            {"key":"administration","state":"excluded","statement":"Publicação sintética sem administração."},
            {"key":"direct_foundations","state":foundations,"statement":"Fundações diretas na referência."}
        ]),
    )
}

fn budget_component() -> Value {
    json!({
        "method":"budget","id":"edificacao","designation":"Edificação principal",
        "scopeKeys":["alvenaria","esquadrias"],
        "lines":[
            {"id":"l1","serviceKey":"alvenaria","quantity":"120","quantityBasis":declared("Levantamento em projeto."),"unit":"m2","sourceId":"fonte-orcamento","rowId":"r1"},
            {"id":"l2","serviceKey":"esquadrias","quantity":"30","quantityBasis":declared("Contagem na vistoria."),"unit":"un","sourceId":"fonte-orcamento","rowId":"r2"}
        ],
        "incidence":{"state":"declared","rates":[
            {"role":"administration","base":"previous","term":term("0.10","administration")},
            {"role":"bdi","base":"direct","term":term("0.20","bdi")}
        ]},
        "coverage":[item("administration","additional"),item("bdi","additional")]
    })
}

fn cub_component() -> Value {
    json!({
        "method":"cub","id":"bloco","designation":"Bloco residencial","scopeKeys":["bloco"],
        "sourceId":"fonte-cub","rowId":"cub-r8n","matching":declared("Projeto-padrão compatível."),
        "areas":[{"id":"a1","kind":"real","value":"100","coefficient":price("1"),"coefficientOrigin":"calculated",
            "criterion":declared("Coeficiente pelo custo da dependência."),"departure":not_applicable("Sem desvio.")}],
        "additions":{"OE":term("10000","elevators"),"OI":term("20000","special_installations"),
            "OFe":term("5000","special_foundations"),"OFd":term("5000","direct_foundations")},
        "rates":{"A":term("0.10","administration"),"F":term("0.05","construction_finance"),"L":term("0.08","builder_remuneration")},
        "coverage":[
            item("elevators","additional"),item("special_installations","additional"),
            item("special_foundations","additional"),item("direct_foundations","additional"),
            item("administration","additional"),item("construction_finance","additional"),
            item("builder_remuneration","additional")
        ]
    })
}

fn wire() -> Value {
    json!({
        "currency":"BRL","baseDate":"2026-10-07",
        "sources":[budget_source(),cub_source("included")],
        "components":[budget_component(),cub_component()]
    })
}

fn parse(value: Value) -> Result<Composition, serde_json::Error> {
    serde_json::from_value(value)
}

fn run(value: Value) -> aimob_engine::financial::cost::Reproduction {
    parse(value).expect("typed composition").reproduce().expect("reproduced")
}

fn refused(value: Value) -> bool {
    parse(value).map_or(true, |composition| composition.reproduce().is_err())
}

#[test]
fn contract_is_versioned_and_sealed() {
    let sealed = contract();
    assert_eq!(sealed.version, "1.0.0");
    assert_eq!(sealed.sha256.len(), 64);
}

#[test]
fn cub_reproduction_follows_the_independent_successive_formula() {
    // (2000×100 + 10000 + 20000 + 5000 − 5000) × 1,10 × 1,05 × 1,08 = 286 902; C = 2869,02.
    let result = run(wire());
    let cub = &result.components[1];
    assert_eq!(cub.reproduction.as_ref().unwrap().exact, "286902");
    let detail = cub.cub.as_ref().unwrap();
    assert_eq!(detail.equivalent_area.as_deref(), Some("100"));
    assert_eq!(detail.base.as_ref().unwrap().exact, "230000");
    let stages: Vec<_> = detail.incidence.iter().map(|stage| stage.after.as_str()).collect();
    assert_eq!(stages, ["253000", "265650", "286902"]);
    assert_eq!(detail.unit_cost.as_ref().unwrap().amount, "2869.02");
}

#[test]
fn budget_direct_cost_and_ordered_rates_keep_their_bases() {
    // 120×85,50 + 30×410,20 = 22 566; ×1,10 = 24 822,6; + 22 566×0,20 = 29 335,8.
    let result = run(wire());
    let budget = &result.components[0];
    let detail = budget.budget.as_ref().unwrap();
    assert_eq!(detail.direct.as_ref().unwrap().exact, "22566");
    let amounts: Vec<_> =
        detail.lines.iter().map(|line| line.amount.as_ref().unwrap().exact.as_str()).collect();
    assert_eq!(amounts, ["10260", "12306"]);
    let stages: Vec<_> = detail.incidence.iter().map(|stage| stage.after.as_str()).collect();
    assert_eq!(stages, ["24822.6", "29335.8"]);
    assert_eq!(budget.reproduction.as_ref().unwrap().exact, "29335.8");
    assert_eq!(result.total.as_ref().unwrap().exact, "316237.8");
    assert_eq!(result.total.as_ref().unwrap().display2, "316237.80");
}

#[test]
fn reproduction_is_never_adoptable_and_never_reedition() {
    let result = run(wire());
    assert!(!result.adoption_eligible);
    assert!(result.refusals.contains(&Refusal::ContractNotQualified));
    assert!(result.refusals.contains(&Refusal::SourcesNotQualified));
    assert!(result.refusals.contains(&Refusal::ReproductionIsNotReedition));
    assert!(!result.refusals.contains(&Refusal::PendingPremises));
    assert_eq!(result.scope, "improvements_only");
}

#[test]
fn land_is_not_an_input_of_the_reproduction() {
    let mut value = wire();
    value["landValue"] = json!("300000");
    assert!(refused(value));
    let mut value = wire();
    value["components"][0]["method"] = json!("land");
    assert!(refused(value));
}

#[test]
fn a_missing_price_keeps_component_and_total_unavailable_never_zero() {
    let mut value = wire();
    value["sources"][0]["data"]["rows"][1]["unitCost"] =
        json!({"state":"pending","reason":"Preço ausente na publicação."});
    let result = run(value);
    let budget = &result.components[0];
    assert!(budget.budget.as_ref().unwrap().lines[1].amount.is_none());
    assert!(budget.reproduction.is_none());
    assert!(result.total.is_none());
    assert!(result.rounding_adjustment.is_none());
    assert!(result.refusals.contains(&Refusal::ReproductionUnavailable));
    assert!(result.refusals.contains(&Refusal::PendingPremises));
    assert!(result.pending_premises.iter().any(|path| path == "source:fonte-orcamento:row:r2"));
}

#[test]
fn budget_and_cub_are_distinct_paths() {
    let mut value = wire();
    value["components"][1]["sourceId"] = json!("fonte-orcamento");
    value["components"][1]["rowId"] = json!("r1");
    assert!(refused(value), "CUB não usa linha de orçamento");
    let mut value = wire();
    value["components"][0]["lines"][0]["sourceId"] = json!("fonte-cub");
    value["components"][0]["lines"][0]["rowId"] = json!("cub-r8n");
    assert!(refused(value), "orçamento não usa preço CUB");
}

#[test]
fn line_unit_and_service_must_match_the_published_row() {
    let mut value = wire();
    value["components"][0]["lines"][0]["unit"] = json!("m3");
    assert!(refused(value));
    let mut value = wire();
    value["components"][0]["lines"][0]["rowId"] = json!("r2");
    assert!(refused(value));
}

#[test]
fn no_service_or_scope_is_counted_twice_or_omitted() {
    let mut value = wire();
    value["components"][1]["scopeKeys"] = json!(["alvenaria"]);
    assert!(refused(value), "escopo em dois componentes");
    let mut value = wire();
    value["components"][0]["scopeKeys"] = json!(["alvenaria", "esquadrias", "pintura"]);
    assert!(refused(value), "escopo sem linha é omissão");
    let mut value = wire();
    let line = value["components"][0]["lines"][0].clone();
    let mut twin = line.clone();
    twin["id"] = json!("l3");
    value["components"][0]["lines"].as_array_mut().unwrap().push(twin);
    assert!(refused(value), "serviço repetido");
}

#[test]
fn coverage_map_has_no_omission_nor_duplication() {
    let mut value = wire();
    value["components"][1]["coverage"].as_array_mut().unwrap().remove(0);
    assert!(refused(value), "parcela cobrada sem item no mapa");
    let mut value = wire();
    value["components"][1]["additions"]["OE"] = absent("elevators");
    assert!(refused(value), "item adicional sem parcela cobrada");
    let mut value = wire();
    value["components"][1]["additions"]["OE"] = absent("elevators");
    value["components"][1]["coverage"][0] = item("elevators", "not_applicable");
    let result = run(value);
    assert_eq!(result.components[1].cub.as_ref().unwrap().base.as_ref().unwrap().exact, "220000");
    let mut value = wire();
    value["components"][1]["rates"]["F"] = term("0.05", "administration");
    assert!(refused(value), "a mesma cobertura duas vezes");
}

#[test]
fn administration_already_in_the_publication_is_not_charged_again() {
    let mut value = wire();
    value["sources"][1]["coverage"][0]["state"] = json!("included");
    assert!(refused(value));
    let mut value = wire();
    value["sources"][1]["coverage"][0]["state"] = json!("included");
    value["components"][1]["rates"]["A"] = absent("administration");
    value["components"][1]["coverage"][4] = item("administration", "included_in_reference");
    let result = run(value);
    // (230 000) × 1,05 × 1,08 = 260 820.
    assert_eq!(result.components[1].reproduction.as_ref().unwrap().exact, "260820");
    let mut value = wire();
    value["sources"][0]["coverage"][0]["state"] = json!("included");
    assert!(refused(value), "BDI já incluído no preço publicado");
}

#[test]
fn included_in_reference_must_agree_with_the_publication() {
    let mut value = wire();
    value["components"][1]["rates"]["A"] = absent("administration");
    value["components"][1]["coverage"][4] = item("administration", "included_in_reference");
    assert!(refused(value), "a publicação exclui a administração");
}

#[test]
fn foundation_deduction_without_demonstrated_coverage_is_unreconciled() {
    let mut value = wire();
    value["sources"][1] = cub_source("pending");
    let result = run(value);
    assert_eq!(result.components[1].reproduction.as_ref().unwrap().exact, "286902");
    assert!(result.refusals.contains(&Refusal::FoundationDeductionUnreconciled));
    let mut value = wire();
    value["sources"][1] = cub_source("excluded");
    assert!(refused(value), "OFd de fundação excluída da publicação");
}

#[test]
fn pending_terms_and_coverage_keep_the_value_unavailable() {
    let mut value = wire();
    value["components"][1]["rates"]["L"] = json!({"state":"pending","coverageKey":"builder_remuneration","statement":"Remuneração a fundamentar."});
    value["components"][1]["coverage"][6] = item("builder_remuneration", "pending");
    let result = run(value);
    assert!(result.components[1].reproduction.is_none());
    assert!(result.refusals.contains(&Refusal::CoveragePending));
    assert!(result.refusals.contains(&Refusal::ReproductionUnavailable));
}

#[test]
fn the_commercialization_factor_is_not_a_cost_incidence() {
    let mut value = wire();
    value["components"][0]["incidence"]["rates"][0]["role"] = json!("fc");
    assert!(refused(value));
}

#[test]
fn equivalent_area_keeps_origin_and_has_no_universal_cap() {
    let mut value = wire();
    value["components"][1]["areas"] = json!([
        {"id":"a1","kind":"private","value":"80","coefficient":price("1"),"coefficientOrigin":"calculated","criterion":declared("Padrão."),"departure":not_applicable("Sem desvio.")},
        {"id":"a2","kind":"shared","value":"20","coefficient":price("1.5"),"coefficientOrigin":"estimated","criterion":declared("Acabamento superior."),"departure":declared("Acima do parâmetro médio por acabamento.")}
    ]);
    let result = run(value);
    let detail = result.components[1].cub.as_ref().unwrap();
    assert_eq!(detail.equivalent_area.as_deref(), Some("110"));
    // (2000×110 + 30 000) × 1,10 × 1,05 × 1,08 = 311 850; C = 311 850 / 110 = 2835 exato.
    assert_eq!(result.components[1].reproduction.as_ref().unwrap().exact, "311850");
    assert_eq!(detail.unit_cost.as_ref().unwrap().amount, "2835");
}

#[test]
fn equivalent_area_must_be_positive_and_categorized() {
    let mut value = wire();
    value["components"][1]["areas"][0]["value"] = json!("0");
    assert!(refused(value));
    let mut value = wire();
    value["components"][1]["areas"][0]["kind"] = json!("equivalent");
    assert!(refused(value), "área equivalente não é categoria medida");
    let mut value = wire();
    value["components"][1]["areas"] = json!([]);
    assert!(refused(value));
}

#[test]
fn a_pending_coefficient_or_departure_is_a_pending_premise() {
    let mut value = wire();
    value["components"][1]["areas"][0]["coefficient"] =
        json!({"state":"pending","reason":"Coeficiente a calcular."});
    let result = run(value);
    assert!(result.components[1].cub.as_ref().unwrap().equivalent_area.is_none());
    assert!(result.refusals.contains(&Refusal::PendingPremises));
    let mut value = wire();
    value["components"][1]["areas"][0]["departure"] =
        json!({"state":"pending","statement":"Desvio a justificar."});
    let result = run(value);
    assert!(result.components[1].reproduction.is_some());
    assert!(result.refusals.contains(&Refusal::PendingPremises));
}

#[test]
fn negative_inputs_and_overflow_are_refused() {
    let mut value = wire();
    value["components"][0]["lines"][0]["quantity"] = json!("-1");
    assert!(refused(value));
    let mut value = wire();
    value["sources"][0]["data"]["rows"][0]["unitCost"] = price("-85.50");
    assert!(refused(value));
    let mut value = wire();
    value["components"][0]["lines"][0]["quantity"] = json!("79228162514264337593543950335");
    assert!(refused(value), "estouro não vira zero nem saturação");
}

#[test]
fn foundation_deduction_cannot_turn_the_reproduction_negative() {
    let mut value = wire();
    value["components"][1]["additions"]["OFd"] = term("900000", "direct_foundations");
    assert!(refused(value));
}

#[test]
fn rounding_reconciliation_is_explicit() {
    let mut value = wire();
    value["sources"][0]["data"]["rows"][0]["unitCost"] = price("0.005");
    value["sources"][0]["data"]["rows"][1]["unitCost"] = price("0.005");
    let mut first = budget_component();
    first["scopeKeys"] = json!(["alvenaria"]);
    first["lines"] = json!([first["lines"][0]]);
    first["lines"][0]["quantity"] = json!("1");
    first["incidence"] = json!({"state":"not_applicable","statement":"Sem incidência."});
    first["coverage"] = json!([]);
    let mut second = first.clone();
    second["id"] = json!("anexo");
    second["scopeKeys"] = json!(["esquadrias"]);
    second["lines"][0]["id"] = json!("l2");
    second["lines"][0]["serviceKey"] = json!("esquadrias");
    second["lines"][0]["unit"] = json!("un");
    second["lines"][0]["rowId"] = json!("r2");
    value["components"] = json!([first, second]);
    value["sources"] = json!([value["sources"][0]]);
    let result = run(value);
    assert_eq!(result.components[0].reproduction.as_ref().unwrap().display2, "0.01");
    assert_eq!(result.components[1].reproduction.as_ref().unwrap().display2, "0.01");
    assert_eq!(result.total.as_ref().unwrap().display2, "0.01");
    assert_eq!(result.rounding_adjustment.as_deref(), Some("-0.01"));
}

#[test]
fn sources_keep_brl_competence_and_unique_identity() {
    let mut value = wire();
    value["currency"] = json!("USD");
    assert!(refused(value));
    let mut value = wire();
    value["sources"][0]["competence"] = json!("2026-13");
    assert!(refused(value));
    let mut value = wire();
    value["sources"][1]["id"] = json!("fonte-orcamento");
    assert!(refused(value));
    let mut value = wire();
    value["sources"][0]["data"]["rows"][1]["id"] = json!("r1");
    assert!(refused(value), "linha de preço repetida");
    let mut value = wire();
    value["sources"][0]["title"] = json!("  ");
    assert!(refused(value));
}

#[test]
fn a_pending_charge_regime_or_source_statement_is_pending() {
    let mut value = wire();
    value["sources"][1]["chargeRegime"] =
        json!({"state":"pending","statement":"Regime não informado na publicação."});
    let result = run(value);
    assert!(result.total.is_some());
    assert!(result.pending_premises.iter().any(|path| path == "source:fonte-cub:chargeRegime"));
}

#[test]
fn an_empty_composition_is_refused() {
    let mut value = wire();
    value["components"] = json!([]);
    assert!(refused(value));
}
