//! Guarantees of [`AppraisalCaseRepo`](crate::AppraisalCaseRepo): optimistic concurrency on the
//! revision, newest-first listings, and a cascaded deletion equal to the announced impact. The
//! deletion check seeds every kind of record of a case, so it runs against the whole
//! [`AppraisalStore`].

use super::fixtures::{
    Judgment, assert_conflict, assert_not_found, create, decision, execution, factor_document,
    framing_review, report, report_pdf, stored, update,
};
use crate::{AppraisalStore, sealed_read::RawAppraisal};
use uuid::Uuid;

/// `update_appraisal` with a revision other than the current one is a conflict and leaves the
/// appraisal and its history exactly as they were.
pub fn stale_revision_is_a_conflict_and_writes_nothing<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let created = create(&store, "Caso", 1);
    let updated = update(&store, created.id, 1, "Caso revisto", 2).expect("revisão 2");
    assert_eq!(updated.revision, 2);

    assert_conflict(update(&store, created.id, 1, "Concorrente", 3), "revisão velha");
    assert_conflict(update(&store, created.id, 3, "Futura", 3), "revisão adiante da atual");
    assert_not_found(update(&store, Uuid::new_v4(), 1, "Inexistente", 3), "caso inexistente");

    let current = stored(store.get_appraisal(created.id)).expect("caso");
    assert_eq!(current.revision, 2);
    assert_eq!(current.document_hash, updated.document_hash);
    assert_eq!(current.document.title, "Caso revisto");
    assert_eq!(store.list_revisions(created.id).expect("histórico").len(), 2);
}

/// Cases are listed by their last update, and the revisions of a case newest first.
pub fn appraisals_and_revisions_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let older = create(&store, "Mais antigo", 1);
    let newer = create(&store, "Mais novo", 2);
    let ids = |list: Vec<RawAppraisal>| {
        list.into_iter().map(|a| stored(Ok(a)).expect("caso").id).collect::<Vec<_>>()
    };
    assert_eq!(ids(store.list_appraisals().expect("casos")), [newer.id, older.id]);
    let older = update(&store, older.id, 1, "Mais antigo, revisto", 3).expect("revisão");
    assert_eq!(
        ids(store.list_appraisals().expect("casos")),
        [older.id, newer.id],
        "a lista segue a última atualização"
    );
    let revisions: Vec<i32> = store
        .list_revisions(older.id)
        .expect("histórico")
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").revision)
        .collect();
    assert_eq!(revisions, [2, 1]);
}

/// Records of one case, enough to give every counter of the deletion impact a value.
struct Seeded {
    appraisal: Uuid,
    executions: Vec<Uuid>,
    reviews: Vec<Uuid>,
    decisions: Vec<Uuid>,
    reports: Vec<Uuid>,
    pdfs: Vec<Uuid>,
    memory: Uuid,
}

fn seed<S: AppraisalStore>(store: &S, title: &str, offset: u32) -> Seeded {
    let created = create(store, title, offset);
    let revised =
        update(store, created.id, 1, &format!("{title}, revisto"), offset + 1).expect("revisão");
    let execution = execution(store, &revised, offset + 2);
    let review = framing_review(store, created.id, execution, offset + 3);
    let decision = decision(store, created.id, execution, offset + 4);
    let report = report(store, created.id, decision, execution, offset + 5);
    let pdfs = vec![report_pdf(store, report, offset + 6), report_pdf(store, report, offset + 7)];
    let memory = factor_document(created.id, execution, title, offset + 8);
    store.insert_factor_document(&memory).expect("memória");
    Judgment::new(&revised, title).commit(store).expect("juízo amostral");
    Seeded {
        appraisal: created.id,
        executions: vec![execution],
        reviews: vec![review],
        decisions: vec![decision],
        reports: vec![report],
        pdfs,
        memory: memory.id,
    }
}

/// `appraisal_deletion_impact` counts exactly what `delete_appraisal` removes, and deleting one
/// case leaves every other case untouched.
pub fn delete_removes_exactly_the_announced_impact<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let doomed = seed(&store, "Excluído", 1);
    let kept = seed(&store, "Mantido", 20);

    let impact = store.appraisal_deletion_impact(doomed.appraisal).expect("impacto");
    // Two revisions from the seed, plus the one the sample judgment committed.
    assert_eq!(impact.revisions, 3);
    assert_eq!(impact.executions, doomed.executions.len());
    assert_eq!(impact.framing_reviews, doomed.reviews.len());
    assert_eq!(impact.decisions, doomed.decisions.len());
    assert_eq!(impact.reports, doomed.reports.len());
    assert_eq!(impact.report_pdfs, doomed.pdfs.len());
    assert_not_found(
        store.appraisal_deletion_impact(Uuid::new_v4()),
        "impacto de caso inexistente",
    );

    store.delete_appraisal(doomed.appraisal).expect("excluir");

    assert_not_found(store.get_appraisal(doomed.appraisal), "caso excluído");
    assert_not_found(store.list_revisions(doomed.appraisal), "histórico do caso excluído");
    assert_not_found(store.appraisal_deletion_impact(doomed.appraisal), "impacto do caso excluído");
    assert_not_found(store.delete_appraisal(doomed.appraisal), "segunda exclusão");
    for id in &doomed.executions {
        assert_not_found(store.get_execution(*id), "execução do caso excluído");
    }
    for id in &doomed.reviews {
        assert_not_found(store.get_framing_review(*id), "enquadramento do caso excluído");
    }
    for id in &doomed.decisions {
        assert_not_found(store.get_decision(*id), "decisão do caso excluído");
    }
    for id in &doomed.reports {
        assert_not_found(store.get_report(*id), "laudo do caso excluído");
    }
    for id in &doomed.pdfs {
        assert_not_found(store.get_report_pdf(*id), "PDF do caso excluído");
    }
    assert_not_found(store.get_factor_document(doomed.memory), "memória do caso excluído");
    assert!(store.factor_sample_facts(doomed.appraisal, true).expect("recibos").is_empty());
    assert!(store.factor_sample_facts(doomed.appraisal, false).expect("atos").is_empty());

    let untouched = store.appraisal_deletion_impact(kept.appraisal).expect("impacto do outro caso");
    assert_eq!((untouched.revisions, untouched.executions, untouched.framing_reviews), (3, 1, 1));
    assert_eq!((untouched.decisions, untouched.reports, untouched.report_pdfs), (1, 1, 2));
    store.get_factor_document(kept.memory).expect("memória do outro caso").verify().expect("selo");
    assert_eq!(store.factor_sample_facts(kept.appraisal, false).expect("atos").len(), 2);
}
