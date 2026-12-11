//! Guarantees of [`FactorDocumentRepo`]: a factor evidence memory is idempotent by key. The
//! checks need a case and an execution, so they run against the whole [`AppraisalStore`].

use super::fixtures::{assert_conflict, create, execution, factor_document};
use crate::AppraisalStore;
use uuid::Uuid;

/// A factor evidence memory is found by its idempotency key, and the key is not reused.
pub fn factor_document_is_idempotent_by_key<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let created = create(&store, "Caso", 1);
    let execution = execution(&store, &created, 2);
    let document = factor_document(created.id, execution, "memória", 3);

    assert!(store.factor_document_by_key(created.id, "memória").expect("chave").is_none());
    store.insert_factor_document(&document).expect("memória");
    let found = store
        .factor_document_by_key(created.id, "memória")
        .expect("chave")
        .expect("achada")
        .verify()
        .expect("o adapter devolve o que gravou");
    assert_eq!(found.id, document.id);
    assert_eq!(found.command_hash, document.command_hash);
    assert_eq!(found.assembly, document.assembly);
    assert_eq!(found.artifact, document.artifact);

    let duplicate = factor_document(created.id, execution, "memória", 4);
    assert_conflict(store.insert_factor_document(&duplicate), "chave de memória repetida");
    assert_eq!(store.list_factor_documents(created.id).expect("memórias").len(), 1);
}

/// The factor evidence memories of a case are listed most recent first.
pub fn factor_documents_are_listed_newest_first<S: AppraisalStore>(make: &impl Fn() -> S) {
    let store = make();
    let created = create(&store, "Caso", 1);
    let first = execution(&store, &created, 2);
    let memories =
        [factor_document(created.id, first, "a", 20), factor_document(created.id, first, "b", 21)];
    for memory in &memories {
        store.insert_factor_document(memory).expect("memória");
    }
    let listed: Vec<Uuid> = store
        .list_factor_documents(created.id)
        .expect("memórias")
        .into_iter()
        .map(|raw| raw.verify().expect("o adapter devolve o que gravou").id)
        .collect();
    assert_eq!(listed, [memories[1].id, memories[0].id]);
}
