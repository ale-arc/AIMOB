use aimob_engine::{
    canonical::canonical_hash,
    factors::sample_judgments,
    methods::{Command as Calculation, Method},
};
use serde_json::{Value, json};

const SUBJECT: &str = "12345678-1234-4234-8234-123456789abc";

fn preview_input() -> Value {
    let prices = [100., 100., 100., 100., 100., 100., 200., 300., 500.];
    let elements: Vec<_> = prices.iter().enumerate().map(|(i, price)| json!({
        "id": format!("E{i}"), "observedValue": price, "values": {"price": price, "area": 10.},
        "texts": {"region": "DEMO", "typology": "DEMO"}, "dataNature": "transaction",
        "collectedAt": "2026-10-01", "source": "Exemplo sintético independente Fraction/Decimal90",
        "excluded": false, "justification": "", "baseValue": 10.,
        "assignment": {"elementId": format!("E{i}"), "offer": {"value": 1., "justification": "Transação sintética sem ajuste de anúncio aplicado explicitamente."}, "factors": []}
    })).collect();
    let sample: Vec<_> = elements.iter().map(|e| json!({"id": e["id"], "values": e["values"], "texts": e["texts"], "dataNature": e["dataNature"], "collectedAt": e["collectedAt"], "source": e["source"], "excluded": false, "justification": ""})).collect();
    json!({"sources_contract": {"version": "1.0.0", "sha256": "660bfee68ddad8bbd5ed7191cd0d5a419f4d36660e7dfa7db331e5960ff53bf2"},
        "homogenization_contract": {"version": "1.0.1", "sha256": "530d37b78d5734f12a08e8df8da7abeb46ca13f04bf477f69c33532879f8c9ec"},
        "sanitation_preview_contract": {"version": "1.0.0", "sha256": "9ca28f3af76c3f3480634f2ae5b154945c48a8dec82328a20c945439c9bdbf63"},
        "criterion_ref": {"criterionId": "chauvenet-candidate", "criterionVersion": "1.0.0", "criterionHash": "5e7426b6aede42518d49d55bb37a648ec01dcf51d87ddba19764782d7d1d254a"},
        "attribute_units": {"price": "BRL/m2", "area": "m2"}, "text_keys": ["region", "typology"],
        "preparation": {"subjectId": SUBJECT, "referenceDate": "2026-10-06", "contextKeys": {"regionKey": "region", "typologyKey": "typology"},
            "reference": {"kind": "appraised_property", "id": SUBJECT, "designation": "Referência sintética DEMO", "values": {"area": 10.}, "texts": {"region": "DEMO", "typology": "DEMO"}, "justification": "Referência explicitamente declarada para o oráculo matemático sintético."},
            "priceBasis": {"dependentKey": "price", "label": "Preço", "unit": "BRL/m2", "category": {"kind": "unit", "baseKey": "area", "currencyUnit": "BRL", "baseUnit": "m2"}, "baseLabel": "Área", "referenceBase": 10., "source": "Base explícita do oráculo matemático sintético sem qualificação."},
            "canonicalSampleHash": canonical_hash(&json!(sample)).unwrap(), "elements": elements, "sourceVersions": []}}
    )
}

fn prefix_command(result: &Value, count: usize) -> Value {
    let decisions: Vec<_> = result["preview"]["rounds"].as_array().unwrap().iter().take(count).map(|r| json!({
        "roundIndex": r["index"], "elementId": r["candidate"]["elementId"],
        "inputStateHash": r["inputStateHash"], "outputStateHash": r["outputStateHash"],
        "basis": {"kind": "observation_review", "evidenceRefs": []},
        "justification": "Revisão individual explícita da observação sintética; não declara qualificação estatística."
    })).collect();
    json!({"contract": sample_judgments::contract(), "idempotencyKey": "72345678-1234-4234-8234-123456789abc", "subjectId": SUBJECT,
        "expectedHead": {"revision": 1, "documentHash": "a".repeat(64)},
        "professional": {"credentialId": "52345678-1234-4234-8234-123456789abc", "credentialHash": "b".repeat(64)},
        "kind": "apply_prefix", "cursor": {"preview": {"executionId": "62345678-1234-4234-8234-123456789abc", "inputHash": result["input_hash"], "snapshotHash": "c".repeat(64), "resultHash": canonical_hash(result).unwrap(), "sanitationPreviewContract": result["sanitation_preview_contract"], "criterionRef": result["criterion_ref"], "initialStateHash": result["preview"]["initialStateHash"]}, "continuedFrom": null, "confirmedPrefixCount": 0},
        "decisions": decisions})
}

