//! Guarantees of [`DecisionRepo`](crate::DecisionRepo). The checks need a case and an
//! execution, so they run against the whole [`AppraisalStore`].

use super::fixtures::{assert_not_found, create, decision, decision_of_category, execution};
use crate::{AppraisalStore, Result, sealed_read::RawDecision};
use uuid::Uuid;

/// The decisions of a case are listed most recent first.
pub fn decisions_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let decisions = [decision(&store, case.id, run, 14), decision(&store, case.id, run, 15)];
    assert_eq!(ids(store.list_decisions(case.id)), [decisions[1], decisions[0]]);
}

/// The selection by category returns, most recent first, the decisions of the case that declare
/// it, and leaves out those of another category, of none and of another case.
pub fn decisions_of_a_category_are_the_listed_ones_that_declare_it<S: AppraisalStore>(
    make: &impl Fn() -> S,
) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let older = decision_of_category(&store, case.id, run, 14, Some("total"));
    let newer = decision_of_category(&store, case.id, run, 15, Some("total"));
    let unit = decision_of_category(&store, case.id, run, 16, Some("unit"));
    decision_of_category(&store, case.id, run, 17, None);
    decision(&store, case.id, run, 18);
    let other = create(&store, "Outro caso", 3);
    let other_run = execution(&store, &other, 4);
    decision_of_category(&store, other.id, other_run, 19, Some("total"));

    assert_eq!(ids(store.list_decisions_of_category(case.id, "total")), [newer, older]);
    assert_eq!(ids(store.list_decisions_of_category(case.id, "unit")), [unit]);
    assert!(ids(store.list_decisions_of_category(case.id, "outra")).is_empty());
    assert_not_found(store.list_decisions_of_category(Uuid::new_v4(), "total"), "caso ausente");
}

/// When the listing stops before the oldest decisions, the selection stops at the same one.
/// The 120 decisions exceed the 100 the SQLite listing returns; an adapter may list them all.
pub fn decisions_of_a_category_come_from_the_listed_window<S: AppraisalStore>(
    make: &impl Fn() -> S,
) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let mut lands = Vec::new();
    for created in 0..120 {
        let land = created % 10 == 0;
        let category = if land { "total" } else { "unit" };
        let id = decision_of_category(&store, case.id, run, created, Some(category));
        if land {
            lands.push(id);
        }
    }
    let mut expected = ids(store.list_decisions(case.id));
    expected.retain(|id| lands.contains(id));
    assert_eq!(ids(store.list_decisions_of_category(case.id, "total")), expected);
}

fn ids(listed: Result<Vec<RawDecision>>) -> Vec<Uuid> {
    listed
        .expect("decisões")
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").id)
        .collect()
}
