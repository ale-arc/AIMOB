use crate::{
    Result,
    dossier::EvidenceReference,
    factor_documents::FactorDocument,
    factor_sample_judgments::Commit,
    factor_sources::{SourceRecord, Withdrawal},
    import_mappings::MappingProfile,
    models::{
        Appraisal, AppraisalDeletionImpact, Artifact, Decision, FramingReview, LocalProfile,
        NewExecutionRecord, Report,
    },
    report_pdf::ReportPdf,
    sealed_read::{
        RawAppraisal, RawAppraisalRevision, RawDecision, RawExecution, RawExecutionPayload,
        RawFact, RawFactorDocument, RawFactorSource, RawFramingReview,
    },
};
use serde_json::Value;
use std::collections::BTreeSet;
use uuid::Uuid;

/// Address of one stored blob: its SHA-256 digest and the extension it was stored with.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlobKey {
    pub sha256: String,
    pub extension: String,
}

/// Content-addressed binary storage boundary for attachments and generated artifacts.
pub trait BlobStore: Send + Sync {
    /// Persists bytes under their SHA-256 content address and returns the verified descriptor.
    fn put(&self, extension: &str, media_type: &str, bytes: &[u8]) -> Result<Artifact>;

    /// Reads and verifies size and SHA-256 integrity of a stored artifact.
    fn get(&self, artifact: &Artifact) -> Result<Vec<u8>>;

    /// Lists the stored blobs; files that are not well-formed blobs (temporaries) are left out.
    fn list(&self) -> Result<Vec<BlobKey>>;

    /// Removes one stored blob; removing an absent one is not an error.
    fn remove(&self, key: &BlobKey) -> Result<()>;
}

/// Persistence boundary decoupling `aimob-core` application rules from SQLite/PostgreSQL.
///
/// Only the composition of the owner repositories (#811): it declares no method of its own and
/// every type that implements all the parts implements it. A new adapter implements each
/// repository and passes the conformance suite of each (`crate::conformance`).
pub trait AppraisalStore:
    LocalProfileRepo
    + ImportMappingRepo
    + BlobReferenceIndex
    + FactorSourceRepo
    + FactorSampleJudgmentRepo
    + FactorDocumentRepo
    + AppraisalCaseRepo
    + ExecutionRepo
    + FramingReviewRepo
    + DecisionRepo
    + ReportRepo
{
}

impl<T> AppraisalStore for T where
    T: LocalProfileRepo
        + ImportMappingRepo
        + BlobReferenceIndex
        + FactorSourceRepo
        + FactorSampleJudgmentRepo
        + FactorDocumentRepo
        + AppraisalCaseRepo
        + ExecutionRepo
        + FramingReviewRepo
        + DecisionRepo
        + ReportRepo
{
}

/// Owner repository of the local evaluator/office profile.
pub trait LocalProfileRepo: Send + Sync {
    /// Returns the local evaluator profile (creating or returning defaults when unconfigured).
    fn get_local_profile(&self) -> Result<LocalProfile>;

    /// Updates the local evaluator profile.
    fn save_local_profile(&self, profile: &LocalProfile) -> Result<LocalProfile>;
}

/// Owner repository of the column mappings memorized by header signature.
pub trait ImportMappingRepo: Send + Sync {
    /// Finds the memorized column mapping of a header signature.
    fn find_import_mapping(&self, signature: &str) -> Result<Option<MappingProfile>>;

    /// Records the mapping confirmed for a header signature, replacing the previous one.
    fn save_import_mapping(&self, profile: &MappingProfile) -> Result<()>;

    /// Deletes a memorized mapping; deleting an absent one is not an error.
    fn delete_import_mapping(&self, signature: &str) -> Result<()>;
}

/// Storage question asked by the orphan blob sweep, not a domain owner: which digests any
/// stored record still points to.
pub trait BlobReferenceIndex: Send + Sync {
    /// Every SHA-256 digest written anywhere in the stored records. A blob whose digest is
    /// missing here is referenced by nothing; extra digests (document hashes) only keep more.
    fn referenced_digests(&self) -> Result<BTreeSet<String>>;
}

/// Owner repository of the factor sources: publications and withdrawals, append-only.
pub trait FactorSourceRepo: Send + Sync {
    /// Creates a factor source with its first publication, atomically.
    fn insert_factor_source(&self, record: &SourceRecord) -> Result<()>;

