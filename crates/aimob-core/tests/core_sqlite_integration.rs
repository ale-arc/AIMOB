use aimob_core::{
    AppraisalService, AttachEvidenceInput, CoreError, LocalFsBlobStore, LocalProfileInput,
    SqliteStore,
    domain::Document,
    sample_import::{Choice, Decision, ImportInput, Mapping, Mode, StateEncoding},
};
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

fn sample_document(subject_id: Uuid) -> Document {
    serde_json::from_value(json!({
        "title": "Apartamento Asa Norte",
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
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
                "designation": "Unidade 302",
                "values": { "area": 85.0 }
            }
        ],
        "sample": [
            {
                "id": "E-1",
                "values": { "area": 80.0, "unit_price": 7500.0 },
                "excluded": false,
                "justification": "",
                "source": "Pesquisa de mercado"
            },
            {
                "id": "E-2",
                "values": { "area": 90.0, "unit_price": 7800.0 },
                "excluded": false,
                "justification": "",
                "source": "Pesquisa de mercado"
            }
        ],
        "independentVariables": ["area"],
        "transformations": { "area": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("valid document fixture")
}

fn new_file_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open(dir.path().join("db/aimob.db")).expect("sqlite open");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blob store");
    (dir, AppraisalService::new(store, blobs))
}

#[test]
fn local_profile_defaults_and_persists_across_reopen() {
    let (dir, service) = new_file_service();
    let initial = service.get_local_profile().expect("default profile");
    assert!(initial.evaluator_name.is_empty());

    let saved = service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "  Ana Mendes  ".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("save profile");
    assert_eq!(saved.evaluator_name, "Ana Mendes");
    assert_eq!(saved.professional_registration, "CREA-DF 12345/D");
    assert!(!saved.updated_at.is_empty());

    let err = service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "x".repeat(201),
            professional_registration: String::new(),
            office_name: String::new(),
            city: String::new(),
        })
        .unwrap_err();
    assert!(matches!(err, CoreError::Invalid(_)));
    drop(service);

    let reopened = AppraisalService::new(
        SqliteStore::open(dir.path().join("db/aimob.db")).expect("reopen"),
        LocalFsBlobStore::new(dir.path().join("blobs")).expect("reopen blobs"),
    );
    let loaded = reopened.get_local_profile().expect("reload profile");
    assert_eq!(loaded.evaluator_name, "Ana Mendes");
    assert_eq!(loaded.city, "Brasília");
}

#[test]
fn sqlite_enforces_wal_foreign_keys_and_idempotent_migrations() {
    let (dir, service) = new_file_service();
    {
        let conn = service.store().connection().expect("conn");
        let mode: String =
            conn.query_row("PRAGMA journal_mode;", [], |row| row.get(0)).expect("wal mode");
        assert_eq!(mode.to_lowercase(), "wal");
        let fk: i64 =
            conn.query_row("PRAGMA foreign_keys;", [], |row| row.get(0)).expect("foreign keys");
        assert_eq!(fk, 1);
    }
    drop(service);

    let reopened = SqliteStore::open(dir.path().join("db/aimob.db")).expect("reopen idempotent");
    let count: i64 = reopened
        .connection()
        .expect("conn")
        .query_row("SELECT count(*) FROM schema_migrations WHERE version = 1", [], |row| row.get(0))
        .expect("migration count");
    assert_eq!(count, 1);
}

#[test]
fn opening_a_database_from_a_newer_aimob_is_refused_without_touching_the_file() {
    let (dir, service) = new_file_service();
    let db_path = dir.path().join("db/aimob.db");
    service
        .store()
        .connection()
        .expect("conn")
        .execute("INSERT INTO schema_migrations (version, applied_at) VALUES (999, 'futuro')", [])
        .expect("future version");
    drop(service);
    let before = std::fs::read(&db_path).expect("db bytes");

    let err = SqliteStore::open(&db_path).err().expect("newer schema refused");

    assert!(
        matches!(&err, CoreError::Integrity(msg) if msg.contains("versão mais nova do AIMOB")),
        "{err:?}"
    );
    assert_eq!(std::fs::read(&db_path).expect("db bytes"), before);
    assert!(!dir.path().join("db/aimob.db-wal").exists());
}

