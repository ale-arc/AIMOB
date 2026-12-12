//! SQLite adapter of [`AppraisalStore`](crate::AppraisalStore): connection lifecycle, schema
//! migrations and one module of queries per aggregate. The impls of the owner repositories below
//! only delegate.

mod appraisals;
mod blob_references;
mod connection;
mod decisions;
mod evidence;
mod executions;
mod factor_documents;
mod factor_sample_judgments;
mod factor_sources;
mod framing;
mod import_mappings;
mod migrations;
mod profile;
mod report_pdfs;
mod reports;
mod rows;
mod schema;
mod sealed;

pub use connection::{LOCK_TIMING_TARGET, LOCK_TIMING_THRESHOLD, SqliteConnectionGuard};
pub use migrations::{SCHEMA_VERSION, ensure_supported_schema_version, read_schema_version};

use crate::{
    Result,
    dossier::EvidenceReference,
    factor_documents::FactorDocument,
    factor_sample_judgments::Commit,
    factor_sources::{SourceRecord, Withdrawal},
    import_mappings::MappingProfile,
    models::{
        Appraisal, AppraisalDeletionImpact, Decision, FramingReview, LocalProfile,
        NewExecutionRecord, Report,
    },
    ports::{
        AppraisalCaseRepo, BlobReferenceIndex, DecisionRepo, ExecutionRepo, FactorDocumentRepo,
        FactorSampleJudgmentRepo, FactorSourceRepo, FramingReviewRepo, ImportMappingRepo,
        LocalProfileRepo, ReportRepo,
    },
    report_pdf::ReportPdf,
    sealed_read::{
        RawAppraisal, RawAppraisalRevision, RawDecision, RawExecution, RawExecutionPayload,
        RawFact, RawFactorDocument, RawFactorSource, RawFramingReview,
    },
};
use aimob_engine::factors::source_contract::SourceVersion;
use rusqlite::Connection;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

/// SQLite-backed implementation of [`AppraisalStore`](crate::AppraisalStore) using WAL mode and
/// automatic migrations.
pub struct SqliteStore {
    conn: Mutex<Option<Connection>>,
    path: Option<PathBuf>,
}

impl SqliteStore {
    /// Opens or creates a SQLite database file, configures WAL + foreign keys, and runs migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let conn = connection::configure_file_connection(path)?;
        Ok(Self { conn: Mutex::new(Some(conn)), path: Some(path.to_path_buf()) })
    }

    /// Creates an isolated in-memory SQLite database with migrations applied.
    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrations::apply_migrations(&mut conn)?;
        Ok(Self { conn: Mutex::new(Some(conn)), path: None })
    }

    /// Returns the filesystem path of the SQLite database if file-backed.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

impl LocalProfileRepo for SqliteStore {
    fn get_local_profile(&self) -> Result<LocalProfile> {
        profile::get_local_profile(&*self.connection()?)
    }

    fn save_local_profile(&self, profile: &LocalProfile) -> Result<LocalProfile> {
        profile::save_local_profile(&*self.connection()?, profile)
    }
}

impl ImportMappingRepo for SqliteStore {
    fn find_import_mapping(&self, signature: &str) -> Result<Option<MappingProfile>> {
        import_mappings::find_import_mapping(&*self.connection()?, signature)
    }

    fn save_import_mapping(&self, profile: &MappingProfile) -> Result<()> {
        import_mappings::save_import_mapping(&*self.connection()?, profile)
    }

    fn delete_import_mapping(&self, signature: &str) -> Result<()> {
        import_mappings::delete_import_mapping(&*self.connection()?, signature)
    }
}

impl BlobReferenceIndex for SqliteStore {
    fn referenced_digests(&self) -> Result<BTreeSet<String>> {
        blob_references::referenced_digests(&*self.connection()?)
    }
}

impl FactorSourceRepo for SqliteStore {
    fn insert_factor_source(&self, record: &SourceRecord) -> Result<()> {
        factor_sources::insert_factor_source(&mut *self.connection()?, record)
    }

    fn append_factor_source_version(&self, version: &SourceVersion) -> Result<()> {
        factor_sources::append_factor_source_version(&mut *self.connection()?, version)
    }

