use aimob_core::models::ExecutionMethod;
use aimob_core::{
    AppraisalService, AttachEvidenceInput, BACKUP_FORMAT_VERSION, CoreError, DecisionInput,
    LocalFsBlobStore, LocalProfileInput, SqliteStore,
    backup::{BackupEntryKind, BackupManifest, inspect_backup},
    domain::Document,
    dossier::{Inspection, InspectionStatus},
    framing::{
        AdditionalRequirement, DiagnosticReview, ItemJudgment, ReviewInput as FramingReviewInput,
        Statement,
    },
    models::Artifact,
    periodic_backup::PeriodicBackups,
    ports::{AppraisalStore, BlobStore},
    report_pdf::{PdfRenderer, ReportPdf},
    report_requirements::ReportModality,
    sha256_hex,
    sqlite::{SCHEMA_VERSION, read_schema_version},
};
use aimob_engine::{
    linear::framing::FoundationGrade,
    report::{docx::create_deterministic_zip, validate_docx_invariants},
};
use serde_json::json;
use std::{collections::BTreeMap, fs, num::NonZeroUsize, path::Path, time::Duration};
use tempfile::tempdir;
use uuid::Uuid;

const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nmock-photo-evidence";
const PROFILE_HASH: &str = "9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151";

fn open_file_service(dir: &Path) -> AppraisalService<SqliteStore, LocalFsBlobStore> {
    let store = SqliteStore::open(dir.join("aimob.db")).expect("open file sqlite");
    let blobs = LocalFsBlobStore::new(dir.join("blobs")).expect("open blobs");
    AppraisalService::new(store, blobs)
}

fn sample_document(subject_id: Uuid) -> Document {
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
        "title": "Apartamento Backup SQN 210",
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
            "text": "Mercado residencial com liquidez regular e demanda estável.",
            "subjectIds": [subject_id]
        }
    }))
    .expect("valid sample document")
}

/// Executa a regressão, registra a coerência lida nela e executa de novo sobre a revisão com o
/// veredito: o laudo completo exige a manifestação de coerência da execução da decisão.
fn with_coherence_verdict(
    service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
    appraisal: aimob_core::Appraisal,
) -> (aimob_core::Appraisal, aimob_core::Execution) {
    let first = service
        .run_method(appraisal.id, ExecutionMethod::Regression, appraisal.revision)
        .expect("regressão");
    let mut doc = appraisal.document.clone();
    doc.model_coherence = vec![aimob_core::model_behavior::CoherenceVerdict {
        variable: "area".into(),
        verdict: aimob_core::model_behavior::CoherenceVerdictKind::Coherent,
        justification: "Sinal e elasticidade da área coerentes com o mercado local.".into(),
        execution_id: first.id,
        result_hash: first.result_hash.clone().expect("selo do resultado"),
    }];
    let updated = service
        .update_appraisal(appraisal.id, appraisal.revision, doc, "Coerência do modelo registrada.")
        .expect("veredito de coerência");
    let execution = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("regressão final");
    assert_eq!(execution.result_hash, first.result_hash, "o veredito não muda o resultado");
    (updated, execution)
}

fn populate_complete_case(
    service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
) -> (Uuid, Uuid, Uuid, Uuid, Uuid) {
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("save profile");

    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(sample_document(subject_id)).expect("create appraisal");

    let evidence = service
        .attach_evidence(
            created.id,
            AttachEvidenceInput {
                expected_revision: 1,
                subject_ids: vec![subject_id],
                origin: "Fotografia de fachada".into(),
                original_name: "fachada.png".into(),
                media_type: "image/png".into(),
                bytes: PNG_BYTES.to_vec(),
            },
        )
        .expect("attach evidence");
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
    doc.method_justification = "Mercado com dados homogêneos suficientes para inferência.".into();
    doc.dependent_category = Some("unit".into());
    doc.base_variable = Some("area".into());
    let updated = service
        .update_appraisal(created.id, 1, doc, "Vinculação de evidência fotográfica.")
        .expect("update appraisal");
    let (_, execution) = with_coherence_verdict(service, updated);
    let point_estimate =
        execution.result.as_ref().expect("result")["projections"][0]["point_estimate"]
            .as_f64()
            .expect("point estimate");

    let diagnostic_reviews = [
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
            justification: format!("Conferência do diagnóstico {key} na memória de cálculo."),
            references: vec![reference.into()],
            evidence_ids: vec![evidence_id],
        },
    })
    .collect();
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
            justification: format!("Requisito {key} verificado nos autos."),
            references: vec!["NBR2-9.2.1.1".into()],
            evidence_ids: vec![evidence_id],
        },
    })
    .collect();

    let review = service
        .record_framing_review(
            created.id,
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
                justification: "Enquadramento em Grau III sustentado pela amostra.".into(),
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
                            justification: "Identificação fotográfica completa.".into(),
                            references: vec!["NBR2-9.2.1-T1:item3".into()],
                            evidence_ids: vec![evidence_id],
                        },
                    },
                ],
                diagnostic_reviews,
                additional_requirements,
                precision_justification: None,
                transformed_estimand: None,
                source_review_id: None,
            },
        )
        .expect("record framing");

    let decision = service
        .record_decision(
            created.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: format!("{point_estimate:.8}"),
                justification: "Adoção integral da tendência central.".into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
        .expect("record decision");

    let report = service
        .generate_report_docx(created.id, decision.id, ReportModality::Full)
        .expect("generate report");

    (created.id, subject_id, evidence_id, execution.id, report.id)
}

