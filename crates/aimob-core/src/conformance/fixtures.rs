//! Records and assertions shared by the conformance suites of the persistence ports.
//!
//! Records are built here directly, without the service: the suites pin the ports, so they must
//! not depend on the validations the service runs before calling them.

use crate::{
    AppraisalStore, CoreError, FactorSampleJudgmentRepo, FactorSourceRepo, Result,
    blobs::sha256_hex,
    domain::Document,
    factor_documents::FactorDocument,
    factor_sample_judgments::{Commit, Fact},
    factor_sources::{SourceRecord, Withdrawal},
    models::{
        Appraisal, Artifact, Decision, ExecutionMethod, ExecutionStatus, FramingReview,
        NewExecutionRecord, Report,
    },
    report_pdf::{PdfRenderer, ReportPdf},
    sealed_read::{RawAppraisal, seal_document},
};
use aimob_engine::{
    canonical::canonical_hash,
    factors::source_contract::{
        ScientificQualification, Scope, SourceDocument, SourceVersion, assess_application,
    },
};
use serde_json::{Value, json};
use uuid::Uuid;

/// RFC 3339 instant `n` seconds after a fixed origin, so listings have a known order.
pub(super) fn at(n: u32) -> String {
    format!("2026-12-01T10:{:02}:{:02}Z", n / 60, n % 60)
}

/// A 64-hex digest standing for a hash the service would compute; the port only stores it.
pub(super) fn digest(seed: &str) -> String {
    sha256_hex(seed.as_bytes())
}

pub(super) fn document(title: &str) -> Document {
    serde_json::from_value(json!({
        "title": title,
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²",
            "representation": "quantitative"},
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²",
            "representation": "quantitative"}],
        "subjects": [{"id": Uuid::from_u128(1), "designation": "Unidade 302",
            "values": {"area": 85.0}}],
        "sample": [
            {"id": "E-1", "values": {"area": 80.0, "unit_price": 7500.0}, "excluded": false,
                "justification": "", "source": "Pesquisa de mercado"},
            {"id": "E-2", "values": {"area": 90.0, "unit_price": 7800.0}, "excluded": false,
                "justification": "", "source": "Pesquisa de mercado"}
        ],
        "independentVariables": ["area"],
        "transformations": {"area": "identity"},
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("documento de conformidade")
}

/// Canonical wire and hash of a document, as the service seals it before calling the port.
pub(super) fn sealed(document: &Document) -> (Value, String) {
    seal_document(document).expect("documento selável")
}

/// The record the adapter hands back after a write, through the sealed read: the adapter
/// returns what it stored.
pub(super) fn stored(raw: Result<RawAppraisal>) -> Result<Appraisal> {
    raw.map(|raw| raw.verify().expect("o adapter devolve o que gravou"))
}

pub(super) fn create<S: AppraisalStore>(store: &S, title: &str, created: u32) -> Appraisal {
    let document = document(title);
    let (wire, hash) = sealed(&document);
    let appraisal = Appraisal {
        id: Uuid::new_v4(),
        sample_hash: document.active_sample_hash(),
        document,
        revision: 1,
        document_hash: hash,
        created_at: at(created),
        updated_at: at(created),
    };
    stored(store.create_appraisal(&appraisal, &wire, "Criação da avaliação."))
        .expect("criar avaliação")
}

pub(super) fn update<S: AppraisalStore>(
    store: &S,
    id: Uuid,
    expected_revision: i32,
    title: &str,
    updated: u32,
) -> Result<Appraisal> {
    let (wire, hash) = sealed(&document(title));
    stored(store.update_appraisal(
        id,
        expected_revision,
        &wire,
        &hash,
        "Revisão do caso.",
        &at(updated),
    ))
}

pub(super) fn execution<S: AppraisalStore>(store: &S, appraisal: &Appraisal, created: u32) -> Uuid {
    let record = NewExecutionRecord {
        id: Uuid::new_v4(),
        appraisal_id: appraisal.id,
        revision: appraisal.revision,
        method: ExecutionMethod::Regression,
        input: json!({}),
        snapshot: json!({}),
        input_hash: digest("input"),
        snapshot_hash: digest("snapshot"),
        engine_version: "conformance".into(),
        status: ExecutionStatus::Failed,
        result: None,
        result_hash: None,
        error: Some("Execução de conformidade.".into()),
        created_at: at(created),
        completed_at: None,
    };
    let stored = store.insert_execution(&record).expect("gravar execução");
    stored.verify().expect("o adapter devolve o que gravou").id
}

