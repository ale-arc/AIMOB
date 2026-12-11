//! Guarantees of [`FactorSourceRepo`]: a source is append-only and refuses a stale version or a
//! use after its withdrawal.

use super::fixtures::{assert_conflict, source, source_version, withdrawal};
use crate::FactorSourceRepo;
use uuid::Uuid;

/// A factor source accepts only its next version, a single withdrawal, and no version after it.
pub fn stale_or_withdrawn_factor_source_is_refused<S: FactorSourceRepo>(make: &impl Fn() -> S) {
    let store = make();
    let id = source(&store, 1);

    store.append_factor_source_version(&source_version(id, 2)).expect("versão 2");
    assert_conflict(store.append_factor_source_version(&source_version(id, 2)), "versão repetida");
    assert_conflict(store.append_factor_source_version(&source_version(id, 4)), "versão pulada");

    store.append_factor_source_withdrawal(&withdrawal(id)).expect("retirada");
    assert_conflict(store.append_factor_source_withdrawal(&withdrawal(id)), "segunda retirada");
    assert!(
        store.append_factor_source_version(&source_version(id, 3)).is_err(),
        "versão nova de fonte retirada"
    );

    let record = store
        .factor_source(id)
        .expect("fonte")
        .expect("fonte gravada")
        .verify()
        .expect("selos da fonte conferem");
    assert_eq!(record.versions.iter().map(|v| v.version).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(record.withdrawals.len(), 1);
}

/// Factor sources are listed most recently created first.
pub fn factor_sources_are_listed_newest_first<S: FactorSourceRepo>(make: &impl Fn() -> S) {
    let store = make();
    let sources = [source(&store, 22), source(&store, 23)];
    let listed: Vec<Uuid> = store
        .list_factor_sources()
        .expect("fontes")
        .into_iter()
        .map(|raw| raw.verify().expect("selos da fonte conferem").id)
        .collect();
    assert_eq!(listed, [sources[1], sources[0]]);
}
