use aimob_engine::linear::least_squares::{self, Failure};
use serde_json::Value;
fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../test/fixtures/numerical-stability-v1.json"))
        .unwrap()
}
#[test]
fn shared_qr_recovers_closed_coefficients_residuals_and_original_units() {
    for case in fixture()["cases"].as_array().unwrap() {
        if case["expected"]["kind"] != "fit" {
            continue;
        }
        let rows = case["rows"].as_array().unwrap();
        let keys = case["variables"].as_array().unwrap();
        let columns: Vec<_> = keys
            .iter()
            .map(|key| {
                rows.iter().map(|row| row[key.as_str().unwrap()].as_f64().unwrap()).collect()
            })
            .collect();
        let y: Vec<_> = rows.iter().map(|row| row["y"].as_f64().unwrap()).collect();
        let fit = least_squares::fit(&columns, &y).unwrap();
        let names: Vec<_> = std::iter::once("intercept")
            .chain(keys.iter().map(|key| key.as_str().unwrap()))
            .collect();
        for (i, name) in names.iter().enumerate() {
            let expected = case["expected"]["coefficients"][name].as_f64().unwrap();
            assert!(
                (fit.coefficients[i] - expected).abs() <= expected.abs().max(1e-300) * 1e-6,
                "{} {name}: {} vs {expected}",
                case["id"],
                fit.coefficients[i]
            );
        }
        let expected_sse = case["expected"]["sse"].as_f64().unwrap();
        let tolerance =
            if expected_sse == 0. { 1e-20 * fit.tss } else { expected_sse.abs() * 1e-6 };
        assert!((fit.sse - expected_sse).abs() <= tolerance, "{} SSE {}", case["id"], fit.sse);
        assert_eq!(fit.has_residual_variance, case["expected"]["sse"] != 0.);
        assert!((fit.leverage.iter().sum::<f64>() - names.len() as f64).abs() < 1e-8);
        for (i, row) in rows.iter().enumerate() {
            let point: Vec<_> =
                keys.iter().map(|key| row[key.as_str().unwrap()].as_f64().unwrap()).collect();
            let (estimate, variance) = fit.project(&point).unwrap();
            assert!((estimate - fit.fitted[i]).abs() < 1e-8);
            assert!((variance - fit.leverage[i]).abs() < 1e-8, "{} variance/leverage", case["id"]);
        }
    }
}
#[test]
fn singularity_conditioning_and_physical_overflow_are_distinct_refusals() {
    for case in fixture()["cases"].as_array().unwrap() {
        if case["expected"]["kind"] != "refused" {
            continue;
        }
        let rows = case["rows"].as_array().unwrap();
        let keys = case["variables"].as_array().unwrap();
        let columns: Vec<_> = keys
            .iter()
            .map(|key| {
                rows.iter().map(|row| row[key.as_str().unwrap()].as_f64().unwrap()).collect()
            })
            .collect();
        let y: Vec<_> = rows.iter().map(|row| row["y"].as_f64().unwrap()).collect();
        let error = least_squares::fit(&columns, &y).err().unwrap();
        let expected = case["expected"]["reason"].as_str().unwrap();
        assert_eq!(error.code(), expected, "{}: {error}", case["id"]);
    }
    assert_eq!(least_squares::fit(&[vec![1.; 5]], &[1., 2., 3., 4.]).err(), Some(Failure::Shape));
}
