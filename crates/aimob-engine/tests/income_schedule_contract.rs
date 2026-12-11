//! Contrato do cronograma de renda (R1). Os instantes e somas esperados são escritos à mão a
//! partir do calendário civil, nunca copiados do próprio motor.
use aimob_engine::financial::decimal;
use aimob_engine::financial::income::ratio::divide;
use aimob_engine::financial::income::schedule::{PeriodKind, Schedule, add_months, contract};
use serde_json::{Value, json};

fn declared() -> Value {
    json!({"state":"declared","statement":"Contrato de locação vigente.","ascertainedAt":"2026-01-15"})
}

fn wire(horizon: u32, flows: Vec<&str>) -> Value {
    json!({
        "monetaryBasis":{"currency":"BRL","baseDate":"2026-01-31","regime":"real"},
        "horizonMonths":horizon,
        "initialFlow":"-1500.005",
        "monthlyFlows":flows,
        "flowsSource":declared(),
        "discountRate":{"value":"0.01","period":"monthly","regime":"real","source":{"state":"pending","statement":"Pesquisa de taxas em curso."}}
    })
}

fn schedule(value: Value) -> Schedule {
    serde_json::from_value(value).expect("typed schedule")
}

#[test]
fn instants_follow_civil_months_from_the_base_date_with_month_end_clamping() {
    let flows = vec!["100"; 25];
    let projection = schedule(wire(25, flows)).project().unwrap();
    let oracle = [
        (0, "2026-01-31"),
        (1, "2026-02-28"),
        (2, "2026-03-31"),
        (3, "2026-04-30"),
        (12, "2027-01-31"),
        (13, "2027-02-28"),
        (25, "2028-02-29"),
    ];
    for (month, instant) in oracle {
        let period = &projection.periods[month as usize];
        assert_eq!(period.month, month);
        assert_eq!(period.instant, instant, "mês {month}");
        assert_eq!(period.discount_exponent_months, month, "mesmo instante no expoente");
    }
    assert_eq!(projection.periods[0].kind, PeriodKind::Initial);
    assert!(projection.periods[1..].iter().all(|period| period.kind == PeriodKind::EndOfMonth));
    assert_eq!(add_months((2024, 2, 29), 12).unwrap(), "2025-02-28");
    assert_eq!(add_months((2025, 12, 15), 1).unwrap(), "2026-01-15");
    assert!(add_months((9999, 12, 1), 1).is_err());
}

#[test]
fn annual_consolidation_sums_months_and_keeps_the_initial_flow_apart() {
    let mut flows = vec!["1000.10"; 12];
    flows.extend(["-200.005", "0.005", "50"]);
    let projection = schedule(wire(15, flows)).project().unwrap();
    assert_eq!(projection.years.len(), 2);
    let first = &projection.years[0];
    assert_eq!((first.year, first.first_month, first.last_month, first.complete), (1, 1, 12, true));
    assert_eq!(first.total.exact, "12001.2");
    let second = &projection.years[1];
    assert_eq!(
        (second.year, second.first_month, second.last_month, second.complete),
        (2, 13, 15, false)
    );
    assert_eq!(second.total.exact, "-150");
    assert_eq!(projection.totals.initial.exact, "-1500.005");
    assert_eq!(projection.totals.initial.display2, "-1500.01");
    assert_eq!(projection.totals.monthly.exact, "11851.2");
    assert_eq!(projection.totals.undiscounted.exact, "10351.195");
    assert_eq!(projection.totals.undiscounted.display2, "10351.20");
    assert_eq!(projection.periods[13].amount.display2, "-200.01");
    assert_eq!(projection.periods[14].amount.exact, "0.005");
}

#[test]
fn the_discount_rate_is_typed_and_on_the_same_regime() {
    let projection = schedule(wire(1, vec!["1"])).project().unwrap();
    let discount = projection.rates.discount.unwrap();
    assert_eq!((discount.value.as_str(), discount.nonpositive), ("0.01", false));
    assert_eq!(projection.pending_premises, vec!["discountRate"]);
    assert!(!projection.adoption_eligible);
    assert_eq!(projection.contract, contract());
    assert_eq!(projection.precision.arithmetic, decimal::contract());

    let mut nominal = wire(1, vec!["1"]);
    nominal["discountRate"]["regime"] = json!("nominal");
    assert!(schedule(nominal).project().is_err(), "regime da taxa diverge da base");

    let mut zero = wire(1, vec!["1"]);
    zero["discountRate"]["value"] = json!("0");
    assert!(schedule(zero.clone()).project().is_err(), "taxa zero sem fundamentação");
    zero["discountRate"]["nonpositiveJustification"] = declared();
    assert!(schedule(zero.clone()).project().unwrap().rates.discount.unwrap().nonpositive);
    zero["discountRate"]["value"] = json!("-1");
    assert!(schedule(zero).project().is_err(), "−100% ou menos");

    let mut misplaced = wire(1, vec!["1"]);
    misplaced["discountRate"]["nonpositiveJustification"] = declared();
    assert!(schedule(misplaced).project().is_err(), "fundamentação sem taxa não positiva");

    // A taxa de capitalização não é premissa do cronograma (R3): a da capitalização direta é da
    // R2 e a de saída pertence ao residual do DCF.
    let mut capitalization = wire(1, vec!["1"]);
    capitalization["capitalizationRate"] = json!({"value":"0.08","period":"annual",
        "regime":"real","source":declared()});
    assert!(serde_json::from_value::<Schedule>(capitalization).is_err());
}

