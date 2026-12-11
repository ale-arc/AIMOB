//! Observed model search (#810): progress before each candidate and cooperative cancellation.

use aimob_engine::{
    EngineError,
    linear::model_search::SearchProgress,
    methods::{Command, Method},
};
use std::{cell::RefCell, ops::ControlFlow};

fn reference_search(budget: usize) -> serde_json::Value {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../test/fixtures/amostra-referencia-30.json"))
            .unwrap();
    serde_json::json!({"rows":fixture["sample"].as_array().unwrap().iter().filter(|row|row["excluded"]!=true).map(|row|row["values"].clone()).collect::<Vec<_>>(),
        "dependent_variable":"valor_total","candidate_variables":["area","topografia","localizacao"],"transforms":["identity","log","inverse","sqrt"],
        "maximum_variables":3,"budget":budget,"result_limit":10})
}

fn multi_scale_search(budget: usize) -> serde_json::Value {
    let mut input = reference_search(budget);
    input["dependent_transformations"] = serde_json::json!(["identity", "log"]);
    input
}

#[test]
fn stopping_at_candidate_k_returns_cancelled_without_any_result() {
    let seen = RefCell::new(Vec::new());
    let observer = |progress: SearchProgress| {
        seen.borrow_mut().push(progress);
        if progress.evaluated == 7 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    };
    let outcome = Command::decode(Method::ModelSearch, reference_search(100))
        .unwrap()
        .execute_observed(&observer);

    assert!(matches!(outcome, Err(EngineError::Cancelled)), "{outcome:?}");
    let seen = seen.into_inner();
    let evaluated: Vec<usize> = seen.iter().map(|p| p.evaluated).collect();
    assert_eq!(evaluated, (0..=7).collect::<Vec<_>>());
    assert!(seen.iter().all(|p| p.planned == 100));
}

#[test]
fn stopping_before_the_first_candidate_cancels_too() {
    let outcome = Command::decode(Method::ModelSearch, reference_search(100))
        .unwrap()
        .execute_observed(&|_| ControlFlow::Break(()));
    assert!(matches!(outcome, Err(EngineError::Cancelled)));
}

#[test]
fn progress_is_monotonic_and_ends_at_the_evaluated_count() {
    for (input, planned) in [
        (reference_search(100), 100),
        (reference_search(10_000), 124),
        (multi_scale_search(101), 101),
        (multi_scale_search(10_000), 248),
    ] {
        let seen = RefCell::new(Vec::new());
        let observer = |progress: SearchProgress| {
            seen.borrow_mut().push(progress);
            ControlFlow::Continue(())
        };
        let wire = Command::decode(Method::ModelSearch, input)
            .unwrap()
            .execute_observed(&observer)
            .unwrap()
            .into_wire();
        let seen = seen.into_inner();
        assert!(seen.windows(2).all(|pair| pair[1].evaluated == pair[0].evaluated + 1));
        assert!(seen.iter().all(|p| p.planned == planned));
        let last = seen.last().unwrap();
        assert_eq!(last.evaluated, planned);
        assert_eq!(wire["evaluated_candidates"], planned);
    }
}

#[test]
fn an_observer_that_never_stops_leaves_the_result_byte_for_byte_unchanged() {
    for input in [reference_search(100), multi_scale_search(60)] {
        let plain = Command::decode(Method::ModelSearch, input.clone()).unwrap().execute().unwrap();
        let observed = Command::decode(Method::ModelSearch, input)
            .unwrap()
            .execute_observed(&|_| ControlFlow::Continue(()))
            .unwrap();
        assert_eq!(plain.hash().unwrap(), observed.hash().unwrap());
        assert_eq!(
            serde_json::to_string(&plain.into_wire()).unwrap(),
            serde_json::to_string(&observed.into_wire()).unwrap()
        );
    }
}
