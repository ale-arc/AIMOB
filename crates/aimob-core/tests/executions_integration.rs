use aimob_core::models::{ExecutionMethod, ExecutionStatus};
use aimob_core::{
    AppraisalService, CoreError, Execution, LocalFsBlobStore, RawExecution, SqliteStore,
    domain::Document, methods::recognize,
};
use aimob_engine::canonical::canonical_hash;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn regression_document(subject_id: Uuid) -> Document {
    let sample = [
        (60.0, 6000.0),
        (65.0, 6337.0),
        (70.0, 6674.0),
        (75.0, 6600.0),
        (80.0, 6937.0),
        (85.0, 7274.0),
    ]
    .iter()
    .enumerate()
    .map(|(index, (area, price))| {
        json!({
            "id": format!("E-{}", index + 1),
            "values": { "area": area, "unit_price": price },
            "excluded": false,
            "justification": "",
            "source": "Caso de referência"
        })
    })
    .collect::<Vec<_>>();

    serde_json::from_value(json!({
        "title": "Apartamento Asa Norte",
        "purpose": "Determinação do valor de mercado",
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
                "designation": "Imóvel avaliando",
                "values": { "area": 72.0 }
            }
        ],
        "sample": sample,
        "independentVariables": ["area"],
        "transformations": { "area": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("valid regression document")
}

#[test]
fn regression_executes_deterministically_and_verifies_frozen_read() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(regression_document(subject_id)).expect("create");

    let first = service
        .run_method(appraisal.id, ExecutionMethod::Regression, 1)
        .expect("run first regression");
    assert_eq!(first.status, ExecutionStatus::Completed);
    assert_eq!(first.method, ExecutionMethod::Regression);
    assert_eq!(first.revision, 1);
    assert!(first.result.is_some());
    assert!(first.result_hash.is_some());
    assert!(first.completed_at.is_some());

    let listed = service.list_executions(appraisal.id).expect("list executions");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].verified().expect("conferida").id, first.id);

    let fetched = service.get_execution(first.id).expect("get execution");
    assert_eq!(fetched.result_hash, first.result_hash);

    let frozen = service.frozen_calculation(first.id).expect("frozen read");
    assert_eq!(frozen.document.title, "Apartamento Asa Norte");
    let basis = frozen.recognized.adoption_basis(&subject_id.to_string()).expect("adoption basis");
    assert_eq!(basis.sample_count, 6);
    assert!(basis.point_estimate > 6000.0 && basis.point_estimate < 7000.0);

    let second = service
        .run_method(appraisal.id, ExecutionMethod::Regression, 1)
        .expect("run deterministic");
    assert_eq!(second.input_hash, first.input_hash);
    assert_eq!(second.snapshot_hash, first.snapshot_hash);
    assert_eq!(second.result_hash, first.result_hash);
}

#[test]
fn model_search_executes_and_seals_ranked_candidates() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(regression_document(subject_id)).expect("create");

    let execution = service
        .run_method(appraisal.id, ExecutionMethod::ModelSearch, 1)
        .expect("run model-search");
    assert_eq!(execution.status, ExecutionStatus::Completed);
    assert_eq!(execution.method, ExecutionMethod::ModelSearch);
    let result = execution.result.as_ref().expect("search result");
    assert!(!result["candidates"].as_array().expect("candidates").is_empty());

    let frozen = service.frozen_calculation(execution.id).expect("frozen search");
    assert!(frozen.recognized.search_result().is_some());
    assert!(frozen.recognized.adoption_basis(&subject_id.to_string()).is_err());
}

#[test]
fn factors_executes_from_golden_payload_bound_to_subject() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let golden: Value = serde_json::from_str(include_str!(
        "../../../assurance/golden/direct_comparative_factors/1.1.0.json"
    ))
    .expect("golden factors json");
    let mut factors_req = golden["cases"][0]["request"].clone();
    factors_req["subject"]["identifier"] = json!(subject_id.to_string());

    let mut doc = regression_document(subject_id);
    doc.factors = Some(factors_req);
    let appraisal = service.create_appraisal(doc).expect("create with factors");

    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Factors, 1).expect("run factors");
    assert_eq!(execution.status, ExecutionStatus::Completed);
    assert_eq!(execution.method, ExecutionMethod::Factors);

    let frozen = service.frozen_calculation(execution.id).expect("frozen factors");
    let basis =
        frozen.recognized.adoption_basis(&subject_id.to_string()).expect("factors adoption basis");
    assert_eq!(basis.sample_count, 3);
    assert!((basis.point_estimate - 4618.80).abs() < 1e-6);
}

#[test]
fn stale_revision_and_invalid_shape_reject_without_persisting_execution() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let mut doc = regression_document(subject_id);
    doc.subjects[0].values.clear();
    let appraisal = service.create_appraisal(doc).expect("create");

    let stale = service.run_method(appraisal.id, ExecutionMethod::Regression, 99);
    assert!(matches!(stale, Err(CoreError::Conflict(_))));
    assert!(service.list_executions(appraisal.id).expect("list").is_empty());

    let invalid = service.run_method(appraisal.id, ExecutionMethod::Regression, 1);
    assert!(matches!(invalid, Err(CoreError::Invalid(_))));
    assert!(service.list_executions(appraisal.id).expect("list").is_empty());
}

