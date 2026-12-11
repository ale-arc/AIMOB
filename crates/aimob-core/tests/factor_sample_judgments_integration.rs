//! F4 (#707): individual exclusion, retention and reintroduction acts over a recognized
//! Chauvenet preview. Each command writes its acts, one receipt and one appraisal revision.

use crate::factor_case;

use aimob_core::{
    Appraisal, CoreError, LocalProfileInput, domain::Document, factor_sanitation_preview::Selection,
};
use aimob_engine::{
    canonical::canonical_hash,
    factors::{sample_judgments, sanitation_preview},
};
use factor_case::{Service, grow, library_case_with};
use serde_json::{Value, json};
use uuid::Uuid;

const REASON: &str = "Revisão individual da observação contra o anúncio original arquivado.";

fn with_outlier(document: &mut Document) {
    grow(document, 6, "FA-OUT");
    for element in &mut document.sample {
        element.values.insert("price".into(), 100.0);
    }
    document.sample[5].values.insert("price".into(), 200.0);
}

struct Case {
    _dir: tempfile::TempDir,
    service: Service,
    case: Appraisal,
    preview: Value,
    cursor: Value,
}

fn setup() -> Case {
    let (dir, service, case, _) = library_case_with(with_outlier);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        })
        .unwrap();
    let selection: Selection = serde_json::from_value(json!({
        "contract": sanitation_preview::contract(), "criterion": sanitation_preview::criterion_ref()
    }))
    .unwrap();
    let execution =
        service.run_factor_sanitation_preview(case.id, case.revision, selection).unwrap();
    let preview = service.frozen_calculation(execution.id).unwrap().recognized.into_wire();
    let cursor = json!({"preview": {
        "executionId": execution.id, "inputHash": execution.input_hash,
        "snapshotHash": execution.snapshot_hash, "resultHash": execution.result_hash,
        "sanitationPreviewContract": preview["sanitation_preview_contract"],
        "criterionRef": preview["criterion_ref"],
        "initialStateHash": preview["preview"]["initialStateHash"]},
        "continuedFrom": null, "confirmedPrefixCount": 0});
    Case { _dir: dir, service, case, preview, cursor }
}

fn common(case: &Case, head: &Appraisal, kind: &str) -> Value {
    let professional = case.service.factor_professional_declaration().unwrap();
    json!({"contract": sample_judgments::contract(), "idempotencyKey": Uuid::new_v4(),
        "subjectId": head.document.subjects[0].id,
        "expectedHead": {"revision": head.revision, "documentHash": head.document_hash},
        "professional": {"credentialId": professional.credential_id,
            "credentialHash": professional.credential_hash},
        "kind": kind})
}

fn basis(head: &Appraisal) -> Value {
    let evidence = &head.document.evidence[0];
    json!({"kind": "observation_review",
        "evidenceRefs": [{"evidenceId": evidence.id, "sha256": evidence.artifact.sha256}]})
}

fn round(case: &Case, index: usize) -> &Value {
    &case.preview["preview"]["rounds"][index]
}

fn prefix(case: &Case, head: &Appraisal, cursor: Value, rounds: std::ops::Range<usize>) -> Value {
    let decisions: Vec<Value> = rounds
        .map(|index| {
            let round = round(case, index);
            json!({"roundIndex": round["index"], "elementId": round["candidate"]["elementId"],
                "inputStateHash": round["inputStateHash"],
                "outputStateHash": round["outputStateHash"],
                "basis": basis(head), "justification": REASON})
        })
        .collect();
    let mut wire = common(case, head, "apply_prefix");
    wire["cursor"] = cursor;
    wire["decisions"] = json!(decisions);
    wire
}

fn excluded(head: &Appraisal, id: &str) -> bool {
    head.document.sample.iter().find(|e| e.id == id).unwrap().excluded
}

