//! Conformance suites of the persistence ports (#809).
//!
//! Every adapter of [`AppraisalStore`](crate::AppraisalStore) or [`BlobStore`](crate::BlobStore)
//! must pass the suite of its port: these are the guarantees the domain depends on, written once
//! against the trait. The SQLite and local filesystem adapters run them in
//! `tests/port_conformance.rs`; a new adapter (PostgreSQL, object storage) enables the
//! `conformance` feature in its dev-dependencies and invokes the macros with its own factory:
//!
//! ```ignore
//! aimob_core::appraisal_store_conformance!(|| PgStore::connect_to_empty_schema());
//! aimob_core::blob_store_conformance!(|| S3BlobFixture::new_bucket());
//! ```
//!
//! Each macro expands to one `#[test]` per guarantee, so a failure names the broken guarantee.
//! The functions behind them are public too, for an adapter that needs its own test harness.

pub mod appraisal_case_repo;
pub mod blob_store;
pub mod decision_repo;
pub mod execution_repo;
pub mod factor_document_repo;
pub mod factor_sample_judgment_repo;
pub mod factor_source_repo;
mod fixtures;
pub mod framing_review_repo;
pub mod report_repo;

/// Expands to one `#[test]` per guarantee of [`AppraisalStore`](crate::AppraisalStore): those of
/// each owner repository it composes, one module per repository.
///
/// `$make` is an expression of type `impl Fn() -> S` returning an empty store on every call.
#[macro_export]
macro_rules! appraisal_store_conformance {
    ($make:expr) => {
        $crate::__conformance_tests!(
            appraisal_case_repo,
            $make,
            [
                stale_revision_is_a_conflict_and_writes_nothing,
                appraisals_and_revisions_are_listed_newest_first,
                delete_removes_exactly_the_announced_impact,
            ]
        );
        $crate::__conformance_tests!(execution_repo, $make, [executions_are_listed_newest_first]);
        $crate::__conformance_tests!(
            framing_review_repo,
            $make,
            [framing_reviews_are_listed_newest_first]
        );
        $crate::__conformance_tests!(
            decision_repo,
            $make,
            [
                decisions_are_listed_newest_first,
                decisions_of_a_category_are_the_listed_ones_that_declare_it,
                decisions_of_a_category_come_from_the_listed_window,
            ]
        );
        $crate::__conformance_tests!(
            report_repo,
            $make,
            [reports_and_pdfs_are_listed_newest_first]
        );
        $crate::__conformance_tests!(
            factor_source_repo,
            $make,
            [stale_or_withdrawn_factor_source_is_refused, factor_sources_are_listed_newest_first,]
        );
        $crate::__conformance_tests!(
            factor_sample_judgment_repo,
            $make,
            [factor_sample_commit_is_atomic, factor_sample_receipt_is_idempotent_by_key,]
        );
        $crate::__conformance_tests!(
            factor_document_repo,
            $make,
            [factor_document_is_idempotent_by_key, factor_documents_are_listed_newest_first,]
        );
    };
}

/// Expands to one `#[test]` per guarantee of [`BlobStore`](crate::BlobStore).
///
/// `$make` is an expression of type `impl Fn() -> F`, where `F` implements
/// [`BlobFixture`](crate::conformance::blob_store::BlobFixture) over an empty store.
#[macro_export]
macro_rules! blob_store_conformance {
    ($make:expr) => {
        $crate::__conformance_tests!(
            blob_store,
            $make,
            [
                put_addresses_by_sha256_and_round_trips,
                put_is_idempotent,
                get_refuses_tampered_or_resized_bytes,
                get_of_an_absent_blob_is_not_found,
                put_refuses_empty_bytes_and_unknown_extensions,
                remove_of_an_absent_blob_is_not_an_error,
            ]
        );
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __conformance_tests {
    ($suite:ident, $make:expr, [$($check:ident),* $(,)?]) => {
        $(
            #[test]
            fn $check() {
                $crate::conformance::$suite::$check(&$make);
            }
        )*
    };
}
