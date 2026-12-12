use aimob_core::models::{ExecutionMethod, ExecutionStatus};
use aimob_core::{
    AppraisalHistoryItem, AppraisalListItem, AppraisalRevision, BACKUP_FORMAT_VERSION,
    DecisionInput, Execution, FramingReview, FramingReviewInput, LocalProfileInput, Report,
    SealedListItem,
    backup::BackupEntryKind,
    domain::Document,
    dossier::{Inspection, InspectionStatus},
    framing::{AdditionalRequirement, DiagnosticReview, ItemJudgment, Statement},
    report_pdf::{
        ConverterDetector, ConverterInfo, ConverterKind, NO_CONVERTER_REASON, PdfConverter,
    },
    report_requirements::ReportModality::Full,
    sample_import::{
        Choice, Decision as ImportDecision, ImportInput, Mapping, Mode, StateEncoding,
    },
    sha256_hex,
};
use aimob_desktop::{
    commands::{UploadEvidenceRequest, ops},
    error::ErrorCode,
    files::{
        MAX_EVIDENCE_BYTES, default_report_filename, materialize_preview_file, read_bounded_file,
        sanitize_file_stem, verified_extension, write_exported_docx,
    },
    state::DesktopState,
};
use aimob_engine::{linear::framing::FoundationGrade, report::validate_docx_invariants};
use serde_json::json;
use std::{fs, path::Path, sync::Arc};
use tauri::webview::PageLoadEvent;
use tempfile::tempdir;
use uuid::Uuid;

use crate::{journey, wire::WireFixtures};

/// Completa o que o laudo completo exige do caso: justificativa do método e categoria de Y.
fn complete_report_fields(doc: &mut Document) {
    doc.method_justification = "Mercado com dados homogêneos suficientes para inferência.".into();
    doc.dependent_category = Some("unit".into());
    doc.base_variable = Some("area".into());
}

/// Registra a coerência lida numa regressão e executa de novo sobre a revisão com o veredito: o
/// laudo completo exige a manifestação de coerência da execução da decisão.
async fn with_coherence_verdict(
    state: &DesktopState,
    appraisal: aimob_core::Appraisal,
    first: aimob_core::Execution,
) -> (aimob_core::Appraisal, aimob_core::Execution) {
    let appraisal_id = appraisal.id.to_string();
    let mut doc = appraisal.document.clone();
    doc.model_coherence = vec![aimob_core::model_behavior::CoherenceVerdict {
        variable: "area".into(),
        verdict: aimob_core::model_behavior::CoherenceVerdictKind::Coherent,
        justification: "Sinal e elasticidade da área coerentes com o mercado local.".into(),
        execution_id: first.id,
        result_hash: first.result_hash.clone().expect("selo do resultado"),
    }];
    let updated = ops::update_appraisal(
        state,
        &appraisal_id,
        appraisal.revision,
        doc,
        "Coerência do modelo registrada.",
    )
    .await
    .expect("veredito de coerência");
    let execution = ops::run_method(state, &appraisal_id, "regression", updated.revision)
        .await
        .expect("regressão final");
    assert_eq!(execution.result_hash, first.result_hash);
    (updated, execution)
}

const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nmock-photo-evidence";
const PROFILE_HASH: &str = "9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151";

pub(crate) fn sample_document(subject_id: Uuid) -> Document {
    let sample: Vec<_> = (0..12)
        .map(|i| {
            let area = 60.0 + (i as f64) * 5.0;
            let noise = if i % 2 == 0 { 8.0 } else { -8.0 };
            let unit_price = 5000.0 + 30.0 * area + noise;
            json!({
                "id": format!("E-{}", i + 1),
                "values": { "area": area, "unit_price": unit_price },
                "excluded": false,
                "justification": "",
                "source": format!("Imobiliária Modelo {}", i + 1),
                "collectedAt": "2026-11-15",
                "dataNature": "offer"
            })
        })
        .collect();

    serde_json::from_value(json!({
        "title": "Apartamento SQN 210 Asa Norte",
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação judicial de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {
            "key": "unit_price",
            "label": "Valor unitário",
            "unit": "R$/m²",
            "representation": "quantitative"
        },
        "variables": [
            {
                "key": "area",
                "label": "Área privativa",
                "unit": "m²",
                "representation": "quantitative"
            }
        ],
        "subjects": [
            {
                "id": subject_id,
                "designation": "Apartamento 302",
                "values": { "area": 87.5 },
                "dossier": {
                    "characterization": {
                        "address": "SQN 210 Bloco A Ap 302, Brasília/DF",
                        "registration": "Matrícula 12.345 — 2º Ofício",
                        "documentaryDescription": "Apartamento residencial de 87,50 m² privativos.",
                        "physicalDescription": "Três quartos, sala, cozinha, dois banheiros e vaga.",
                        "occupation": "Ocupado pelo proprietário"
                    },
                    "assumptions": "Presume-se regularidade dominial da matrícula.",
                    "limitations": "Vistoria visual sem ensaios destrutivos."
                }
            }
        ],
        "sample": sample,
        "independentVariables": ["area"],
        "transformations": { "area": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null,
        "requester": {
            "name": "Vara Cível de Exemplo",
            "identification": "Processo 0000000-00.2026.0.00.0000",
            "contact": "pericias@example.com"
        },
        "marketDiagnosis": {
            "text": "Mercado residencial com liquidez regular e demanda estável na Asa Norte.",
            "subjectIds": [subject_id]
        }
    }))
    .expect("valid sample document")
}

#[test]
fn opening_leaves_the_orphan_sweep_to_the_background() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("first open");
    let orphan = state.blobs_dir().join("sha256").join(format!("{}.png", sha256_hex(b"orfao")));
    fs::write(&orphan, b"orfao").expect("orphan left by an interrupted deletion");
    drop(state);

    let state = DesktopState::open_in_dir(dir.path()).expect("reopen");
    assert!(orphan.exists(), "a abertura não espera a varredura");

    aimob_desktop::on_window_page_load(&state, PageLoadEvent::Finished);
    state.service().wait_for_orphan_sweep();
    assert!(!orphan.exists(), "a varredura depois da janela pronta deveria remover o arquivo");
}

/// The opening sweep waits for the window to finish loading, and a reload does not repeat it (#110).
#[test]
fn opening_sweep_runs_once_the_window_has_loaded_and_not_on_reloads() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("open");
    let orphan_named = |name: &str| {
        let path =
            state.blobs_dir().join("sha256").join(format!("{}.png", sha256_hex(name.as_bytes())));
        fs::write(&path, name).expect("orphan left by an interrupted deletion");
        path
    };
    let first = orphan_named("antes-da-janela");

    aimob_desktop::on_window_page_load(&state, PageLoadEvent::Started);
    state.service().wait_for_orphan_sweep();
    assert!(first.exists(), "a página ainda carrega: a varredura espera a janela pronta");

    aimob_desktop::on_window_page_load(&state, PageLoadEvent::Finished);
    state.service().wait_for_orphan_sweep();
    assert!(!first.exists(), "a janela pronta pede a varredura de abertura");

    let second = orphan_named("depois-do-recarregamento");
    aimob_desktop::on_window_page_load(&state, PageLoadEvent::Finished);
    state.service().wait_for_orphan_sweep();
    assert!(second.exists(), "recarregar a página não repete a varredura de abertura");
}

#[test]
fn open_in_dir_collects_temporaries_a_crash_left_and_keeps_recent_ones() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("first open");
    let sha_dir = state.blobs_dir().join("sha256");
    drop(state);
    let abandoned = sha_dir.join(".tmpQueda");
    let in_progress = sha_dir.join(".tmpOutroProcesso");
    fs::write(&abandoned, b"meia gravacao").expect("temporary left by a crash");
    fs::write(&in_progress, b"gravando").expect("temporary of another open AIMOB");
    fs::File::options()
        .write(true)
        .open(&abandoned)
        .and_then(|file| {
            file.set_modified(
                std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 3600),
            )
        })
        .expect("age the abandoned temporary");

    DesktopState::open_in_dir(dir.path()).expect("reopen");

    assert!(!abandoned.exists(), "a abertura deveria remover o temporário abandonado");
    assert!(in_progress.exists(), "um temporário recente pode estar em uso e fica");
}

#[test]
fn open_in_dir_initializes_wal_database_and_blob_store_on_clean_directory() {
    let dir = tempdir().expect("tempdir");
    let app_dir = dir.path().join("aimob-data");

    let state = DesktopState::open_in_dir(&app_dir).expect("desktop state should initialize");
    assert_eq!(state.data_dir(), app_dir.as_path());
    assert!(state.db_path().is_file(), "aimob.db should exist");
    assert!(state.blobs_dir().join("sha256").is_dir(), "blobs/sha256 should exist");

    let header = fs::read(state.db_path()).expect("read sqlite header");
    assert!(header.len() >= 20, "sqlite file should have full header");
    assert_eq!(&header[..16], b"SQLite format 3\0");
    assert_eq!(header[18], 2, "sqlite write format version should be WAL (2)");
    assert_eq!(header[19], 2, "sqlite read format version should be WAL (2)");

    let profile = state.service().get_local_profile().expect("default profile readable");
    assert_eq!(profile.evaluator_name, "");

    let err =
        DesktopState::open_in_dir(Path::new("")).err().expect("empty data directory must fail");
    assert_eq!(err.code, ErrorCode::Invalid);
}

#[test]
fn files_module_sanitizes_materializes_and_exports_safely() {
    assert_eq!(verified_extension("application/pdf").expect("pdf"), "pdf");
    assert_eq!(verified_extension("image/png").expect("png"), "png");
    assert_eq!(verified_extension("image/jpeg").expect("jpg"), "jpg");
    assert_eq!(
        verified_extension(
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        )
        .expect("docx"),
        "docx"
    );
    assert_eq!(
        verified_extension("application/x-msdownload").expect_err("exe rejected").code,
        ErrorCode::Invalid
    );

    assert_eq!(sanitize_file_stem("../../etc/passwd.pdf", "evidencia"), "passwd");
    assert_eq!(sanitize_file_stem("CON.pdf", "evidencia"), "arquivo-CON");
    assert_eq!(sanitize_file_stem("laudo:final*v1?.docx", "laudo"), "laudo_final_v1_");
    assert_eq!(sanitize_file_stem("...", "evidencia"), "evidencia");

    let id = Uuid::parse_str("12345678-1234-4123-8123-1234567890ab").expect("uuid");
    assert_eq!(default_report_filename(id), "aimob-laudo-12345678.docx");

    let dir = tempdir().expect("tempdir");
    let preview_root = dir.path().join("preview");
    let sha = "a".repeat(64);
    let pdf_bytes = b"%PDF-1.7\nhello";

    let first = materialize_preview_file(
        &preview_root,
        "evidence",
        &sha,
        "../../matricula:01.pdf",
        "application/pdf",
        pdf_bytes,
    )
    .expect("first materialize");
    assert_eq!(first.file_name, "matricula_01.pdf");
    assert_eq!(fs::read(&first.path).expect("read preview"), pdf_bytes);

    let second = materialize_preview_file(
        &preview_root,
        "evidence",
        &sha,
        "../../matricula:01.pdf",
        "application/pdf",
        pdf_bytes,
    )
    .expect("idempotent materialize");
    assert_eq!(second.path, first.path);

    let exported_no_ext = dir.path().join("exports").join("laudo-final");
    let final_path = write_exported_docx(&exported_no_ext, b"PK\x03\x04docx").expect("export");
    assert_eq!(final_path.extension().and_then(|e| e.to_str()), Some("docx"));
    assert_eq!(fs::read(&final_path).expect("read exported"), b"PK\x03\x04docx");

    assert_eq!(
        read_bounded_file(Path::new(""), MAX_EVIDENCE_BYTES).expect_err("empty").code,
        ErrorCode::Invalid
    );
    assert_eq!(
        read_bounded_file(&dir.path().join("missing.pdf"), MAX_EVIDENCE_BYTES)
            .expect_err("missing")
            .code,
        ErrorCode::NotFound
    );
}

