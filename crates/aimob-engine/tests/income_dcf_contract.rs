//! Contrato `urban-income-dcf@1.0.0` (R3): DCF mensal sobre o cronograma da R1 e residual.
//!
//! Os valores esperados vêm do corpus independente `r-independent-oracles-20261006.json`
//! (Fraction/Decimal100, sem importar o AIMOB), recuperado byte a byte de
//! `aimob-privado@85cf6cf5`, ou de contas à mão indicadas no próprio teste.
use aimob_engine::financial::income::{
    dcf::{self, Dcf, Valuation},
    schedule::Schedule,
};
use num_bigint::BigInt;
use num_traits::Signed;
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

fn schedule(rate: &str, period: &str, initial: &str, flows: &[&str]) -> Value {
    json!({
        "monetaryBasis":{"currency":"BRL","baseDate":"2026-10-07","regime":"real"},
        "horizonMonths":flows.len(),"initialFlow":initial,"monthlyFlows":flows,
        "flowsSource":pending(),
        "discountRate":{"value":rate,"period":period,"regime":"real","source":pending()}
    })
}

/// Q1 do corpus: −100 no instante inicial, 101 e 102,01 no fim dos meses 1 e 2, a 1% ao mês.
fn q1() -> Value {
    schedule("0.01", "monthly", "-100", &["101", "102.01"])
}

fn sale() -> Value {
    json!({"residual":{"kind":"sale","grossSalePrice":"214.02","saleSource":pending(),
        "exitExpenses":[{"id":"corretagem","amount":"10.00","source":pending()}]}})
}

fn none() -> Value {
    json!({"residual":{"kind":"none_justified","justification":{"state":"pending",
        "statement":"DEMO sem residual; ausência expressa."}}})
}

fn capitalization(month: &str, rate: Value) -> Value {
    json!({"residual":{"kind":"post_horizon_capitalization",
        "monthlyNetIncome":vec![month; 12],"incomeSource":pending(),"stabilization":pending(),
        "exitCapitalizationRate":rate}})
}

fn annual(value: &str) -> Value {
    json!({"value":value,"period":"annual","regime":"real","source":pending()})
}

fn value(schedule: &Value, dcf: &Value) -> Result<Valuation, String> {
    let schedule: Schedule = serde_json::from_value(schedule.clone()).map_err(|e| e.to_string())?;
    let dcf: Dcf = serde_json::from_value(dcf.clone()).map_err(|e| e.to_string())?;
    dcf.value(&schedule).map_err(|error| error.to_string())
}

fn wire(schedule: &Value, dcf: &Value) -> Value {
    serde_json::to_value(value(schedule, dcf).unwrap()).unwrap()
}

/// `|actual − expected| ≤ tolerance`, em inteiros sobre os textos decimais.
fn within(actual: &str, expected: &str, tolerance: &str) {
    let parts = |text: &str| {
        let negative = text.starts_with('-');
        let unsigned = text.trim_start_matches('-');
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let n: BigInt = format!("{whole}{fraction}").parse().unwrap();
        (if negative { -n } else { n }, num_traits::pow(BigInt::from(10), fraction.len()))
    };
    let (a, ad) = parts(actual);
    let (e, ed) = parts(expected);
    let (t, td) = parts(tolerance);
    assert!(
        (a * &ed - e * &ad).abs() * td <= t * ad * ed,
        "{actual} difere do oráculo {expected} além de {tolerance}"
    );
}

