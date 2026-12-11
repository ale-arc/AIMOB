//! SQL text of the published schema migrations. Each entry is immutable once released.

pub(super) const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS local_profile (
    id TEXT PRIMARY KEY CHECK (id = 'default'),
    evaluator_name TEXT NOT NULL DEFAULT '',
    professional_registration TEXT NOT NULL DEFAULT '',
    office_name TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS appraisals (
    id TEXT PRIMARY KEY,
    document TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    document_hash TEXT NOT NULL CHECK (length(document_hash) = 64),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS appraisal_revisions (
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0),
    document TEXT NOT NULL,
    document_hash TEXT NOT NULL CHECK (length(document_hash) = 64),
    justification TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (appraisal_id, revision)
);

CREATE TABLE IF NOT EXISTS evidence_files (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    base_revision INTEGER NOT NULL,
    reference TEXT NOT NULL,
    created_at TEXT NOT NULL,
    FOREIGN KEY (appraisal_id, base_revision) REFERENCES appraisal_revisions(appraisal_id, revision) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS executions (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    method TEXT NOT NULL CHECK (method IN ('regression', 'model-search', 'factors')),
    input TEXT NOT NULL,
    snapshot TEXT NOT NULL,
    input_hash TEXT NOT NULL CHECK (length(input_hash) = 64),
    snapshot_hash TEXT NOT NULL CHECK (length(snapshot_hash) = 64),
    engine_version TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'completed', 'failed', 'cancelled')),
    result TEXT,
    result_hash TEXT,
    error TEXT,
    created_at TEXT NOT NULL,
    completed_at TEXT,
    FOREIGN KEY (appraisal_id, revision) REFERENCES appraisal_revisions(appraisal_id, revision) ON DELETE CASCADE,
    CHECK (status <> 'completed' OR (result IS NOT NULL AND result_hash IS NOT NULL AND completed_at IS NOT NULL))
);

CREATE INDEX IF NOT EXISTS idx_executions_appraisal_created
    ON executions(appraisal_id, created_at DESC);