    fn append_factor_source_withdrawal(&self, act: &Withdrawal) -> Result<()> {
        factor_sources::append_factor_source_withdrawal(&mut *self.connection()?, act)
    }

    fn factor_source(&self, id: Uuid) -> Result<Option<RawFactorSource>> {
        factor_sources::factor_source(&*self.connection()?, id)
    }

    fn list_factor_sources(&self) -> Result<Vec<RawFactorSource>> {
        factor_sources::list_factor_sources(&*self.connection()?)
    }
}

impl FactorSampleJudgmentRepo for SqliteStore {
    fn commit_factor_sample_judgments(&self, commit: &Commit<'_>) -> Result<RawAppraisal> {
        factor_sample_judgments::commit(&mut *self.connection()?, commit)
    }

    fn factor_sample_receipt_by_key(
        &self,
        appraisal_id: Uuid,
        idempotency_key: &str,
    ) -> Result<Option<(Uuid, String)>> {
        factor_sample_judgments::receipt_by_key(&*self.connection()?, appraisal_id, idempotency_key)
    }

    fn factor_sample_fact(
        &self,
        appraisal_id: Uuid,
        id: Uuid,
        receipt: bool,
    ) -> Result<Option<RawFact>> {
        let fact = factor_sample_judgments::fact(&*self.connection()?, appraisal_id, id, receipt)?;
        Ok(fact.map(RawFact::new))
    }

    fn factor_sample_facts(&self, appraisal_id: Uuid, receipt: bool) -> Result<Vec<RawFact>> {
        let facts = factor_sample_judgments::facts(&*self.connection()?, appraisal_id, receipt)?;
        Ok(facts.into_iter().map(RawFact::new).collect())
    }
}

impl FactorDocumentRepo for SqliteStore {
    fn insert_factor_document(&self, document: &FactorDocument) -> Result<()> {
        factor_documents::insert(&*self.connection()?, document)
    }

    fn get_factor_document(&self, id: Uuid) -> Result<RawFactorDocument> {
        factor_documents::get(&*self.connection()?, id)
    }

    fn factor_document_by_key(
        &self,
        appraisal_id: Uuid,
        key: &str,
    ) -> Result<Option<RawFactorDocument>> {
        factor_documents::by_key(&*self.connection()?, appraisal_id, key)
    }

    fn list_factor_documents(&self, appraisal_id: Uuid) -> Result<Vec<RawFactorDocument>> {
        factor_documents::list(&*self.connection()?, appraisal_id)
    }
}

impl AppraisalCaseRepo for SqliteStore {
    fn list_appraisals(&self) -> Result<Vec<RawAppraisal>> {
        appraisals::list_appraisals(&*self.connection()?)
    }

    fn get_appraisal(&self, id: Uuid) -> Result<RawAppraisal> {
        appraisals::get_appraisal(&*self.connection()?, id)
    }

    fn create_appraisal(
        &self,
        appraisal: &Appraisal,
        document_wire: &Value,
        justification: &str,
    ) -> Result<RawAppraisal> {
        appraisals::create_appraisal(
            &mut *self.connection()?,
            appraisal,
            document_wire,
            justification,
        )
    }

    fn update_appraisal(
        &self,
        id: Uuid,
        expected_revision: i32,
        document_wire: &Value,
        document_hash: &str,
        justification: &str,
        updated_at: &str,
    ) -> Result<RawAppraisal> {
        appraisals::update_appraisal(
            &mut *self.connection()?,
            id,
            expected_revision,
            document_wire,
            document_hash,
            justification,
            updated_at,
        )
    }

    fn appraisal_deletion_impact(&self, id: Uuid) -> Result<AppraisalDeletionImpact> {
        appraisals::appraisal_deletion_impact(&*self.connection()?, id)
    }

    fn delete_appraisal(&self, id: Uuid) -> Result<()> {
        appraisals::delete_appraisal(&*self.connection()?, id)
    }

    fn list_revisions(&self, appraisal_id: Uuid) -> Result<Vec<RawAppraisalRevision>> {
        appraisals::list_revisions(&*self.connection()?, appraisal_id)
    }

