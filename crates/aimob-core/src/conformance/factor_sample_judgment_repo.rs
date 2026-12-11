//! Guarantees of [`FactorSampleJudgmentRepo`]: the F4 commit is atomic and its receipt is
//! idempotent by key. The checks need cases, so they run against the whole [`AppraisalStore`].

use super::fixtures::{Judgment, assert_conflict, create, digest, stored};
use crate::AppraisalStore;
use uuid::Uuid;

/// `commit_factor_sample_judgments` writes the revision, the receipt and its acts together, or
/// nothing at all when any of them fails.
pub fn factor_sample_commit_is_atomic<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let created = create(&store, "Caso", 1);

    let mut broken = Judgment::new(&created, "falha");
    // The second act repeats the first one's identity: the write fails after the revision and
    // the receipt were already issued.
    broken.acts[1].id = broken.acts[0].id;
    assert!(broken.commit(&store).is_err(), "ato repetido deveria falhar");

    let current = stored(store.get_appraisal(created.id)).expect("caso");
    assert_eq!(current.revision, 1, "a falha deixou revisão");
    assert_eq!(current.document_hash, created.document_hash);
    assert_eq!(store.list_revisions(created.id).expect("histórico").len(), 1);
    assert_eq!(store.factor_sample_receipt_by_key(created.id, "falha").expect("chave"), None);
    assert!(store.factor_sample_facts(created.id, true).expect("recibos").is_empty());
    assert!(store.factor_sample_facts(created.id, false).expect("atos").is_empty());

    let judgment = Judgment::new(&created, "inteiro");
    let committed = judgment.commit(&store).expect("juízo inteiro");
    assert_eq!(committed.revision, 2);
    assert_eq!(committed.document_hash, judgment.hash);
    let receipt = store
        .factor_sample_fact(created.id, judgment.receipt.id, true)
        .expect("recibo")
        .expect("recibo gravado")
        .verify()
        .expect("o adapter devolve o que gravou");
    assert_eq!(receipt.hash, judgment.receipt.hash);
    let acts = store.factor_sample_facts(created.id, false).expect("atos");
    let ids: Vec<Uuid> = acts
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").id)
        .collect();
    assert_eq!(ids, judgment.acts.iter().map(|act| act.id).collect::<Vec<_>>(), "ordem dos atos");
    assert!(
        store.factor_sample_fact(created.id, judgment.acts[0].id, true).expect("ato").is_none(),
        "ato não é recibo"
    );
}

/// The receipt of an idempotency key is found by it, and the key is not reused in the case.
pub fn factor_sample_receipt_is_idempotent_by_key<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let created = create(&store, "Caso", 1);
    let other = create(&store, "Outro caso", 2);

    let first = Judgment::new(&created, "chave");
    let committed = first.commit(&store).expect("primeiro juízo");
    assert_eq!(
        store.factor_sample_receipt_by_key(created.id, "chave").expect("chave"),
        Some((first.receipt.id, first.command_hash.clone()))
    );
    assert_eq!(store.factor_sample_receipt_by_key(other.id, "chave").expect("outro caso"), None);

    let mut replay = Judgment::new(&committed, "chave");
    replay.command_hash = digest("outro comando");
    assert_conflict(replay.commit(&store), "chave repetida no caso");
    assert_eq!(stored(store.get_appraisal(created.id)).expect("caso").revision, 2);
    assert_eq!(store.factor_sample_facts(created.id, true).expect("recibos").len(), 1);

    Judgment::new(&other, "chave").commit(&store).expect("a mesma chave vale em outro caso");
}
