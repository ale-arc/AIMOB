//! Cancelled model search (#810): nothing is written, the case stays where it was.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{
    AppraisalService, CoreError, LocalFsBlobStore, SqliteStore, domain::Document,
    model_search::SearchProgress,
};
use serde_json::json;
use std::{cell::RefCell, ops::ControlFlow};
use tempfile::tempdir;
use uuid::Uuid;

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn document() -> Document {
    let sample = (0..10)
        .map(|index| {
            let area = 60.0 + index as f64 * 5.0;
            let rooms = (index % 3 + 1) as f64;
            json!({
                "id": format!("E-{}", index + 1),
                "values": {
                    "area": area,
                    "rooms": rooms,
                    "unit_price": 5800.0 + area * 12.0 + rooms * 140.0 + (index % 4) as f64 * 35.0
                },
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
            "key": "unit_price", "label": "Valor unitário", "unit": "R$/m²",
            "representation": "quantitative"
        },
        "variables": [
            { "key": "area", "label": "Área privativa", "unit": "m²", "representation": "quantitative" },
            { "key": "rooms", "label": "Dormitórios", "unit": "un", "representation": "quantitative" }
        ],
        "subjects": [
            { "id": Uuid::new_v4(), "designation": "Imóvel avaliando", "values": { "area": 72.0, "rooms": 2.0 } }
        ],
        "sample": sample,
        "independentVariables": ["area", "rooms"],
        "transformations": { "area": "identity", "rooms": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("valid document")
}

#[test]
fn a_cancelled_search_writes_no_execution_and_leaves_the_revision() {
    let (_dir, service) = new_service();
    let appraisal = service.create_appraisal(document()).expect("create");

    let seen = RefCell::new(Vec::new());
    let observer = |progress: SearchProgress| {
        seen.borrow_mut().push(progress.evaluated);
        if progress.evaluated == 3 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    };
    let outcome = service.run_model_search(appraisal.id, appraisal.revision, &observer);

    assert!(matches!(outcome, Err(CoreError::Cancelled)), "{outcome:?}");
    assert_eq!(seen.into_inner(), vec![0, 1, 2, 3]);
    assert!(service.list_executions(appraisal.id).expect("list").is_empty());
    let after = service.get_appraisal(appraisal.id).expect("reload");
    assert_eq!(after.revision, appraisal.revision);
    assert_eq!(
        serde_json::to_value(&after.document).unwrap(),
        serde_json::to_value(&appraisal.document).unwrap()
    );
}

#[test]
fn an_uncancelled_observed_search_seals_the_same_result_as_the_plain_run() {
    let (_dir, service) = new_service();
    let appraisal = service.create_appraisal(document()).expect("create");

    let plain = service.run_method(appraisal.id, ExecutionMethod::ModelSearch, 1).expect("plain");
    let last = RefCell::new(None);
    let observed = service
        .run_model_search(appraisal.id, 1, &|progress| {
            *last.borrow_mut() = Some(progress);
            ControlFlow::Continue(())
        })
        .expect("observed");

    assert_eq!(observed.status, ExecutionStatus::Completed);
    assert_eq!(observed.result_hash, plain.result_hash);
    let last = last.into_inner().expect("progress reported");
    assert_eq!(last.evaluated, last.planned);
    assert_eq!(observed.result.as_ref().unwrap()["evaluated_candidates"], json!(last.evaluated));
    assert_eq!(service.list_executions(appraisal.id).unwrap().len(), 2);
}