#[test]
fn an_explicit_observation_prefix_plans_n_individual_acts_without_changing_the_preview() {
    assert_eq!(
        sample_judgments::contract().sha256,
        "a2fe1f0a51f113237343d9f8b9658a994ac9e54baeb772c94dca3f7d859bb3fa"
    );
    // Independent preparation oracle A..I=100x6+200+300+500: I→H→G.
    let calculation =
        Calculation::decode(Method::Factors, preview_input()).unwrap().execute().unwrap();
    let original = calculation.into_wire();
    let before = canonical_hash(&original).unwrap();
    let wire = prefix_command(&original, 2);
    let recognized =
        aimob_engine::methods::RecognizedResult::decode(Method::Factors, original).unwrap();
    let command = sample_judgments::Command::decode(&wire).unwrap();
    let plan = recognized.factor_sample_plan(&command, None).unwrap();
    assert_eq!(plan.acts.len(), 2);
    assert_eq!(plan.acts[0].element_id, "E8");
    assert_eq!(plan.acts[1].element_id, "E7");
    assert_eq!(plan.acts[0].action, sample_judgments::Action::Exclude);
    assert_eq!(plan.acts[1].action, sample_judgments::Action::Exclude);
    assert_eq!(plan.prefix_before, Some(0));
    assert_eq!(plan.prefix_after, Some(2));
    assert_eq!(plan.cursor_state, sample_judgments::CursorState::Open);
    assert_eq!(plan.acts[0].evidence.observation["id"], "E8");
    assert_eq!(plan.acts[1].evidence.observation["id"], "E7");
    assert!(plan.acts.iter().all(|a| a.evidence.round.is_some()));
    if let Ok(folder) = std::env::var("AIMOB_F4_CAPTURE_FOLDER") {
        std::fs::create_dir_all(&folder).unwrap();
        let path = std::path::Path::new(&folder);
        std::fs::write(
            path.join("synthetic-command-prefix2.json"),
            serde_json::to_string_pretty(&wire).unwrap(),
        )
        .unwrap();
        std::fs::write(
            path.join("synthetic-plan-prefix2.json"),
            serde_json::to_string_pretty(&plan).unwrap(),
        )
        .unwrap();
        std::fs::write(
            path.join("contract.json"),
            serde_json::to_string_pretty(&sample_judgments::contract()).unwrap(),
        )
        .unwrap();
        println!("F4 contract {}", sample_judgments::contract().sha256);
    }
    assert!(recognized.adoption_basis(SUBJECT).is_err());
    drop(plan);
    let after = recognized.into_wire();
    assert_eq!(canonical_hash(&after).unwrap(), before);
    assert_eq!(after["eligibility"]["acts"], false);
    assert_eq!(after["scientificQualification"]["status"], "not_established");
    if let Ok(path) = std::env::var("AIMOB_F4_PUBLIC_PREPARED_JSON") {
        // Optional read-only replay of the distinct HTTP proofer's real prepared
        // fixture. This verifies the pure seam only, never Auth/SQL/Storage.
        let mut prepared: Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let command = sample_judgments::Command::decode(&prepared["command"]).unwrap();
        assert_eq!(serde_json::to_value(&command).unwrap(), prepared["command"]);
        let reserialized = prepared["execution"].as_object_mut().unwrap().remove("result").unwrap();
        let refusal =
            aimob_engine::methods::RecognizedResult::decode(Method::Factors, reserialized)
                .unwrap_err()
                .to_string();
        if let Ok(folder) = std::env::var("AIMOB_F4_CAPTURE_FOLDER") {
            std::fs::write(std::path::Path::new(&folder).join("prepared-node-result-refusal.json"), serde_json::to_string_pretty(&json!({"reason":refusal,"scope":"Node-reserialized result; not native numeric wire. No normalization or bypass."})).unwrap()).unwrap();
        }
        if let Ok(native) = std::env::var("AIMOB_F4_NATIVE_EXECUTION_JSON") {
            let mut execution: Value =
                serde_json::from_str(&std::fs::read_to_string(native).unwrap()).unwrap();
            let native_result = execution.as_object_mut().unwrap().remove("result").unwrap();
            let public =
                aimob_engine::methods::RecognizedResult::decode(Method::Factors, native_result)
                    .unwrap();
            assert_eq!(public.hash().unwrap(), command.cursor().unwrap().preview.result_hash);
            let plan = public.factor_sample_plan(&command, None).unwrap();
            assert_eq!(plan.acts.iter().map(|a| a.element_id).collect::<Vec<_>>(), ["I", "H"]);
            assert_eq!(plan.prefix_after, Some(2));
            assert_eq!(plan.cursor_state, sample_judgments::CursorState::Open);
        }
    }
}

