use aimob_engine::financial::decimal::{add, money2, mul, parse, sub};

#[test]
fn plain_decimal_inputs_preserve_value_without_quantizing_excess_precision() {
    assert_eq!(parse("0.005").unwrap().to_string(), "0.005");
    assert_eq!(parse("-12.3400").unwrap().to_string(), "-12.34");
    assert_eq!(
        parse("0.0000000000000000000000000001").unwrap().to_string(),
        "0.0000000000000000000000000001"
    );
    let maximum = "79228162514264337593543950335";
    assert_eq!(parse(&format!("{maximum}.00")).unwrap().to_string(), maximum);
    for invalid in [
        "",
        "+1",
        "01",
        ".5",
        "1.",
        "1e2",
        "1,25",
        " 1",
        "NaN",
        "79228162514264337593543950336",
        "0.00000000000000000000000000001",
        "1.00000000000000000000000000000",
    ] {
        assert!(parse(invalid).is_err(), "must refuse {invalid:?}");
    }
    if let Ok(path) = std::env::var("AIMOB_R1_DECIMAL_CAPTURE") {
        let valid: Vec<_> = ["100.00", "-0.00", "0.005", "-12.3400", "9000000000000000.005", "79228162514264337593543950335.00", "0.0000000000000000000000000001"]
            .into_iter()
            .map(|original| {
                let value = parse(original).unwrap();
                serde_json::json!({"original":original,"normalized":value.to_string(),"display2":money2(value).unwrap()})
            })
            .collect();
        let capture = serde_json::json!({"contract":aimob_engine::financial::decimal::contract(),"purpose":"public-helper-transport-conformance","isNumericalOracle":false,"qualificationEstablished":false,"valid":valid});
        std::fs::write(path, serde_json::to_string_pretty(&capture).unwrap()).unwrap();
    }
}

#[test]
fn terminating_operations_keep_subcent_reconciliation_and_large_money_exact() {
    let half_cent = parse("0.005").unwrap();
    let total = add(half_cent, half_cent).unwrap();
    assert_eq!(total.to_string(), "0.01");
    assert_eq!(money2(half_cent).unwrap(), "0.01");
    assert_eq!(money2(total).unwrap(), "0.01");
    assert_eq!(sub(parse("100.01").unwrap(), parse("100").unwrap()).unwrap().to_string(), "0.01");
    assert_eq!(
        mul(parse("9000000000000000.005").unwrap(), parse("2").unwrap()).unwrap().to_string(),
        "18000000000000000.01"
    );
}

#[test]
fn multiplication_cancels_decimal_factors_before_deciding_representability() {
    let smallest = parse("0.0000000000000000000000000005").unwrap();
    assert_eq!(
        mul(smallest, parse("0.2").unwrap()).unwrap().to_string(),
        "0.0000000000000000000000000001"
    );
    let maximum = parse("79228162514264337593543950335").unwrap();
    assert_eq!(
        mul(maximum, parse("0.2").unwrap()).unwrap().to_string(),
        "15845632502852867518708790067"
    );
    assert_eq!(money2(maximum).unwrap(), "79228162514264337593543950335.00");
}

#[test]
fn unrepresentable_exact_results_are_refused_instead_of_rounded_or_zeroed() {
    let smallest = parse("0.0000000000000000000000000001").unwrap();
    assert!(mul(smallest, smallest).is_err());
    assert!(add(parse("79228162514264337593543950335").unwrap(), smallest).is_err());
    assert!(mul(parse("79228162514264337593543950335").unwrap(), parse("2").unwrap()).is_err());
    assert_eq!(mul(smallest, parse("0").unwrap()).unwrap().to_string(), "0");
    assert_eq!(add(smallest, -smallest).unwrap().to_string(), "0");
    assert_eq!(money2(parse("-0.005").unwrap()).unwrap(), "-0.01");
}
