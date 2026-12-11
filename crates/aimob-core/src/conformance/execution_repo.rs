//! Guarantees of [`ExecutionRepo`](crate::ExecutionRepo). The checks need a case, so they run
//! against the whole [`AppraisalStore`].

use super::fixtures::{create, execution};
use crate::AppraisalStore;
use uuid::Uuid;

/// The executions of a case are listed most recent first.
pub fn executions_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let runs = [execution(&store, &case, 10), execution(&store, &case, 11)];
    let listed: Vec<Uuid> = store
        .list_executions(case.id)
        .expect("execuções")
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").id)
        .collect();
    assert_eq!(listed, [runs[1], runs[0]]);
}
