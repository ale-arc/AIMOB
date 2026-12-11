//! Guarantees of [`ReportRepo`](crate::ReportRepo), derived PDFs included. The checks need a
//! case, an execution and a decision, so they run against the whole [`AppraisalStore`].

use super::fixtures::{create, decision, execution, report, report_pdf};
use crate::AppraisalStore;
use uuid::Uuid;

/// The reports of a case, and the PDFs derived from a report, are listed most recent first.
pub fn reports_and_pdfs_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let decided = decision(&store, case.id, run, 14);
    let reports =
        [report(&store, case.id, decided, run, 16), report(&store, case.id, decided, run, 17)];
    let listed: Vec<Uuid> =
        store.list_reports(case.id).expect("laudos").iter().map(|r| r.id).collect();
    assert_eq!(listed, [reports[1], reports[0]]);

    let pdfs = [report_pdf(&store, reports[0], 18), report_pdf(&store, reports[0], 19)];
    let listed: Vec<Uuid> =
        store.list_report_pdfs(reports[0]).expect("PDFs").iter().map(|r| r.id).collect();
    assert_eq!(listed, [pdfs[1], pdfs[0]]);
}