#[test]
fn initial_flow_is_undiscounted_and_the_sale_residual_is_a_separate_line_at_the_horizon() {
    let reference = &oracle()["q1Sale"];
    let result = wire(&q1(), &sale());
    let periods = result["periods"].as_array().unwrap();
    assert_eq!(periods.len(), 3);
    assert_eq!(periods[0]["kind"], "initial");
    assert_eq!(periods[0]["discountFactor"]["amount"], "1");
    for (line, expected) in periods.iter().zip(reference["lines"].as_array().unwrap()) {
        assert_eq!(line["month"], expected["month"]);
        assert_eq!(line["presentValue"]["amount"], expected["presentValue"]);
        within(
            line["discountFactor"]["amount"].as_str().unwrap(),
            expected["df"].as_str().unwrap(),
            "0.00000000000000000001",
        );
    }
    // O residual é realizado no fim de H, com o mesmo fator do último fluxo e fora dele.
    let residual = &result["residual"];
    assert_eq!(residual["month"], 2);
    assert_eq!(residual["instant"], "2026-12-07");
    assert_eq!(residual["discountFactor"], periods[2]["discountFactor"]);
    assert_eq!(periods[2]["cashFlow"]["exact"], "102.01");
    assert_eq!(residual["formation"]["kind"], "sale");
    assert_eq!(residual["formation"]["exitExpenseTotal"]["exact"], "10");
    assert_eq!(residual["formation"]["netSale"]["exact"], "204.02");
    assert_eq!(residual["presentValue"]["amount"], reference["residualPresentValue"]);
    assert_eq!(result["value"]["amount"], reference["value"]);
    assert_eq!(result["value"]["display2"], "300.00");
    assert_eq!(result["value"]["representation"], "exact_terminating");
    assert_eq!(result["reconciliation"]["flowsPresentValue"]["amount"], "100");
    assert_eq!(result["reconciliation"]["residualPresentValue"]["amount"], "200");
    assert_eq!(result["adoptionEligible"], false);
    assert_eq!(result["refusals"], json!(["contract_not_qualified", "pending_premises"]));
    assert_eq!(
        result["pendingPremises"],
        json!(["flows", "discountRate", "residual:sale", "residual:exitExpense:corretagem"])
    );
    assert_eq!(result["contract"], json!(dcf::contract()));
}

#[test]
fn discount_factors_match_the_independent_corpus_and_real_and_nominal_bases_agree() {
    let reference = oracle();
    let zeros = vec!["0"; 120];
    let long = wire(&schedule("0.01", "monthly", "0", &zeros), &none());
    for row in reference["monthlyDf"].as_array().unwrap() {
        let month = row["month"].as_u64().unwrap() as usize;
        within(
            long["periods"][month]["discountFactor"]["amount"].as_str().unwrap(),
            row["df"].as_str().unwrap(),
            "0.00000000000000000001",
        );
    }
    let real = wire(&schedule("0.01", "monthly", "0", &["100", "100"]), &none());
    within(
        real["value"]["amount"].as_str().unwrap(),
        reference["real"]["value"].as_str().unwrap(),
        "0.00000001",
    );
    // Inflação de 0,5% ao mês: fluxos nominais e taxa nominal (1,01·1,005 − 1) nos mesmos
    // instantes dão o mesmo valor da base real.
    let mut nominal = schedule("0.01505", "monthly", "0", &["100.50", "101.0025"]);
    nominal["monetaryBasis"]["regime"] = json!("nominal");
    nominal["discountRate"]["regime"] = json!("nominal");
    let nominal = wire(&nominal, &none());
    within(
        nominal["value"]["amount"].as_str().unwrap(),
        reference["nominal"]["value"].as_str().unwrap(),
        "0.00000001",
    );
    assert_eq!(real["value"], nominal["value"]);
    assert_eq!(real["value"]["representation"], "rounded_decimal");
    assert_eq!(real["value"]["absoluteErrorBound"], "0.000000005");
}

#[test]
fn annual_rate_is_converted_by_effective_equivalence_on_the_same_monthly_instants() {
    let reference = oracle();
    let equivalent = reference["annualEquivalent"].as_str().unwrap();
    let exact = wire(&schedule(equivalent, "annual", "-100", &["101", "102.01"]), &sale());
    assert_eq!(exact["value"]["amount"], "300");
    assert_eq!(exact["discountRate"]["effectiveMonthly"]["amount"], "0.01");
    assert_eq!(exact["discountRate"]["effectiveAnnual"]["amount"], equivalent);
    assert_eq!(exact["discountRate"]["conversion"], "exact_rational");
    assert_eq!(exact["discountRate"]["rootScale"], 0);

    let bracketed = wire(&schedule("0.1", "annual", "-100", &["101", "102.01"]), &sale());
    assert_eq!(bracketed["discountRate"]["conversion"], "algebraic_root_bracket");
    assert_eq!(bracketed["discountRate"]["rootScale"], 80);
    assert_eq!(bracketed["discountRate"]["effectiveAnnual"]["amount"], "0.1");
    assert_eq!(bracketed["value"]["representation"], "algebraic_bracket");
    assert_eq!(bracketed["value"]["absoluteErrorBound"], "0.00000001");
    // (1,1)^(1/12) − 1 em Decimal de 60 dígitos (Python), fora do motor.
    within(
        bracketed["discountRate"]["effectiveMonthly"]["amount"].as_str().unwrap(),
        "0.00797414042890374106603184422323033318250514514397579143354",
        "0.00000000000000000001",
    );
    // Somar os meses e movê-los para o fim do ano não é a mesma operação.
    let yearly = wire(&schedule("0.1", "annual", "0", &["100"; 12]), &none());
    let mut lumped = vec!["0"; 11];
    lumped.push("1200");
    let lumped = wire(&schedule("0.1", "annual", "0", &lumped), &none());
    assert_ne!(yearly["value"]["display2"], lumped["value"]["display2"]);
    assert_eq!(lumped["value"]["display2"], "1090.91");
}

