//! Offline application domain, local SQLite persistence, and content-addressed file storage.

pub mod adoption;
pub mod backup;
mod blob_sweep;
pub mod blobs;
pub mod calendar;
mod case_binding;
pub mod characterization;
pub mod conclusion;
#[cfg(feature = "conformance")]
pub mod conformance;
pub mod cost_composition;
pub mod cost_depreciation;
pub mod cost_evolutive;
pub mod cost_import;
pub mod decisions;
pub mod diagnostics;
pub mod domain;
pub mod dossier;
pub mod error;
pub mod factor_documentary_framing;
pub mod factor_documents;
pub mod factor_framing;
pub mod factor_homogenization;
pub mod factor_mean_interval;
pub mod factor_preparation;
pub mod factor_sample_judgments;
pub mod factor_sanitation_preview;
pub mod factor_sources;
pub mod factor_value_conversion;
pub mod framing;
pub mod import_mappings;
pub mod income_capitalization;
pub mod income_dcf;
pub mod income_scenarios;
pub mod income_schedule;
pub mod inference;
pub mod inspection;
pub mod involutive;
pub mod methods;
pub mod model_behavior;
pub mod model_search;
pub mod models;
pub mod paradigm;
pub mod periodic_backup;
pub mod ports;
pub mod pt_br_decimal;
pub mod report_content;
pub mod report_factor_conclusion;
pub mod report_inference;
pub mod report_pdf;
pub mod report_requirements;
pub mod report_text;
pub mod reports;
pub mod review_regime;
pub mod sample_import;
pub mod sanitation;
pub mod sealed_analysis;
pub mod sealed_read;
pub mod search_selection;
pub mod service;
pub mod sqlite;
pub mod support;
pub mod variables;
pub mod version;
pub mod workbook;

pub use backup::{
    BACKUP_FORMAT_VERSION, BackupCounts, BackupEntryKind, BackupExportSummary, BackupFileEntry,
    BackupManifest, BackupRestoreSummary,
};
pub use blobs::{LocalFsBlobStore, sha256_hex};
pub use decisions::DecisionInput;
pub use error::{CoreError, Result};
pub use framing::ReviewInput as FramingReviewInput;
pub use models::{
    Appraisal, AppraisalDeletionImpact, AppraisalHistoryItem, AppraisalListItem, AppraisalRevision,
    Artifact, AttachEvidenceInput, Decision, Execution, FramingReview, FrozenCalculation,
    LocalProfile, LocalProfileInput, NewExecutionRecord, Report, SealedListItem,
};
pub use ports::{
    AppraisalCaseRepo, AppraisalStore, BlobKey, BlobReferenceIndex, BlobStore, DecisionRepo,
    ExecutionRepo, FactorDocumentRepo, FactorSampleJudgmentRepo, FactorSourceRepo,
    FramingReviewRepo, ImportMappingRepo, LocalProfileRepo, ReportRepo,
};
pub use sealed_read::{
    RawAppraisal, RawAppraisalRevision, RawDecision, RawExecution, RawExecutionPayload, RawFact,
    RawFactorDocument, RawFactorSource, RawFramingReview,
};
pub use service::AppraisalService;
pub use sqlite::SqliteStore;
