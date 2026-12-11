use crate::models::{ExecutionMethod, ExecutionStatus};
use crate::{
    CoreError, LocalFsBlobStore, Result, SqliteStore, adoption,
    backup::{self, BackupExportSummary, BackupRestoreSummary},
    conclusion,
    decisions::{self, VerifiedDecision},
    diagnostics::{self, DiagnosticExportSummary, DiagnosticInput},
    domain::{Document, justification},
    dossier::{self, EvidenceReference},
    factor_sources::{self, CreateSource, NewVersion, SourceRecord, Withdrawal},
    framing,
    import_mappings::{self, MappingProfile},
    model_behavior,
    models::{
        Appraisal, AppraisalDeletionImpact, AppraisalHistoryItem, AppraisalListItem,
        AppraisalRevision, AttachEvidenceInput, Decision, Execution, FramingReview,
        FrozenCalculation, LocalProfile, LocalProfileInput, NewExecutionRecord, Report,
    },
    ports::{AppraisalStore, BlobStore},
    report_requirements::{Readiness, ReportModality},
    reports,
    sample_import::{self, Decision as ImportDecision, ImportInput, Preview},
    sealed_read::RawFactorSource,
    variables,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, btree_map::Entry};
use std::path::Path;
use uuid::Uuid;

/// Engine version identifier recorded on persisted local executions.
pub const ENGINE_VERSION: &str = concat!("aimob-engine:", env!("CARGO_PKG_VERSION"));

mod appraisals;
mod executions;
mod judgments;
mod maintenance;
mod profile;
mod reporting;
mod sample_imports;
mod sources;

/// Offline application service orchestrating domain validation, hashes, persistence, and blobs.
pub struct AppraisalService<S, B> {
    pub(crate) store: S,
    pub(crate) blobs: B,
    /// Shared while a blob is stored and its reference committed; exclusive while orphans are
    /// swept, so a sweep never sees a stored file before the row that references it.
    pub(crate) blob_gate: std::sync::RwLock<()>,
}

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Creates a new application service backed by the given persistence and blob stores.
    pub fn new(store: S, blobs: B) -> Self {
        Self { store, blobs, blob_gate: std::sync::RwLock::new(()) }
    }

    /// Returns read-only access to the underlying appraisal store.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Returns read-only access to the underlying blob store.
    pub fn blobs(&self) -> &B {
        &self.blobs
    }
}