#[test]
fn runtime_engine_failure_records_failed_execution_and_refuses_frozen_read() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let mut doc = regression_document(subject_id);
    for comparable in &mut doc.sample {
        comparable.values.insert("unit_price".into(), 5000.0);
    }
    let appraisal = service.create_appraisal(doc).expect("create");

    let failed = service
        .run_method(appraisal.id, ExecutionMethod::Regression, 1)
        .expect("persist failed run");
    assert_eq!(failed.status, ExecutionStatus::Failed);
    assert!(failed.result.is_none());
    assert!(failed.result_hash.is_none());
    assert!(failed.error.as_deref().is_some_and(|msg| !msg.is_empty()));

    assert!(matches!(service.frozen_calculation(failed.id), Err(CoreError::Invalid(_))));
}

#[test]
fn execution_immutability_and_tamper_detection_fail_closed() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(regression_document(subject_id)).expect("create");
    let execution = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("run");

    // 1. SQL trigger blocks updating terminal executions.
    {
        let conn = service.store().connection().expect("conn");
        let err = conn
            .execute(
                "UPDATE executions SET error = 'adulterado' WHERE id = ?1",
                [execution.id.to_string()],
            )
            .unwrap_err();
        assert!(err.to_string().contains("immutable"));
    }

    // 2. Tampering result_hash on disk/DB is rejected by get_execution and frozen_calculation,
    //    and listed as an incident.
    let tampered_result_id = Uuid::new_v4();
    {
        let conn = service.store().connection().expect("conn");
        let bad_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        conn.execute(
            "INSERT INTO executions (
                id, appraisal_id, revision, method, input, snapshot,
                input_hash, snapshot_hash, engine_version, status,
                result, result_hash, error, created_at, completed_at
            )
            SELECT ?1, appraisal_id, revision, method, input, snapshot,
                   input_hash, snapshot_hash, engine_version, status,
                   result, ?2, error, created_at, completed_at
            FROM executions WHERE id = ?3",
            [tampered_result_id.to_string(), bad_hash.to_string(), execution.id.to_string()],
        )
        .expect("insert tampered result hash row");
    }
    assert!(matches!(service.get_execution(tampered_result_id), Err(CoreError::Integrity(_))));
    let listed = service.list_executions(appraisal.id).expect("a lista sobrevive");
    assert_eq!(listed.iter().filter(|item| item.verified().is_none()).count(), 1);
    assert!(matches!(service.frozen_calculation(tampered_result_id), Err(CoreError::Integrity(_))));

    // 3. Remove the bad result row and insert a row with tampered snapshot_hash -> frozen_calculation must fail.
    let tampered_snapshot_id = Uuid::new_v4();
    {
        let conn = service.store().connection().expect("conn");
        conn.execute("DELETE FROM executions WHERE id = ?1", [tampered_result_id.to_string()])
            .expect("delete tampered result row");
        let bad_hash = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
        conn.execute(
            "INSERT INTO executions (
                id, appraisal_id, revision, method, input, snapshot,
                input_hash, snapshot_hash, engine_version, status,
                result, result_hash, error, created_at, completed_at
            )
            SELECT ?1, appraisal_id, revision, method, input, snapshot,
                   input_hash, ?2, engine_version, status,
                   result, result_hash, error, created_at, completed_at
            FROM executions WHERE id = ?3",
            [tampered_snapshot_id.to_string(), bad_hash.to_string(), execution.id.to_string()],
        )
        .expect("insert tampered snapshot hash row");
    }
    assert!(matches!(
        service.frozen_calculation(tampered_snapshot_id),
        Err(CoreError::Integrity(_))
    ));
}

#[test]
fn conformance_vectors_verify_method_recognition_and_integrity() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../protocols/method-execution/runtime-0.1.0/result-conformance.json"
    ))
    .expect("conformance json");
    let cases = fixture["cases"].as_array().expect("cases array");
    for case in cases {
        let method = case["method"].as_str().expect("method");
        let wire = case["result"].clone();
        let hash = case["resultHash"].as_str().expect("resultHash");

        assert!(recognize(method, wire.clone(), Some(hash)).is_ok());
        assert!(matches!(recognize(method, wire.clone(), None), Err(CoreError::Integrity(_))));
        assert!(matches!(
            recognize(method, wire.clone(), Some("wrong-hash")),
            Err(CoreError::Integrity(_))
        ));

        let exec = Execution {
            id: Uuid::nil(),
            appraisal_id: Uuid::nil(),
            revision: 1,
            method: ExecutionMethod::try_from(method).expect("método conhecido"),
            status: ExecutionStatus::Completed,
            input_hash: "input".into(),
            snapshot_hash: "snapshot".into(),
            engine_version: "aimob-engine:0.1.0".into(),
            result: Some(wire.clone()),
            result_hash: Some(hash.into()),
            error: None,
            created_at: "2026-11-21T00:00:00Z".into(),
            completed_at: Some("2026-11-21T00:00:01Z".into()),
            conversions: Vec::new(),
            sign_checks: Vec::new(),
        };
        assert!(RawExecution::new(exec).verify().is_ok());
    }

    let mut mutated = cases[0]["result"].clone();
    mutated["extra_evidence"] = json!({ "declared": true });
    let mutated_hash = canonical_hash(&mutated).expect("hash");
    assert!(recognize("regression", mutated.clone(), Some(&mutated_hash)).is_ok());
    assert!(matches!(
        recognize("unknown", mutated, Some(&mutated_hash)),
        Err(CoreError::Invalid(_))
    ));
    assert!(ExecutionMethod::try_from("unknown").is_err());
}
