//! The homogenization protocol (F2, #707) cites the sealed profile it was written against; these
//! tests keep its identity and its Table 3 item 4 limits tied to that official profile, so a
//! protocol constant never diverges silently from the profile (ADR 0001, ADR 0028, #732).
use aimob_engine::{factors::homogenization, normative};
use rust_decimal::Decimal;
use serde_json::Value;

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../protocols/urban-factor-homogenization/1.0.1.json"))
        .unwrap()
}

fn decimal(value: &Value) -> Decimal {
    match value {
        Value::String(text) => Decimal::from_str_exact(text).unwrap(),
        Value::Number(number) => Decimal::from_str_exact(&number.to_string()).unwrap(),
        other => panic!("limite não numérico: {other}"),
    }
}

fn same_interval(protocol: &Value, profile: &Value) {
    assert_eq!(decimal(&protocol["lower"]), decimal(&profile["lower"]));
    assert_eq!(decimal(&protocol["upper"]), decimal(&profile["upper"]));
}

#[test]
fn the_cited_profile_is_the_official_sealed_one() {
    let cited = &protocol()["normativeProfile"];
    let version = cited["profileVersion"].as_str().unwrap();
    let document = normative::official_document(version).expect("perfil oficial embarcado");
    normative::verify_document(&document).expect("selo do perfil");
    assert_eq!(cited["profileHash"], document["profileHash"]);
    assert_eq!(cited["profileId"], document["profileId"]);
    assert_eq!(homogenization::contract().version, "1.0.1");
}

#[test]
fn adjustment_intervals_are_those_of_table_3_item_4_of_the_cited_profile() {
    let protocol = protocol();
    let version = protocol["normativeProfile"]["profileVersion"].as_str().unwrap();
    let profile = normative::official_document(version).unwrap();
    let table3 = &profile["rules"]["factorTreatment"]["foundation"]["table3"];
    let limits = &protocol["rules"]["adjustmentIntervals"];
    assert_eq!(limits["referenceId"], table3["referenceId"]);
    let item = table3["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == limits["itemId"])
        .expect("item da Tabela 3");
    assert_eq!(item["key"], "adjustment_interval");
    for grade in ["III", "II", "I"] {
        same_interval(&limits[grade], &item["intervals"][grade]);
    }
    let small = &item["smallSampleOverride"];
    assert_eq!(limits["smallSample"]["maximumCountExclusive"], small["maximumSampleSizeExclusive"]);
    same_interval(&limits["smallSample"], &small["interval"]);
}