#[test]
fn malformed_inputs_are_refused_instead_of_normalized() {
    for (path, value) in [
        ("horizonMonths", json!(0)),
        ("horizonMonths", json!(1201)),
        ("initialFlow", json!("1e3")),
        ("initialFlow", json!("1,5")),
    ] {
        let mut input = wire(1, vec!["1"]);
        input[path] = value;
        let refused = serde_json::from_value::<Schedule>(input).map(|s| s.project());
        assert!(!matches!(refused, Ok(Ok(_))), "{path}");
    }
    assert!(schedule(wire(2, vec!["1"])).project().is_err(), "um fluxo por mês");
    let mut float = wire(1, vec!["1"]);
    float["initialFlow"] = json!(1500.5);
    assert!(serde_json::from_value::<Schedule>(float).is_err(), "dinheiro em ponto flutuante");
    let mut currency = wire(1, vec!["1"]);
    currency["monetaryBasis"]["currency"] = json!("USD");
    assert!(serde_json::from_value::<Schedule>(currency).is_err());
    let mut unknown = wire(1, vec!["1"]);
    unknown["rate"] = json!("0.01");
    assert!(serde_json::from_value::<Schedule>(unknown).is_err());
    let mut date = wire(1, vec!["1"]);
    date["monetaryBasis"]["baseDate"] = json!("2026-02-30");
    assert!(schedule(date).project().is_err());
    let mut undated = wire(1, vec!["1"]);
    undated["flowsSource"] = json!({"state":"declared","statement":"Sem data."});
    assert!(schedule(undated).project().is_err(), "declarada exige data de apuração");
    let mut overflow = wire(2, vec!["79228162514264337593543950335", "1"]);
    overflow["initialFlow"] = json!("0");
    assert!(schedule(overflow).project().is_err(), "soma não representável recusa");
}

#[test]
fn rational_division_is_exact_when_terminating_and_explicitly_rounded_otherwise() {
    let quarter = divide(decimal::parse("1").unwrap(), decimal::parse("4").unwrap()).unwrap();
    assert!(quarter.exact);
    assert_eq!((quarter.value.to_string(), quarter.display.as_str()), ("0.25".into(), "0.25"));
    let third = divide(decimal::parse("1").unwrap(), decimal::parse("3").unwrap()).unwrap();
    assert!(!third.exact);
    assert_eq!(third.value.to_string(), "0.33333333");
    let two_thirds = divide(decimal::parse("-2").unwrap(), decimal::parse("3").unwrap()).unwrap();
    assert_eq!(
        (two_thirds.value.to_string(), two_thirds.display.as_str()),
        ("-0.66666667".into(), "-0.67")
    );
    // 57600 / 0.08 = 720000, exato; o display parte do racional original.
    let value = divide(decimal::parse("57600").unwrap(), decimal::parse("0.08").unwrap()).unwrap();
    assert_eq!(
        (value.value.to_string(), value.display.as_str(), value.exact),
        ("720000".into(), "720000.00", true)
    );
    // 0.0149999999 fica abaixo do meio centavo: o display não fabrica empate.
    let below =
        divide(decimal::parse("0.0149999999").unwrap(), decimal::parse("1").unwrap()).unwrap();
    assert_eq!(below.display, "0.01");
    assert!(divide(decimal::parse("1").unwrap(), rust_decimal_zero()).is_err());
    assert!(
        divide(decimal::parse("1").unwrap(), decimal::parse("300000000000").unwrap()).is_err(),
        "não zero não vira zero"
    );
    assert_eq!(divide(rust_decimal_zero(), decimal::parse("7").unwrap()).unwrap().display, "0.00");
}

/// Numerador com mais casas que o denominador: `rounded` corta potências de dez do quociente
/// inteiro e descarta o resto `n mod d`. Isso só é correto porque meia potência de dez é inteira:
/// `q mod 10^k + r/d ≥ 10^k/2` equivale a `q mod 10^k ≥ 10^k/2`. Os valores esperados vêm da
/// divisão longa à mão.
#[test]
fn rational_division_rounds_correctly_when_the_numerator_carries_more_places() {
    let three = decimal::parse("3").unwrap();
    let case = |numerator: &str| divide(decimal::parse(numerator).unwrap(), three).unwrap();
    // 0.3703703551 / 3 = 0.123456785033…: o corte vê exatamente 50 e sobe.
    let tie = case("0.3703703551");
    assert!(!tie.exact);
    assert_eq!((tie.value.to_string(), tie.display.as_str()), ("0.12345679".into(), "0.12"));
    // 0.3703703549 / 3 = 0.1234567849666…: o corte vê 49 e o resto 2/3 não leva ao meio.
    let below = case("0.3703703549");
    assert_eq!(below.value.to_string(), "0.12345678");
    // 1.2345678916 / 3 = 0.4115226305333…
    assert_eq!(case("1.2345678916").value.to_string(), "0.41152263");
    // O sinal não muda a magnitude: meio para longe do zero.
    let negative = case("-0.3703703551");
    assert_eq!(
        (negative.value.to_string(), negative.display.as_str()),
        ("-0.12345679".into(), "-0.12")
    );
    // Display com expoente negativo: 0.0149999999 / 3 = 0.00499999996…, abaixo do meio centavo.
    assert_eq!(case("0.0149999999").display, "0.00");
    assert_eq!(case("0.015").display, "0.01", "0.005 exato arredonda para longe do zero");
}

fn rust_decimal_zero() -> rust_decimal::Decimal {
    decimal::parse("0").unwrap()
}