#[tokio::test]
async fn profile_appraisal_crud_history_and_sample_import_commands_work() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("open state");

    let initial_profile = ops::get_local_profile(&state).await.expect("get profile");
    assert!(initial_profile.evaluator_name.is_empty());

    let saved_profile = ops::save_local_profile(
        &state,
        LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        },
    )
    .await
    .expect("save profile");
    assert_eq!(saved_profile.evaluator_name, "Ana Mendes");

    let subject_id = Uuid::new_v4();
    let created =
        ops::create_appraisal(&state, sample_document(subject_id)).await.expect("create appraisal");
    let appraisal_id = created.id.to_string();
    assert_eq!(created.revision, 1);

    let listed = ops::list_appraisals(&state).await.expect("list appraisals");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].appraisal_id(), created.id);

    let fetched = ops::get_appraisal(&state, &appraisal_id).await.expect("get appraisal");
    assert_eq!(fetched.document_hash, created.document_hash);

    let invalid_id_err = ops::get_appraisal(&state, "nao-eh-uuid").await.expect_err("invalid uuid");
    assert_eq!(invalid_id_err.code, ErrorCode::Invalid);

    let mut updated_doc = fetched.document.clone();
    updated_doc.title = "Apartamento SQN 210 Atualizado".into();
    let updated = ops::update_appraisal(
        &state,
        &appraisal_id,
        1,
        updated_doc.clone(),
        "Revisão de título da avaliação.",
    )
    .await
    .expect("update appraisal");
    assert_eq!(updated.revision, 2);

    let stale_err = ops::update_appraisal(
        &state,
        &appraisal_id,
        1,
        updated_doc,
        "Tentativa com revisão obsoleta.",
    )
    .await
    .expect_err("stale revision must conflict");
    assert_eq!(stale_err.code, ErrorCode::Conflict);

    let history = ops::list_appraisal_history(&state, &appraisal_id).await.expect("history");
    assert_eq!(history.len(), 2);

    let import_input = ImportInput {
        csv: "id;area;unit_price\nE-13;120;8500".into(),
        mapping: Mapping {
            id_column: "id".into(),
            state_column: None,
            justification_column: None,
            state_encoding: StateEncoding::Canonical,
            version: 1,
            columns: Vec::new(),
        },
        mode: Mode::Merge,
        source: None,
    };
    let import_reason = "Inclusão de elemento amostral adicional via CSV.";
    let preview =
        ops::preview_sample_import(&state, &appraisal_id, 2, &import_input, &[], import_reason)
            .await
            .expect("preview sample import");
    assert!(preview.can_confirm);
    assert_eq!(preview.after.active, 13);

    let blank_hash_err = ops::confirm_sample_import(
        &state,
        &appraisal_id,
        2,
        &import_input,
        "   ",
        &[ImportDecision {
            id: "E-13".into(),
            choice: Some(Choice::Incoming),
            duplicate: None,
            justification: "Confirmação explícita da importação.".into(),
        }],
        import_reason,
    )
    .await
    .expect_err("blank previewHash rejected");
    assert_eq!(blank_hash_err.code, ErrorCode::Invalid);

    let confirmed = ops::confirm_sample_import(
        &state,
        &appraisal_id,
        2,
        &import_input,
        &preview.hash,
        &[],
        import_reason,
    )
    .await
    .expect("confirm sample import");
    assert_eq!(confirmed.revision, 3);
    assert_eq!(confirmed.document.sample.len(), 13);

    ops::delete_appraisal(&state, &appraisal_id).await.expect("delete appraisal");
    assert!(ops::list_appraisals(&state).await.expect("empty list").is_empty());
}

#[tokio::test]
async fn evidence_upload_open_and_run_method_enforce_validation_and_integrity() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path().join("app-data")).expect("open state");
    let subject_id = Uuid::new_v4();
    let created =
        ops::create_appraisal(&state, sample_document(subject_id)).await.expect("create appraisal");
    let appraisal_id = created.id.to_string();

    let neither_err = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Vistoria".into(),
            original_name: "foto.png".into(),
            media_type: "image/png".into(),
            bytes: None,
            file_path: None,
        },
    )
    .await
    .expect_err("neither bytes nor filePath rejected");
    assert_eq!(neither_err.code, ErrorCode::Invalid);

    let both_err = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Vistoria".into(),
            original_name: "foto.png".into(),
            media_type: "image/png".into(),
            bytes: Some(b"\x89PNG\r\n\x1a\ninline".to_vec()),
            file_path: Some("some/file.png".into()),
        },
    )
    .await
    .expect_err("both bytes and filePath rejected");
    assert_eq!(both_err.code, ErrorCode::Invalid);

    let missing_file_err = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Vistoria".into(),
            original_name: "foto.png".into(),
            media_type: "image/png".into(),
            bytes: None,
            file_path: Some(dir.path().join("nao-existe.png").to_string_lossy().into_owned()),
        },
    )
    .await
    .expect_err("missing file rejected");
    assert_eq!(missing_file_err.code, ErrorCode::NotFound);

    let unsafe_name_err = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Foto inline".into(),
            original_name: "../../fachada.png".into(),
            media_type: "image/png".into(),
            bytes: Some(b"\x89PNG\r\n\x1a\nfachada-bytes".to_vec()),
            file_path: None,
        },
    )
    .await
    .expect_err("path separators in originalName rejected");
    assert_eq!(unsafe_name_err.code, ErrorCode::Invalid);

    let png_bytes = b"\x89PNG\r\n\x1a\nfachada-bytes".to_vec();
    let inline_ref = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Foto inline".into(),
            original_name: "fachada.png".into(),
            media_type: "image/png".into(),
            bytes: Some(png_bytes.clone()),
            file_path: None,
        },
    )
    .await
    .expect("inline upload succeeds");

    let pdf_path = dir.path().join("matricula-original.pdf");
    let pdf_bytes = b"%PDF-1.7\nconteudo-matricula".to_vec();
    fs::write(&pdf_path, &pdf_bytes).expect("write temp pdf");
    let file_ref = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Cartório local".into(),
            original_name: "CON.pdf".into(),
            media_type: "application/pdf".into(),
            bytes: None,
            file_path: Some(pdf_path.to_string_lossy().into_owned()),
        },
    )
    .await
    .expect("filePath upload succeeds");

    let mut doc = created.document.clone();
    doc.evidence.push(inline_ref.clone());
    doc.evidence.push(file_ref.clone());
    let updated = ops::update_appraisal(
        &state,
        &appraisal_id,
        1,
        doc,
        "Vinculação de evidências fotográfica e documental.",
    )
    .await
    .expect("update appraisal with evidences");
    assert_eq!(updated.revision, 2);

    let opened_first = ops::prepare_open_evidence(
        &state,
        &appraisal_id,
        2,
        &subject_id.to_string(),
        &file_ref.id.to_string(),
    )
    .await
    .expect("prepare open evidence");
    assert_eq!(opened_first.file_name, "arquivo-CON.pdf");
    assert_eq!(fs::read(&opened_first.path).expect("read preview pdf"), pdf_bytes);

    let opened_second = ops::prepare_open_evidence(
        &state,
        &appraisal_id,
        2,
        &subject_id.to_string(),
        &file_ref.id.to_string(),
    )
    .await
    .expect("idempotent prepare open evidence");
    assert_eq!(opened_second.path, opened_first.path);

    let invalid_method = ops::run_method(&state, &appraisal_id, "xgboost", 2)
        .await
        .expect_err("invalid method rejected");
    assert_eq!(invalid_method.code, ErrorCode::Invalid);
    assert_eq!(invalid_method.message, "Método não reconhecido: xgboost");

    let execution =
        ops::run_method(&state, &appraisal_id, "regression", 2).await.expect("run regression");
    assert_eq!(execution.status, ExecutionStatus::Completed);
    assert_eq!(execution.method, ExecutionMethod::Regression);
    let executions = ops::list_executions(&state, &appraisal_id).await.expect("list executions");
    assert_eq!(executions.len(), 1);
    assert_eq!(executions[0].verified().expect("verified").id, execution.id);

    let curve =
        ops::response_curve(&state, &execution.id.to_string(), &subject_id.to_string(), "area")
            .await
            .expect("response curve");
    assert_eq!(curve["variable"], "area");
    assert!(curve["points"].as_array().is_some_and(|points| points.len() >= 15));
    let bad_subject = ops::response_curve(&state, &execution.id.to_string(), "x", "area")
        .await
        .expect_err("invalid subject id rejected");
    assert_eq!(bad_subject.code, ErrorCode::Invalid);

    // Tamper stored evidence blob on disk -> integrity failure on open.
    let blob_path = state.blobs_dir().join(&file_ref.artifact.path);
    fs::write(&blob_path, b"%PDF-1.7\nadulterado").expect("tamper blob");
    let tampered_err = ops::prepare_open_evidence(
        &state,
        &appraisal_id,
        2,
        &subject_id.to_string(),
        &file_ref.id.to_string(),
    )
    .await
    .expect_err("tampered blob must fail integrity");
    assert_eq!(tampered_err.code, ErrorCode::Integrity);
}

fn valid_diagnostics(evidence_id: Uuid) -> Vec<DiagnosticReview> {
    [
        ("normality", "graphical", "NBR2-A.2"),
        ("homoscedasticity", "graphical", "NBR2-A.2"),
        ("influence", "graphical", "NBR2-A.2"),
        ("autocorrelation", "graphical", "NBR2-A.2.1.4"),
        ("multicollinearity", "graphical", "NBR2-A.2"),
        ("outliers", "graphical", "NBR2-A.2"),
        ("robust_comparison", "manual", "NBR2-A.2"),
    ]
    .into_iter()
    .map(|(key, procedure, reference)| DiagnosticReview {
        evidence_ref: None,
        key: key.into(),
        procedure: procedure.into(),
        conclusion: "accepted_with_limitations".into(),
        statement: Statement {
            justification: format!(
                "Conferência técnica do diagnóstico {key} com exame completo da memória."
            ),
            references: vec![reference.into()],
            evidence_ids: vec![evidence_id],
        },
    })
    .collect()
}