    /// Appends the next version of a source that is not withdrawn; a stale version is a conflict.
    fn append_factor_source_version(
        &self,
        version: &aimob_engine::factors::source_contract::SourceVersion,
    ) -> Result<()>;

    /// Appends the withdrawal of a source from new use; a second withdrawal is a conflict.
    fn append_factor_source_withdrawal(&self, act: &Withdrawal) -> Result<()>;

    /// Loads one factor source with all versions and withdrawals, as a raw record.
    fn factor_source(&self, id: Uuid) -> Result<Option<RawFactorSource>>;

    /// Lists factor sources from the most recently created, as raw records.
    fn list_factor_sources(&self) -> Result<Vec<RawFactorSource>>;
}

/// Owner repository of the F4 sample judgments: receipts and their ordered acts.
pub trait FactorSampleJudgmentRepo: Send + Sync {
    /// Atomically writes the next appraisal revision, one F4 receipt and its ordered acts, and
    /// returns the appraisal as stored.
    fn commit_factor_sample_judgments(&self, commit: &Commit<'_>) -> Result<RawAppraisal>;

    /// Receipt identity and command hash recorded for an idempotency key of the case.
    fn factor_sample_receipt_by_key(
        &self,
        appraisal_id: Uuid,
        idempotency_key: &str,
    ) -> Result<Option<(Uuid, String)>>;

    /// One F4 receipt (`receipt = true`) or act of the case, as stored, unchecked.
    fn factor_sample_fact(
        &self,
        appraisal_id: Uuid,
        id: Uuid,
        receipt: bool,
    ) -> Result<Option<RawFact>>;

    /// All F4 receipts or acts of the case, in recording order, unchecked.
    fn factor_sample_facts(&self, appraisal_id: Uuid, receipt: bool) -> Result<Vec<RawFact>>;
}

/// Owner repository of the factor evidence memories (F5), idempotent by key.
pub trait FactorDocumentRepo: Send + Sync {
    /// Records an immutable factor evidence memory (F5).
    fn insert_factor_document(&self, document: &FactorDocument) -> Result<()>;

    /// Loads one factor evidence memory by ID, unchecked.
    fn get_factor_document(&self, id: Uuid) -> Result<RawFactorDocument>;

    /// Finds the memory an idempotency key already produced in the case.
    fn factor_document_by_key(
        &self,
        appraisal_id: Uuid,
        key: &str,
    ) -> Result<Option<RawFactorDocument>>;

    /// Lists the factor evidence memories of a case, newest first, unchecked.
    fn list_factor_documents(&self, appraisal_id: Uuid) -> Result<Vec<RawFactorDocument>>;
}

/// Owner repository of the appraisal case: its lifecycle (creation, revisions under optimistic
/// concurrency, cascaded deletion in one transaction) and the evidence staged on it.
///
/// Every read of the appraisal and its revisions returns a raw record: the adapter hands back
/// what it stored and checks no seal. Only the sealed read (`crate::sealed_read`, ADR 0049)
/// turns it into a domain record.
pub trait AppraisalCaseRepo: Send + Sync {
    /// Lists appraisals ordered from most recently updated to oldest.
    fn list_appraisals(&self) -> Result<Vec<RawAppraisal>>;

    /// Loads a single appraisal by ID.
    fn get_appraisal(&self, id: Uuid) -> Result<RawAppraisal>;

    /// Atomically creates an appraisal at revision 1 and its initial immutable revision record,
    /// and returns the appraisal as stored.
    fn create_appraisal(
        &self,
        appraisal: &Appraisal,
        document_wire: &Value,
        justification: &str,
    ) -> Result<RawAppraisal>;

    /// Atomically updates an appraisal enforcing optimistic concurrency on `expected_revision`.
    fn update_appraisal(
        &self,
        id: Uuid,
        expected_revision: i32,
        document_wire: &Value,
        document_hash: &str,
        justification: &str,
        updated_at: &str,
    ) -> Result<RawAppraisal>;

    /// Counts the records that deleting the appraisal would remove in cascade, without deleting.
    fn appraisal_deletion_impact(&self, id: Uuid) -> Result<AppraisalDeletionImpact>;

    /// Deletes a local appraisal and its cascaded records.
    fn delete_appraisal(&self, id: Uuid) -> Result<()>;

    /// Lists all recorded revisions of an appraisal ordered newest-first.
    fn list_revisions(&self, appraisal_id: Uuid) -> Result<Vec<RawAppraisalRevision>>;