#[test]
fn appraisal_lifecycle_revisions_optimistic_concurrency_and_cascade_delete() {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    let service = AppraisalService::new(store, blobs);

    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(sample_document(subject_id)).expect("create appraisal");
    assert_eq!(created.revision, 1);
    assert_eq!(created.document_hash.len(), 64);

    let listed = service.list_appraisals().expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].appraisal_id(), created.id);

    let mut updated_doc = created.document.clone();
    updated_doc.title = "Apartamento Asa Norte — Revisado".into();
    let updated = service
        .update_appraisal(
            created.id,
            1,
            updated_doc.clone(),
            "Ajuste do título e conferência inicial do caso.",
        )
        .expect("update rev 2");
    assert_eq!(updated.revision, 2);
    assert_ne!(updated.document_hash, created.document_hash);

    let stale = service.update_appraisal(
        created.id,
        1,
        updated_doc,
        "Tentativa concorrente sobre revisão antiga.",
    );
    assert!(matches!(stale, Err(CoreError::Conflict(_))));

    let history = service.list_appraisal_history(created.id).expect("history");
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].revision(), 2);
    assert_eq!(history[1].revision(), 1);

    // What the deletion impact counts and what the cascade removes is the `AppraisalStore`
    // conformance suite's (`delete_removes_exactly_the_announced_impact`).
    service.delete_appraisal(created.id).expect("delete");
    assert!(matches!(service.get_appraisal(created.id), Err(CoreError::NotFound(_))));
}

#[test]
fn triggers_forbid_mutations_and_tampering_fails_integrity_check() {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    let service = AppraisalService::new(store, blobs);

    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(sample_document(subject_id)).expect("create");

    {
        let conn = service.store().connection().expect("conn");
        let trigger_err = conn
            .execute(
                "UPDATE appraisal_revisions SET justification = 'adulterado' WHERE appraisal_id = ?1",
                [created.id.to_string()],
            )
            .unwrap_err();
        assert!(trigger_err.to_string().contains("immutable"));

        conn.execute(
            "UPDATE appraisals SET document_hash = ?1 WHERE id = ?2",
            [
                "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
                created.id.to_string(),
            ],
        )
        .expect("tamper appraisals hash");
    }

    assert!(matches!(service.get_appraisal(created.id), Err(CoreError::Integrity(_))));
}

#[test]
fn sample_import_supports_merge_replace_conflicts_and_stale_guards() {
    let (_dir, service) = new_file_service();
    let subject_id = Uuid::new_v4();
    let mut doc = sample_document(subject_id);
    doc.sample[0].excluded = true;
    doc.sample[0].justification = "Exclusão técnica anterior registrada pelo avaliador.".into();
    let created = service.create_appraisal(doc).expect("create");

    let csv_merge = concat!(
        "id;area;unit_price;estado;source\n",
        "E-1;82,5;7600,50;active;\"Fonte; declarada\nlinha 2\"\n",
        "E-3;95;8000;active;Pesquisa nova\n"
    );
    let merge_input = ImportInput {
        csv: csv_merge.into(),
        mapping: Mapping {
            id_column: "id".into(),
            state_column: Some("estado".into()),
            justification_column: None,
            state_encoding: StateEncoding::Canonical,
            version: 1,
            columns: Vec::new(),
        },
        mode: Mode::Merge,
        source: None,
    };

    let preview = service
        .preview_sample_import(created.id, 1, &merge_input, &[], "Importação de pesquisa.")
        .expect("preview merge");
    assert!(!preview.can_confirm);
    assert!(preview.rows[0].conflict);

    let decisions = vec![Decision {
        id: "E-1".into(),
        choice: Some(Choice::Local),
        duplicate: None,
        justification: "Manter a exclusão técnica já documentada na amostra.".into(),
    }];
    let reviewed = service
        .preview_sample_import(
            created.id,
            1,
            &merge_input,
            &decisions,
            "Atualização da pesquisa de mercado com preservação local.",
        )
        .expect("reviewed merge");
    assert!(reviewed.can_confirm);
    assert_eq!(reviewed.after.preserved, 3);
    assert_eq!(reviewed.after.active, 2);
    assert_eq!(reviewed.after.excluded, 1);

    let bad_hash = service.confirm_sample_import(
        created.id,
        1,
        &merge_input,
        "stale_hash",
        &decisions,
        "Atualização da pesquisa de mercado com preservação local.",
    );
    assert!(matches!(bad_hash, Err(CoreError::Conflict(_))));

    let stale_rev = service.confirm_sample_import(
        created.id,
        99,
        &merge_input,
        &reviewed.hash,
        &decisions,
        "Atualização da pesquisa de mercado com preservação local.",
    );
    assert!(matches!(stale_rev, Err(CoreError::Conflict(_))));

    let merged = service
        .confirm_sample_import(
            created.id,
            1,
            &merge_input,
            &reviewed.hash,
            &decisions,
            "Atualização da pesquisa de mercado com preservação local.",
        )
        .expect("confirm merge");
    assert_eq!(merged.revision, 2);
    assert_eq!(merged.document.sample.len(), 3);
    let e1 = merged.document.sample.iter().find(|r| r.id == "E-1").expect("E-1");
    assert!(e1.excluded);
    assert_eq!(e1.values["area"], 82.5);
    assert_eq!(e1.source, "Fonte; declarada\nlinha 2");

    let replace_input = ImportInput {
        csv: "id;area;unit_price;estado;motivo\nE-4;100;8100;*;Fora da tipologia avaliada neste estudo.\n".into(),
        mapping: Mapping {
            id_column: "id".into(),
            state_column: Some("estado".into()),
            justification_column: Some("motivo".into()),
            state_encoding: StateEncoding::Asterisk,
            version: 1,
            columns: Vec::new(),
        },
        mode: Mode::Replace,
        source: None,
    };
    let replace_preview = service
        .preview_sample_import(
            created.id,
            2,
            &replace_input,
            &[],
            "Substituição integral por nova coleta verificada.",
        )
        .expect("replace preview");
    assert!(replace_preview.can_confirm);
    assert_eq!(replace_preview.removed_ids.len(), 3);
    let replaced = service
        .confirm_sample_import(
            created.id,
            2,
            &replace_input,
            &replace_preview.hash,
            &[],
            "Substituição integral por nova coleta verificada.",
        )
        .expect("confirm replace");
    assert_eq!(replaced.revision, 3);
    assert_eq!(replaced.document.sample.len(), 1);
    assert_eq!(replaced.document.sample[0].id, "E-4");
    assert!(replaced.document.sample[0].excluded);
}