#[test]
fn a_prefix_excludes_each_observation_in_one_revision_and_replays_by_key() {
    let case = setup();
    let id = round(&case, 0)["candidate"]["elementId"].as_str().unwrap().to_string();
    let wire = prefix(&case, &case.case, case.cursor.clone(), 0..1);
    let outcome = case.service.confirm_factor_sample_judgments(case.case.id, wire.clone()).unwrap();
    assert_eq!(outcome.appraisal.revision, case.case.revision + 1);
    assert!(excluded(&outcome.appraisal, &id));
    assert_eq!(outcome.acts.len(), 1);
    assert_eq!(outcome.acts[0].document["action"], "exclude");
    assert_eq!(outcome.acts[0].document["justification"], REASON);
    assert_eq!(outcome.receipt.document["cursorState"], "open");
    assert_eq!(canonical_hash(&outcome.receipt.document).unwrap(), outcome.receipt.hash);
    let stored = case.service.get_appraisal(case.case.id).unwrap();
    assert_eq!(stored.document_hash, outcome.appraisal.document_hash);
    assert_eq!(case.service.list_factor_sample_acts(case.case.id).unwrap(), outcome.acts);

    let replayed =
        case.service.confirm_factor_sample_judgments(case.case.id, wire.clone()).unwrap();
    assert_eq!(replayed.receipt, outcome.receipt);
    assert_eq!(replayed.appraisal.document_hash, outcome.appraisal.document_hash);
    assert_eq!(case.service.get_appraisal(case.case.id).unwrap().revision, stored.revision);

    let mut other = wire;
    other["decisions"][0]["justification"] = json!(format!("{REASON} Outra redação."));
    let error = case.service.confirm_factor_sample_judgments(case.case.id, other).unwrap_err();
    assert!(matches!(error, CoreError::Conflict(_)), "{error}");
}

#[test]
fn a_continuation_follows_the_receipt_and_a_retention_closes_the_trajectory() {
    let case = setup();
    let first = case
        .service
        .confirm_factor_sample_judgments(
            case.case.id,
            prefix(&case, &case.case, case.cursor.clone(), 0..1),
        )
        .unwrap();
    let mut cursor = case.cursor.clone();
    cursor["continuedFrom"] = json!({"receiptId": first.receipt.id, "hash": first.receipt.hash});
    cursor["confirmedPrefixCount"] = json!(1);
    let second = case
        .service
        .confirm_factor_sample_judgments(
            case.case.id,
            prefix(&case, &first.appraisal, cursor.clone(), 1..2),
        )
        .unwrap();
    assert_eq!(second.receipt.document["prefixBefore"], 1);
    assert_eq!(second.receipt.document["prefixAfter"], 2);
    assert_eq!(second.receipt.document["parentReceipt"]["receiptId"], first.receipt.id.to_string());
    let id = round(&case, 1)["candidate"]["elementId"].as_str().unwrap();
    assert!(excluded(&second.appraisal, id));

    // Skipping the receipt that already confirmed round 2 is not a valid continuation.
    let stale = prefix(&case, &second.appraisal, cursor, 1..2);
    assert!(case.service.confirm_factor_sample_judgments(case.case.id, stale).is_err());
}

#[test]
fn retaining_the_next_candidate_changes_no_observation_and_closes_the_cursor() {
    let case = setup();
    let next = round(&case, 0);
    let mut wire = common(&case, &case.case, "retain_next");
    wire["cursor"] = case.cursor.clone();
    wire["roundIndex"] = next["index"].clone();
    wire["elementId"] = next["candidate"]["elementId"].clone();
    wire["inputStateHash"] = next["inputStateHash"].clone();
    wire["basis"] = basis(&case.case);
    wire["justification"] = json!(REASON);
    let outcome = case.service.confirm_factor_sample_judgments(case.case.id, wire).unwrap();
    assert_eq!(outcome.acts[0].document["action"], "retain");
    assert_eq!(outcome.receipt.document["cursorState"], "closed");
    assert!(outcome.appraisal.document.sample.iter().all(|e| !e.excluded));

    let mut cursor = case.cursor.clone();
    cursor["continuedFrom"] =
        json!({"receiptId": outcome.receipt.id, "hash": outcome.receipt.hash});
    cursor["confirmedPrefixCount"] = json!(0);
    let after = prefix(&case, &outcome.appraisal, cursor, 0..1);
    assert!(case.service.confirm_factor_sample_judgments(case.case.id, after).is_err());
}