#[tokio::test]
async fn framing_decision_and_docx_report_export_and_open_end_to_end() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path().join("app-data")).expect("open state");

    ops::save_local_profile(
        &state,
        LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        },
    )
    .await
    .expect("save profile");

    let subject_id = Uuid::new_v4();
    let created =
        ops::create_appraisal(&state, sample_document(subject_id)).await.expect("create appraisal");
    let appraisal_id = created.id.to_string();

    let evidence = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: 1,
            subject_ids: vec![subject_id.to_string()],
            origin: "Fotografia de fachada e vistoria local".into(),
            original_name: "fachada.png".into(),
            media_type: "image/png".into(),
            bytes: Some(PNG_BYTES.to_vec()),
            file_path: None,
        },
    )
    .await
    .expect("upload photo evidence");
    let evidence_id = evidence.id;

    let mut doc = created.document;
    doc.evidence.push(evidence);
    for element in &mut doc.sample {
        element.address = Some(format!("Quadra SQN 210, elemento {}", element.id));
        element.observed_locally = true;
        element.photo_evidence_ids = vec![evidence_id];
    }
    if let Some(dossier) = doc.subjects[0].dossier.as_mut() {
        dossier.inspection = Some(Inspection {
            status: InspectionStatus::Performed,
            performed_at: Some("2026-11-18".into()),
            responsible: "Ana Mendes".into(),
            reason: String::new(),
            limitations: "Sem acesso à cobertura técnica.".into(),
            evidence_ids: vec![evidence_id],
            scope: None,
            inspector: None,
        });
        let keys: Vec<_> = doc.variables.iter().map(|v| v.key.clone()).collect();
        for key in keys {
            dossier
                .characterization
                .value_origins
                .insert(key, aimob_core::characterization::ValueOrigin::Inspection);
        }
    }
    complete_report_fields(&mut doc);
    let updated = ops::update_appraisal(
        &state,
        &appraisal_id,
        1,
        doc,
        "Inclusão de evidência fotográfica e vistoria.",
    )
    .await
    .expect("update appraisal");

    let first = ops::run_method(&state, &appraisal_id, "regression", updated.revision)
        .await
        .expect("run regression");
    let (_, execution) = with_coherence_verdict(&state, updated, first).await;
    let result = execution.result.as_ref().expect("regression result");
    let point_estimate =
        result["projections"][0]["point_estimate"].as_f64().expect("point estimate");

    let additional_requirements = [
        "full_report_modality",
        "model_market_coherence_and_elasticities",
        "complete_market_addresses_and_sources",
        "adopted_central_tendency",
    ]
    .into_iter()
    .map(|key| AdditionalRequirement {
        key: key.into(),
        statement: Statement {
            justification: format!(
                "Requisito adicional {key} verificado e comprovado nos autos do caso."
            ),
            references: vec!["NBR2-9.2.1.1".into()],
            evidence_ids: vec![evidence_id],
        },
    })
    .collect();

    let review =
        ops::record_framing_review(
            &state,
            &appraisal_id,
            FramingReviewInput {
                requirements_ref: None,
                execution_id: execution.id,
                subject_id,
                result_hash: execution.result_hash.clone().expect("result hash"),
                snapshot_hash: execution.snapshot_hash.clone(),
                profile_hash: PROFILE_HASH.into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                final_grade: Some(FoundationGrade::Three),
                justification:
                    "Enquadramento em Grau III sustentado pelos seis itens e requisitos 9.2.1.1."
                        .into(),
                item_judgments: vec![
                    ItemJudgment {
                        item_id: "1".into(),
                        grade: Some(FoundationGrade::Three),
                        statement: Statement {
                            justification:
                                "Caracterização completa do avaliando com todas as variáveis."
                                    .into(),
                            references: vec!["NBR2-9.2.1-T1:item1".into()],
                            evidence_ids: vec![evidence_id],
                        },
                    },
                    ItemJudgment {
                        item_id: "3".into(),
                        grade: Some(FoundationGrade::Three),
                        statement: Statement {
                            justification:
                                "Identificação local e fotográfica completa de todos os dados."
                                    .into(),
                            references: vec!["NBR2-9.2.1-T1:item3".into()],
                            evidence_ids: vec![evidence_id],
                        },
                    },
                ],
                diagnostic_reviews: valid_diagnostics(evidence_id),
                additional_requirements,
                precision_justification: None,
                transformed_estimand: None,
                source_review_id: None,
            },
        )
        .await
        .expect("record framing review");

    let reviews = ops::list_framing_reviews(&state, &appraisal_id).await.expect("list reviews");
    assert_eq!(reviews.len(), 1);
    assert_eq!(reviews[0].verified().expect("verified").id, review.id);

    let basis = ops::adoption_basis(
        &state,
        &appraisal_id,
        &execution.id.to_string(),
        &subject_id.to_string(),
    )
    .await
    .expect("adoption basis");
    assert_eq!(basis.point_estimate, format!("{point_estimate:.8}"));
    assert!(
        ops::adoption_basis(&state, &appraisal_id, "x", &subject_id.to_string()).await.is_err()
    );
    assert!(ops::list_decisions(&state, &appraisal_id).await.expect("list").is_empty());

    let decision = ops::record_decision(
        &state,
        &appraisal_id,
        DecisionInput {
            execution_id: execution.id,
            subject_id,
            value: basis.point_estimate.clone(),
            justification: "Adoção integral da estimativa de tendência central conforme Grau III."
                .into(),
            professional_name: String::new(),
            professional_registration: String::new(),
            framing_review_id: Some(review.id),
            arbitration_insufficiency: None,
        },
    )
    .await
    .expect("record decision");

    let decisions = ops::list_decisions(&state, &appraisal_id).await.expect("list decisions");
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].verified().expect("verified").id, decision.id);

    let report = ops::generate_report_docx(&state, &appraisal_id, &decision.id.to_string(), Full)
        .await
        .expect("generate docx report");
    assert_eq!(report.status, "ready");
    let artifact = report.artifact.as_ref().expect("report artifact");

    let reports = ops::list_reports(&state, &appraisal_id).await.expect("list reports");
    assert_eq!(reports.len(), 1);
    assert_eq!(verified(&reports[0]).id, report.id);

    let report_id = report.id.to_string();
    let export_target = dir.path().join("exports").join("laudo-oficial");
    let export_res = ops::export_report_docx_to_path(&state, &report_id, &export_target)
        .await
        .expect("export docx report");
    assert!(export_res.exported);
    let exported_path = export_res.path.expect("exported path");
    assert!(exported_path.ends_with(".docx"));
    let exported_bytes = fs::read(&exported_path).expect("read exported docx");
    assert_eq!(exported_bytes.len(), export_res.size_bytes);
    assert_eq!(export_res.sha256, artifact.sha256);
    validate_docx_invariants(&exported_bytes).expect("exported docx invariants");

    assert_eq!(
        ops::export_report_docx_to_path(&state, &report_id, Path::new("   "))
            .await
            .expect_err("blank export path")
            .code,
        ErrorCode::Invalid
    );
    assert_eq!(
        ops::export_report_docx_to_path(&state, &report_id, dir.path())
            .await
            .expect_err("directory export path")
            .code,
        ErrorCode::Invalid
    );

    let opened_first =
        ops::prepare_open_report_docx(&state, &report_id).await.expect("prepare open docx");
    assert_eq!(opened_first.file_name, default_report_filename(report.id));
    assert_eq!(opened_first.sha256, artifact.sha256);
    let opened_bytes = fs::read(&opened_first.path).expect("read preview docx");
    validate_docx_invariants(&opened_bytes).expect("preview docx invariants");

    let opened_second = ops::prepare_open_report_docx(&state, &report_id)
        .await
        .expect("idempotent prepare open docx");
    assert_eq!(opened_second.path, opened_first.path);

    let docx_blob_path = state.blobs_dir().join(&artifact.path);
    fs::write(&docx_blob_path, b"not-a-valid-docx").expect("tamper docx blob");
    let tampered_docx_err = ops::prepare_open_report_docx(&state, &report_id)
        .await
        .expect_err("tampered docx blob fails integrity");
    assert_eq!(tampered_docx_err.code, ErrorCode::Integrity);
}

/// The record of a list item; the journeys never tamper with what they list.
fn verified<T>(item: &SealedListItem<T>) -> &T {
    item.verified().expect("the journey never tampers with a record")
}

/// The core's own list item for a record diverging from its seal.
fn divergent_item<T>(id: Uuid, reason: &str) -> SealedListItem<T> {
    SealedListItem::IntegrityIncident { id, reason: reason.into() }
}