pub(super) fn sealed_value(seed: &str) -> (Value, String) {
    let document = json!({"conformance": seed});
    let hash = canonical_hash(&document).expect("ato canonicalizável");
    (document, hash)
}

pub(super) fn framing_review<S: AppraisalStore>(
    store: &S,
    appraisal: Uuid,
    execution: Uuid,
    created: u32,
) -> Uuid {
    let (document, hash) = sealed_value("enquadramento");
    let review = FramingReview {
        id: Uuid::new_v4(),
        appraisal_id: appraisal,
        execution_id: execution,
        subject_id: Uuid::from_u128(1),
        hash,
        document,
        created_at: at(created),
    };
    let stored = store.insert_framing_review(&review).expect("gravar enquadramento");
    stored.verify().expect("o adapter devolve o que gravou").id
}

pub(super) fn decision<S: AppraisalStore>(
    store: &S,
    appraisal: Uuid,
    execution: Uuid,
    created: u32,
) -> Uuid {
    let (document, hash) = sealed_value("decisão");
    insert_decision(store, appraisal, execution, created, document, hash)
}

/// A decision whose adopted document declares `category`, or none.
pub(super) fn decision_of_category<S: AppraisalStore>(
    store: &S,
    appraisal: Uuid,
    execution: Uuid,
    created: u32,
    category: Option<&str>,
) -> Uuid {
    let mut document = json!({"conformance": "decisão", "document": {}});
    if let Some(category) = category {
        document["document"]["dependentCategory"] = json!(category);
    }
    let hash = canonical_hash(&document).expect("ato canonicalizável");
    insert_decision(store, appraisal, execution, created, document, hash)
}

fn insert_decision<S: AppraisalStore>(
    store: &S,
    appraisal: Uuid,
    execution: Uuid,
    created: u32,
    document: Value,
    hash: String,
) -> Uuid {
    let decision = Decision {
        id: Uuid::new_v4(),
        appraisal_id: appraisal,
        execution_id: execution,
        subject_id: Uuid::from_u128(1),
        hash,
        document,
        created_at: at(created),
    };
    let stored = store.insert_decision(&decision).expect("gravar decisão");
    stored.verify().expect("o adapter devolve o que gravou").id
}

pub(super) fn report<S: AppraisalStore>(
    store: &S,
    appraisal: Uuid,
    decision: Uuid,
    execution: Uuid,
    created: u32,
) -> Uuid {
    let report = Report {
        id: Uuid::new_v4(),
        appraisal_id: appraisal,
        decision_id: decision,
        execution_id: execution,
        assembly_hash: digest("montagem"),
        status: "failed".into(),
        artifact: None,
        error: Some("Laudo de conformidade.".into()),
        created_at: at(created),
        app_version: None,
        seal: None,
    };
    store.insert_report(&report).expect("gravar laudo").id
}

pub(super) fn artifact(extension: &str, seed: &str) -> Artifact {
    let sha256 = digest(seed);
    Artifact {
        path: format!("sha256/{sha256}.{extension}"),
        sha256,
        media_type: "application/octet-stream".into(),
        size_bytes: seed.len(),
    }
}

pub(super) fn report_pdf<S: AppraisalStore>(store: &S, report: Uuid, created: u32) -> Uuid {
    let pdf = ReportPdf {
        id: Uuid::new_v4(),
        report_id: report,
        docx_sha256: digest("docx"),
        artifact: artifact("pdf", &format!("pdf-{created}")),
        renderer: PdfRenderer::AimobEngine,
        renderer_version: "conformance".into(),
        created_at: at(created),
    };
    store.insert_report_pdf(&pdf).expect("gravar PDF");
    pdf.id
}

pub(super) fn factor_document(
    appraisal: Uuid,
    execution: Uuid,
    key: &str,
    created: u32,
) -> FactorDocument {
    FactorDocument {
        id: Uuid::new_v4(),
        appraisal_id: appraisal,
        execution_id: execution,
        subject_id: Uuid::from_u128(1),
        idempotency_key: key.into(),
        command_hash: digest(key),
        assembly: json!({"key": key}),
        assembly_hash: canonical_hash(&json!({"key": key})).expect("montagem"),
        artifact: artifact("docx", key),
        created_at: at(created),
    }
}

pub(super) fn fact(seed: &str, element: &str) -> Fact {
    let document = json!({"elementId": element, "action": "exclude", "seed": seed});
    Fact { id: Uuid::new_v4(), hash: canonical_hash(&document).expect("ato"), document }
}

