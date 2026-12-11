//! I1 offline-first: the declared inference scope travels from the SQLite document to the sealed
//! regression, and the same-sample selection history survives later declarations.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn document(subject_id: Uuid) -> Value {
    let sample = [(60.0, 6000.0), (65.0, 6337.0), (70.0, 6674.0), (75.0, 6600.0), (80.0, 6937.0)]
        .iter()
        .enumerate()
        .map(|(index, (area, price))| {
            json!({"id": format!("E-{}", index + 1), "values": {"area": area, "unit_price": price},
                "source": "Caso sintético de teste"})
        })
        .collect::<Vec<_>>();
    json!({
        "title": "Escopo inferencial", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²"}],
        "subjects": [{"id": subject_id, "designation": "Avaliando", "values": {"area": 72.0}}],
        "sample": sample, "independentVariables": ["area"], "factors": null
    })
}

fn pre_specified() -> Value {
    json!({"selection": {"kind": "pre_specified",
        "justification": "Modelo e transformação definidos antes de examinar a amostra.",
        "sourceReference": "Plano de avaliação registrado antes da coleta."}})
}

fn regression_result(
    service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
    id: Uuid,
    revision: i32,
) -> Value {
    let run = service.run_method(id, ExecutionMethod::Regression, revision).expect("regression");
    assert_eq!(run.status, ExecutionStatus::Completed, "{:?}", run.error);
    run.result.expect("result")
}

#[test]
fn a_new_regression_consumes_the_sealed_policy_and_keeps_unknown_origin_unknown() {
    let (_dir, service) = new_service();
    let wire = document(Uuid::new_v4());
    let appraisal =
        service.create_appraisal(serde_json::from_value(wire.clone()).unwrap()).unwrap();
    assert!(serde_json::to_value(&appraisal.document).unwrap().get("inferenceScope").is_none());
    let result = regression_result(&service, appraisal.id, 1);
    assert_eq!(result["engine_version"], "2.11.0");
    assert_eq!(result["diagnostics_contract"]["version"], "1.1.0");
    let homoscedasticity = &result["diagnostics"]["homoscedasticity"]["details"]["tests"];
    assert_eq!(homoscedasticity["breusch_pagan"]["variant"], "studentized_koenker");
    assert_eq!(homoscedasticity["white"]["classification"], "conditional_mathematical");
    // Without a declared serial order, DW and BG stay unavailable rather than computed by
    // an arbitrary row order.
    let autocorrelation = &result["diagnostics"]["autocorrelation"]["details"]["tests"];
    assert!(autocorrelation["breusch_godfrey"]["p_value"].is_null());
    assert_eq!(autocorrelation["breusch_godfrey"]["execution_status"], "skipped");
    let reference = result["robust_inference"]["referenceEstimator"].as_str().unwrap();
    let joint = &result["robust_inference"]["estimators"][reference]["jointTest"];
    assert!(joint.is_object());
    assert_eq!(result["compliance"]["robust_comparison"]["estimator"], reference);
    assert_eq!(result["policy"]["policyVersion"], "1.2.0");
    assert_eq!(result["policy_document"]["policyVersion"], "1.2.0");
    let scope = &result["inference_scope"];
    assert_eq!(scope["selection"]["provenance"]["declaration"]["kind"], "unknown");
    assert_eq!(scope["selection"]["provenance"]["knownSameSampleSelection"], false);
    assert_eq!(scope["serial"]["status"], "undeclared");
    assert_eq!(scope["selection"]["qualification"], "not_established_by_declaration");
}

#[test]
fn a_declared_scope_is_persisted_and_published_by_the_frozen_execution() {
    let (_dir, service) = new_service();
    let mut wire = document(Uuid::new_v4());
    let mut scope = pre_specified();
    scope["serial"] = json!({"sequence": "Ofertas mensais", "orderingKey": "mês",
        "positions": {"E-1": 1, "E-2": 2, "E-3": 3, "E-4": 4, "E-5": 5},
        "containsLaggedDependent": false});
    wire["inferenceScope"] = scope;
    let document: Document = serde_json::from_value(wire).unwrap();
    let appraisal = service.create_appraisal(document).unwrap();
    let stored = service.get_appraisal(appraisal.id).unwrap();
    assert!(stored.document.inference_scope.is_some());
    let result = regression_result(&service, appraisal.id, 1);
    let evidence = &result["inference_scope"];
    assert_eq!(evidence["selection"]["preSpecifiedScope"], true);
    assert_eq!(evidence["serial"]["status"], "out_of_scope");
    assert!(evidence["serial"]["reason"].as_str().unwrap().contains("Pressupostos seriais"));
    assert_eq!(evidence["serial"]["orderedElementIds"], json!(["E-1", "E-2", "E-3", "E-4", "E-5"]));
}

#[test]
fn a_model_search_on_the_same_sample_cannot_be_erased_by_a_later_declaration() {
    let (_dir, service) = new_service();
    let appraisal = service
        .create_appraisal(serde_json::from_value(document(Uuid::new_v4())).unwrap())
        .unwrap();
    let search = service.run_method(appraisal.id, ExecutionMethod::ModelSearch, 1).unwrap();
    assert_eq!(search.status, ExecutionStatus::Completed);
    let result = regression_result(&service, appraisal.id, 1);
    assert_eq!(
        result["inference_scope"]["selection"]["provenance"]["knownSameSampleSelection"],
        true
    );
    let mut declared = serde_json::to_value(&appraisal.document).unwrap();
    declared["inferenceScope"] = pre_specified();
    let revised = service
        .update_appraisal(
            appraisal.id,
            1,
            serde_json::from_value(declared).unwrap(),
            "Declaração posterior de modelo prévio.",
        )
        .unwrap();
    let error =
        service.run_method(revised.id, ExecutionMethod::Regression, revised.revision).unwrap_err();
    assert!(error.to_string().contains("mesma amostra"), "{error}");
}

#[test]
fn an_unsupported_declaration_is_refused_before_persistence() {
    let (_dir, service) = new_service();
    let mut wire = document(Uuid::new_v4());
    wire["inferenceScope"] = json!({"selection": {"kind": "pre_specified", "justification": "curta", "sourceReference": ""}});
    let document: Document = serde_json::from_value(wire).unwrap();
    assert!(service.create_appraisal(document).is_err());
}