#[tokio::test]
async fn full_offline_journey_through_backup_and_clean_directory_restore() {
    let source_dir = tempdir().expect("source tempdir");
    let state = DesktopState::open_in_dir(source_dir.path().join("app-data"))
        .expect("open state")
        .with_converter_detector(Arc::new(FakeDetector(true)));
    let clean_dir = tempdir().expect("clean restore tempdir");
    let mut wire = WireFixtures::new(&[source_dir.path(), clean_dir.path()]);

    // 1. Local evaluator profile
    let profile_input = LocalProfileInput {
        evaluator_name: "Ana Mendes".into(),
        professional_registration: "CREA-DF 12345/D".into(),
        office_name: "Mendes Engenharia".into(),
        city: "Brasília".into(),
    };
    wire.command("save_local_profile", json!({ "input": profile_input }), "localProfile");
    let profile = ops::save_local_profile(&state, profile_input).await.expect("save profile");
    assert_eq!(profile.evaluator_name, "Ana Mendes");
    wire.record_probed("localProfile", &profile);
    wire.command("get_local_profile", json!({}), "localProfile");
    let app_info = ops::app_info();
    assert_eq!(app_info.app_version, env!("CARGO_PKG_VERSION"));
    wire.command("get_app_info", json!({}), "appInfo");
    wire.record_probed("appInfo", &app_info);
    let preferences = aimob_desktop::updates::UpdatePreferences { check_on_startup: false };
    wire.command(
        "save_update_preferences",
        json!({ "preferences": preferences }),
        "updatePreferences",
    );
    let preferences =
        ops::save_update_preferences(&state, preferences).expect("save update preferences");
    wire.command("get_update_preferences", json!({}), "updatePreferences");
    assert_eq!(ops::get_update_preferences(&state), preferences);
    wire.record_probed("updatePreferences", &preferences);
    // The check against a served manifest lives in `updates_integration.rs`; here only its shape.
    wire.command("check_for_update", json!({}), "updateCheck");
    wire.record_probed(
        "updateCheck",
        &aimob_desktop::updates::UpdateCheck {
            available: Some(aimob_desktop::updates::AvailableUpdate {
                version: "99.0.0".into(),
                notes: Some("Correções do laudo.".into()),
                published_at: Some("2026-12-01T12:00:00Z".into()),
            }),
            ..aimob_desktop::updates::UpdateCheck::without_update(
                aimob_desktop::updates::UpdateStatus::Available,
            )
        },
    );
    for status in [
        aimob_desktop::updates::UpdateStatus::Disabled,
        aimob_desktop::updates::UpdateStatus::UpToDate,
        aimob_desktop::updates::UpdateStatus::Unavailable,
    ] {
        wire.add_variants(
            "updateCheck",
            &aimob_desktop::updates::UpdateCheck::without_update(status),
        );
    }
    wire.command("install_update", json!({ "version": "99.0.0" }), "installUpdateResult");
    wire.record_probed(
        "installUpdateResult",
        &aimob_desktop::updates::InstallUpdateResult {
            version: "99.0.0".into(),
            backup_path: state
                .backups_dir()
                .join("aimob-pre-update-99.0.0-20261201-120000.zip")
                .to_string_lossy()
                .into_owned(),
        },
    );

    wire.command("get_periodic_backup", json!({}), "periodicBackup");
    let periodic = ops::get_periodic_backup(&state).await.expect("periodic backup status");
    let periodic_folder = source_dir.path().join("backups-periodicos");
    wire.command(
        "pick_periodic_backup_folder",
        json!({ "folderPath": periodic_folder }),
        "pickedFolder",
    );
    wire.record_probed("pickedFolder", &Some(periodic_folder.clone()));
    let periodic_preferences = aimob_desktop::periodic_backup::PeriodicBackupPreferences {
        folder: Some(periodic_folder),
        ..periodic.preferences
    };
    wire.command(
        "save_periodic_backup_preferences",
        json!({ "preferences": periodic_preferences }),
        "periodicBackup",
    );
    let periodic = ops::save_periodic_backup_preferences(&state, periodic_preferences)
        .await
        .expect("save periodic backup preference");
    // The backup of the opening lives in `periodic_backup_integration.rs`; here only its shape.
    wire.record_probed(
        "periodicBackup",
        &aimob_desktop::periodic_backup::PeriodicBackupStatus {
            last_backup_at: Some("2026-12-01T12:00:00+00:00".into()),
            warning: Some("O backup periódico não foi gravado.".into()),
            ..periodic
        },
    );

    // 2. Create appraisal
    let subject_id = Uuid::new_v4();
    let document = sample_document(subject_id);
    wire.command("create_appraisal", json!({ "document": document }), "appraisal");
    let created = ops::create_appraisal(&state, document).await.expect("create appraisal");
    let appraisal_id = created.id.to_string();
    // `FramingPanel.test.tsx` opens the recorded execution inside the recorded appraisal.
    wire.link("appraisal", created.id);
    wire.link("subject", subject_id);
    wire.record_probed("appraisal", &created);
    wire.command("get_appraisal", json!({ "appraisalId": appraisal_id }), "appraisal");
    // Listed before the inspection exists: the inspection's correlated fields are pinned only in
    // the history, which carries the hand-built `not_performed` sample.
    let listed = ops::list_appraisals(&state).await.expect("list appraisals");
    wire.command("list_appraisals", json!({}), "appraisals");
    wire.record_probed("appraisals", &listed);
    // The journey never tampers with the database; the incident is the core's own item for an
    // appraisal diverging from its seal, listed beside the verified ones (#23).
    let incident = AppraisalListItem::IntegrityIncident {
        appraisal_id: created.id,
        reason: "Integridade da avaliação divergente do selo.".into(),
    };
    // Incident first: the probe reads the first element of a list.
    wire.add_variants("appraisals", &vec![incident, listed[0].clone()]);
    wire.command(
        "find_import_mapping",
        json!({ "headers": ["id", "area", "unit_price", "source"] }),
        "importMapping",
    );
    let no_mapping = ops::find_import_mapping(
        &state,
        vec!["id".into(), "area".into(), "unit_price".into(), "source".into()],
    )
    .await
    .expect("find import mapping");
    wire.record("importMapping", &no_mapping);
    // An `.xls` is a binary container that only the reader's own tests assemble: the arguments
    // carry its signature bytes (the replay checks they deserialize), the response is built here.
    wire.command("read_workbook", json!({ "bytes": [0xd0, 0xcf, 0x11, 0xe0] }), "workbook");
    wire.record_probed(
        "workbook",
        &aimob_core::workbook::Workbook {
            sheets: vec![aimob_core::workbook::Sheet {
                name: "Amostra".into(),
                rows: vec![vec!["id".into(), "area".into()], vec!["E-1".into(), "60".into()]],
            }],
        },
    );

    // 3. Import sample CSV
    let import_input = ImportInput {
        csv: "id;area;unit_price;source\nE-13;120;8600;Imobiliária Modelo 13".into(),
        mapping: Mapping {
            id_column: "id".into(),
            state_column: None,
            justification_column: None,
            state_encoding: StateEncoding::Canonical,
            version: 1,
            columns: Vec::new(),
        },
        mode: Mode::Merge,
        source: None,
    };
    let import_reason = "Inclusão de elemento amostral adicional para jornada ponta a ponta.";
    let preview =
        ops::preview_sample_import(&state, &appraisal_id, 1, &import_input, &[], import_reason)
            .await
            .expect("preview sample import");
    assert!(preview.can_confirm);
    wire.command(
        "preview_sample_import",
        json!({
            "appraisalId": appraisal_id, "expectedRevision": 1, "input": import_input,
            "decisions": [], "justification": import_reason
        }),
        "sampleImportPreview",
    );
    wire.record("sampleImportPreview", &preview);
    wire.command(
        "confirm_sample_import",
        json!({
            "appraisalId": appraisal_id, "expectedRevision": 1, "input": import_input,
            "previewHash": preview.hash, "decisions": [], "justification": import_reason
        }),
        "appraisal",
    );
    let after_import = ops::confirm_sample_import(
        &state,
        &appraisal_id,
        1,
        &import_input,
        &preview.hash,
        &[],
        import_reason,
    )
    .await
    .expect("confirm sample import");
    assert_eq!(after_import.revision, 2);
    assert_eq!(after_import.document.sample.len(), 13);

    // 4. Attach local evidence file from disk and bind inspection in revision 3
    let local_photo_path = source_dir.path().join("fachada-local.png");
    fs::write(&local_photo_path, PNG_BYTES).expect("write local evidence file");
    let upload = UploadEvidenceRequest {
        appraisal_id: appraisal_id.clone(),
        expected_revision: 2,
        subject_ids: vec![subject_id.to_string()],
        origin: "Vistoria presencial com registro fotográfico".into(),
        original_name: "fachada-local.png".into(),
        media_type: "image/png".into(),
        bytes: None,
        file_path: Some(local_photo_path.to_string_lossy().into_owned()),
    };
    wire.command("upload_evidence", json!({ "input": upload }), "evidence");
    let evidence = ops::upload_evidence(&state, upload).await.expect("upload disk evidence");
    let evidence_id = evidence.id;
    wire.record_probed("evidence", &evidence);

    let mut doc = after_import.document;
    doc.evidence.push(evidence);
    for element in &mut doc.sample {
        element.address = Some(format!("Quadra SQN 210, elemento {}", element.id));
        element.observed_locally = true;
        element.photo_evidence_ids = vec![evidence_id];
    }
    if let Some(dossier) = doc.subjects[0].dossier.as_mut() {
        dossier.inspection = Some(Inspection {
            status: InspectionStatus::Performed,
            performed_at: Some("2026-11-20".into()),
            responsible: "Ana Mendes".into(),
            reason: String::new(),
            limitations: "Sem acesso à cobertura.".into(),
            evidence_ids: vec![evidence_id],
            scope: None,
            inspector: None,
        });
        let keys: Vec<_> = doc.variables.iter().map(|v| v.key.clone()).collect();
        for key in keys {
            dossier
                .characterization
                .value_origins
                .insert(key, aimob_core::characterization::ValueOrigin::Inspection);
        }
    }
    complete_report_fields(&mut doc);
    doc.income_schedule = Some(
        serde_json::from_value(json!({
            "monetaryBasis": {"currency": "BRL", "baseDate": "2026-11-21", "regime": "nominal"},
            "horizonMonths": 2,
            "initialFlow": "-1500.005",
            "monthlyFlows": ["3200.10", "3200.10"],
            "flowsSource": {"state": "declared", "statement": "Contrato de locação vigente.",
                "ascertainedAt": "2026-11-20", "evidenceIds": [evidence_id]},
            "discountRate": {"value": "0.009", "period": "monthly", "regime": "nominal",
                "source": {"state": "pending", "statement": "Pesquisa de taxas em curso."}}
        }))
        .expect("income schedule"),
    );
    doc.income_dcf = Some(
        serde_json::from_value(json!({
            "residual": {
                "kind": "post_horizon_capitalization",
                "monthlyNetIncome": vec!["2839.995"; 12],
                "incomeSource": {"state": "declared", "statement": "Contrato de locação vigente.",
                    "ascertainedAt": "2026-11-20", "evidenceIds": [evidence_id]},
                "stabilization": {"state": "pending", "statement": "Ocupação estável a demonstrar."},
                "exitCapitalizationRate": {"value": "0.08", "period": "annual", "regime": "nominal",
                    "source": {"state": "declared", "statement": "Taxas de mercado da região.",
                        "ascertainedAt": "2026-11-15"}}
            }
        }))
        .expect("income dcf"),
    );
    doc.involutive = Some(serde_json::from_value(involutive(evidence_id)).expect("involutive"));
    doc.income_capitalization = Some(
        serde_json::from_value(json!({
            "monetaryBasis": {"currency": "BRL", "baseDate": "2026-11-21", "regime": "nominal"},
            "income": {
                "rentalBasis": "contract", "grossMonthlyRent": "3200.10",
                "rentSource": {"state": "declared", "statement": "Contrato de locação vigente.",
                    "ascertainedAt": "2026-11-20", "evidenceIds": [evidence_id]},
                "vacancyRate": "0.05",
                "vacancySource": {"state": "pending", "statement": "Vacância da região a apurar."},
                "defaultRate": "0",
                "defaultSource": {"state": "declared", "statement": "Histórico de pagamentos.",
                    "ascertainedAt": "2026-11-20"},
                "expenses": [{"id": "iptu", "kind": "operation_tax", "amount": "200.10",
                    "payer": "owner", "includedInNetIncome": true,
                    "source": {"state": "declared", "statement": "Carnê do IPTU.",
                        "ascertainedAt": "2026-11-20"}}],
                "recoveries": []
            },
            "stabilization": {"state": "pending", "statement": "Ocupação estável a demonstrar."},
            "capitalizationRate": {"value": "0.07", "period": "annual", "regime": "nominal",
                "source": {"state": "declared", "statement": "Taxas de mercado da região.",
                    "ascertainedAt": "2026-11-15"}}
        }))
        .expect("income capitalization"),
    );
    doc.cost_composition = Some(
        serde_json::from_value(json!({
            "currency": "BRL", "baseDate": "2026-11-21",
            "sources": [{
                "id": "cub-rs", "title": "CUB sintético", "issuer": "Emissor sintético",
                "publication": "DEMO 2026-10", "competence": "2026-10",
                "dateStatement": "Competência mensal da publicação.", "region": {"state": "RS"},
                "chargeRegime": {"state": "pending", "statement": "Regime a conferir na publicação."},
                "conditionsOfUse": "Referência sintética de teste.",
                "data": {"kind": "cub", "rows": [{"id": "r8n", "standardProject": "R8-N",
                    "constructionStandard": "normal", "series": "2026-10",
                    "unitCost": {"state": "declared", "value": "2000"}}]},
                "coverage": [{"key": "administration", "state": "included",
                    "statement": "A publicação inclui administração."}]
            }],
            "components": [{
                "method": "cub", "id": "casa", "designation": "Casa", "scopeKeys": ["casa"],
                "sourceId": "cub-rs", "rowId": "r8n",
                "matching": {"state": "declared", "statement": "Projeto-padrão compatível.",
                    "evidenceIds": [evidence_id]},
                "areas": [{"id": "a1", "kind": "real", "value": "100",
                    "coefficient": {"state": "declared", "value": "1"},
                    "coefficientOrigin": "calculated",
                    "criterion": {"state": "declared", "statement": "Custo da dependência."},
                    "departure": {"state": "not_applicable", "statement": "Sem desvio."}}],
                "additions": {
                    "OE": {"state": "not_applicable", "coverageKey": "elevators", "statement": "Sem elevador."},
                    "OI": {"state": "not_applicable", "coverageKey": "special_installations", "statement": "Sem instalações especiais."},
                    "OFe": {"state": "not_applicable", "coverageKey": "special_foundations", "statement": "Sem fundações especiais."},
                    "OFd": {"state": "not_applicable", "coverageKey": "direct_foundations", "statement": "Sem dedução."}
                },
                "rates": {
                    "A": {"state": "not_applicable", "coverageKey": "administration", "statement": "Já incluída no CUB."},
                    "F": {"state": "declared", "value": "0.05", "coverageKey": "construction_finance", "statement": "Custo financeiro da obra."},
                    "L": {"state": "declared", "value": "0.08", "coverageKey": "builder_remuneration", "statement": "Remuneração da construtora."}
                },
                "coverage": [
                    {"key": "elevators", "treatment": "not_applicable", "statement": "Sem elevador."},
                    {"key": "special_installations", "treatment": "not_applicable", "statement": "Sem instalações especiais."},
                    {"key": "special_foundations", "treatment": "not_applicable", "statement": "Sem fundações especiais."},
                    {"key": "direct_foundations", "treatment": "not_applicable", "statement": "Sem dedução."},
                    {"key": "administration", "treatment": "included_in_reference", "statement": "Já no CUB."},
                    {"key": "construction_finance", "treatment": "additional", "statement": "Fora do CUB."},
                    {"key": "builder_remuneration", "treatment": "additional", "statement": "Fora do CUB."}
                ]
            }]
        }))
        .expect("cost composition"),
    );
    let foundation_items = [1, 2, 3].map(|item| {
        json!({"item": item, "state": "declared", "proposedGrade": 2, "componentIds": ["casa"],
            "statement": "Julgamento sobre o escopo completo."})
    });
    doc.cost_depreciation = Some(
        serde_json::from_value(json!({
            "treatments": [{
                "id": "t-casa", "componentIds": ["casa"],
                "memory": {
                    "homogeneity": {"state": "not_applicable", "statement": "Componente único."},
                    "cause": {"state": "declared", "statement": "Desgaste físico.",
                        "evidenceIds": [evidence_id]},
                    "inspection": {"state": "declared", "statement": "Vistoria da fachada."},
                    "age": {"state": "declared", "value": "20", "unit": "years",
                        "statement": "Habite-se de 2006."},
                    "usefulLife": {"state": "not_applicable",
                        "statement": "O coeficiente documentado não usa vida útil."},
                    "condition": {"state": "declared", "statement": "Reparos simples."},
                    "hypotheses": {"state": "declared", "statement": "Sem obsolescência."},
                    "basis": {"state": "declared", "statement": "Memória técnica anexa."}
                },
                "approach": {"method": "documented_coefficient",
                    "residual": {"amount": {"state": "declared", "value": "26800"},
                        "basis": {"state": "declared", "statement": "Parcela preservada medida."}},
                    "coefficient": {"kind": "loss_rate", "amount": {"state": "declared", "value": "0.2"},
                        "source": {"state": "declared", "statement": "Tabela documentada."}}}
            }],
            "recompositions": [],
            "foundation": {
                "items": foundation_items,
                "completeReport": {"state": "declared", "statement": "Laudo completo."},
                "nonFramingReview": {"state": "not_applicable", "statement": "Enquadrado."}
            }
        }))
        .expect("cost depreciation"),
    );
    doc.income_scenarios = Some(income_scenarios(&doc));
    wire.command(
        "update_appraisal",
        json!({
            "appraisalId": appraisal_id, "expectedRevision": 2, "document": doc,
            "justification": "Registro de vistoria e fotografia da fachada."
        }),
        "appraisal",
    );
    let ready_case = ops::update_appraisal(
        &state,
        &appraisal_id,
        2,
        doc,
        "Registro de vistoria e fotografia da fachada.",
    )
    .await
    .expect("update appraisal with evidence");
    assert_eq!(ready_case.revision, 3);
    wire.command(
        "income_schedule",
        json!({ "appraisalId": appraisal_id, "revision": 3 }),
        "incomeSchedule",
    );
    let schedule = ops::income_schedule(&state, &appraisal_id, 3).await.expect("income schedule");
    assert_eq!(schedule.periods[2].instant, "2027-01-21");
    assert_eq!(schedule.totals.undiscounted.exact, "4900.195");
    assert_eq!(schedule.pending_premises, vec!["discountRate"]);
    wire.record_probed("incomeSchedule", &schedule);
    let refused = ops::income_schedule(&state, &appraisal_id, 2).await;
    assert!(refused.is_err(), "revisão sem cronograma não projeta nada");
    wire.command(
        "income_capitalization",
        json!({ "appraisalId": appraisal_id, "revision": 3 }),
        "incomeCapitalization",
    );
    let capitalized =
        ops::income_capitalization(&state, &appraisal_id, 3).await.expect("income capitalization");
    // À mão: 3200,10 − 160,005 de vacância − 200,10 de IPTU = 2839,995; × 12 = 34079,94;
    // ÷ 0,07 = 486856,2857142857… (não terminante, oito casas).
    assert_eq!(capitalized.formation.net_monthly_income.exact, "2839.995");
    assert_eq!(capitalized.value.amount, "486856.28571429");
    assert_eq!(capitalized.value.display2, "486856.29");
    assert_eq!(capitalized.pending_premises, vec!["vacancy", "stabilization"]);
    wire.record_probed("incomeCapitalization", &capitalized);
    assert!(ops::income_capitalization(&state, &appraisal_id, 2).await.is_err());
    wire.command("income_dcf", json!({ "appraisalId": appraisal_id, "revision": 3 }), "incomeDcf");
    let discounted = ops::income_dcf(&state, &appraisal_id, 3).await.expect("income dcf");
    // Fora do motor (Python, Fraction): residual 12 × 2839,995 / 0,08 = 425999,25 no fim do mês
    // 2, descontado a 418433,55; com −1500,005 + 3200,10/1,009 + 3200,10/1,009², 423248,37.
    assert_eq!(discounted.residual.present_value.display2.as_deref(), Some("418433.55"));
    assert_eq!(discounted.value.display2.as_deref(), Some("423248.37"));
    assert_eq!(discounted.pending_premises, vec!["discountRate", "residual:stabilization"]);
    wire.record_probed("incomeDcf", &discounted);
    let schedule = ready_case.document.income_schedule.as_ref().expect("schedule");
    for closing in other_closings() {
        wire.add_variants("incomeDcf", &closing.value(schedule).expect("other closing"));
    }
    assert!(ops::income_dcf(&state, &appraisal_id, 2).await.is_err());
    wire.command("involutive", json!({ "appraisalId": appraisal_id, "revision": 3 }), "involutive");
    let land = ops::involutive(&state, &appraisal_id, 3).await.expect("involutive");
    // Fora do motor (Python, Fraction): fluxos −200000, 290000, 272000 e 240000 a 1% ao mês e
    // residual 12 × 4100 / 0,08 = 615000 no fim do mês 3; P = 1219488800000/1030301
    // (1183623,81); Σ αt·DFt = 0,03 + 0,01/1,01 = 403/10100; V0 = P/(1 + 403/10100).
    assert_eq!(land.development.present_value.display2.as_deref(), Some("1183623.81"));
    assert_eq!(land.value.display2.as_deref(), Some("1138208.18"));
    assert_eq!(land.acquisition.charges_present_value.display2.as_deref(), Some("45415.63"));
    assert_eq!(land.stock[1].remaining_quantity, "60.25");
    wire.record_probed("involutive", &land);
    for closing in other_involutive_closings() {
        let mut declared = ready_case.document.involutive.clone().expect("involutive");
        declared.residual = closing;
        wire.add_variants("involutive", &declared.value().expect("other closing"));
    }
    assert!(ops::involutive(&state, &appraisal_id, 2).await.is_err());
    wire.command(
        "income_scenarios",
        json!({ "appraisalId": appraisal_id, "revision": 3 }),
        "incomeScenarios",
    );
    let scenarios =
        ops::income_scenarios(&state, &appraisal_id, 3).await.expect("income scenarios");
    // À mão: adverso 3000 − 150 − 200,10 = 2649,90; × 12 = 31798,80; ÷ 0,08 = 397485.
    assert_eq!(scenarios.analysis.scenarios[0].value.amount, capitalized.value.amount);
    assert_eq!(scenarios.analysis.scenarios[1].value.amount, "397485");
    assert_eq!(scenarios.document_hash, ready_case.document_hash);
    assert_eq!(scenarios.state, "evidence_draft");
    wire.record_probed("incomeScenarios", &scenarios);
    assert!(ops::income_scenarios(&state, &appraisal_id, 2).await.is_err());
    let scenarios_docx = source_dir.path().join("cenarios.docx");
    wire.command(
        "export_income_scenarios_docx",
        json!({ "appraisalId": appraisal_id, "revision": 3, "destinationPath": scenarios_docx }),
        "exportReportResult",
    );
    let scenarios_bytes =
        ops::income_scenarios_docx(&state, &appraisal_id, 3).await.expect("docx bytes");
    let exported_scenarios =
        ops::write_analysis_docx(&state, &scenarios_docx, scenarios_bytes.clone())
            .await
            .expect("export income scenarios");
    assert!(exported_scenarios.exported);
    assert_eq!(std::fs::read(&scenarios_docx).expect("written docx"), scenarios_bytes);
    wire.command(
        "cost_reproduction",
        json!({ "appraisalId": appraisal_id, "revision": 3 }),
        "costReproduction",
    );
    let reproduction =
        ops::cost_reproduction(&state, &appraisal_id, 3).await.expect("cost reproduction");
    // À mão: 2000 × 100 = 200000; × 1,05 × 1,08 = 226800; C = 2268.
    assert_eq!(reproduction.total.as_ref().expect("total").exact, "226800");
    assert_eq!(reproduction.pending_premises, vec!["source:cub-rs:chargeRegime"]);
    assert!(!reproduction.adoption_eligible);
    wire.record_probed("costReproduction", &reproduction);
    assert!(ops::cost_reproduction(&state, &appraisal_id, 2).await.is_err());
    wire.command(
        "cost_reedition",
        json!({ "appraisalId": appraisal_id, "revision": 3 }),
        "costReedition",
    );
    let reedition = ops::cost_reedition(&state, &appraisal_id, 3).await.expect("cost reedition");
    // À mão: D = 226800 − 26800 = 200000; P = 0,2 × D = 40000; CB = 186800.
    assert_eq!(reedition.total.as_ref().expect("total").exact, "186800");
    assert!(!reedition.adoption_eligible);
    wire.record_probed("costReedition", &reedition);
    let (repair_composition, repair_depreciation) = analytical_cost();
    wire.add_variants(
        "costReedition",
        &repair_depreciation.reedit(&repair_composition).expect("analytical reedition"),
    );
    assert!(ops::cost_reedition(&state, &appraisal_id, 2).await.is_err());
    let import_request: aimob_core::cost_import::ImportRequest = serde_json::from_value(json!({
        "kind": "budget", "locale": "pt_br",
        "rows": [["Código", "Serviço", "Descrição", "Unid", "Custo"],
            ["87503", "alvenaria", "Alvenaria", "m2", "85,50"],
            ["94570", "esquadrias", "Janela", "un", ""]],
        "mapping": {"id": "Código", "serviceKey": "Serviço", "description": "Descrição",
            "unit": "Unid", "unitCost": "Custo"}
    }))
    .expect("import request");
    wire.command(
        "preview_cost_source_import",
        json!({ "request": import_request }),
        "costImportPreview",
    );
    let import_preview =
        ops::preview_cost_source_import(&state, import_request).await.expect("cost import preview");
    assert_eq!(import_preview.totals.accepted, 2);
    assert_eq!(import_preview.totals.pending_prices, 1);
    wire.record_probed("costImportPreview", &import_preview);
    let cub_request: aimob_core::cost_import::ImportRequest = serde_json::from_value(json!({
        "kind": "cub", "locale": "canonical",
        "rows": [["Projeto", "Padrão", "Série", "Código", "CUB"], ["R8-N", "normal", "2026-10", "r8n", ""]],
        "mapping": {"id": "Código", "standardProject": "Projeto",
            "constructionStandard": "Padrão", "series": "Série", "unitCost": "CUB"}
    }))
    .expect("cub import request");
    let cub_preview =
        ops::preview_cost_source_import(&state, cub_request).await.expect("cub import preview");
    wire.add_variants("costImportPreview", &cub_preview);

    // 5. Run model-search, as the client does: through its own command, with a progress channel
    // (`__CHANNEL__:<id>` is how the webview serializes a `Channel` argument).
    wire.command(
        "run_model_search",
        json!({ "appraisalId": appraisal_id, "expectedRevision": 3, "onProgress": "__CHANNEL__:1" }),
        "execution",
    );
    let progress = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = Arc::clone(&progress);
    let search_exec = ops::run_model_search(&state, &appraisal_id, 3, move |seen| {
        sink.lock().expect("progress").push(seen);
    })
    .await
    .expect("run model-search");
    assert_eq!(search_exec.status, ExecutionStatus::Completed);
    let last_progress = *progress.lock().expect("progress").last().expect("search progress");
    wire.record("searchProgress", &last_progress);
    wire.add_variants("execution", &search_exec);
    wire.command("cancel_execution", json!({ "appraisalId": appraisal_id }), "cancelled");
    let cancelled = ops::cancel_execution(&state, &appraisal_id).expect("cancel execution");
    assert!(!cancelled, "nothing is running after the search ends");
    wire.record_probed("cancelled", &cancelled);
    let search_candidates = search_exec.result.as_ref().expect("search result")["candidates"]
        .as_array()
        .expect("candidates");
    assert!(!search_candidates.is_empty());

    // 6. Run regression
    wire.command(
        "run_method",
        json!({ "appraisalId": appraisal_id, "method": "regression", "expectedRevision": 3 }),
        "execution",
    );
    let first_regression =
        ops::run_method(&state, &appraisal_id, "regression", 3).await.expect("run regression");
    assert_eq!(first_regression.status, ExecutionStatus::Completed);
    let (ready_case, regression_exec) =
        with_coherence_verdict(&state, ready_case, first_regression).await;
    assert_eq!(ready_case.revision, 4);
    let point_estimate = regression_exec.result.as_ref().expect("regression result")["projections"]
        [0]["point_estimate"]
        .as_f64()
        .expect("point estimate");
    wire.record_probed("execution", &regression_exec);
    wire.command(
        "response_curve",
        json!({ "executionId": regression_exec.id, "subjectId": subject_id, "variable": "area" }),
        "responseCurve",
    );
    let curve = ops::response_curve(
        &state,
        &regression_exec.id.to_string(),
        &subject_id.to_string(),
        "area",
    )
    .await
    .expect("response curve");
    wire.record("responseCurve", &curve);

    // 7. Record professional framing review
    let additional_requirements = [
        "full_report_modality",
        "model_market_coherence_and_elasticities",
        "complete_market_addresses_and_sources",
        "adopted_central_tendency",
    ]
    .into_iter()
    .map(|key| AdditionalRequirement {
        key: key.into(),
        statement: Statement {
            justification: format!("Requisito {key} conferido integralmente nos autos."),
            references: vec!["NBR2-9.2.1.1".into()],
            evidence_ids: vec![evidence_id],
        },
    })
    .collect();

    let review_input = FramingReviewInput {
        requirements_ref: None,
        execution_id: regression_exec.id,
        subject_id,
        result_hash: regression_exec.result_hash.clone().expect("result hash"),
        snapshot_hash: regression_exec.snapshot_hash.clone(),
        profile_hash: PROFILE_HASH.into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        final_grade: Some(FoundationGrade::Three),
        justification: "Enquadramento em Grau III sustentado pela amostra ampliada.".into(),
        item_judgments: vec![
            ItemJudgment {
                item_id: "1".into(),
                grade: Some(FoundationGrade::Three),
                statement: Statement {
                    justification: "Caracterização completa do avaliando.".into(),
                    references: vec!["NBR2-9.2.1-T1:item1".into()],
                    evidence_ids: vec![evidence_id],
                },
            },
            ItemJudgment {
                item_id: "3".into(),
                grade: Some(FoundationGrade::Three),
                statement: Statement {
                    justification: "Identificação fotográfica e endereço completos.".into(),
                    references: vec!["NBR2-9.2.1-T1:item3".into()],
                    evidence_ids: vec![evidence_id],
                },
            },
        ],
        diagnostic_reviews: valid_diagnostics(evidence_id),
        additional_requirements,
        precision_justification: None,
        transformed_estimand: None,
        source_review_id: None,
    };
    wire.command(
        "record_framing_review",
        json!({ "appraisalId": appraisal_id, "input": review_input }),
        "framingReview",
    );
    let review = ops::record_framing_review(&state, &appraisal_id, review_input)
        .await
        .expect("record framing review");
    wire.record_probed("framingReview", &review);
    wire.command(
        "adoption_basis",
        json!({ "appraisalId": appraisal_id, "executionId": regression_exec.id, "subjectId": subject_id }),
        "adoptionBasis",
    );
    let basis = ops::adoption_basis(
        &state,
        &appraisal_id,
        &regression_exec.id.to_string(),
        &subject_id.to_string(),
    )
    .await
    .expect("adoption basis");
    wire.record("adoptionBasis", &basis);

    // 8. Record value adoption decision
    let decision_input = DecisionInput {
        execution_id: regression_exec.id,
        subject_id,
        value: format!("{point_estimate:.8}"),
        justification: "Adoção da estimativa de tendência central do modelo linear.".into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        framing_review_id: Some(review.id),
        arbitration_insufficiency: None,
    };
    wire.command(
        "record_decision",
        json!({ "appraisalId": appraisal_id, "input": decision_input }),
        "decision",
    );
    let decision =
        ops::record_decision(&state, &appraisal_id, decision_input).await.expect("record decision");
    wire.record_probed("decision", &decision);
    let conclusion = ops::conclusion_state(&state, &appraisal_id).await.expect("conclusion state");
    wire.command("conclusion_state", json!({ "appraisalId": appraisal_id }), "conclusionState");
    wire.record_probed("conclusionState", &conclusion);
    let report_args =
        json!({ "appraisalId": appraisal_id, "decisionId": decision.id, "reportKind": Full });
    let readiness = ops::report_readiness(&state, &appraisal_id, &decision.id.to_string(), Full)
        .await
        .expect("report readiness");
    wire.command("report_readiness", report_args.clone(), "reportReadiness");
    wire.record_probed("reportReadiness", &readiness);

    // 9. Generate and validate DOCX
    let report = ops::generate_report_docx(&state, &appraisal_id, &decision.id.to_string(), Full)
        .await
        .expect("generate docx");
    assert_eq!(report.status, "ready");
    wire.command("generate_report_docx", report_args, "report");
    wire.record_probed("report", &report);
    let history = ops::list_appraisal_history(&state, &appraisal_id).await.expect("history");
    wire.command("list_appraisal_history", json!({ "appraisalId": appraisal_id }), "history");
    wire.record_probed("history", &history);
    let revisions: Vec<AppraisalRevision> =
        history.iter().filter_map(AppraisalHistoryItem::verified).cloned().collect();
    assert_eq!(revisions.len(), history.len(), "the journey never tampers with a revision");
    let listed = |revisions: Vec<AppraisalRevision>| -> Vec<AppraisalHistoryItem> {
        revisions
            .into_iter()
            .map(|revision| AppraisalHistoryItem::Verified(Box::new(revision)))
            .collect()
    };
    wire.add_variants("history", &listed(without_inspection(&revisions)));
    for revision in with_other_closings(&revisions) {
        wire.add_variants("history", &listed(vec![revision]));
    }
    for variant in with_budget_cost(&revisions) {
        wire.add_variants("history", &listed(vec![variant]));
    }
    for revision in with_other_scenario_families(&revisions) {
        wire.add_variants("history", &listed(vec![revision]));
    }
    for variant in with_analytical_depreciation(&revisions) {
        wire.add_variants("history", &listed(vec![variant]));
    }
    // The incident is the core's own item for a revision diverging from its seal, listed beside
    // the verified ones (#74). Incident first: the probe reads the first element of a list.
    let divergent_revision = AppraisalHistoryItem::IntegrityIncident {
        revision: 1,
        reason: "Integridade da revisão 1 divergente do selo.".into(),
    };
    wire.add_variants("history", &vec![divergent_revision, history[0].clone()]);
    // Lists reuse the single-record schemas; only the model-search run adds a shape of its own.
    let listed_runs = ops::list_executions(&state, &appraisal_id).await.expect("executions");
    wire.command("list_executions", json!({ "appraisalId": appraisal_id }), "executions");
    let (search_runs, other_runs): (Vec<_>, Vec<_>) =
        listed_runs.into_iter().partition(|run| verified(run).id == search_exec.id);
    wire.record_probed("executions", &search_runs);
    wire.add_variants("executions", &other_runs[..1].to_vec());
    let divergent = "O resultado não corresponde ao hash da execução.";
    wire.add_variants("executions", &vec![divergent_item::<Execution>(search_exec.id, divergent)]);
    let report_id = report.id.to_string();
    let exported_docx = source_dir.path().join("laudo-exportado.docx");
    let exported_report = ops::export_report_docx_to_path(&state, &report_id, &exported_docx)
        .await
        .expect("export docx");
    wire.command(
        "export_report_docx",
        json!({ "reportId": report_id, "destinationPath": exported_docx }),
        "exportReportResult",
    );
    wire.record_probed("exportReportResult", &exported_report);
    let opened_docx =
        ops::prepare_open_report_docx(&state, &report_id).await.expect("open report docx");
    wire.command("open_report_docx", json!({ "reportId": report_id }), "openedFile");
    wire.record_probed("openedFile", &opened_docx);
    let original_docx =
        ops::read_verified_report_docx(&state, &report_id).await.expect("read docx");
    validate_docx_invariants(&original_docx.bytes).expect("original docx invariants");
    assert_eq!(sha256_hex(&original_docx.bytes), original_docx.sha256);

    // 9a. PDF derived from the verified DOCX by an installed converter (a double here)
    let converters = ops::report_pdf_converters(&state).await.expect("pdf converters");
    assert_eq!(converters.converters.len(), 1);
    assert!(converters.unavailable_reason.is_none());
    wire.command("report_pdf_converters", json!({}), "reportPdfConverters");
    wire.record_probed("reportPdfConverters", &converters);
    let pdf = ops::generate_report_pdf(&state, &report_id, None).await.expect("generate pdf");
    assert_eq!(pdf.docx_sha256, original_docx.sha256);
    assert_eq!(pdf.artifact.sha256, sha256_hex(FAKE_PDF));
    wire.command(
        "generate_report_pdf",
        json!({ "reportId": report_id, "converter": null }),
        "reportPdf",
    );
    wire.record_probed("reportPdf", &pdf);
    let pdfs = ops::list_report_pdfs(&state, &report_id).await.expect("list pdfs");
    assert_eq!(pdfs, vec![pdf.clone()]);
    wire.command("list_report_pdfs", json!({ "reportId": report_id }), "reportPdfs");
    wire.record_probed("reportPdfs", &pdfs);
    let opened_pdf =
        ops::prepare_open_report_pdf(&state, &pdf.id.to_string()).await.expect("open pdf");
    assert_eq!(fs::read(&opened_pdf.path).expect("staged pdf"), FAKE_PDF);
    assert_eq!(opened_pdf.media_type, "application/pdf");
    assert!(opened_pdf.file_name.ends_with(".pdf"), "{}", opened_pdf.file_name);
    wire.command("open_report_pdf", json!({ "reportPdfId": pdf.id }), "openedFile");
    wire.add_variants("openedFile", &opened_pdf);
    let unchanged_docx =
        ops::read_verified_report_docx(&state, &report_id).await.expect("docx after pdf");
    assert_eq!(unchanged_docx.bytes, original_docx.bytes);

    // 9b. Deletion impact lists every cascaded record before anything is removed
    let impact =
        ops::appraisal_deletion_impact(&state, &appraisal_id).await.expect("deletion impact");
    assert_eq!(impact.revisions, 4);
    assert_eq!(impact.executions, 3);
    assert_eq!(impact.framing_reviews, 1);
    assert_eq!(impact.decisions, 1);
    assert_eq!(impact.reports, 1);
    assert_eq!(impact.report_pdfs, 1);
    assert_eq!(ops::list_appraisals(&state).await.expect("still listed").len(), 1);
    wire.command(
        "appraisal_deletion_impact",
        json!({ "appraisalId": appraisal_id }),
        "appraisalDeletionImpact",
    );
    wire.record_probed("appraisalDeletionImpact", &impact);

    // 10. Export atomic ZIP backup
    let backup_file = source_dir.path().join("jornada-completa-backup.zip");
    let exported = ops::export_backup_to_path(&state, &backup_file).await.expect("export backup");
    assert!(exported.exported);
    wire.command("export_backup", json!({ "destinationPath": backup_file }), "exportBackupResult");
    wire.record_probed("exportBackupResult", &exported);
    let diagnostic_file = source_dir.path().join("jornada-completa-diagnostico.zip");
    let diagnostic =
        ops::export_diagnostic_to_path(&state, &diagnostic_file).await.expect("export diagnostic");
    wire.command(
        "export_diagnostic",
        json!({ "destinationPath": diagnostic_file }),
        "exportDiagnosticResult",
    );
    wire.record_probed("exportDiagnosticResult", &diagnostic);
    assert_eq!(
        diagnostic.manifest.expect("diagnostic manifest").counts.expect("counts").appraisals,
        1
    );
    let manifest = exported.manifest.expect("manifest");
    assert_eq!(manifest.format_version, BACKUP_FORMAT_VERSION);
    assert_eq!(manifest.counts.appraisals, 1);
    assert_eq!(manifest.counts.revisions, 4);
    assert_eq!(manifest.counts.executions, 3);
    assert_eq!(manifest.counts.framing_reviews, 1);
    assert_eq!(manifest.counts.decisions, 1);
    assert_eq!(manifest.counts.reports, 1);
    assert_eq!(manifest.counts.blobs, 3, "evidence, DOCX and the derived PDF");
    assert!(
        manifest.files.iter().any(|f| f.path == "aimob.db" && f.kind == BackupEntryKind::Database)
    );

    // 10b. Inspecting the package previews date and counts without touching live state
    let inspected =
        ops::inspect_backup_at_path(&state, &backup_file).await.expect("inspect backup");
    wire.command("inspect_backup", json!({ "sourcePath": backup_file }), "inspectBackupResult");
    wire.record_probed("inspectBackupResult", &inspected);
    assert_eq!(inspected.source_path.as_deref(), Some(backup_file.to_string_lossy().as_ref()));
    let preview = inspected.manifest.expect("preview manifest");
    assert_eq!(preview.created_at, manifest.created_at);
    assert_eq!(preview.counts, manifest.counts);

    // 11. Reject corrupted ZIP without affecting live state
    let corrupted_backup = source_dir.path().join("corrompido.zip");
    let mut corrupted_bytes = fs::read(&backup_file).expect("read backup zip");
    let last_idx = corrupted_bytes.len() - 1;
    corrupted_bytes[last_idx] ^= 0xff;
    fs::write(&corrupted_backup, corrupted_bytes).expect("write corrupted backup");
    let inspect_err = ops::inspect_backup_at_path(&state, &corrupted_backup)
        .await
        .expect_err("corrupted backup rejected on preview");
    assert_eq!(inspect_err.code, ErrorCode::Integrity);
    let corrupt_err = ops::restore_backup_from_path(&state, &corrupted_backup)
        .await
        .expect_err("corrupted backup rejected");
    assert_eq!(corrupt_err.code, ErrorCode::Integrity);
    assert_eq!(ops::list_appraisals(&state).await.expect("live appraisals intact").len(), 1);

    // 12. Restore backup into a clean directory and verify all hashes and records
    let clean_state = DesktopState::open_in_dir(clean_dir.path().join("clean-app-data"))
        .expect("open clean state");
    let restored = ops::restore_backup_from_path(&clean_state, &backup_file)
        .await
        .expect("restore into clean dir");
    assert!(restored.restored);
    wire.command("restore_backup", json!({ "sourcePath": backup_file }), "restoreBackupResult");
    wire.record_probed("restoreBackupResult", &restored);
    assert!(restored.safety_backup_path.is_some());
    assert_eq!(restored.manifest.expect("restored manifest").counts, manifest.counts);

    let restored_profile = ops::get_local_profile(&clean_state).await.expect("restored profile");
    assert_eq!(restored_profile.evaluator_name, "Ana Mendes");
    assert_eq!(restored_profile.professional_registration, "CREA-DF 12345/D");

    let restored_cases = ops::list_appraisals(&clean_state).await.expect("restored cases");
    assert_eq!(restored_cases.len(), 1);
    let restored_case = restored_cases[0].verified().expect("restored case verified");
    assert_eq!(restored_case.id, created.id);
    assert_eq!(restored_case.revision, 4);
    assert_eq!(restored_case.document_hash, ready_case.document_hash);
    assert_eq!(restored_case.document.sample.len(), 13);

    let restored_history =
        ops::list_appraisal_history(&clean_state, &appraisal_id).await.expect("restored history");
    assert_eq!(restored_history.len(), 4);

    let opened_evidence = ops::prepare_open_evidence(
        &clean_state,
        &appraisal_id,
        3,
        &subject_id.to_string(),
        &evidence_id.to_string(),
    )
    .await
    .expect("open restored evidence");
    assert_eq!(fs::read(&opened_evidence.path).expect("read restored png"), PNG_BYTES);
    assert_eq!(opened_evidence.sha256, sha256_hex(PNG_BYTES));
    wire.command(
        "open_evidence",
        json!({
            "appraisalId": appraisal_id, "revision": 3, "subjectId": subject_id,
            "evidenceId": evidence_id
        }),
        "openedFile",
    );
    wire.add_variants("openedFile", &opened_evidence);

    let restored_execs =
        ops::list_executions(&clean_state, &appraisal_id).await.expect("restored execs");
    assert_eq!(restored_execs.len(), 3);
    let restored_execs: Vec<_> = restored_execs.iter().map(verified).collect();
    let restored_reg =
        restored_execs.iter().find(|e| e.id == regression_exec.id).expect("restored regression");
    assert_eq!(restored_reg.input_hash, regression_exec.input_hash);
    assert_eq!(restored_reg.snapshot_hash, regression_exec.snapshot_hash);
    assert_eq!(restored_reg.result_hash, regression_exec.result_hash);
    let restored_search =
        restored_execs.iter().find(|e| e.id == search_exec.id).expect("restored search");
    assert_eq!(restored_search.result_hash, search_exec.result_hash);

    let restored_reviews =
        ops::list_framing_reviews(&clean_state, &appraisal_id).await.expect("restored reviews");
    assert_eq!(restored_reviews.len(), 1);
    assert_eq!(verified(&restored_reviews[0]).id, review.id);
    assert_eq!(verified(&restored_reviews[0]).hash, review.hash);
    wire.command("list_framing_reviews", json!({ "appraisalId": appraisal_id }), "framingReviews");
    wire.record_probed("framingReviews", &restored_reviews);
    let divergent = "Integridade de enquadramento profissional divergente do selo registrado.";
    wire.add_variants(
        "framingReviews",
        &vec![divergent_item::<FramingReview>(review.id, divergent)],
    );

    let restored_decisions =
        ops::list_decisions(&clean_state, &appraisal_id).await.expect("restored decisions");
    assert_eq!(restored_decisions.len(), 1);
    assert_eq!(verified(&restored_decisions[0]).id, decision.id);
    assert_eq!(verified(&restored_decisions[0]).hash, decision.hash);
    // `list_decisions` is recorded over the smaller case of `journey::factors`.

    let restored_reports =
        ops::list_reports(&clean_state, &appraisal_id).await.expect("restored reports");
    assert_eq!(restored_reports.len(), 1);
    assert_eq!(verified(&restored_reports[0]).assembly_hash, report.assembly_hash);
    wire.command("list_reports", json!({ "appraisalId": appraisal_id }), "reports");
    wire.record_probed("reports", &restored_reports);
    let divergent = "Integridade da montagem do laudo divergente do selo registrado.";
    wire.add_variants("reports", &vec![divergent_item::<Report>(report.id, divergent)]);
    let restored_docx =
        ops::read_verified_report_docx(&clean_state, &report_id).await.expect("read restored docx");
    assert_eq!(restored_docx.sha256, original_docx.sha256);
    assert_eq!(restored_docx.bytes, original_docx.bytes);
    validate_docx_invariants(&restored_docx.bytes).expect("restored docx invariants");
    let restored_pdf = ops::prepare_open_report_pdf(&clean_state, &pdf.id.to_string())
        .await
        .expect("open restored pdf");
    assert_eq!(fs::read(&restored_pdf.path).expect("restored pdf"), FAKE_PDF);

    // 13. Removals answer with no body (`null` on the wire)
    wire.command("delete_import_mapping", json!({ "signature": "id|area" }), "unit");
    wire.command("delete_appraisal", json!({ "appraisalId": appraisal_id }), "unit");
    let deleted: () =
        ops::delete_appraisal(&clean_state, &appraisal_id).await.expect("delete appraisal");
    wire.record("unit", &deleted);

    journey::factors::record(&mut wire, source_dir.path()).await;
    let costs: Vec<AppraisalRevision> = revisions
        .iter()
        .filter(|revision| revision.document.cost_depreciation.is_some())
        .take(1)
        .cloned()
        .chain(with_budget_cost(&revisions))
        .chain(with_analytical_depreciation(&revisions))
        .collect();
    journey::evolutive::record(&mut wire, source_dir.path(), &costs).await;
    wire.verify_or_update();
}