fn read_zip_entries_test(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let eocd_idx = (0..=bytes.len() - 22)
        .rev()
        .find(|&i| bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .expect("eocd");
    let total_entries = u16::from_le_bytes([bytes[eocd_idx + 10], bytes[eocd_idx + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd_idx + 16],
        bytes[eocd_idx + 17],
        bytes[eocd_idx + 18],
        bytes[eocd_idx + 19],
    ]) as usize;

    let mut map = BTreeMap::new();
    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        let comp_size = u32::from_le_bytes([
            bytes[cursor + 20],
            bytes[cursor + 21],
            bytes[cursor + 22],
            bytes[cursor + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[cursor + 30], bytes[cursor + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[cursor + 32], bytes[cursor + 33]]) as usize;
        let local_offset = u32::from_le_bytes([
            bytes[cursor + 42],
            bytes[cursor + 43],
            bytes[cursor + 44],
            bytes[cursor + 45],
        ]) as usize;
        let name = std::str::from_utf8(&bytes[cursor + 46..cursor + 46 + name_len])
            .expect("utf8")
            .to_string();
        let local_name_len =
            u16::from_le_bytes([bytes[local_offset + 26], bytes[local_offset + 27]]) as usize;
        let local_extra_len =
            u16::from_le_bytes([bytes[local_offset + 28], bytes[local_offset + 29]]) as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        map.insert(name, bytes[data_start..data_start + comp_size].to_vec());
        cursor += 46 + name_len + extra_len + comment_len;
    }
    map
}

#[test]
fn backup_exports_consistent_wal_snapshot_and_restores_into_clean_directory() {
    let source_dir = tempdir().expect("source tempdir");
    let source_service = open_file_service(source_dir.path());
    let (appraisal_id, subject_id, evidence_id, execution_id, report_id) =
        populate_complete_case(&source_service);

    // Confirm WAL file exists with uncommitted-to-main-db pages before backup.
    assert!(source_dir.path().join("aimob.db-wal").exists());

    let export_dir = tempdir().expect("export tempdir");
    let backup_path = export_dir.path().join("aimob-backup");
    let exported = source_service.export_backup(&backup_path).expect("export backup");
    assert!(exported.path.ends_with("aimob-backup.zip"));
    assert!(exported.path.is_file());
    assert_eq!(exported.manifest.format_version, BACKUP_FORMAT_VERSION);
    assert_eq!(exported.manifest.counts.appraisals, 1);
    assert_eq!(exported.manifest.counts.revisions, 3);
    assert_eq!(exported.manifest.counts.executions, 2);
    assert_eq!(exported.manifest.counts.framing_reviews, 1);
    assert_eq!(exported.manifest.counts.decisions, 1);
    assert_eq!(exported.manifest.counts.reports, 1);
    assert_eq!(exported.manifest.counts.blobs, 2);

    let inspected = inspect_backup(&exported.path).expect("inspect backup");
    assert_eq!(inspected.counts, exported.manifest.counts);
    assert!(
        inspected.files.iter().any(|f| f.path == "aimob.db" && f.kind == BackupEntryKind::Database)
    );
    assert_eq!(inspected.files.iter().filter(|f| f.kind == BackupEntryKind::Blob).count(), 2);

    let target_dir = tempdir().expect("target tempdir");
    let target_service = open_file_service(target_dir.path());
    let restored = target_service
        .restore_backup(&exported.path, Some(&target_dir.path().join("backups")))
        .expect("restore backup");
    assert_eq!(restored.manifest.counts, exported.manifest.counts);
    assert!(restored.safety_backup_path.as_ref().is_some_and(|p| p.is_file()));

    let profile = target_service.get_local_profile().expect("restored profile");
    assert_eq!(profile.evaluator_name, "Ana Mendes");
    assert_eq!(profile.professional_registration, "CREA-DF 12345/D");

    let appraisals = target_service.list_appraisals().expect("list restored appraisals");
    assert_eq!(appraisals.len(), 1);
    assert_eq!(appraisals[0].appraisal_id(), appraisal_id);
    assert_eq!(appraisals[0].verified().expect("verified").revision, 3);

    let (_ev_ref, ev_bytes) = target_service
        .read_evidence_bytes(appraisal_id, 3, subject_id, evidence_id)
        .expect("read restored evidence");
    assert_eq!(ev_bytes, PNG_BYTES);

    let frozen = target_service.frozen_calculation(execution_id).expect("frozen restored calc");
    assert_eq!(frozen.execution.id, execution_id);

    let (_report, docx_bytes) =
        target_service.read_report_docx(report_id).expect("read restored docx");
    validate_docx_invariants(&docx_bytes).expect("restored docx invariants");
}

#[test]
fn restore_rejects_corrupted_tampered_and_unsafe_backups_without_losing_live_data() {
    let backup_src_dir = tempdir().expect("backup src tempdir");
    let backup_src_service = open_file_service(backup_src_dir.path());
    let (backed_up_id, ..) = populate_complete_case(&backup_src_service);
    let backup_out_dir = tempdir().expect("backup out tempdir");
    let valid_backup = backup_src_service
        .export_backup(&backup_out_dir.path().join("valid.zip"))
        .expect("export valid backup");
    let valid_zip_bytes = fs::read(&valid_backup.path).expect("read valid zip");

    // Populate a live target store with distinct data that must survive all rejected restores.
    let live_dir = tempdir().expect("live tempdir");
    let live_service = open_file_service(live_dir.path());
    live_service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Avaliador Vigente".into(),
            professional_registration: "CREA-SP 99999/D".into(),
            office_name: "Escritório Vigente".into(),
            city: "São Paulo".into(),
        })
        .expect("save live profile");
    let live_case = live_service
        .create_appraisal(sample_document(Uuid::new_v4()))
        .expect("create live appraisal");
    let orphan_blob = live_dir.path().join("blobs").join("sha256").join("orphan.png");
    fs::write(&orphan_blob, b"orphan-before-restore").expect("write orphan blob");

    let safety_dir = live_dir.path().join("backups");
    let tamper_dir = tempdir().expect("tamper tempdir");

    // 1. Truncated / corrupted ZIP
    let truncated_path = tamper_dir.path().join("truncated.zip");
    fs::write(&truncated_path, &valid_zip_bytes[..valid_zip_bytes.len() / 2])
        .expect("write truncated");
    let err = live_service
        .restore_backup(&truncated_path, Some(&safety_dir))
        .expect_err("truncated zip rejected");
    assert!(matches!(err, CoreError::Integrity(_)));

    // 2. Hash mismatch on aimob.db
    let mut entries = read_zip_entries_test(&valid_zip_bytes);
    let mut manifest: BackupManifest =
        serde_json::from_slice(entries.get("manifest.json").expect("manifest"))
            .expect("parse manifest");
    manifest.files.iter_mut().find(|f| f.path == "aimob.db").expect("db entry").sha256 =
        "f".repeat(64);
    entries.insert("manifest.json".into(), serde_json::to_vec(&manifest).expect("encode manifest"));
    let db_hash_mismatch_path = tamper_dir.path().join("db-hash-mismatch.zip");
    let refs: Vec<(&str, &[u8])> =
        entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    fs::write(&db_hash_mismatch_path, create_deterministic_zip(&refs)).expect("write db mismatch");
    let err = live_service
        .restore_backup(&db_hash_mismatch_path, Some(&safety_dir))
        .expect_err("db hash mismatch rejected");
    assert!(matches!(err, CoreError::Integrity(_)));

    // 3. Blob payload tampered (hash mismatch against manifest + filename)
    let mut entries = read_zip_entries_test(&valid_zip_bytes);
    let blob_key = entries
        .keys()
        .find(|k| k.starts_with("blobs/sha256/") && k.ends_with(".png"))
        .expect("png blob key")
        .clone();
    entries.insert(blob_key, b"\x89PNG\r\n\x1a\ntampered-bytes".to_vec());
    let blob_tampered_path = tamper_dir.path().join("blob-tampered.zip");
    let refs: Vec<(&str, &[u8])> =
        entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    fs::write(&blob_tampered_path, create_deterministic_zip(&refs)).expect("write blob tampered");
    let err = live_service
        .restore_backup(&blob_tampered_path, Some(&safety_dir))
        .expect_err("tampered blob rejected");
    assert!(matches!(err, CoreError::Integrity(_)));

    // 4. Extra undeclared file in ZIP
    let mut entries = read_zip_entries_test(&valid_zip_bytes);
    entries.insert("extra.txt".into(), b"undeclared".to_vec());
    let extra_entry_path = tamper_dir.path().join("extra-entry.zip");
    let refs: Vec<(&str, &[u8])> =
        entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    fs::write(&extra_entry_path, create_deterministic_zip(&refs)).expect("write extra entry");
    let err = live_service
        .restore_backup(&extra_entry_path, Some(&safety_dir))
        .expect_err("extra entry rejected");
    assert!(matches!(err, CoreError::Integrity(_)));

    // 5. Missing blob referenced by DB
    let mut entries = read_zip_entries_test(&valid_zip_bytes);
    let mut manifest: BackupManifest =
        serde_json::from_slice(entries.get("manifest.json").expect("manifest"))
            .expect("parse manifest");
    let removed_blob = manifest
        .files
        .iter()
        .find(|f| f.kind == BackupEntryKind::Blob)
        .expect("blob entry")
        .path
        .clone();
    entries.remove(&removed_blob);
    manifest.files.retain(|f| f.path != removed_blob);
    entries.insert("manifest.json".into(), serde_json::to_vec(&manifest).expect("encode manifest"));
    let missing_blob_path = tamper_dir.path().join("missing-blob.zip");
    let refs: Vec<(&str, &[u8])> =
        entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    fs::write(&missing_blob_path, create_deterministic_zip(&refs)).expect("write missing blob");
    let err = live_service
        .restore_backup(&missing_blob_path, Some(&safety_dir))
        .expect_err("missing blob rejected");
    assert!(matches!(err, CoreError::Integrity(_)));

    // 6. Path traversal inside ZIP
    let mut entries = read_zip_entries_test(&valid_zip_bytes);
    entries.insert("../escape.txt".into(), b"evil".to_vec());
    let traversal_path = tamper_dir.path().join("traversal.zip");
    let refs: Vec<(&str, &[u8])> =
        entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    fs::write(&traversal_path, create_deterministic_zip(&refs)).expect("write traversal");
    let err = live_service
        .restore_backup(&traversal_path, Some(&safety_dir))
        .expect_err("traversal rejected");
    assert!(matches!(err, CoreError::Integrity(_)));

    // Live data must remain completely intact and no safety backup should be created on rejected restores.
    assert!(!safety_dir.exists(), "no safety backup created when validation fails");
    assert_eq!(
        live_service.get_local_profile().expect("live profile").evaluator_name,
        "Avaliador Vigente"
    );
    let live_cases = live_service.list_appraisals().expect("live appraisals");
    assert_eq!(live_cases.len(), 1);
    assert_eq!(live_cases[0].appraisal_id(), live_case.id);
    assert!(orphan_blob.exists());

    // Now restore the valid backup: safety backup is created, live DB is replaced, orphan blob is cleaned.
    let restored = live_service
        .restore_backup(&valid_backup.path, Some(&safety_dir))
        .expect("valid restore over populated store");
    let safety_path = restored.safety_backup_path.expect("safety backup path");
    assert!(safety_path.is_file());
    assert!(!orphan_blob.exists(), "orphan blob should be removed after successful restore");
    assert_eq!(
        live_service.get_local_profile().expect("restored profile").evaluator_name,
        "Ana Mendes"
    );
    let restored_cases = live_service.list_appraisals().expect("restored appraisals");
    assert_eq!(restored_cases.len(), 1);
    assert_eq!(restored_cases[0].appraisal_id(), backed_up_id);

    // And the safety backup itself can restore the previous live state!
    let safety_manifest = inspect_backup(&safety_path).expect("inspect safety backup");
    assert_eq!(safety_manifest.counts.appraisals, 1);
    live_service.restore_backup(&safety_path, None).expect("restore safety backup");
    assert_eq!(
        live_service.get_local_profile().expect("re-restored profile").evaluator_name,
        "Avaliador Vigente"
    );
    assert_eq!(
        live_service.list_appraisals().expect("re-restored appraisals")[0].appraisal_id(),
        live_case.id
    );
    assert_eq!(sha256_hex(PNG_BYTES).len(), 64);
}

