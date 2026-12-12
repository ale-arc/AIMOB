//! Contrato `urban-involutive@1.0.0` (R4): projeto, estoque e absorção; terreno incógnito por
//! equação linear de aquisição; resultado negativo preservado e não adotável.
//!
//! O caso Q2 vem do corpus independente `r-independent-oracles-20261006.json` (Fraction, sem
//! importar o AIMOB): `P = 1070`, `α0 = 1/50`, `α1 = 101/2000`, `Σ αt·DFt = 0,07`,
//! `V0 = 1000`. Os demais valores são contas à mão indicadas em cada teste.
use aimob_engine::financial::income::involutive::{Involutive, Valuation};
use serde_json::{Value, json};

fn oracle() -> Value {
    serde_json::from_str(include_str!("fixtures/r-independent-oracles-20261006.json")).unwrap()
}

fn pending() -> Value {
    json!({"state":"pending","statement":"DEMO aritmético sintético, sem fonte qualificada."})
}

fn declared() -> Value {
    json!({"state":"declared","statement":"Fonte declarada.","ascertainedAt":"2026-10-01"})
}

/// Q2: uma unidade vendida a 1070 na data-base, orçamento próprio zero, desconto de 1% ao mês,
/// encargos α0 = 0,02 na data-base e α1 = 0,0505 no fim do mês 1, sem residual.
fn q2() -> Value {
    json!({
        "monetaryBasis":{"currency":"BRL","baseDate":"2026-10-07","regime":"real"},
        "horizonMonths":1,
        "discountRate":{"value":"0.01","period":"monthly","regime":"real","source":pending()},
        "project":{
            "declaration":"Aproveitamento hipotético DEMO; viabilidade urbanística não estabelecida.",
            "source":pending(),
            "products":[{"id":"unit","designation":"Produto DEMO","unit":"un",
                "totalQuantity":"1","unitPrice":"1070","source":pending()}],
            "budgets":[{"id":"obra","kind":"construction","description":"Orçamento próprio DEMO.",
                "scopeKeys":["estrutura"],"amount":"0","source":pending()}]
        },
        "sales":[{"id":"venda-0","month":0,"productId":"unit","quantity":"1","source":pending()}],
        "payments":[{"id":"parcela-0","month":0,"budgetId":"obra","amount":"0","source":pending()}],
        "residual":{"kind":"none_justified","justification":pending()},
        "acquisitionCharges":[
            {"id":"itbi","month":0,"coefficient":"0.02","source":pending()},
            {"id":"registro","month":1,"coefficient":"0.0505","source":pending()}
        ]
    })
}

fn value(input: &Value) -> Result<Valuation, String> {
    let involutive: Involutive =
        serde_json::from_value(input.clone()).map_err(|error| error.to_string())?;
    involutive.value().map_err(|error| error.to_string())
}

fn wire(input: &Value) -> Value {
    serde_json::to_value(value(input).unwrap()).unwrap()
}

