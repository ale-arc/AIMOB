use crate::{CoreError, Result, domain::Document};
use aimob_engine::methods::RecognizedResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Calculation method of an execution; serialized as `regression`, `model-search`, `factors`.
pub use aimob_engine::methods::Method as ExecutionMethod;

/// Outcome of a local execution. The offline core runs synchronously: an execution is recorded
/// only once it has completed or failed, so there is no queued, running or cancelled state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionStatus {
    Completed,
    Failed,
}

impl ExecutionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

impl TryFrom<&str> for ExecutionStatus {
    type Error = CoreError;

    fn try_from(value: &str) -> Result<Self> {
        match value {
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            other => {
                Err(CoreError::integrity(format!("Estado de execução desconhecido: {other}.")))
            }
        }
    }
}

/// Records that deleting an appraisal removes in cascade, shown before the user confirms.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppraisalDeletionImpact {
    pub revisions: usize,
    pub executions: usize,
    pub framing_reviews: usize,
    pub decisions: usize,
    pub reports: usize,
    /// PDFs derived from those reports (`report_pdfs`), removed together with them.
    pub report_pdfs: usize,
}

/// Content-addressed local artifact descriptor.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Artifact {
    pub path: String,
    pub sha256: String,
    pub media_type: String,
    pub size_bytes: usize,
}

/// Persisted local evaluator/office profile used in offline mode.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalProfile {
    pub evaluator_name: String,
    pub professional_registration: String,
    pub office_name: String,
    pub city: String,
    pub updated_at: String,
}

/// Input payload to update the local evaluator/office profile.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalProfileInput {
    pub evaluator_name: String,
    pub professional_registration: String,
    pub office_name: String,
    pub city: String,
}

/// Current materialized state of a local appraisal case.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appraisal {
    pub id: Uuid,
    pub document: Document,
    pub revision: i32,
    pub document_hash: String,
    /// Hash da amostra ativa; sugestão de saneamento com outro hash está obsoleta.
    #[serde(default)]
    pub sample_hash: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Item da listagem de avaliações: a avaliação conferida contra o selo, ou o incidente de
/// integridade da que diverge dele (#23). O incidente leva só a identidade e o motivo; o
/// conteúdo lido nunca sai do núcleo (ADR 0049).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AppraisalListItem {
    Verified { appraisal: Box<Appraisal> },
    IntegrityIncident { appraisal_id: Uuid, reason: String },
}

impl AppraisalListItem {
    /// Identidade da avaliação, conferida ou não.
    pub fn appraisal_id(&self) -> Uuid {
        match self {
            Self::Verified { appraisal } => appraisal.id,
            Self::IntegrityIncident { appraisal_id, .. } => *appraisal_id,
        }
    }

    /// A avaliação conferida, quando o item não é incidente.
    pub fn verified(&self) -> Option<&Appraisal> {
        match self {
            Self::Verified { appraisal } => Some(appraisal.as_ref()),
            Self::IntegrityIncident { .. } => None,
        }
    }
}

/// Immutable historical revision record of an appraisal case.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppraisalRevision {
    pub appraisal_id: Uuid,
    pub revision: i32,
    pub document: Document,
    pub document_hash: String,
    pub justification: String,
    pub created_at: String,
}

/// Item do histórico de revisões: a revisão conferida contra o seu selo, com o tipo ao lado dos
/// campos dela, ou o incidente de integridade da que diverge dele (#74). O incidente leva só o
/// número da revisão e o motivo; o conteúdo lido nunca sai do núcleo (ADR 0049).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AppraisalHistoryItem {
    Verified(Box<AppraisalRevision>),
    IntegrityIncident { revision: i32, reason: String },
}

impl AppraisalHistoryItem {
    /// Número da revisão, conferida ou não.
    pub fn revision(&self) -> i32 {
        match self {
            Self::Verified(revision) => revision.revision,
            Self::IntegrityIncident { revision, .. } => *revision,
        }
    }

    /// A revisão conferida, quando o item não é incidente.
    pub fn verified(&self) -> Option<&AppraisalRevision> {
        match self {
            Self::Verified(revision) => Some(revision.as_ref()),
            Self::IntegrityIncident { .. } => None,
        }
    }
}