/// Rewrites the packaged `aimob.db` through `edit_db` and the manifest through `edit_manifest`,
/// keeping the database entry's hash and size consistent so only the schema checks can object.
fn rewrite_backup(
    valid_zip_bytes: &[u8],
    edit_db: impl FnOnce(&rusqlite::Connection),
    edit_manifest: impl FnOnce(&mut BackupManifest),
) -> Vec<u8> {
    let mut entries = read_zip_entries_test(valid_zip_bytes);
    let scratch = tempdir().expect("scratch tempdir");
    let db_path = scratch.path().join("aimob.db");
    fs::write(&db_path, &entries["aimob.db"]).expect("write packaged db");
    {
        let conn = rusqlite::Connection::open(&db_path).expect("open packaged db");
        edit_db(&conn);
    }
    let db_bytes = fs::read(&db_path).expect("read edited db");

    let mut manifest: BackupManifest =
        serde_json::from_slice(&entries["manifest.json"]).expect("parse manifest");
    let db_entry = manifest.files.iter_mut().find(|f| f.path == "aimob.db").expect("db entry");
    db_entry.sha256 = sha256_hex(&db_bytes);
    db_entry.size_bytes = db_bytes.len();
    edit_manifest(&mut manifest);

    entries.insert("aimob.db".into(), db_bytes);
    entries.insert("manifest.json".into(), serde_json::to_vec(&manifest).expect("encode manifest"));
    let refs: Vec<(&str, &[u8])> =
        entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    create_deterministic_zip(&refs)
}