#[test]
fn evidence_and_blob_store_validate_magic_bytes_and_detect_disk_tampering() {
    let (dir, service) = new_file_service();
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(sample_document(subject_id)).expect("create");

    let invalid_magic = service.attach_evidence(
        created.id,
        AttachEvidenceInput {
            expected_revision: 1,
            subject_ids: vec![subject_id],
            origin: "Foto de fachada".into(),
            original_name: "fachada.png".into(),
            media_type: "image/png".into(),
            bytes: b"not-a-png".to_vec(),
        },
    );
    assert!(matches!(invalid_magic, Err(CoreError::Invalid(_))));

    let pdf_bytes = b"%PDF-1.7\n%mock-laudo-anexo\n".to_vec();
    let evidence = service
        .attach_evidence(
            created.id,
            AttachEvidenceInput {
                expected_revision: 1,
                subject_ids: vec![subject_id],
                origin: "Matrícula digital".into(),
                original_name: "matricula.pdf".into(),
                media_type: "application/pdf".into(),
                bytes: pdf_bytes.clone(),
            },
        )
        .expect("attach valid pdf");
    assert_eq!(evidence.created_revision, 2);

    // Trigger immutability check on evidence_files
    {
        let conn = service.store().connection().expect("conn");
        let err = conn
            .execute(
                "UPDATE evidence_files SET base_revision = 99 WHERE id = ?1",
                [evidence.id.to_string()],
            )
            .unwrap_err();
        assert!(err.to_string().contains("immutable"));
    }

    let mut next_doc = created.document.clone();
    next_doc.evidence.push(evidence.clone());
    let rev2 = service
        .update_appraisal(
            created.id,
            1,
            next_doc,
            "Vinculação da matrícula digital ao imóvel avaliando.",
        )
        .expect("save rev 2 with evidence");
    assert_eq!(rev2.revision, 2);

    let projection =
        service.dossier_projection(created.id, 2, subject_id).expect("dossier projection");
    assert_eq!(projection["evidence"].as_array().expect("arr").len(), 1);

    let (read_ref, read_bytes) = service
        .read_evidence_bytes(created.id, 2, subject_id, evidence.id)
        .expect("read verified evidence");
    assert_eq!(read_ref, evidence);
    assert_eq!(read_bytes, pdf_bytes);

    // Idempotent `put` and tamper detection of the port itself are in the `BlobStore`
    // conformance suite; this checks that reading evidence goes through that verification.
    // Tamper file on disk and confirm integrity check fails loudly
    let blob_path = dir.path().join("blobs").join(&evidence.artifact.path);
    std::fs::write(&blob_path, b"%PDF-1.7\n%TAMPERED!!\n").expect("tamper blob on disk");
    let tampered = service.read_evidence_bytes(created.id, 2, subject_id, evidence.id);
    assert!(matches!(tampered, Err(CoreError::Integrity(_))));
}