/// The two closings the journey does not declare, so every residual kind has a wire sample.
fn other_closings() -> Vec<aimob_core::income_dcf::Dcf> {
    let source = json!({"state": "pending", "statement": "Fonte a apurar."});
    [
        json!({"kind": "sale", "grossSalePrice": "420000", "saleSource": source,
            "exitExpenses": [{"id": "corretagem", "amount": "25200", "source": source}]}),
        json!({"kind": "none_justified", "justification": source}),
    ]
    .into_iter()
    .map(|residual| serde_json::from_value(json!({ "residual": residual })).expect("closing"))
    .collect()
}

/// Aproveitamento hipotético da jornada: dois produtos, dois orçamentos, residual pela renda do
/// estoque mantido e dois encargos de aquisição.
fn involutive(evidence_id: Uuid) -> serde_json::Value {
    let cited = json!({"state": "declared", "statement": "Estudo de massa do terreno.",
        "ascertainedAt": "2026-11-20", "evidenceIds": [evidence_id]});
    let pending = json!({"state": "pending", "statement": "Pesquisa de preços em curso."});
    let sale = |id: &str, month: u32, product: &str, quantity: &str| {
        json!({"id": id, "month": month, "productId": product, "quantity": quantity,
            "source": pending})
    };
    let payment = |id: &str, month: u32, budget: &str, amount: &str| {
        json!({"id": id, "month": month, "budgetId": budget, "amount": amount,
            "source": cited})
    };
    json!({
        "monetaryBasis": {"currency": "BRL", "baseDate": "2026-11-21", "regime": "nominal"},
        "horizonMonths": 3,
        "discountRate": {"value": "0.01", "period": "monthly", "regime": "nominal",
            "source": cited},
        "project": {
            "declaration": "Edifício misto de quatro apartamentos e uma loja.", "source": cited,
            "products": [
                {"id": "apto", "designation": "Apartamento", "unit": "un",
                    "totalQuantity": "4", "unitPrice": "250000", "source": pending},
                {"id": "loja", "designation": "Loja térrea", "unit": "m2",
                    "totalQuantity": "120.5", "unitPrice": "8000", "source": pending}
            ],
            "budgets": [
                {"id": "obra", "kind": "construction", "description": "Obra completa.",
                    "scopeKeys": ["estrutura", "acabamento"], "amount": "600000",
                    "source": cited},
                {"id": "vendas", "kind": "marketing", "description": "Comercialização.",
                    "scopeKeys": ["corretagem"], "amount": "30000", "source": cited}
            ]
        },
        "sales": [sale("v1", 1, "apto", "2"), sale("v2", 2, "loja", "60.25"),
            sale("v3", 3, "apto", "1")],
        "payments": [payment("o0", 0, "obra", "200000"), payment("o1", 1, "obra", "200000"),
            payment("o2", 2, "obra", "200000"), payment("m1", 1, "vendas", "10000"),
            payment("m2", 2, "vendas", "10000"), payment("m3", 3, "vendas", "10000")],
        "residual": {"kind": "post_horizon_capitalization",
            "retainedProductIds": ["apto", "loja"], "monthlyNetIncome": vec!["4100"; 12],
            "incomeSource": pending, "stabilization": pending,
            "exitCapitalizationRate": {"value": "0.08", "period": "annual",
                "regime": "nominal", "source": cited}},
        "acquisitionCharges": [
            {"id": "itbi", "month": 0, "coefficient": "0.03", "source": cited},
            {"id": "registro", "month": 1, "coefficient": "0.01", "source": cited}
        ]
    })
}