#[test]
fn v7_backup_with_a_converted_pdf_is_restored_and_read_on_the_current_schema() {
    let source_dir = tempdir().expect("source tempdir");
    let source = open_file_service(source_dir.path());
    let (.., report_id) = populate_complete_case(&source);
    let pdf = source.generate_report_pdf(report_id).expect("pdf");
    let pdf_bytes = source.read_report_pdf(pdf.id).expect("pdf bytes").1;
    let exported = source.export_backup(&source_dir.path().join("atual.zip")).expect("export");

    // O pacote volta a ser o de um AIMOB v7, cuja linha registra o PDF convertido pelo Word.
    let v7_path = source_dir.path().join("v7.zip");
    fs::write(
        &v7_path,
        rewrite_backup(
            &fs::read(&exported.path).expect("zip"),
            |conn| {
                conn.execute_batch(
                    "DROP TRIGGER protect_report_pdfs_update;
                     ALTER TABLE report_pdfs RENAME COLUMN renderer TO converter;
                     ALTER TABLE report_pdfs RENAME COLUMN renderer_version TO converter_version;
                     UPDATE report_pdfs SET converter = 'word', converter_version = '16.0.17928';
                     DELETE FROM schema_migrations WHERE version > 7;",
                )
                .expect("downgrade packaged db to v7");
            },
            |manifest| manifest.schema_version = Some(7),
        ),
    )
    .expect("write v7 backup");

    let target_dir = tempdir().expect("target tempdir");
    let target = open_file_service(target_dir.path());
    target.restore_backup(&v7_path, Some(&target_dir.path().join("backups"))).expect("restore");

    let (restored, bytes) = target.read_report_pdf(pdf.id).expect("converted pdf readable");
    assert_eq!(
        (restored.renderer, restored.renderer_version.as_str()),
        (PdfRenderer::Word, "16.0.17928")
    );
    assert_eq!(bytes, pdf_bytes);
    let conn = target.store().connection().expect("conn");
    assert_eq!(read_schema_version(&conn).expect("schema version"), Some(SCHEMA_VERSION));
}