#[test]
fn the_three_closings_are_exclusive_and_post_horizon_income_never_reenters_the_flows() {
    let none = wire(&q1(), &none());
    assert_eq!(none["value"]["amount"], oracle()["q1NoneJustified"]["value"]);
    assert_eq!(none["residual"]["presentValue"]["sign"], "zero");
    assert_eq!(none["residual"]["formation"]["kind"], "none_justified");

    // Renda líquida dos 12 meses depois de H: 12 × 1,0201 = 12,2412; a 6% ao ano, 204,02.
    let capitalized = wire(&q1(), &capitalization("1.0201", annual("0.06")));
    let formation = &capitalized["residual"]["formation"];
    assert_eq!(formation["firstMonth"], 3);
    assert_eq!(formation["lastMonth"], 14);
    assert_eq!(formation["annualNetIncome"]["exact"], "12.2412");
    assert_eq!(formation["capitalized"]["amount"], "204.02");
    assert_eq!(formation["capitalized"]["ratio"]["denominator"], "0.06");
    assert_eq!(capitalized["value"]["amount"], "300");
    assert_eq!(
        capitalized["refusals"],
        json!(["contract_not_qualified", "pending_premises", "stabilization_not_demonstrated"])
    );

    let mut declared_stabilization = capitalization("1.0201", annual("0.06"));
    declared_stabilization["residual"]["stabilization"] = declared();
    let result = wire(&q1(), &declared_stabilization);
    assert!(
        !result["refusals"].as_array().unwrap().contains(&json!("stabilization_not_demonstrated"))
    );

    let mut eleven = capitalization("1.0201", annual("0.06"));
    eleven["residual"]["monthlyNetIncome"].as_array_mut().unwrap().pop();
    assert!(value(&q1(), &eleven).unwrap_err().contains("12 meses"));
    let monthly = json!({"value":"0.005","period":"monthly","regime":"real","source":pending()});
    assert!(value(&q1(), &capitalization("1.0201", monthly)).unwrap_err().contains("anual"));
    let mut nominal = annual("0.06");
    nominal["regime"] = json!("nominal");
    assert!(value(&q1(), &capitalization("1.0201", nominal)).is_err());
    assert!(value(&q1(), &capitalization("1.0201", annual("0"))).is_err());
}

#[test]
fn the_total_comes_from_the_original_rationals_and_reconciles_with_the_rounded_lines() {
    let mut zero_rate = schedule("0", "monthly", "0.005", &["0.005"]);
    zero_rate["discountRate"]["nonpositiveJustification"] = pending();
    let half = wire(&zero_rate, &none());
    assert_eq!(half["value"]["amount"], "0.01");
    assert_eq!(half["value"]["display2"], "0.01");
    assert_eq!(half["periods"][0]["presentValue"]["display2"], "0.01");
    assert_eq!(half["periods"][1]["presentValue"]["display2"], "0.01");
    assert_eq!(half["reconciliation"]["sumOfDisplayedLines"], "0.02");
    assert_eq!(half["reconciliation"]["displayRoundingAdjustment"], "-0.01");
    assert_eq!(
        half["refusals"],
        json!(["contract_not_qualified", "pending_premises", "nonpositive_discount_rate"])
    );
    assert!(
        half["pendingPremises"].as_array().unwrap().contains(&json!("discountRateJustification"))
    );

    let zero = wire(&schedule("0.01", "monthly", "0", &["0"]), &none());
    assert_eq!(zero["value"]["amount"], "0");
    assert_eq!(zero["value"]["sign"], "zero");
    assert!(zero["refusals"].as_array().unwrap().contains(&json!("nonpositive_value")));

    let negative = wire(&schedule("0.01", "monthly", "-200", &["101"]), &none());
    assert_eq!(negative["value"]["amount"], "-100");
    assert_eq!(negative["value"]["sign"], "negative");
    assert!(negative["refusals"].as_array().unwrap().contains(&json!("nonpositive_value")));

    assert!(value(&schedule("-0.01", "monthly", "0", &["1"]), &none()).is_err());
}