/// Cenários da capitalização da jornada: adverso e favorável, uma sensibilidade de taxa e a
/// escolha do base, com responsável.
fn income_scenarios(doc: &Document) -> aimob_core::income_scenarios::Scenarios {
    let base = serde_json::to_value(doc.income_capitalization.as_ref().expect("capitalization"))
        .expect("capitalization wire");
    let with = |rent: &str, rate: &str| {
        let mut premises = base.clone();
        premises["income"]["grossMonthlyRent"] = json!(rent);
        premises["capitalizationRate"]["value"] = json!(rate);
        json!({"family": "capitalization", "capitalization": premises})
    };
    let source = json!({"state": "declared", "statement": "Loja locada, sem exploração autônoma.",
        "ascertainedAt": "2026-11-20"});
    serde_json::from_value(json!({
        "family": "capitalization",
        "economicNature": {"kind": "urban_property", "source": source},
        "base": {"name": "Contrato vigente", "justification": "Aluguel contratado em curso."},
        "adverse": {"name": "Renegociação", "justification": "Aluguel e taxa da retração.",
            "premises": with("3000", "0.08")},
        "favorable": {"name": "Taxa menor", "justification": "Taxas da recuperação regional.",
            "premises": with("3200.10", "0.065")},
        "sensitivities": [{"id": "taxa", "dimension": "rate",
            "justification": "Faixa de taxas da pesquisa regional.",
            "premises": with("3200.10", "0.08")}],
        "choice": {"scenario": "base", "justification": "O contrato vigente sustenta a renda.",
            "professionalName": "Ana Mendes", "professionalRegistration": "CREA-RS 000000"}
    }))
    .expect("income scenarios")
}