#[test]
fn restore_checks_the_packaged_schema_version_before_touching_local_data() {
    let src_dir = tempdir().expect("src tempdir");
    let src_service = open_file_service(src_dir.path());
    let (backed_up_id, ..) = populate_complete_case(&src_service);
    let out_dir = tempdir().expect("out tempdir");
    let valid = src_service.export_backup(&out_dir.path().join("valid.zip")).expect("export");
    assert_eq!(valid.manifest.schema_version, Some(SCHEMA_VERSION));
    let valid_zip_bytes = fs::read(&valid.path).expect("read valid zip");

    let live_dir = tempdir().expect("live tempdir");
    let live_service = open_file_service(live_dir.path());
    let live_case = live_service
        .create_appraisal(sample_document(Uuid::new_v4()))
        .expect("create live appraisal");
    let safety_dir = live_dir.path().join("backups");
    let live_ids = || -> Vec<Uuid> {
        live_service
            .list_appraisals()
            .expect("live appraisals")
            .iter()
            .map(|a| a.appraisal_id())
            .collect()
    };
    let live_db_before = live_ids();

    // Newer schema: refused on inspection and on restore, before the safety backup.
    let newer_path = out_dir.path().join("newer.zip");
    fs::write(
        &newer_path,
        rewrite_backup(
            &valid_zip_bytes,
            |conn| {
                conn.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (999, 'futuro')",
                    [],
                )
                .expect("future version");
            },
            |manifest| manifest.schema_version = Some(999),
        ),
    )
    .expect("write newer backup");
    for err in [
        inspect_backup(&newer_path).expect_err("newer inspection refused"),
        live_service.restore_backup(&newer_path, Some(&safety_dir)).expect_err("newer refused"),
    ] {
        assert!(
            matches!(&err, CoreError::Integrity(msg) if msg.contains("versão mais nova do AIMOB")),
            "{err:?}"
        );
    }

    // Manifest declaring a version the packaged database does not have is tampered.
    let mismatch_path = out_dir.path().join("mismatch.zip");
    fs::write(
        &mismatch_path,
        rewrite_backup(&valid_zip_bytes, |_| {}, |manifest| manifest.schema_version = Some(1)),
    )
    .expect("write mismatch backup");
    let err = live_service
        .restore_backup(&mismatch_path, Some(&safety_dir))
        .expect_err("schema mismatch refused");
    assert!(matches!(err, CoreError::Integrity(_)));

    assert!(!safety_dir.exists(), "no safety backup created when the schema check fails");
    assert_eq!(live_ids(), live_db_before);
    assert_eq!(live_db_before, vec![live_case.id]);

    // Older schema in a pre-#742 manifest (no schemaVersion): accepted and migrated on reopen.
    let older_path = out_dir.path().join("older.zip");
    fs::write(
        &older_path,
        rewrite_backup(
            &valid_zip_bytes,
            |conn| {
                // Desfaz o que não é idempotente: a v7 acrescenta uma coluna a `reports`, e a v8
                // renomeia as colunas do renderizador de `report_pdfs`.
                conn.execute_batch(
                    "DROP TABLE import_mapping_profiles;
                     ALTER TABLE reports DROP COLUMN app_version;
                     ALTER TABLE report_pdfs RENAME COLUMN renderer TO converter;
                     ALTER TABLE report_pdfs RENAME COLUMN renderer_version TO converter_version;
                     DELETE FROM schema_migrations WHERE version > 1;",
                )
                .expect("downgrade packaged db to v1");
            },
            |manifest| manifest.schema_version = None,
        ),
    )
    .expect("write older backup");
    let manifest_json =
        &read_zip_entries_test(&fs::read(&older_path).expect("older zip"))["manifest.json"];
    assert!(!String::from_utf8_lossy(manifest_json).contains("schemaVersion"));

    live_service.restore_backup(&older_path, Some(&safety_dir)).expect("older restore");
    assert!(safety_dir.is_dir(), "safety backup created for the accepted restore");
    assert_eq!(live_service.list_appraisals().expect("restored")[0].appraisal_id(), backed_up_id);
    let conn = live_service.store().connection().expect("conn");
    assert_eq!(read_schema_version(&conn).expect("schema version"), Some(SCHEMA_VERSION));
}