fn reintroduction_command() -> Value {
    json!({"contract": sample_judgments::contract(), "idempotencyKey": "72345678-1234-4234-8234-123456789abc", "subjectId": SUBJECT,
        "expectedHead": {"revision": 2, "documentHash": "a".repeat(64)},
        "professional": {"credentialId": "52345678-1234-4234-8234-123456789abc", "credentialHash": "b".repeat(64)},
        "kind": "reintroduce", "elementId": "E8", "priorExclusion": {"kind": "f4_act", "actId": "82345678-1234-4234-8234-123456789abc", "hash": "d".repeat(64)},
        "basis": {"kind": "observation_review", "evidenceRefs": []},
        "justification": "Reexame individual novo da observação sintética com motivo próprio de reintrodução."})
}

#[test]
fn reintroduction_requires_current_observation_and_causal_facts_to_agree_without_f3() {
    use sample_judgments::{CurrentObservationFacts, PriorExclusionFacts, PriorExclusionState};
    let command = sample_judgments::Command::decode(&reintroduction_command()).unwrap();
    let old_reason = "Exclusão sintética anterior expressamente documentada.";
    let prior = PriorExclusionFacts {
        reference: command.prior_exclusion().unwrap(),
        element_id: "E8",
        state: PriorExclusionState::LatestExclude,
    };
    let other = json!({"id": "outro", "values": {"price": 500.}, "excluded": true, "justification": old_reason, "source": "Observação sintética auditada"});
    let current = CurrentObservationFacts {
        element_id: "E8",
        excluded: true,
        justification: old_reason,
        observation: &other,
    };
    assert!(sample_judgments::admit_reintroduction(&command, &current, &prior).is_err());
    let observation = json!({"id": "E8", "values": {"price": 500.}, "excluded": true, "justification": old_reason, "source": "Observação sintética auditada"});
    let current = CurrentObservationFacts {
        element_id: "E8",
        excluded: true,
        justification: old_reason,
        observation: &observation,
    };
    let plan = sample_judgments::admit_reintroduction(&command, &current, &prior).unwrap();
    assert_eq!(plan.acts.len(), 1);
    assert_eq!(plan.acts[0].action, sample_judgments::Action::Reintroduce);
    assert_eq!(plan.acts[0].element_id, "E8");
    assert!(plan.acts[0].evidence.round.is_none());
    assert_eq!(plan.prefix_before, None);
    assert_eq!(plan.prefix_after, None);
    assert_eq!(plan.cursor_state, sample_judgments::CursorState::Closed);
    if let Ok(folder) = std::env::var("AIMOB_F4_CAPTURE_FOLDER") {
        let path = std::path::Path::new(&folder);
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(
            path.join("synthetic-command-reintroduce.json"),
            serde_json::to_string_pretty(&reintroduction_command()).unwrap(),
        )
        .unwrap();
        std::fs::write(
            path.join("synthetic-plan-reintroduce.json"),
            serde_json::to_string_pretty(&plan).unwrap(),
        )
        .unwrap();
    }
    drop(plan);
    for (field, value) in [
        ("id", json!("outro")),
        ("excluded", json!(false)),
        ("justification", json!("Outro motivo sintético de exclusão.")),
    ] {
        let mut changed = observation.clone();
        changed[field] = value;
        let current = CurrentObservationFacts {
            element_id: "E8",
            excluded: true,
            justification: old_reason,
            observation: &changed,
        };
        assert!(
            sample_judgments::admit_reintroduction(&command, &current, &prior).is_err(),
            "{field}"
        );
    }
    let stale = PriorExclusionFacts { state: PriorExclusionState::Superseded, ..prior };
    assert!(sample_judgments::admit_reintroduction(&command, &current, &stale).is_err());
}