/// Os dois encerramentos do involutivo que a jornada não declara.
fn other_involutive_closings() -> Vec<aimob_core::involutive::Residual> {
    let source = json!({"state": "pending", "statement": "Fonte a apurar."});
    [
        json!({"kind": "remaining_stock_sale", "source": source,
            "exitExpenses": [{"id": "corretagem", "amount": "25200", "source": source}]}),
        json!({"kind": "none_justified", "justification": source}),
    ]
    .into_iter()
    .map(|residual| serde_json::from_value(residual).expect("involutive closing"))
    .collect()
}

fn with_other_closings(
    history: &[aimob_core::AppraisalRevision],
) -> Vec<aimob_core::AppraisalRevision> {
    let latest = history.iter().find(|revision| revision.document.income_dcf.is_some());
    let latest = latest.expect("revision with a DCF");
    other_closings()
        .into_iter()
        .map(|dcf| {
            let mut revision = latest.clone();
            revision.document.income_dcf = Some(dcf);
            revision
        })
        .chain(other_involutive_closings().into_iter().map(|residual| {
            let mut revision = latest.clone();
            if let Some(involutive) = revision.document.involutive.as_mut() {
                involutive.residual = residual;
            }
            revision
        }))
        .collect()
}

/// Revisões com os cenários das famílias que a jornada não compara.
fn with_other_scenario_families(
    history: &[aimob_core::AppraisalRevision],
) -> Vec<aimob_core::AppraisalRevision> {
    let latest = history.iter().find(|revision| revision.document.income_scenarios.is_some());
    let latest = latest.expect("revision with scenarios");
    other_scenario_families(&latest.document)
        .into_iter()
        .map(|scenarios| {
            let mut revision = latest.clone();
            revision.document.income_scenarios = Some(scenarios);
            revision
        })
        .collect()
}

/// Cenários das duas famílias que a jornada não compara, DCF e involutivo, com as premissas da
/// própria família no caso, uma amostra por encerramento.
fn other_scenario_families(doc: &Document) -> Vec<aimob_core::income_scenarios::Scenarios> {
    let declared = doc.income_scenarios.as_ref().expect("scenarios");
    let dcf_closings =
        std::iter::once(doc.income_dcf.clone().expect("dcf")).chain(other_closings());
    let dcf = dcf_closings
        .map(|dcf| ("dcf", json!({"family": "dcf", "schedule": doc.income_schedule, "dcf": dcf})));
    let declared_involutive = doc.involutive.clone().expect("involutive");
    let involutive = std::iter::once(declared_involutive.residual.clone())
        .chain(other_involutive_closings())
        .map(|residual| {
            let mut premises = declared_involutive.clone();
            premises.residual = residual;
            ("involutive", json!({"family": "involutive", "involutive": premises}))
        });
    dcf.chain(involutive)
        .map(|(family, premises)| {
            let mut wire = serde_json::to_value(declared).expect("scenarios wire");
            wire["family"] = json!(family);
            for key in ["adverse", "favorable"] {
                wire[key]["premises"] = premises.clone();
            }
            wire["sensitivities"][0]["premises"] = premises.clone();
            serde_json::from_value(wire).expect("other scenario family")
        })
        .collect()
}

/// The `not_performed` inspection the journey never reaches, built over the latest revision:
/// the inspection's status and date are pinned together (see `wire::PINS`).
fn without_inspection(
    history: &[aimob_core::AppraisalRevision],
) -> Vec<aimob_core::AppraisalRevision> {
    let mut revision = history[0].clone();
    let dossier = revision.document.subjects[0].dossier.as_mut().expect("dossier");
    dossier.inspection = Some(Inspection {
        status: InspectionStatus::NotPerformed,
        performed_at: None,
        responsible: "Ana Mendes".into(),
        reason: "Acesso ao imóvel negado pelo ocupante.".into(),
        limitations: "Caracterização baseada apenas na documentação.".into(),
        evidence_ids: Vec::new(),
        scope: None,
        inspector: None,
    });
    vec![revision]
}

/// The cost compositions the journey did not show, one revision each (the probe reads the first
/// element of every list): a budget source and component with a missing price and pending or
/// declared incidence, and a CUB area with a pending coefficient. Wire samples only; the core
/// validates real revisions.
fn with_budget_cost(
    history: &[aimob_core::AppraisalRevision],
) -> Vec<aimob_core::AppraisalRevision> {
    let mut revision = history
        .iter()
        .find(|revision| revision.document.cost_composition.is_some())
        .expect("revision with cost")
        .clone();
    let composition = revision.document.cost_composition.as_mut().expect("cost");
    let mut cub = serde_json::to_value(&composition.components[0]).expect("cub component");
    cub["areas"][0]["coefficient"] =
        json!({"state": "pending", "reason": "Coeficiente a calcular."});
    let declared = json!({"state": "declared", "statement": "Levantamento."});
    let budget = json!({
        "method": "budget", "id": "muro", "designation": "Muro", "scopeKeys": ["muro"],
        "lines": [{"id": "l1", "serviceKey": "muro", "quantity": "30", "quantityBasis": declared,
            "unit": "m2", "sourceId": "tabela", "rowId": "r1"}],
        "incidence": {"state": "pending", "statement": "BDI a compor."},
        "coverage": []
    });
    let mut source = serde_json::to_value(&composition.sources[0]).expect("source");
    source["id"] = json!("tabela");
    source["data"] = json!({"kind": "budget", "rows": [{"id": "r1", "serviceKey": "muro",
        "code": "1", "description": "Muro", "unit": "m2",
        "unitCost": {"state": "pending", "reason": "Preço ausente."}}]});
    composition.sources.insert(0, serde_json::from_value(source).expect("budget source"));
    let mut declared_budget = budget.clone();
    declared_budget["incidence"] = json!({"state": "declared", "rates": [{"role": "bdi",
        "base": "direct", "term": {"state": "pending", "coverageKey": "bdi",
            "statement": "BDI a compor."}}]});
    [budget, declared_budget, cub]
        .into_iter()
        .map(|component| {
            let mut variant = revision.clone();
            variant.document.cost_composition.as_mut().expect("cost").components =
                vec![serde_json::from_value(component).expect("component")];
            variant
        })
        .collect()
}

