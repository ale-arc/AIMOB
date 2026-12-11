//! Guarantees of [`ReportRepo`](crate::ReportRepo), derived PDFs included. The checks need a
//! case, an execution and a decision, so they run against the whole [`AppraisalStore`].

use super::fixtures::{create, decision, digest, execution, report, report_pdf, report_pdf_with};
use crate::{
    AppraisalStore,
    report_pdf::{PdfaEvidence, PdfaFlavour, PdfaResult, ValidatorInfo, ValidatorKind},
};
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

/// The PDF/A evidence of a PDF (#48) is read back exactly as recorded, in every result.
pub fn pdfa_evidence_round_trips<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let case = create(&store, "Caso", 1);
    let run = execution(&store, &case, 2);
    let decided = decision(&store, case.id, run, 14);
    let laudo = report(&store, case.id, decided, run, 16);
    let validator = ValidatorInfo::new(ValidatorKind::VeraPdf, "1.26.2");
    let evidence = |seed: &str, compliant| {
        let report = PdfaEvidence::report_artifact(digest(seed), seed.len());
        PdfaEvidence::validated(PdfaFlavour::Pdfa2b, validator.clone(), compliant, report)
    };

    let stored = [
        report_pdf_with(&store, laudo, 18, None),
        report_pdf_with(&store, laudo, 19, Some(evidence("conforme", true))),
        report_pdf_with(&store, laudo, 20, Some(evidence("reprovado", false))),
        report_pdf_with(&store, laudo, 21, Some(PdfaEvidence::not_validated(PdfaFlavour::Pdfa1b))),
    ];

    for pdf in &stored {
        assert_eq!(&store.get_report_pdf(pdf.id).expect("PDF"), pdf);
    }
    let listed = store.list_report_pdfs(laudo).expect("PDFs");
    assert_eq!(listed.iter().rev().cloned().collect::<Vec<_>>(), stored);
    assert_eq!(listed[1].pdfa.as_ref().map(|e| e.result), Some(PdfaResult::Reprovado));
}