/// Item das listas de execuções, enquadramentos, decisões, laudos e memórias de fatores: o registro
/// conferido contra o seu selo, ou o incidente de integridade do que diverge dele (#115, #132). O incidente leva só a identidade e o
/// motivo; o conteúdo lido nunca sai do núcleo (ADR 0049).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SealedListItem<T> {
    Verified { record: Box<T> },
    IntegrityIncident { id: Uuid, reason: String },
}

impl<T> SealedListItem<T> {
    /// O registro conferido, quando o item não é incidente.
    pub fn verified(&self) -> Option<&T> {
        match self {
            Self::Verified { record } => Some(record.as_ref()),
            Self::IntegrityIncident { .. } => None,
        }
    }
}

/// Input payload to stage and store an evidence file locally.
#[derive(Clone, Debug)]
pub struct AttachEvidenceInput {
    pub expected_revision: i32,
    pub subject_ids: Vec<Uuid>,
    pub origin: String,
    pub original_name: String,
    pub media_type: String,
    pub bytes: Vec<u8>,
}

/// Persisted calculation execution record for regression, model-search, or factors.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Execution {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub revision: i32,
    pub method: ExecutionMethod,
    pub status: ExecutionStatus,
    pub input_hash: String,
    pub snapshot_hash: String,
    pub engine_version: String,
    pub result: Option<Value>,
    pub result_hash: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    /// Unit/total complement derived on read from the sealed revision; never stored or adopted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conversions: Vec<crate::variables::Conversion>,
    /// Declared versus estimated sign, derived on read; informative only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sign_checks: Vec<crate::variables::SignCheck>,
}

impl Execution {
    /// Recognizes and hash-verifies a completed execution result.
    pub fn method_result(&self) -> Result<RecognizedResult> {
        if self.status != ExecutionStatus::Completed {
            return Err(CoreError::invalid("Selecione resultado concluído desta avaliação."));
        }
        let wire = self
            .result
            .clone()
            .ok_or_else(|| CoreError::integrity("Execução concluída sem resultado."))?;
        crate::methods::recognize(self.method.as_str(), wire, self.result_hash.as_deref())
    }
}

/// Complete record inserted when persisting a new execution in the store.
#[derive(Clone, Debug)]
pub struct NewExecutionRecord {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub revision: i32,
    pub method: ExecutionMethod,
    pub input: Value,
    pub snapshot: Value,
    pub input_hash: String,
    pub snapshot_hash: String,
    pub engine_version: String,
    pub status: ExecutionStatus,
    pub result: Option<Value>,
    pub result_hash: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

/// Cálculo congelado: execução concluída com entrada, snapshot e resultado conferidos contra os
/// seus selos. Só a leitura selada o produz (`crate::sealed_read`, ADR 0049); é a base
/// autoritativa de enquadramento, decisões, laudo e de toda regra que lê a entrada ou o snapshot.
#[derive(Clone, Debug)]
pub struct FrozenCalculation {
    pub execution: Execution,
    pub input: Value,
    pub snapshot: Value,
    pub document: Document,
    pub recognized: RecognizedResult,
}

/// Immutable professional framing judgment anchored to an exact execution (regression or factor
/// IC80) and subject.
/// Read from the store only through the sealed read (`crate::sealed_read::RawFramingReview`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FramingReview {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub hash: String,
    pub document: Value,
    pub created_at: String,
}

/// Immutable professional value adoption decision anchored to a frozen execution and subject.
/// Read from the store only through the sealed read (`crate::sealed_read::RawDecision`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub hash: String,
    pub document: Value,
    pub created_at: String,
}

/// Generated technical report record pointing to its canonical assembly hash and DOCX artifact.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub decision_id: Uuid,
    pub execution_id: Uuid,
    pub assembly_hash: String,
    pub status: String,
    pub artifact: Option<Artifact>,
    pub error: Option<String>,
    pub created_at: String,
    /// Versão do AIMOB que gerou o laudo, gravada na geração (#778); a montagem 7 a sela. `None`
    /// nos laudos anteriores. Fica fora do fio: o DOCX selado é onde ela é lida.
    #[serde(skip)]
    pub app_version: Option<String>,
    /// Versão da montagem e modalidade com que o selo confere; preenchido na verificação, não
    /// gravado (o selo é a fonte).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seal: Option<crate::reports::ReportSeal>,
}