CREATE TABLE IF NOT EXISTS framing_reviews (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    execution_id TEXT NOT NULL REFERENCES executions(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL,
    document TEXT NOT NULL,
    document_hash TEXT NOT NULL CHECK (length(document_hash) = 64),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS decisions (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    execution_id TEXT NOT NULL REFERENCES executions(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL,
    document TEXT NOT NULL,
    document_hash TEXT NOT NULL CHECK (length(document_hash) = 64),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reports (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    decision_id TEXT NOT NULL REFERENCES decisions(id) ON DELETE CASCADE,
    execution_id TEXT NOT NULL REFERENCES executions(id) ON DELETE CASCADE,
    assembly_hash TEXT NOT NULL CHECK (length(assembly_hash) = 64),
    status TEXT NOT NULL CHECK (status IN ('ready', 'failed')),
    artifact TEXT,
    error TEXT,
    created_at TEXT NOT NULL,
    CHECK (status <> 'ready' OR artifact IS NOT NULL)
);

CREATE TRIGGER IF NOT EXISTS protect_appraisal_revisions_update
BEFORE UPDATE ON appraisal_revisions
BEGIN
    SELECT RAISE(ABORT, 'appraisal revisions are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_evidence_files_update
BEFORE UPDATE ON evidence_files
BEGIN
    SELECT RAISE(ABORT, 'evidence files are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_executions_terminal_update
BEFORE UPDATE ON executions
WHEN OLD.status IN ('completed', 'failed', 'cancelled')
BEGIN
    SELECT RAISE(ABORT, 'terminal execution is immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_framing_reviews_update
BEFORE UPDATE ON framing_reviews
BEGIN
    SELECT RAISE(ABORT, 'framing reviews are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_decisions_update
BEFORE UPDATE ON decisions
BEGIN
    SELECT RAISE(ABORT, 'decisions are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_reports_ready_update
BEFORE UPDATE ON reports
WHEN OLD.status = 'ready'
BEGIN
    SELECT RAISE(ABORT, 'ready reports are immutable');
END;
"#;

/// Memorized import mappings (#718): local user data, deletable, outside the sealed records.
pub(super) const MIGRATION_V2: &str = r#"
CREATE TABLE IF NOT EXISTS import_mapping_profiles (
    signature TEXT PRIMARY KEY CHECK (length(signature) = 64),
    profile TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

/// Versioned factor sources (F1): organization library and case studies. Versions and
/// withdrawals are append-only; a case study goes away with its case.
pub(super) const MIGRATION_V3: &str = r#"
CREATE TABLE IF NOT EXISTS factor_sources (
    id TEXT PRIMARY KEY,
    scope TEXT NOT NULL CHECK (scope IN ('organization', 'case')),
    appraisal_id TEXT REFERENCES appraisals(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    CHECK ((scope = 'case') = (appraisal_id IS NOT NULL))
);

CREATE TABLE IF NOT EXISTS factor_source_versions (
    source_id TEXT NOT NULL REFERENCES factor_sources(id) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK (version >= 1),
    publication TEXT NOT NULL,
    publication_hash TEXT NOT NULL CHECK (length(publication_hash) = 64),
    PRIMARY KEY (source_id, version)
);

CREATE TABLE IF NOT EXISTS factor_source_withdrawals (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES factor_sources(id) ON DELETE CASCADE,
    act TEXT NOT NULL,
    act_hash TEXT NOT NULL CHECK (length(act_hash) = 64),
    recorded_at TEXT NOT NULL
);

CREATE TRIGGER IF NOT EXISTS protect_factor_sources_update
BEFORE UPDATE ON factor_sources
BEGIN
    SELECT RAISE(ABORT, 'factor sources are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_factor_source_versions_update
BEFORE UPDATE ON factor_source_versions
BEGIN
    SELECT RAISE(ABORT, 'factor source versions are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_factor_source_withdrawals_update
BEFORE UPDATE ON factor_source_withdrawals
BEGIN
    SELECT RAISE(ABORT, 'factor source withdrawals are immutable');
END;
"#;

/// Individual factor sample acts (F4) and the receipt that commits them with one appraisal
/// revision. Both are append-only; they go away only with their case.
pub(super) const MIGRATION_V4: &str = r#"
CREATE TABLE IF NOT EXISTS factor_sample_receipts (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    command_hash TEXT NOT NULL CHECK (length(command_hash) = 64),
    document TEXT NOT NULL,
    document_hash TEXT NOT NULL CHECK (length(document_hash) = 64),
    recorded_at TEXT NOT NULL,
    UNIQUE (appraisal_id, idempotency_key)
);

CREATE TABLE IF NOT EXISTS factor_sample_acts (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    receipt_id TEXT NOT NULL REFERENCES factor_sample_receipts(id) ON DELETE CASCADE,
    act_order INTEGER NOT NULL CHECK (act_order > 0),
    element_id TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('exclude', 'retain', 'reintroduce')),
    document TEXT NOT NULL,
    document_hash TEXT NOT NULL CHECK (length(document_hash) = 64),
    recorded_at TEXT NOT NULL,
    UNIQUE (receipt_id, act_order)
);

CREATE TRIGGER IF NOT EXISTS protect_factor_sample_receipts_update
BEFORE UPDATE ON factor_sample_receipts
BEGIN
    SELECT RAISE(ABORT, 'factor sample receipts are immutable');
END;

CREATE TRIGGER IF NOT EXISTS protect_factor_sample_acts_update
BEFORE UPDATE ON factor_sample_acts
BEGIN
    SELECT RAISE(ABORT, 'factor sample acts are immutable');
END;
"#;

/// PDFs derived from a report DOCX by a local converter (#746), linked by the DOCX hash. The
/// PDF blob is content-addressed (`sha256/<pdf_sha256>.pdf`); rows go away only with the report.
pub(super) const MIGRATION_V5: &str = r#"
CREATE TABLE IF NOT EXISTS report_pdfs (
    id TEXT PRIMARY KEY,
    report_id TEXT NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
    docx_sha256 TEXT NOT NULL CHECK (length(docx_sha256) = 64),
    pdf_sha256 TEXT NOT NULL CHECK (length(pdf_sha256) = 64),
    pdf_size_bytes INTEGER NOT NULL CHECK (pdf_size_bytes > 0),
    converter TEXT NOT NULL CHECK (converter IN ('word', 'libreoffice')),
    converter_version TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_report_pdfs_report ON report_pdfs (report_id, created_at);

CREATE TRIGGER IF NOT EXISTS protect_report_pdfs_update
BEFORE UPDATE ON report_pdfs
BEGIN
    SELECT RAISE(ABORT, 'report pdfs are immutable');
END;
"#;

/// Factor evidence memories (F5, #707): one immutable DOCX evidence draft per command, bound to
/// the sealed IC80 execution it transcribes. The assembly is kept to re-verify the artifact.
pub(super) const MIGRATION_V6: &str = r#"
CREATE TABLE IF NOT EXISTS factor_documents (
    id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES appraisals(id) ON DELETE CASCADE,
    execution_id TEXT NOT NULL REFERENCES executions(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    command_hash TEXT NOT NULL CHECK (length(command_hash) = 64),
    assembly TEXT NOT NULL,
    assembly_hash TEXT NOT NULL CHECK (length(assembly_hash) = 64),
    artifact TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (appraisal_id, idempotency_key)
);

CREATE INDEX IF NOT EXISTS idx_factor_documents_appraisal
    ON factor_documents (appraisal_id, created_at);

CREATE TRIGGER IF NOT EXISTS protect_factor_documents_update
BEFORE UPDATE ON factor_documents
BEGIN
    SELECT RAISE(ABORT, 'factor documents are immutable');
END;
"#;

/// Versão do AIMOB que gerou cada laudo (#778). A montagem 7 a transcreve no conteúdo selado, e a
/// verificação a relê daqui em vez de usar a versão do binário atual. Laudos anteriores ficam com
/// `NULL` e continuam verificando pelas montagens 1 a 6. Coluna anulável: versões anteriores do
/// AIMOB a ignoram.
pub(super) const MIGRATION_V7: &str = r#"
ALTER TABLE reports ADD COLUMN app_version TEXT
    CHECK (app_version IS NULL OR length(app_version) > 0);
"#;

/// PDF/A evidence of a derived PDF (#48): the declared part and level, the validator and its
/// version, the result and the content-addressed JSON report (`sha256/<hash>.json`). Rows from
/// before this migration keep every column NULL and read as not PDF/A. The last column's CHECK
/// ties them together: no part means nothing else; `nao_validado` carries no validator nor
/// report; a verdict carries both.
pub(super) const MIGRATION_V8: &str = r#"
ALTER TABLE report_pdfs ADD COLUMN pdfa_part INTEGER
    CHECK (pdfa_part IS NULL OR pdfa_part IN (1, 2));
ALTER TABLE report_pdfs ADD COLUMN pdfa_level TEXT
    CHECK (pdfa_level IS NULL OR pdfa_level = 'b');
ALTER TABLE report_pdfs ADD COLUMN pdfa_validator TEXT
    CHECK (pdfa_validator IS NULL OR pdfa_validator = 'verapdf');
ALTER TABLE report_pdfs ADD COLUMN pdfa_validator_version TEXT;
ALTER TABLE report_pdfs ADD COLUMN pdfa_report_sha256 TEXT
    CHECK (pdfa_report_sha256 IS NULL OR length(pdfa_report_sha256) = 64);
ALTER TABLE report_pdfs ADD COLUMN pdfa_report_size_bytes INTEGER
    CHECK (pdfa_report_size_bytes IS NULL OR pdfa_report_size_bytes > 0);
ALTER TABLE report_pdfs ADD COLUMN pdfa_result TEXT
    CHECK (
        (pdfa_part IS NULL AND pdfa_level IS NULL AND pdfa_result IS NULL
            AND pdfa_validator IS NULL AND pdfa_validator_version IS NULL
            AND pdfa_report_sha256 IS NULL AND pdfa_report_size_bytes IS NULL)
        OR (pdfa_part IS NOT NULL AND pdfa_level IS NOT NULL AND pdfa_result = 'nao_validado'
            AND pdfa_validator IS NULL AND pdfa_validator_version IS NULL
            AND pdfa_report_sha256 IS NULL AND pdfa_report_size_bytes IS NULL)
        OR (pdfa_part IS NOT NULL AND pdfa_level IS NOT NULL
            AND pdfa_result IN ('conforme', 'reprovado')
            AND pdfa_validator IS NOT NULL AND pdfa_validator_version IS NOT NULL
            AND pdfa_report_sha256 IS NOT NULL AND pdfa_report_size_bytes IS NOT NULL)
    );
"#;