#[test]
fn a_partial_prefix_continues_only_from_its_exact_open_receipt_and_current_head() {
    use sample_judgments::{ConfirmedPrefixFacts, CursorState, FactRef, Head};
    let original = Calculation::decode(Method::Factors, preview_input())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let mut wire = prefix_command(&original, 2);
    wire["decisions"].as_array_mut().unwrap().remove(0);
    wire["expectedHead"] = json!({"revision": 2, "documentHash": "e".repeat(64)});
    wire["cursor"]["confirmedPrefixCount"] = json!(1);
    wire["cursor"]["continuedFrom"] =
        json!({"receiptId": "92345678-1234-4234-8234-123456789abc", "hash": "f".repeat(64)});
    let command = sample_judgments::Command::decode(&wire).unwrap();
    let preview = command.cursor().unwrap().preview.clone();
    let facts = ConfirmedPrefixFacts {
        receipt_id: "92345678-1234-4234-8234-123456789abc".into(),
        receipt_hash: "f".repeat(64),
        subject_id: SUBJECT.into(),
        preview,
        prefix_before: 0,
        prefix_after: 1,
        trajectory_state_hash: original["preview"]["rounds"][0]["outputStateHash"]
            .as_str()
            .unwrap()
            .into(),
        cursor_state: CursorState::Open,
        after_head: Head { revision: 2, document_hash: "e".repeat(64) },
        act_refs: vec![FactRef {
            id: "82345678-1234-4234-8234-123456789abc".into(),
            hash: "d".repeat(64),
        }],
    };
    let recognized =
        aimob_engine::methods::RecognizedResult::decode(Method::Factors, original).unwrap();
    assert!(recognized.factor_sample_plan(&command, None).is_err());
    let plan = recognized.factor_sample_plan(&command, Some(&facts)).unwrap();
    assert_eq!(plan.acts.len(), 1);
    assert_eq!(plan.acts[0].element_id, "E7");
    assert_eq!(plan.prefix_before, Some(1));
    assert_eq!(plan.prefix_after, Some(2));
    assert_eq!(plan.cursor_state, CursorState::Open);
    drop(plan);
    for field in ["head", "receipt", "preview", "subject", "count", "state", "closed", "actRefs"] {
        let mut bad = ConfirmedPrefixFacts {
            receipt_id: facts.receipt_id.clone(),
            receipt_hash: facts.receipt_hash.clone(),
            subject_id: facts.subject_id.clone(),
            preview: facts.preview.clone(),
            prefix_before: facts.prefix_before,
            prefix_after: facts.prefix_after,
            trajectory_state_hash: facts.trajectory_state_hash.clone(),
            cursor_state: facts.cursor_state,
            after_head: facts.after_head.clone(),
            act_refs: facts.act_refs.clone(),
        };
        match field {
            "head" => bad.after_head.revision = 3,
            "receipt" => bad.receipt_hash = "0".repeat(64),
            "preview" => bad.preview.result_hash = "0".repeat(64),
            "subject" => bad.subject_id = "22345678-1234-4234-8234-123456789abc".into(),
            "count" => bad.prefix_after = 2,
            "state" => bad.trajectory_state_hash = "0".repeat(64),
            "closed" => bad.cursor_state = CursorState::Closed,
            "actRefs" => bad.act_refs.clear(),
            _ => unreachable!(),
        }
        assert!(recognized.factor_sample_plan(&command, Some(&bad)).is_err(), "{field}");
    }
}