fn refusals(result: &Value) -> Vec<&str> {
    result["refusals"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect()
}

#[test]
fn linear_acquisition_solves_the_unknown_land_and_reconciles_with_the_development() {
    let reference = &oracle()["q2"];
    let result = wire(&q2());
    assert_eq!(result["development"]["presentValue"]["amount"], reference["P"]);
    let acquisition = &result["acquisition"];
    assert_eq!(acquisition["weightedCoefficientSum"]["amount"], reference["sumAlphaDf"]);
    assert_eq!(acquisition["denominator"]["amount"], reference["denominator"]);
    assert_eq!(acquisition["chargesPresentValue"]["amount"], reference["proportionalPresentValue"]);
    assert_eq!(acquisition["reconciliation"]["amount"], reference["reconciliation"]);
    assert_eq!(acquisition["equation"], "V0 = P / (1 + Σ αt·DFt)");
    assert_eq!(acquisition["charges"][0]["weightedCoefficient"]["amount"], "0.02");
    assert_eq!(acquisition["charges"][1]["weightedCoefficient"]["amount"], "0.05");
    assert_eq!(result["value"]["amount"], reference["V0"]);
    assert_eq!(result["value"]["display2"], "1000.00");
    assert_eq!(result["value"]["representation"], "exact_terminating");
    // Mês 0 sem desconto; o fim do mês 1 é um mês civil depois da data-base.
    assert_eq!(result["periods"][0]["kind"], "initial");
    assert_eq!(result["periods"][0]["discountFactor"]["amount"], "1");
    assert_eq!(result["periods"][0]["revenue"]["exact"], "1070");
    assert_eq!(result["periods"][1]["instant"], "2026-11-07");
    assert_eq!(result["stock"][0]["remainingQuantity"], "0");
    assert_eq!(result["residual"]["formation"]["kind"], "none_justified");
    assert_eq!(result["adoptionEligible"], false);
    assert_eq!(refusals(&result), ["contract_not_qualified", "pending_premises"]);
}

#[test]
fn post_horizon_income_capitalizes_only_the_retained_stock() {
    let mut input = q2();
    input["project"]["products"][0]["totalQuantity"] = json!("2");
    input["project"]["products"][0]["unitPrice"] = json!("868");
    input["residual"] = json!({"kind":"post_horizon_capitalization",
        "retainedProductIds":["unit"],"monthlyNetIncome":vec!["1.0201"; 12],
        "incomeSource":pending(),"stabilization":pending(),
        "exitCapitalizationRate":{"value":"0.06","period":"annual","regime":"real","source":pending()}});
    let result = wire(&input);
    // 12 × 1,0201 = 12,2412; 12,2412 / 0,06 = 204,02; em H = 1, 204,02 / 1,01 = 202.
    let formation = &result["residual"]["formation"];
    assert_eq!(formation["annualNetIncome"]["exact"], "12.2412");
    assert_eq!(formation["capitalized"]["amount"], "204.02");
    assert_eq!(result["residual"]["presentValue"]["amount"], "202");
    assert_eq!(result["development"]["flowsPresentValue"]["amount"], "868");
    assert_eq!(result["development"]["presentValue"]["amount"], "1070");
    assert_eq!(result["value"]["amount"], "1000");
    assert!(refusals(&result).contains(&"stabilization_not_demonstrated"));

    // Produto já vendido não volta como ativo terminal, e o mantido não pode faltar.
    input["residual"]["retainedProductIds"] = json!([]);
    assert!(value(&input).unwrap_err().contains("falta o produto unit"));
    input["residual"]["retainedProductIds"] = json!(["unit", "unit"]);
    assert!(value(&input).unwrap_err().contains("produto unit aparece mais de uma vez"));
    input["residual"]["retainedProductIds"] = json!(["unit", "retirado"]);
    assert!(value(&input).unwrap_err().contains("produto retirado não está declarado"));
    input["project"]["products"][0]["totalQuantity"] = json!("1");
    input["residual"]["retainedProductIds"] = json!(["unit"]);
    assert!(value(&input).unwrap_err().contains("produto unit não tem estoque"));
    input["residual"]["retainedProductIds"] = json!([]);
    assert!(value(&input).unwrap_err().contains("nenhum produto tem estoque"));
}

#[test]
fn refusals_name_the_orphan_the_row_out_of_horizon_and_the_unbalanced_item() {
    for (pointer, replacement, expected) in [
        ("/sales/0/productId", json!("outro"), "Venda venda-0: o produto outro não está declarado"),
        (
            "/payments/0/budgetId",
            json!("outro"),
            "Desembolso parcela-0: o orçamento outro não está declarado",
        ),
        ("/sales/0/month", json!(2), "Venda venda-0 no mês 2, fora do horizonte 0..1"),
        ("/payments/0/month", json!(2), "Desembolso parcela-0 no mês 2, fora do horizonte 0..1"),
        (
            "/acquisitionCharges/1/month",
            json!(2),
            "Encargo de aquisição registro no mês 2, fora do horizonte 0..1",
        ),
        (
            "/sales/0/quantity",
            json!("2"),
            "Venda venda-0: a absorção acumulada excede o estoque do produto unit",
        ),
        ("/project/budgets/0/amount", json!("1"), "não conciliam o orçamento obra"),
    ] {
        let mut input = q2();
        *input.pointer_mut(pointer).unwrap() = replacement;
        let error = value(&input).unwrap_err();
        assert!(error.contains(expected), "{pointer}: {error}");
    }
}

#[test]
fn remaining_stock_sale_values_only_unsold_quantities_at_the_horizon() {
    let mut input = q2();
    input["project"]["products"][0]["totalQuantity"] = json!("2");
    input["residual"] = json!({"kind":"remaining_stock_sale","exitExpenses":[],"source":pending()});
    let result = wire(&input);
    assert_eq!(result["stock"][0]["soldQuantity"], "1");
    assert_eq!(result["stock"][0]["remainingQuantity"], "1");
    assert_eq!(result["residual"]["formation"]["grossSalePrice"]["exact"], "1070");
    // P = 1070 + 1070/1,01; V0 = P / 1,07 = 1000 × 2,01/1,01 = 201000/101.
    assert_eq!(result["value"]["amount"], "1990.0990099");
    assert_eq!(result["value"]["display2"], "1990.10");
    assert_eq!(result["value"]["representation"], "rounded_decimal");
}

#[test]
fn zero_and_negative_land_values_stay_visible_and_refuse_adoption() {
    let mut input = q2();
    input["project"]["products"][0]["unitPrice"] = json!("0");
    let zero = wire(&input);
    assert_eq!(zero["value"]["sign"], "zero");
    assert_eq!(zero["value"]["amount"], "0");
    assert!(refusals(&zero).contains(&"nonpositive_value"));

    input["project"]["budgets"][0]["amount"] = json!("107");
    input["payments"][0]["amount"] = json!("107");
    let negative = wire(&input);
    assert_eq!(negative["value"]["amount"], "-100");
    assert_eq!(negative["value"]["sign"], "negative");
    assert_eq!(negative["acquisition"]["chargesPresentValue"]["amount"], "-7");
    assert_eq!(negative["acquisition"]["reconciliation"]["amount"], "-107");
    assert_eq!(negative["adoptionEligible"], false);
    assert!(refusals(&negative).contains(&"nonpositive_value"));
}

#[test]
fn annual_rate_is_bracketed_and_a_long_horizon_stays_within_the_bit_budget() {
    let mut input = q2();
    input["discountRate"] =
        json!({"value":"0.12","period":"annual","regime":"real","source":declared()});
    input["horizonMonths"] = json!(1200);
    input["acquisitionCharges"][1]["month"] = json!(1200);
    input["acquisitionCharges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"meio","month":600,"coefficient":"0.0123456789","source":pending()}));
    // Pior caso do orçamento de bits: desembolso em todos os meses, receita no último e residual
    // capitalizado a taxa que não termina.
    input["project"]["products"][0]["totalQuantity"] = json!("3");
    input["project"]["products"][0]["unitPrice"] = json!("10000000");
    input["project"]["budgets"][0]["amount"] = json!("1201");
    input["payments"] = json!(
        (0..=1200)
            .map(|month| json!({"id":format!("p{month}"),"month":month,"budgetId":"obra",
                "amount":"1","source":pending()}))
            .collect::<Vec<_>>()
    );
    input["sales"][0]["month"] = json!(1200);
    input["residual"] = json!({"kind":"post_horizon_capitalization",
        "retainedProductIds":["unit"],"monthlyNetIncome":vec!["7.3333333"; 12],
        "incomeSource":pending(),"stabilization":declared(),
        "exitCapitalizationRate":{"value":"0.07","period":"annual","regime":"real","source":pending()}});
    let result = wire(&input);
    assert_eq!(result["discountRate"]["conversion"], "algebraic_root_bracket");
    assert_eq!(result["value"]["representation"], "algebraic_bracket");
    assert_eq!(result["periods"].as_array().unwrap().len(), 1201);
    assert_eq!(result["value"]["sign"], "positive");
}

#[test]
fn declared_sources_leave_only_the_contract_refusal() {
    let mut input = q2();
    let text = serde_json::to_string(&input).unwrap().replace(
        &serde_json::to_string(&pending()).unwrap(),
        &serde_json::to_string(&declared()).unwrap(),
    );
    input = serde_json::from_str(&text).unwrap();
    let result = wire(&input);
    assert_eq!(result["pendingPremises"], json!([]));
    assert_eq!(refusals(&result), ["contract_not_qualified"]);
}

#[test]
fn nonpositive_discount_rate_needs_its_own_justification_and_refuses_adoption() {
    let mut input = q2();
    input["discountRate"]["value"] = json!("0");
    assert!(value(&input).is_err());
    input["discountRate"]["nonpositiveJustification"] = pending();
    let result = wire(&input);
    assert!(refusals(&result).contains(&"nonpositive_discount_rate"));
    assert!(
        result["pendingPremises"].as_array().unwrap().contains(&json!("discountRateJustification"))
    );
}

#[test]
fn known_land_price_financing_duplication_and_inconsistent_schedules_are_refused() {
    let original = q2();
    for (pointer, replacement) in [
        // Terreno conhecido, financiamento e lucro do empreendedor não são orçamentos.
        ("/project/budgets/0/kind", json!("land_purchase")),
        ("/project/budgets/0/kind", json!("financing")),
        ("/project/budgets/0/kind", json!("entrepreneur_profit")),
        // Orçamento não conciliado pelos desembolsos.
        ("/project/budgets/0/amount", json!("1")),
        // Absorção acima do estoque e unidade fracionada.
        ("/sales/0/quantity", json!("2")),
        ("/sales/0/quantity", json!("0.5")),
        ("/sales/0/productId", json!("outro")),
        ("/payments/0/budgetId", json!("outro")),
        // Encargo negativo ou fora do horizonte.
        ("/acquisitionCharges/0/coefficient", json!("-0.01")),
        ("/acquisitionCharges/1/month", json!(2)),
        ("/sales/0/month", json!(2)),
        // Regime da taxa diferente do dos valores.
        ("/discountRate/regime", json!("nominal")),
        ("/horizonMonths", json!(0)),
    ] {
        let mut invalid = original.clone();
        *invalid.pointer_mut(pointer).unwrap() = replacement.clone();
        assert!(value(&invalid).is_err(), "deveria recusar {pointer} = {replacement}");
    }
    for key in ["knownLandValue", "loanProceeds", "entrepreneurProfitRate", "nonlinearAcquisition"]
    {
        let mut invalid = original.clone();
        invalid[key] = json!("1");
        assert!(value(&invalid).is_err(), "campo {key} fora do contrato");
    }
    // A mesma cobertura em dois orçamentos contaria o serviço duas vezes.
    let mut duplicated = original.clone();
    let mut budget = duplicated["project"]["budgets"][0].clone();
    budget["id"] = json!("obra-2");
    duplicated["project"]["budgets"].as_array_mut().unwrap().push(budget);
    duplicated["payments"].as_array_mut().unwrap().push(
        json!({"id":"parcela-1","month":0,"budgetId":"obra-2","amount":"0","source":pending()}),
    );
    assert!(value(&duplicated).unwrap_err().contains("Cobertura repetida"));
    // Identificador repetido.
    let mut repeated = original.clone();
    repeated["acquisitionCharges"][1]["id"] = json!("itbi");
    assert!(value(&repeated).is_err());
}