#[test]
fn a_reintroduction_needs_the_causal_exclusion_and_a_new_justification() {
    let case = setup();
    let excluded_by = case
        .service
        .confirm_factor_sample_judgments(
            case.case.id,
            prefix(&case, &case.case, case.cursor.clone(), 0..1),
        )
        .unwrap();
    let act = &excluded_by.acts[0];
    let id = act.document["elementId"].clone();
    let head = &excluded_by.appraisal;
    let reintroduce = |reason: &str| {
        let mut wire = common(&case, head, "reintroduce");
        wire["elementId"] = id.clone();
        wire["priorExclusion"] = json!({"kind": "f4_act", "actId": act.id, "hash": act.hash});
        wire["basis"] = basis(head);
        wire["justification"] = json!(reason);
        wire
    };
    let same = case.service.confirm_factor_sample_judgments(case.case.id, reintroduce(REASON));
    assert!(same.unwrap_err().to_string().contains("nova justificativa"));
    let outcome = case
        .service
        .confirm_factor_sample_judgments(
            case.case.id,
            reintroduce("Anúncio confirmado com o corretor; a observação volta à amostra."),
        )
        .unwrap();
    assert_eq!(outcome.acts[0].document["action"], "reintroduce");
    assert!(!excluded(&outcome.appraisal, id.as_str().unwrap()));
    assert_eq!(outcome.appraisal.revision, head.revision + 1);
}

#[test]
fn stale_heads_other_professionals_and_foreign_evidence_are_refused() {
    let case = setup();
    let mut stale = prefix(&case, &case.case, case.cursor.clone(), 0..1);
    stale["expectedHead"]["documentHash"] = json!("0".repeat(64));
    let error = case.service.confirm_factor_sample_judgments(case.case.id, stale).unwrap_err();
    assert!(matches!(error, CoreError::Conflict(_)), "{error}");

    let mut stranger = prefix(&case, &case.case, case.cursor.clone(), 0..1);
    stranger["professional"]["credentialHash"] = json!("1".repeat(64));
    let error = case.service.confirm_factor_sample_judgments(case.case.id, stranger).unwrap_err();
    assert!(error.to_string().contains("perfil profissional"), "{error}");

    let mut foreign = prefix(&case, &case.case, case.cursor.clone(), 0..1);
    foreign["decisions"][0]["basis"]["evidenceRefs"][0]["sha256"] = json!("2".repeat(64));
    assert!(case.service.confirm_factor_sample_judgments(case.case.id, foreign).is_err());

    let mut qualified = prefix(&case, &case.case, case.cursor.clone(), 0..1);
    qualified["decisions"][0]["basis"] = json!({"kind": "qualified_criterion",
        "qualificationRef": {"id": Uuid::new_v4(), "hash": "3".repeat(64)}});
    assert!(case.service.confirm_factor_sample_judgments(case.case.id, qualified).is_err());

    assert_eq!(case.service.get_appraisal(case.case.id).unwrap().revision, case.case.revision);
    assert!(case.service.list_factor_sample_acts(case.case.id).unwrap().is_empty());
}

/// Every object key of `value`, with its path; values themselves (ids, dates) vary per run.
fn shape(value: &Value, path: &str, keys: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                let path = format!("{path}/{key}");
                keys.push(path.clone());
                shape(field, &path, keys);
            }
        }
        Value::Array(items) => {
            items.iter().for_each(|item| shape(item, &format!("{path}[]"), keys))
        }
        _ => {}
    }
}

/// The web fixture is a real outcome of a one-act prefix. Ids and dates change per run, so the
/// check pins its shape; `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change.
#[test]
fn the_web_fixture_has_the_shape_of_a_real_outcome() {
    let case = setup();
    let outcome = case
        .service
        .confirm_factor_sample_judgments(
            case.case.id,
            prefix(&case, &case.case, case.cursor.clone(), 0..1),
        )
        .unwrap();
    let wire = serde_json::to_value(&outcome).unwrap();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-sample-judgment-outcome.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&wire).unwrap() + "\n").unwrap();
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (mut expected, mut current) = (Vec::new(), Vec::new());
    shape(&fixture, "", &mut expected);
    shape(&wire, "", &mut current);
    expected.sort();
    current.sort();
    assert_eq!(expected, current);
}