#[test]
fn an_explicit_retention_preserves_the_current_state_and_closes_dependent_rounds() {
    let original = Calculation::decode(Method::Factors, preview_input())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let mut wire = prefix_command(&original, 1);
    let decision = wire["decisions"][0].clone();
    wire.as_object_mut().unwrap().remove("decisions");
    wire["kind"] = json!("retain_next");
    for field in ["roundIndex", "elementId", "inputStateHash", "basis", "justification"] {
        wire[field] = decision[field].clone();
    }
    let recognized =
        aimob_engine::methods::RecognizedResult::decode(Method::Factors, original).unwrap();
    let command = sample_judgments::Command::decode(&wire).unwrap();
    let plan = recognized.factor_sample_plan(&command, None).unwrap();
    assert_eq!(plan.acts.len(), 1);
    assert_eq!(plan.acts[0].action, sample_judgments::Action::Retain);
    assert_eq!(plan.acts[0].element_id, "E8");
    assert_eq!(plan.prefix_before, Some(0));
    assert_eq!(plan.prefix_after, Some(0));
    assert_eq!(plan.cursor_state, sample_judgments::CursorState::Closed);
    assert_eq!(plan.acts[0].input_state_hash, plan.acts[0].output_state_hash);
    assert_eq!(plan.input_state_hash, plan.output_state_hash);
    assert_ne!(
        plan.output_state_hash.unwrap(),
        plan.acts[0].evidence.round.as_ref().unwrap().simulated_output_state_hash
    );
    if let Ok(folder) = std::env::var("AIMOB_F4_CAPTURE_FOLDER") {
        let path = std::path::Path::new(&folder);
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(
            path.join("synthetic-command-retain-next.json"),
            serde_json::to_string_pretty(&wire).unwrap(),
        )
        .unwrap();
        std::fs::write(
            path.join("synthetic-plan-retain-next.json"),
            serde_json::to_string_pretty(&plan).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn unknown_fields_struct_sequences_and_qualification_claims_refuse_the_closed_command() {
    let original = Calculation::decode(Method::Factors, preview_input())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let wire = prefix_command(&original, 2);
    for pointer in [
        "",
        "/contract",
        "/professional",
        "/expectedHead",
        "/cursor",
        "/cursor/preview",
        "/cursor/preview/sanitationPreviewContract",
        "/cursor/preview/criterionRef",
        "/decisions/0",
        "/decisions/0/basis",
    ] {
        let mut unknown = wire.clone();
        unknown
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknownClaim".into(), json!(true));
        assert!(sample_judgments::Command::decode(&unknown).is_err(), "unknown {pointer}");
        let mut sequence = wire.clone();
        let value = sequence.pointer_mut(pointer).unwrap();
        *value = json!(value.as_object().unwrap().values().cloned().collect::<Vec<_>>());
        assert!(sample_judgments::Command::decode(&sequence).is_err(), "sequence {pointer}");
    }
    for (pointer, value) in [
        ("/contract/sha256", json!("0".repeat(64))),
        ("/contract/version", json!("0.9.0")),
        ("/expectedHead/revision", json!(0)),
        ("/expectedHead/revision", json!(-1)),
        ("/expectedHead/revision", json!(2147483648u64)),
        ("/expectedHead/documentHash", json!("invalid")),
        ("/professional/credentialId", json!("unbound")),
        ("/professional/credentialHash", json!("A".repeat(64))),
        ("/subjectId", json!("missing")),
        ("/idempotencyKey", json!("missing")),
        ("/cursor/preview/sanitationPreviewContract/sha256", json!("0".repeat(64))),
        ("/cursor/preview/criterionRef/criterionHash", json!("0".repeat(64))),
        ("/cursor/preview/criterionRef/criterionId", json!("legacy-confidence-interval")),
        ("/cursor/confirmedPrefixCount", json!(65)),
        ("/decisions", json!([])),
        ("/decisions/0/roundIndex", json!(0)),
        ("/decisions/0/roundIndex", json!(65)),
        ("/decisions/1/justification", json!("motivo")),
        (
            "/decisions/0/basis",
            json!({"kind":"qualified_criterion","qualificationRef":{"id":"42345678-1234-4234-8234-123456789abc","hash":"d".repeat(64)}}),
        ),
        (
            "/decisions/0/basis/evidenceRefs",
            json!([{"evidenceId":"42345678-1234-4234-8234-123456789abc","sha256":"d".repeat(64),"verified":true}]),
        ),
    ] {
        let mut bad = wire.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert!(sample_judgments::Command::decode(&bad).is_err(), "{pointer}");
    }
    let encoded = serde_json::to_value(sample_judgments::Command::decode(&wire).unwrap()).unwrap();
    assert_eq!(encoded, wire);
    if let Ok(folder) = std::env::var("AIMOB_F4_CAPTURE_FOLDER") {
        let mut qualified = wire;
        qualified["decisions"][0]["basis"] = json!({"kind":"qualified_criterion","qualificationRef":{"id":"42345678-1234-4234-8234-123456789abc","hash":"d".repeat(64)}});
        let refusal = sample_judgments::Command::decode(&qualified).unwrap_err().to_string();
        let path = std::path::Path::new(&folder);
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(
            path.join("synthetic-qualified-refusal.json"),
            serde_json::to_string_pretty(&json!({"command":qualified,"refusalReason":refusal}))
                .unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn arbitrary_subsets_order_changes_terminal_rounds_and_other_methods_never_plan_a_prefix() {
    let original = Calculation::decode(Method::Factors, preview_input())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let wire = prefix_command(&original, 2);
    let recognized =
        aimob_engine::methods::RecognizedResult::decode(Method::Factors, original.clone()).unwrap();
    for kind in [
        "onlyH",
        "skipH",
        "reversed",
        "duplicate",
        "state",
        "subject",
        "input",
        "origin",
        "terminal",
    ] {
        let mut bad = wire.clone();
        match kind {
            "onlyH" => {
                bad["decisions"].as_array_mut().unwrap().remove(0);
            }
            "skipH" => bad["decisions"][1] = prefix_command(&original, 3)["decisions"][2].clone(),
            "reversed" => bad["decisions"].as_array_mut().unwrap().reverse(),
            "duplicate" => bad["decisions"][1] = bad["decisions"][0].clone(),
            "state" => bad["decisions"][1]["inputStateHash"] = json!("0".repeat(64)),
            "subject" => bad["subjectId"] = json!("22345678-1234-4234-8234-123456789abc"),
            "input" => bad["cursor"]["preview"]["inputHash"] = json!("0".repeat(64)),
            "origin" => bad["cursor"]["preview"]["initialStateHash"] = json!("0".repeat(64)),
            "terminal" => {
                bad = prefix_command(&original, 3);
                bad["decisions"].as_array_mut().unwrap().push(json!({"roundIndex":4,"elementId":"E0","inputStateHash":original["preview"]["finalStateHash"],"outputStateHash":original["preview"]["finalStateHash"],"basis":{"kind":"observation_review","evidenceRefs":[]},"justification":"Rodada terminal não é um ato de retirada e deve recusar."}));
            }
            _ => unreachable!(),
        }
        let command = sample_judgments::Command::decode(&bad).unwrap();
        assert!(recognized.factor_sample_plan(&command, None).is_err(), "{kind}");
    }
    let full = sample_judgments::Command::decode(&prefix_command(&original, 3)).unwrap();
    let plan = recognized.factor_sample_plan(&full, None).unwrap();
    assert_eq!(plan.acts.iter().map(|a| a.element_id).collect::<Vec<_>>(), ["E8", "E7", "E6"]);
    assert_eq!(plan.cursor_state, sample_judgments::CursorState::Closed);
    let mut f2 = preview_input();
    f2.as_object_mut().unwrap().remove("sanitation_preview_contract");
    f2.as_object_mut().unwrap().remove("criterion_ref");
    let homogeneous = Calculation::decode(Method::Factors, f2).unwrap().execute().unwrap();
    assert!(homogeneous.factor_sample_plan(&full, None).is_err());
}

#[test]
fn each_individual_reason_counts_unicode_non_whitespace_and_retains_its_literal_content() {
    let original = Calculation::decode(Method::Factors, preview_input())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    let wire = prefix_command(&original, 1);
    for (reason, accepted) in [
        ("\u{2003} a b c d e f g h i \n".into(), false),
        ("\u{2003} a b c d e f g h i j \n".into(), true),
        ("á".repeat(4000), true),
        ("á".repeat(4001), false),
    ] {
        let mut command = wire.clone();
        command["decisions"][0]["justification"] = json!(reason);
        let result = sample_judgments::Command::decode(&command);
        assert_eq!(result.is_ok(), accepted);
        if let Ok(decoded) = result {
            assert_eq!(serde_json::to_value(decoded).unwrap(), command);
        }
    }
}

#[test]
fn historical_reintroduction_distinguishes_a_causal_transition_from_an_initial_baseline() {
    use sample_judgments::{CurrentObservationFacts, PriorExclusionFacts, PriorExclusionState};
    let old_reason = "Exclusão histórica sintética preservada na revisão de origem.";
    let observation = json!({"id":"E8","values":{"price":500.},"excluded":true,"justification":old_reason,"source":"Observação histórica sintética auditada"});
    let current = CurrentObservationFacts {
        element_id: "E8",
        excluded: true,
        justification: old_reason,
        observation: &observation,
    };
    for (reference, state) in [
        (
            json!({"kind":"audited_revision","revision":2,"documentHash":"d".repeat(64)}),
            PriorExclusionState::LatestExclude,
        ),
        (
            json!({"kind":"audited_baseline","revision":1,"documentHash":"d".repeat(64)}),
            PriorExclusionState::InitialExcludedBaseline,
        ),
    ] {
        let mut wire = reintroduction_command();
        wire["priorExclusion"] = reference;
        let command = sample_judgments::Command::decode(&wire).unwrap();
        let prior = PriorExclusionFacts {
            reference: command.prior_exclusion().unwrap(),
            element_id: "E8",
            state,
        };
        assert_eq!(
            sample_judgments::admit_reintroduction(&command, &current, &prior).unwrap().acts[0]
                .action,
            sample_judgments::Action::Reintroduce
        );
        for wrong in [
            PriorExclusionState::Superseded,
            if state == PriorExclusionState::LatestExclude {
                PriorExclusionState::InitialExcludedBaseline
            } else {
                PriorExclusionState::LatestExclude
            },
        ] {
            let prior = PriorExclusionFacts { state: wrong, ..prior };
            assert!(sample_judgments::admit_reintroduction(&command, &current, &prior).is_err());
        }
        let active = CurrentObservationFacts { excluded: false, ..current };
        assert!(sample_judgments::admit_reintroduction(&command, &active, &prior).is_err());
        wire["justification"] = json!(format!("  {old_reason}  "));
        let repeated = sample_judgments::Command::decode(&wire).unwrap();
        assert!(sample_judgments::admit_reintroduction(&repeated, &current, &prior).is_err());
    }
    for prior in [
        json!({"kind":"audited_revision","revision":1,"documentHash":"d".repeat(64)}),
        json!({"kind":"audited_baseline","revision":2,"documentHash":"d".repeat(64)}),
        json!({"kind":"f4_act","actId":"82345678-1234-4234-8234-123456789abc","hash":"d".repeat(64),"action":"retain"}),
        json!(["f4_act", "82345678-1234-4234-8234-123456789abc", "d".repeat(64)]),
    ] {
        let mut wire = reintroduction_command();
        wire["priorExclusion"] = prior;
        assert!(sample_judgments::Command::decode(&wire).is_err());
    }
}