    fn get_revision(&self, appraisal_id: Uuid, revision: i32) -> Result<RawAppraisalRevision> {
        appraisals::get_revision(&*self.connection()?, appraisal_id, revision)
    }

    fn insert_evidence(
        &self,
        appraisal_id: Uuid,
        base_revision: i32,
        reference: &EvidenceReference,
    ) -> Result<()> {
        evidence::insert_evidence(&*self.connection()?, appraisal_id, base_revision, reference)
    }

    fn get_evidence_reference(
        &self,
        appraisal_id: Uuid,
        evidence_id: Uuid,
    ) -> Result<Option<Value>> {
        evidence::get_evidence_reference(&*self.connection()?, appraisal_id, evidence_id)
    }
}

impl ExecutionRepo for SqliteStore {
    fn insert_execution(&self, record: &NewExecutionRecord) -> Result<RawExecution> {
        executions::insert_execution(&*self.connection()?, record).map(RawExecution::new)
    }

    fn get_execution(&self, id: Uuid) -> Result<RawExecution> {
        executions::get_execution(&*self.connection()?, id).map(RawExecution::new)
    }

    fn get_execution_with_payload(&self, id: Uuid) -> Result<RawExecutionPayload> {
        executions::get_execution_with_payload(&*self.connection()?, id)
    }

    fn list_executions(&self, appraisal_id: Uuid) -> Result<Vec<RawExecution>> {
        let rows = executions::list_executions(&*self.connection()?, appraisal_id)?;
        Ok(rows.into_iter().map(RawExecution::new).collect())
    }
}

impl FramingReviewRepo for SqliteStore {
    fn insert_framing_review(&self, review: &FramingReview) -> Result<RawFramingReview> {
        framing::insert_framing_review(&*self.connection()?, review).map(RawFramingReview::new)
    }

    fn get_framing_review(&self, id: Uuid) -> Result<RawFramingReview> {
        framing::get_framing_review(&*self.connection()?, id).map(RawFramingReview::new)
    }

    fn list_framing_reviews(&self, appraisal_id: Uuid) -> Result<Vec<RawFramingReview>> {
        let rows = framing::list_framing_reviews(&*self.connection()?, appraisal_id)?;
        Ok(rows.into_iter().map(RawFramingReview::new).collect())
    }
}

impl DecisionRepo for SqliteStore {
    fn insert_decision(&self, decision: &Decision) -> Result<RawDecision> {
        decisions::insert_decision(&*self.connection()?, decision).map(RawDecision::new)
    }

    fn get_decision(&self, id: Uuid) -> Result<RawDecision> {
        decisions::get_decision(&*self.connection()?, id).map(RawDecision::new)
    }

    fn list_decisions(&self, appraisal_id: Uuid) -> Result<Vec<RawDecision>> {
        let rows = decisions::list_decisions(&*self.connection()?, appraisal_id)?;
        Ok(rows.into_iter().map(RawDecision::new).collect())
    }

    fn list_decisions_of_category(
        &self,
        appraisal_id: Uuid,
        category: &str,
    ) -> Result<Vec<RawDecision>> {
        let rows =
            decisions::list_decisions_of_category(&*self.connection()?, appraisal_id, category)?;
        Ok(rows.into_iter().map(RawDecision::new).collect())
    }
}

impl ReportRepo for SqliteStore {
    fn insert_report(&self, report: &Report) -> Result<Report> {
        reports::insert_report(&*self.connection()?, report)
    }

    fn get_report(&self, id: Uuid) -> Result<Report> {
        reports::get_report(&*self.connection()?, id)
    }

    fn list_reports(&self, appraisal_id: Uuid) -> Result<Vec<Report>> {
        reports::list_reports(&*self.connection()?, appraisal_id)
    }

    fn insert_report_pdf(&self, pdf: &ReportPdf) -> Result<()> {
        report_pdfs::insert_report_pdf(&*self.connection()?, pdf)
    }

    fn get_report_pdf(&self, id: Uuid) -> Result<ReportPdf> {
        report_pdfs::get_report_pdf(&*self.connection()?, id)
    }

    fn list_report_pdfs(&self, report_id: Uuid) -> Result<Vec<ReportPdf>> {
        report_pdfs::list_report_pdfs(&*self.connection()?, report_id)
    }
}