// --- PDF of the report, rendered by the engine (#746, ADR 0050) --------------------------------

/// A PDF converted by Microsoft Word before ADR 0050, as such rows were recorded.
const CONVERTED_PDF: &[u8] = b"%PDF-1.7\n1 0 obj << >> endobj\ntrailer\n%%EOF\n";

fn record_converted_pdf<S: AppraisalStore, B: BlobStore>(
    service: &AppraisalService<S, B>,
    report_id: Uuid,
) -> ReportPdf {
    let docx = service.get_report(report_id).expect("report").artifact.expect("docx");
    let artifact = service.blobs().put("pdf", "application/pdf", CONVERTED_PDF).expect("blob");
    let pdf = ReportPdf {
        id: Uuid::new_v4(),
        report_id,
        docx_sha256: docx.sha256,
        artifact,
        renderer: PdfRenderer::Word,
        renderer_version: "16.0.17928".into(),
        created_at: "2026-11-30T10:00:00Z".into(),
    };
    service.store().insert_report_pdf(&pdf).expect("converted pdf row");
    pdf
}

#[test]
fn report_pdf_is_rendered_by_the_engine_and_linked_to_the_docx_by_hash() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (appraisal_id, .., report_id) = populate_complete_case(&service);
    let report_before = service.get_report(report_id).expect("report");
    let (_, docx) = service.read_report_docx(report_id).expect("docx");

    let pdf = service.generate_report_pdf(report_id).expect("pdf");

    let docx_artifact = report_before.artifact.clone().expect("docx artifact");
    assert_eq!(pdf.report_id, report_id);
    assert_eq!(pdf.docx_sha256, docx_artifact.sha256);
    assert_eq!(pdf.artifact.path, format!("sha256/{}.pdf", pdf.artifact.sha256));
    assert_eq!(
        (pdf.renderer, pdf.renderer_version.as_str()),
        (PdfRenderer::AimobEngine, aimob_engine::PDF_LAYOUT_VERSION)
    );
    let stored = fs::read(dir.path().join("blobs").join(&pdf.artifact.path)).expect("pdf blob");
    assert!(stored.starts_with(b"%PDF-1.7"));
    assert!(String::from_utf8_lossy(&stored).contains("<pdfaid:part>2</pdfaid:part>"));

    // Rendered from the sealed assembly: the same report always gives the same bytes.
    let again = service.generate_report_pdf(report_id).expect("second pdf");
    assert_ne!(again.id, pdf.id);
    assert_eq!(again.artifact, pdf.artifact);

    // Derived, not a new report: the DOCX, its seal and the report list are untouched.
    let report_after = service.get_report(report_id).expect("report after");
    assert_eq!(report_after.assembly_hash, report_before.assembly_hash);
    assert_eq!(report_after.seal, report_before.seal);
    assert_eq!(service.read_report_docx(report_id).expect("docx after").1, docx);
    assert_eq!(service.list_reports(appraisal_id).expect("reports").len(), 1);

    let listed = service.list_report_pdfs(report_id).expect("pdfs");
    assert_eq!(listed.len(), 2);
    assert!(listed.contains(&pdf));
    let (read, bytes) = service.read_report_pdf(pdf.id).expect("read pdf");
    assert_eq!((read, bytes), (pdf, stored));
}