#[test]
fn incoherent_rates_and_premises_are_refused_instead_of_converted_or_imputed() {
    let mut mixed = q1();
    mixed["discountRate"]["regime"] = json!("nominal");
    assert!(value(&mixed, &sale()).unwrap_err().contains("real/nominal"));
    let mut absent = q1();
    absent.as_object_mut().unwrap().remove("discountRate");
    assert!(value(&absent, &sale()).unwrap_err().contains("taxa de desconto"));
    assert!(value(&schedule("-1", "monthly", "0", &["1"]), &none()).is_err());

    let mut negative_price = sale();
    negative_price["residual"]["grossSalePrice"] = json!("-1");
    assert!(value(&q1(), &negative_price).is_err());
    let mut repeated = sale();
    let expense = repeated["residual"]["exitExpenses"][0].clone();
    repeated["residual"]["exitExpenses"].as_array_mut().unwrap().push(expense);
    assert!(value(&q1(), &repeated).unwrap_err().contains("repetida"));
    let mut unknown = sale();
    unknown["residual"]["excludedFromMonthlyReceipts"] = json!(true);
    assert!(value(&q1(), &unknown).is_err());
    let mut float = sale();
    float["residual"]["grossSalePrice"] = json!(214.02);
    assert!(value(&q1(), &float).is_err());
}

#[test]
fn the_declared_horizon_limit_runs_and_unrepresentable_outputs_refuse_without_zero() {
    let zeros = vec!["0"; 1200];
    let started = std::time::Instant::now();
    let limit = wire(&schedule("0.01", "monthly", "0", &zeros), &none());
    assert_eq!(limit["periods"].as_array().unwrap().len(), 1201);
    assert_eq!(limit["value"]["amount"], "0");
    let flows = vec!["1000"; 1200];
    let bracketed =
        wire(&schedule("0.1", "annual", "0", &flows), &capitalization("1000", annual("0.08")));
    assert_eq!(bracketed["value"]["sign"], "positive");
    eprintln!("R3 H=1200 (mensal e anual) em {:?}", started.elapsed());

    let huge = schedule("79228162514264337593543950335", "monthly", "0", &["1"]);
    assert!(value(&huge, &none()).is_err());
}

#[test]
fn money_and_rates_cross_the_wire_as_decimal_strings() {
    let result = wire(&q1(), &sale());
    for pointer in [
        "/value/amount",
        "/periods/1/presentValue/amount",
        "/periods/1/discountFactor/amount",
        "/discountRate/effectiveMonthly/amount",
        "/residual/formation/grossSalePrice/exact",
    ] {
        assert!(result.pointer(pointer).unwrap().is_string(), "{pointer} deve ser texto");
    }
    // Todo limite de erro publicado é um decimal admitido (até 28 casas), inclusive o da taxa
    // anual equivalente arredondada.
    let mut bounds = vec![];
    fn collect(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => map.iter().for_each(|(key, item)| {
                if key == "absoluteErrorBound" {
                    out.push(item.as_str().unwrap().to_string());
                }
                collect(item, out);
            }),
            Value::Array(items) => items.iter().for_each(|item| collect(item, out)),
            _ => {}
        }
    }
    collect(&result, &mut bounds);
    // 1,009^12 − 1 termina em 36 casas: a taxa anual equivalente sai arredondada em 28.
    let rounded = wire(&schedule("0.009", "monthly", "-100", &["101"]), &none());
    assert_eq!(rounded["discountRate"]["effectiveAnnual"]["representation"], "rounded_decimal");
    collect(&rounded, &mut bounds);
    assert!(bounds.iter().any(|bound| bound != "0"));
    for bound in bounds {
        assert!(aimob_engine::financial::decimal::parse(&bound).is_ok(), "limite {bound}");
    }
    let round_trip: Valuation = serde_json::from_value(result.clone()).unwrap();
    assert_eq!(serde_json::to_value(round_trip).unwrap(), result);
}
