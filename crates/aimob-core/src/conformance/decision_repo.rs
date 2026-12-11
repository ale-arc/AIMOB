//! Guarantees of [`DecisionRepo`](crate::DecisionRepo). The checks need a case and an
//! execution, so they run against the whole [`AppraisalStore`].

use super::fixtures::{create, decision, execution};
use crate::AppraisalStore;
use uuid::Uuid;

/// The decisions of a case are listed most recent first.
pub fn decisions_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let decisions = [decision(&store, case.id, run, 14), decision(&store, case.id, run, 15)];
    let listed: Vec<Uuid> = store
        .list_decisions(case.id)
        .expect("decisões")
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").id)
        .collect();
    assert_eq!(listed, [decisions[1], decisions[0]]);
}