/// Owns what a [`Commit`] borrows, so a check can build one and change a field.
pub(super) struct Judgment {
    pub(super) appraisal_id: Uuid,
    pub(super) expected_revision: i32,
    pub(super) wire: Value,
    pub(super) hash: String,
    pub(super) key: String,
    pub(super) command_hash: String,
    pub(super) receipt: Fact,
    pub(super) acts: Vec<Fact>,
}

impl Judgment {
    pub(super) fn new(appraisal: &Appraisal, key: &str) -> Self {
        let (wire, hash) = sealed(&document(&format!("Juízo {key}")));
        Self {
            appraisal_id: appraisal.id,
            expected_revision: appraisal.revision,
            wire,
            hash,
            key: key.into(),
            command_hash: digest(&format!("comando-{key}")),
            receipt: fact(&format!("recibo-{key}"), "E-1"),
            acts: vec![fact(&format!("ato-1-{key}"), "E-1"), fact(&format!("ato-2-{key}"), "E-2")],
        }
    }

    pub(super) fn commit<S: FactorSampleJudgmentRepo>(&self, store: &S) -> Result<Appraisal> {
        stored(store.commit_factor_sample_judgments(&Commit {
            appraisal_id: self.appraisal_id,
            expected_revision: self.expected_revision,
            document_wire: &self.wire,
            document_hash: &self.hash,
            justification: "Juízo amostral de conformidade.",
            recorded_at: &at(30),
            subject_id: "00000000-0000-0000-0000-000000000001",
            idempotency_key: &self.key,
            command_hash: &self.command_hash,
            receipt: self.receipt.clone(),
            acts: self.acts.clone(),
        }))
    }
}

pub(super) fn source_document() -> SourceDocument {
    serde_json::from_value(json!({"title": "Fonte de conformidade", "origin": "author_study",
        "authorEntity": "Conformidade", "methodology": "Exemplo matemático limitado",
        "sampling": "Dados sintéticos declarados", "calculations": "Sem qualificação científica",
        "composition": "additive_with_separate_offer",
        "applicationField": {"characteristics": [{"key": "area", "minimum": 0.5, "maximum": 2.5,
            "inputField": {"kind": "numeric", "unit": "m²", "minimum": 0.0, "maximum": 500.0}}],
            "typologies": ["DEMO"], "regions": ["DEMO"], "validFrom": "2022-01-01",
            "validUntil": "2028-12-31"},
        "ascertainedAt": "2022-01-01", "reviewedAt": "2022-10-06",
        "conditions": "Somente o domínio declarado", "limitations": "Sem parecer real",
        "evidenceRefs": []}))
    .expect("documento de fonte")
}

pub(super) fn source_version(source: Uuid, version: u32) -> SourceVersion {
    let document = source_document();
    let mut published = SourceVersion {
        source_id: source.to_string(),
        version,
        scope: Scope::Organization,
        appraisal_id: None,
        application: assess_application(&document, &[]),
        document,
        evidence_snapshots: vec![],
        actor_id: "conformance".into(),
        recorded_at: at(version),
        hash: String::new(),
        scientific_qualification: ScientificQualification::not_established(),
    };
    published.hash = published.publication_hash().expect("selo da fonte");
    published
}

pub(super) fn source<S: FactorSourceRepo>(store: &S, created: u32) -> Uuid {
    let id = Uuid::new_v4();
    let record = SourceRecord {
        id,
        scope: Scope::Organization,
        appraisal_id: None,
        created_at: at(created),
        versions: vec![source_version(id, 1)],
        withdrawals: vec![],
    };
    store.insert_factor_source(&record).expect("criar fonte");
    id
}

/// Withdrawal sealed as the service seals it, so the sealed read of the source confers it.
pub(super) fn withdrawal(source: Uuid) -> Withdrawal {
    crate::factor_sources::withdrawal(source, "Retirada de conformidade.", "conformance", &at(40))
        .expect("selar a retirada")
}

#[track_caller]
pub(super) fn assert_conflict<T: std::fmt::Debug>(result: Result<T>, what: &str) {
    assert!(
        matches!(result, Err(CoreError::Conflict(_))),
        "{what}: esperado conflito, veio {result:?}"
    );
}

#[track_caller]
pub(super) fn assert_not_found<T: std::fmt::Debug>(result: Result<T>, what: &str) {
    assert!(
        matches!(result, Err(CoreError::NotFound(_))),
        "{what}: esperado não encontrado, veio {result:?}"
    );
}