/// A budget composition depreciated by the analytical path with a pending inclusion and a
/// pending repair price: the shapes the CUB journey does not show (recomposition budget,
/// analytical detail, pending data). Wire samples only; the engine validates them.
fn analytical_cost()
-> (aimob_core::cost_composition::Composition, aimob_core::cost_depreciation::Depreciation) {
    let declared = json!({"state": "declared", "statement": "Levantamento."});
    let line = |service: &str, quantity: &str| {
        json!([{"id": "l1", "serviceKey": service, "quantity": quantity,
            "quantityBasis": declared, "unit": "m2", "sourceId": "tabela", "rowId": service}])
    };
    let row = |service: &str, unit_cost: serde_json::Value| {
        json!({"id": service, "serviceKey": service, "code": "1", "description": service,
            "unit": "m2", "unitCost": unit_cost})
    };
    let composition = json!({
        "currency": "BRL", "baseDate": "2026-11-21",
        "sources": [{
            "id": "tabela", "title": "Tabela sintética", "issuer": "Emissor sintético",
            "publication": "DEMO 2026-10", "competence": "2026-10",
            "dateStatement": "Competência mensal.", "region": {"state": "RS"},
            "chargeRegime": declared, "conditionsOfUse": "Teste.",
            "data": {"kind": "budget", "rows": [
                row("muro", json!({"state": "declared", "value": "120"})),
                row("reboco", json!({"state": "pending", "reason": "Preço ausente."}))
            ]},
            "coverage": []
        }],
        "components": [{"method": "budget", "id": "muro", "designation": "Muro",
            "scopeKeys": ["muro"], "lines": line("muro", "100"),
            "incidence": {"state": "not_applicable", "statement": "Preço com incidências."},
            "coverage": []}]
    });
    let pending = json!({"state": "pending", "statement": "A conferir."});
    let depreciation = json!({
        "treatments": [{
            "id": "t-muro", "componentIds": ["muro"],
            "memory": {"homogeneity": {"state": "not_applicable", "statement": "Único."},
                "cause": declared, "inspection": declared,
                "age": {"state": "pending", "statement": "Idade a apurar."},
                "usefulLife": {"state": "declared", "value": "40", "unit": "years",
                    "statement": "Vida útil de referência."},
                "condition": declared, "hypotheses": declared, "basis": declared},
            "approach": {"method": "analytical", "recompositionIds": ["reparo"],
                "inclusion": {"state": "pending", "statement": "Conciliação a fazer."},
                "scopeMap": [{"recompositionId": "reparo", "reproductionScopeKeys": ["muro"],
                    "basis": pending}]}
        }],
        "recompositions": [{"id": "reparo", "designation": "Reboco do muro",
            "scopeKeys": ["reboco"], "lines": line("reboco", "50"),
            "incidence": {"state": "declared", "rates": [{"role": "bdi", "base": "direct",
                "term": {"state": "pending", "coverageKey": "bdi", "statement": "BDI a compor."}}]},
            "coverage": [{"key": "bdi", "treatment": "pending", "statement": "BDI a conferir."}]}],
        "foundation": {
            "items": [
                {"item": 1, "state": "not_met", "componentIds": ["muro"], "statement": "Sem orçamento detalhado."},
                {"item": 2, "state": "not_applicable", "componentIds": ["muro"], "statement": "Sem BDI."},
                {"item": 3, "state": "pending", "componentIds": [], "statement": "Aguardando reparo."}
            ],
            "completeReport": pending,
            "nonFramingReview": pending
        }
    });
    (
        serde_json::from_value(composition).expect("budget composition"),
        serde_json::from_value(depreciation).expect("analytical depreciation"),
    )
}

/// The analytical depreciation (with each recomposition incidence) and a coefficient with
/// pending residual and rate, as document fields. Wire samples only.
fn with_analytical_depreciation(
    history: &[aimob_core::AppraisalRevision],
) -> Vec<aimob_core::AppraisalRevision> {
    let mut revision = history
        .iter()
        .find(|revision| revision.document.cost_depreciation.is_some())
        .expect("revision with depreciation")
        .clone();
    let mut pending = revision.clone();
    let (composition, depreciation) = analytical_cost();
    revision.document.cost_composition = Some(composition);
    revision.document.cost_depreciation = Some(depreciation);
    let mut coefficient = serde_json::to_value(&pending.document.cost_depreciation).expect("dep");
    let absent = json!({"state": "pending", "reason": "A apurar."});
    coefficient["treatments"][0]["approach"]["residual"]["amount"] = absent.clone();
    coefficient["treatments"][0]["approach"]["coefficient"]["amount"] = absent;
    pending.document.cost_depreciation = serde_json::from_value(coefficient).expect("pending");
    let mut variants = vec![revision.clone(), pending];
    for state in ["not_applicable", "pending"] {
        let mut other = revision.clone();
        let mut value = serde_json::to_value(&other.document.cost_depreciation).expect("dep");
        value["recompositions"][0]["incidence"] =
            json!({"state": state, "statement": "Incidência da recomposição."});
        other.document.cost_depreciation = serde_json::from_value(value).expect("incidence");
        variants.push(other);
    }
    variants
}

const FAKE_PDF: &[u8] = b"%PDF-1.7\n1 0 obj << >> endobj\ntrailer\n%%EOF\n";

/// Converter double: the journey never depends on Word or LibreOffice being installed.
struct FakePdfConverter;

impl PdfConverter for FakePdfConverter {
    fn info(&self) -> ConverterInfo {
        ConverterInfo::new(ConverterKind::LibreOffice, "24.2.7.2")
    }

    fn convert(&self, docx: &[u8]) -> aimob_core::Result<Vec<u8>> {
        validate_docx_invariants(docx).expect("converter receives the verified DOCX");
        Ok(FAKE_PDF.to_vec())
    }
}

struct FakeDetector(bool);

impl ConverterDetector for FakeDetector {
    fn detect(&self) -> Vec<Box<dyn PdfConverter>> {
        if self.0 { vec![Box::new(FakePdfConverter)] } else { Vec::new() }
    }
}

#[tokio::test]
async fn without_converter_the_pdf_is_explained_and_refused() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path())
        .expect("open state")
        .with_converter_detector(Arc::new(FakeDetector(false)));

    let availability = ops::report_pdf_converters(&state).await.expect("availability");
    assert!(availability.converters.is_empty());
    assert_eq!(availability.unavailable_reason.as_deref(), Some(NO_CONVERTER_REASON));

    let err = ops::generate_report_pdf(&state, &Uuid::new_v4().to_string(), None)
        .await
        .expect_err("no converter");
    assert_eq!(err.code, ErrorCode::Invalid);
    assert_eq!(err.message, NO_CONVERTER_REASON);
}

/// F5 (#707): the factor memory commands reach the core and refuse what the core refuses.
#[tokio::test]
async fn factor_memory_commands_refuse_unknown_origins_and_price_adoption() {
    use aimob_core::factor_documents::{AdoptionIntent, AdoptionKind, Objective};
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("open state");
    let subject_id = Uuid::new_v4();
    let appraisal =
        ops::create_appraisal(&state, sample_document(subject_id)).await.expect("create");
    let appraisal_id = appraisal.id.to_string();
    let unknown = Uuid::new_v4().to_string();

    assert!(ops::list_factor_documents(&state, &appraisal_id).await.expect("list").is_empty());
    let err = ops::generate_factor_document(&state, &unknown, &subject_id.to_string(), "k".into())
        .await
        .expect_err("unknown execution");
    assert_eq!(err.code, ErrorCode::NotFound);
    let err = ops::generate_factor_document(&state, "x", &subject_id.to_string(), "k".into())
        .await
        .expect_err("invalid id");
    assert_eq!(err.code, ErrorCode::Invalid);
    assert_eq!(
        ops::factor_document_readiness(&state, &unknown).await.expect_err("unknown").code,
        ErrorCode::NotFound
    );
    let blank = ops::export_factor_document_docx_to_path(&state, &unknown, Path::new("   "))
        .await
        .expect_err("blank path");
    assert_eq!(blank.code, ErrorCode::Invalid);

    let intent = |objective| AdoptionIntent {
        execution_id: Uuid::new_v4(),
        subject_id,
        objective,
        kind: AdoptionKind::Central,
        interval_requested: false,
    };
    let price = ops::factor_adoption_domain(&state, &appraisal_id, intent(Objective::Price))
        .await
        .expect_err("price");
    assert!(price.message.contains("Preço de transação"), "{}", price.message);
    let missing =
        ops::factor_adoption_domain(&state, &appraisal_id, intent(Objective::MarketValue))
            .await
            .expect_err("unknown execution");
    assert_eq!(missing.code, ErrorCode::NotFound);
    // Nothing was written: the case stays at its first revision.
    assert_eq!(ops::get_appraisal(&state, &appraisal_id).await.expect("get").revision, 1);
}

/// Progress observed by the test: every value the IPC sink received, in arrival order.
type Seen = Arc<std::sync::Mutex<Vec<aimob_core::model_search::SearchProgress>>>;

#[tokio::test]
async fn model_search_progress_arrives_in_order_and_ends_at_the_evaluated_total() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path().join("app-data")).expect("open state");
    let created =
        ops::create_appraisal(&state, sample_document(Uuid::new_v4())).await.expect("create");
    let appraisal_id = created.id.to_string();

    let seen: Seen = Arc::default();
    let sink = Arc::clone(&seen);
    let observed = ops::run_model_search(&state, &appraisal_id, 1, move |progress| {
        sink.lock().unwrap().push(progress);
    })
    .await
    .expect("observed search");
    let plain = ops::run_method(&state, &appraisal_id, "model-search", 1).await.expect("plain");

    assert_eq!(observed.status, ExecutionStatus::Completed);
    assert_eq!(observed.result_hash, plain.result_hash);
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.first().map(|p| p.evaluated), Some(0));
    assert!(seen.windows(2).all(|pair| pair[0].evaluated <= pair[1].evaluated));
    let last = seen.last().expect("progress");
    assert_eq!(last.evaluated, last.planned);
    assert_eq!(observed.result.as_ref().unwrap()["evaluated_candidates"], json!(last.evaluated));
}

#[tokio::test]
async fn cancel_execution_stops_the_running_search_and_nothing_is_written() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path().join("app-data")).expect("open state");
    let created =
        ops::create_appraisal(&state, sample_document(Uuid::new_v4())).await.expect("create");
    let appraisal_id = created.id.to_string();
    assert!(!ops::cancel_execution(&state, &appraisal_id).expect("nothing to cancel"));

    // The search pauses at its first candidate until the test has tried a second one and
    // cancelled, so both happen while it is certainly running.
    let (reached, wait_reached) = std::sync::mpsc::channel::<()>();
    let (release, wait_release) = std::sync::mpsc::channel::<()>();
    let wait_release = std::sync::Mutex::new(wait_release);
    let seen: Seen = Arc::default();
    let sink = Arc::clone(&seen);
    let running = tokio::spawn({
        let state = state.clone();
        let appraisal_id = appraisal_id.clone();
        async move {
            ops::run_model_search(&state, &appraisal_id, 1, move |progress| {
                sink.lock().unwrap().push(progress);
                if progress.evaluated == 1 {
                    reached.send(()).unwrap();
                    wait_release.lock().unwrap().recv().unwrap();
                }
            })
            .await
        }
    });
    tokio::task::spawn_blocking(move || wait_reached.recv().unwrap()).await.unwrap();

    let second = ops::run_model_search(&state, &appraisal_id, 1, |_| {})
        .await
        .expect_err("second search on the same appraisal");
    assert_eq!(second.code, ErrorCode::Conflict);
    assert!(ops::cancel_execution(&state, &appraisal_id).expect("cancel"));
    release.send(()).unwrap();

    let outcome = running.await.unwrap().expect_err("cancelled search");
    assert_eq!(outcome.code, ErrorCode::Cancelled);
    let evaluated: Vec<usize> = seen.lock().unwrap().iter().map(|p| p.evaluated).collect();
    assert_eq!(evaluated, vec![0, 1]);
    assert!(ops::list_executions(&state, &appraisal_id).await.expect("list").is_empty());
    assert_eq!(ops::get_appraisal(&state, &appraisal_id).await.expect("get").revision, 1);

    // The appraisal is free again once the cancelled search has ended.
    let after = ops::run_model_search(&state, &appraisal_id, 1, |_| {}).await.expect("again");
    assert_eq!(after.status, ExecutionStatus::Completed);
}