    /// Loads an exact revision of an appraisal.
    fn get_revision(&self, appraisal_id: Uuid, revision: i32) -> Result<RawAppraisalRevision>;

    /// Stages an immutable evidence reference anchored to `base_revision`.
    fn insert_evidence(
        &self,
        appraisal_id: Uuid,
        base_revision: i32,
        reference: &EvidenceReference,
    ) -> Result<()>;

    /// Reads a staged evidence reference JSON payload if present.
    fn get_evidence_reference(
        &self,
        appraisal_id: Uuid,
        evidence_id: Uuid,
    ) -> Result<Option<Value>>;
}

/// Owner repository of the sealed executions of a case.
///
/// Every read returns a raw record: the adapter hands back what it stored and checks no seal.
/// Only the sealed read (`crate::sealed_read`, ADR 0049) turns it into a domain record.
pub trait ExecutionRepo: Send + Sync {
    /// Inserts a sealed execution record with its full compiled input and frozen snapshot and
    /// returns the record as stored.
    fn insert_execution(&self, record: &NewExecutionRecord) -> Result<RawExecution>;

    /// Loads a single execution record by ID, without its payload.
    fn get_execution(&self, id: Uuid) -> Result<RawExecution>;

    /// Loads an execution record alongside its stored `input` and `snapshot` JSON payloads.
    fn get_execution_with_payload(&self, id: Uuid) -> Result<RawExecutionPayload>;

    /// Lists executions for an appraisal ordered newest-first, without payloads.
    fn list_executions(&self, appraisal_id: Uuid) -> Result<Vec<RawExecution>>;
}

/// Owner repository of the professional framing reviews.
///
/// Every read returns a raw record: the adapter hands back what it stored and checks no seal.
/// Only the sealed read (`crate::sealed_read`, ADR 0049) turns it into a domain record.
pub trait FramingReviewRepo: Send + Sync {
    /// Inserts an immutable professional framing review record and returns it as stored.
    fn insert_framing_review(&self, review: &FramingReview) -> Result<RawFramingReview>;

    /// Loads a single framing review record by ID.
    fn get_framing_review(&self, id: Uuid) -> Result<RawFramingReview>;

    /// Lists framing reviews for an appraisal ordered newest-first.
    fn list_framing_reviews(&self, appraisal_id: Uuid) -> Result<Vec<RawFramingReview>>;
}

/// Owner repository of the value adoption decisions.
///
/// Every read returns a raw record: the adapter hands back what it stored and checks no seal.
/// Only the sealed read (`crate::sealed_read`, ADR 0049) turns it into a domain record.
pub trait DecisionRepo: Send + Sync {
    /// Inserts an immutable value adoption decision record and returns it as stored.
    fn insert_decision(&self, decision: &Decision) -> Result<RawDecision>;

    /// Loads a single decision record by ID.
    fn get_decision(&self, id: Uuid) -> Result<RawDecision>;

    /// Lists decisions for an appraisal ordered newest-first.
    fn list_decisions(&self, appraisal_id: Uuid) -> Result<Vec<RawDecision>>;

    /// The records of [`list_decisions`](Self::list_decisions), in the same order, whose adopted
    /// document declares `category` as its `dependentCategory`.
    ///
    /// The adapter selects before it reads the records, over content no seal has vouched for yet:
    /// a record left out was not conferred, and a record returned still has to be.
    fn list_decisions_of_category(
        &self,
        appraisal_id: Uuid,
        category: &str,
    ) -> Result<Vec<RawDecision>>;
}

/// Owner repository of the reports and of the PDFs derived from them, which are a kind of
/// report version rather than an owner of their own.
pub trait ReportRepo: Send + Sync {
    /// Inserts a generated report record.
    fn insert_report(&self, report: &Report) -> Result<Report>;

    /// Loads a single report record by ID.
    fn get_report(&self, id: Uuid) -> Result<Report>;

    /// Lists reports for an appraisal ordered newest-first.
    fn list_reports(&self, appraisal_id: Uuid) -> Result<Vec<Report>>;

    /// Records the link between a report DOCX and a PDF derived from it.
    fn insert_report_pdf(&self, pdf: &ReportPdf) -> Result<()>;

    /// Loads one derived PDF record by ID.
    fn get_report_pdf(&self, id: Uuid) -> Result<ReportPdf>;

    /// Lists the PDFs derived from a report, newest first.
    fn list_report_pdfs(&self, report_id: Uuid) -> Result<Vec<ReportPdf>>;
}
