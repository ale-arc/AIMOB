//! Guarantees of [`FramingReviewRepo`](crate::FramingReviewRepo). The checks need a case and an
//! execution, so they run against the whole [`AppraisalStore`].

use super::fixtures::{create, execution, framing_review};
use crate::AppraisalStore;
use uuid::Uuid;

/// The framing reviews of a case are listed most recent first.
pub fn framing_reviews_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let reviews =
        [framing_review(&store, case.id, run, 12), framing_review(&store, case.id, run, 13)];
    let listed: Vec<Uuid> = store
        .list_framing_reviews(case.id)
        .expect("enquadramentos")
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").id)
        .collect();
    assert_eq!(listed, [reviews[1], reviews[0]]);
}