#[test]
fn report_pdf_refuses_a_corrupted_docx_and_records_nothing() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (.., report_id) = populate_complete_case(&service);
    let artifact = service.get_report(report_id).expect("report").artifact.expect("artifact");
    fs::write(dir.path().join("blobs").join(&artifact.path), b"PK corrompido").expect("tamper");

    let err = service.generate_report_pdf(report_id).expect_err("refused");

    assert!(matches!(err, CoreError::Integrity(_)), "{err:?}");
    assert!(service.list_report_pdfs(report_id).expect("pdfs").is_empty());
}

#[test]
fn report_pdf_tampered_blob_is_refused_on_read() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (.., report_id) = populate_complete_case(&service);
    let pdf = service.generate_report_pdf(report_id).expect("pdf");
    fs::write(dir.path().join("blobs").join(&pdf.artifact.path), b"%PDF-1.7 outro\n%%EOF")
        .expect("tamper");

    assert!(matches!(service.read_report_pdf(pdf.id), Err(CoreError::Integrity(_))));
}

#[test]
fn deletion_impact_counts_report_pdfs_and_deletion_removes_them() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (appraisal_id, .., report_id) = populate_complete_case(&service);
    let other = service.create_appraisal(sample_document(Uuid::new_v4())).expect("other appraisal");
    let first = service.generate_report_pdf(report_id).expect("first pdf");
    let second = record_converted_pdf(&service, report_id);

    let impact = service.appraisal_deletion_impact(appraisal_id).expect("impact");
    assert_eq!(impact.report_pdfs, 2);
    assert_eq!(service.appraisal_deletion_impact(other.id).expect("other impact").report_pdfs, 0);

    service.delete_appraisal(appraisal_id).expect("delete");

    assert!(matches!(service.list_report_pdfs(report_id), Err(CoreError::NotFound(_))));
    for pdf in [&first, &second] {
        assert!(matches!(service.read_report_pdf(pdf.id), Err(CoreError::NotFound(_))));
    }
    // The content-addressed file is no longer referenced, so no later backup carries it.
    let exported = service.export_backup(&dir.path().join("sem-pdf.zip")).expect("export");
    let pdf_entry = format!("blobs/{}", first.artifact.path);
    assert!(exported.manifest.files.iter().all(|f| f.path != pdf_entry));
}

fn blob_file(dir: &Path, artifact: &Artifact) -> std::path::PathBuf {
    dir.join("blobs").join(&artifact.path)
}

#[test]
fn deleting_an_appraisal_removes_its_files_but_keeps_content_another_case_cites() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (appraisal_id, .., report_id) = populate_complete_case(&service);
    let pdf = service.generate_report_pdf(report_id).expect("pdf");
    let docx = service.get_report(report_id).expect("report").artifact.expect("docx");
    let subject = Uuid::new_v4();
    let other = service.create_appraisal(sample_document(subject)).expect("other appraisal");
    let shared = service
        .attach_evidence(
            other.id,
            AttachEvidenceInput {
                expected_revision: 1,
                subject_ids: vec![subject],
                origin: "Mesma fotografia, outro caso".into(),
                original_name: "fachada.png".into(),
                media_type: "image/png".into(),
                bytes: PNG_BYTES.to_vec(),
            },
        )
        .expect("same bytes in another case");
    for artifact in [&pdf.artifact, &docx, &shared.artifact] {
        assert!(blob_file(dir.path(), artifact).exists(), "{}", artifact.path);
    }

    service.delete_appraisal(appraisal_id).expect("delete");
    service.wait_for_orphan_sweep();

    assert!(!blob_file(dir.path(), &pdf.artifact).exists(), "PDF do laudo continua em disco");
    assert!(!blob_file(dir.path(), &docx).exists(), "DOCX do laudo continua em disco");
    assert!(blob_file(dir.path(), &shared.artifact).exists(), "o outro caso perdeu a evidência");

    service.delete_appraisal(other.id).expect("delete other");
    service.wait_for_orphan_sweep();

    assert!(!blob_file(dir.path(), &shared.artifact).exists());
}

#[test]
fn sweep_removes_orphans_a_crash_left_and_never_temporaries_or_referenced_files() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (.., report_id) = populate_complete_case(&service);
    let docx = service.get_report(report_id).expect("report").artifact.expect("docx");
    let sha_dir = dir.path().join("blobs").join("sha256");
    let orphan = sha_dir.join(format!("{}.pdf", sha256_hex(b"%PDF orfao")));
    let temporary = sha_dir.join(".tmpGravandoAgora");
    fs::write(&orphan, b"%PDF orfao").expect("orphan");
    fs::write(&temporary, b"meio arquivo").expect("temporary");

    assert_eq!(service.sweep_orphan_blobs().expect("sweep"), 1);

    assert!(!orphan.exists());
    assert!(temporary.exists());
    assert!(blob_file(dir.path(), &docx).exists());
    assert_eq!(service.sweep_orphan_blobs().expect("second sweep"), 0);
}

#[test]
fn backup_carries_engine_and_converted_report_pdfs_through_restore() {
    let source_dir = tempdir().expect("source tempdir");
    let source = open_file_service(source_dir.path());
    let (.., report_id) = populate_complete_case(&source);
    let rendered = source.generate_report_pdf(report_id).expect("pdf");
    let converted = record_converted_pdf(&source, report_id);
    let rendered_bytes = source.read_report_pdf(rendered.id).expect("rendered").1;

    let exported = source.export_backup(&source_dir.path().join("com-pdf.zip")).expect("export");
    assert_eq!(exported.manifest.counts.blobs, 4);
    for pdf in [&rendered, &converted] {
        let entry = format!("blobs/{}", pdf.artifact.path);
        assert!(exported.manifest.files.iter().any(|f| f.path == entry), "{entry}");
    }

    let target_dir = tempdir().expect("target tempdir");
    let target = open_file_service(target_dir.path());
    target
        .restore_backup(&exported.path, Some(&target_dir.path().join("backups")))
        .expect("restore");

    let (restored, bytes) = target.read_report_pdf(rendered.id).expect("restored pdf");
    assert_eq!((restored, bytes), (rendered, rendered_bytes));
    let (restored, bytes) = target.read_report_pdf(converted.id).expect("restored converted pdf");
    assert_eq!((restored, bytes.as_slice()), (converted, CONVERTED_PDF));
}

#[test]
fn periodic_backup_restores_like_a_manual_one_and_rotates_only_after_it_is_written() {
    let dir = tempdir().expect("tempdir");
    let service = open_file_service(dir.path());
    let (.., report_id) = populate_complete_case(&service);
    let docx = service.get_report(report_id).expect("report").artifact.expect("docx");
    let folder = dir.path().join("backups");
    let backups = PeriodicBackups::new(&folder, "maquina");
    let day = Duration::from_secs(24 * 60 * 60);
    assert!(backups.is_overdue(day).expect("no backup yet"));

    let manual = service.export_backup(&folder.join("aimob-backup-manual.zip")).expect("manual");
    let first = service.take_periodic_backup(&backups, NonZeroUsize::MIN).expect("periodic");
    assert!(!backups.is_overdue(day).expect("just taken"));
    assert_eq!(first.manifest.counts, manual.manifest.counts);

    let target_dir = tempdir().expect("target tempdir");
    let target = open_file_service(target_dir.path());
    target.restore_backup(&first.path, None).expect("verified restore");
    assert!(blob_file(target_dir.path(), &docx).exists());

    // An older one goes only with a new package in place: a failed export removes nothing.
    let name = first.path.file_name().unwrap().to_str().unwrap();
    let stamp_at = name.len() - "AAAAMMDD-HHMMSS.zip".len();
    let older = folder.join(format!("{}20200101-000000.zip", &name[..stamp_at]));
    fs::rename(&first.path, &older).expect("age the backup");
    let docx_path = blob_file(dir.path(), &docx);
    let docx_bytes = fs::read(&docx_path).expect("docx bytes");
    fs::remove_file(&docx_path).expect("lose the docx");
    service.take_periodic_backup(&backups, NonZeroUsize::MIN).expect_err("missing blob");
    assert!(older.exists());
    assert_eq!(fs::read_dir(&folder).expect("folder").count(), 2);

    fs::write(&docx_path, docx_bytes).expect("docx back");
    let second = service.take_periodic_backup(&backups, NonZeroUsize::MIN).expect("periodic");
    assert!(second.path.exists());
    assert!(!older.exists());
    assert!(manual.path.exists());
}

/// The database was lost and the application opened an empty one: its backup must not push out the
/// only package that still has the work.
#[test]
fn periodic_backup_without_appraisals_never_removes_one_that_has_them() {
    let dir = tempdir().expect("tempdir");
    let backups = PeriodicBackups::new(dir.path().join("backups"), "maquina");
    let keep = NonZeroUsize::MIN;
    let aged = |backup: &Path, stamp: &str| {
        let name = backup.file_name().unwrap().to_str().unwrap();
        let stamp_at = name.len() - "AAAAMMDD-HHMMSS.zip".len();
        let older = backup.with_file_name(format!("{}{stamp}.zip", &name[..stamp_at]));
        fs::rename(backup, &older).expect("age the backup");
        older
    };
    let service = open_file_service(&dir.path().join("antes"));
    populate_complete_case(&service);
    let taken = service.take_periodic_backup(&backups, keep).expect("periodic");
    let with_work = aged(&taken.path, "20200101-000000");

    let empty = open_file_service(&dir.path().join("depois"));
    let taken = empty.take_periodic_backup(&backups, keep).expect("empty");
    assert!(with_work.exists());
    let without_work = aged(&taken.path, "20200102-000000");
    empty.take_periodic_backup(&backups, keep).expect("empty again");
    assert!(with_work.exists());
    assert!(!without_work.exists());

    let current = service.take_periodic_backup(&backups, keep).expect("work is back");
    assert!(!with_work.exists());
    assert!(current.path.exists());
}
