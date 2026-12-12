//! #59: the appraiser grades items 1 and 3 of Table 3 over a sealed factor IC80. With the
//! judgment sealed in the decision, the foundation has a grade and the memory becomes ready.

use crate::factor_case;

use aimob_core::{
    Appraisal, Decision, DecisionInput, Execution, FramingReviewInput, LocalProfileInput,
    adoption::engine_decimal, domain::Document, factor_documents::Command,
    factor_mean_interval::Selection, report_requirements::ReportModality,
};
use aimob_engine::factors::mean_interval;
use factor_case::{Service, assignments, grow, library_case_with};
use serde_json::{Value, json};
use uuid::Uuid;

/// Six comparables with dispersed prices and the subject's dossier: item 2 is II by count and
/// item 4 is II by the adjustment interval.
fn documented(document: &mut Document) {
    grow(document, 6, "FA-FR");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
    }
    document.subjects[0].dossier = Some(
        serde_json::from_value(json!({
            "characterization": {"address": "Rua DEMO, 10", "registration": "Matrícula DEMO",
                "documentaryDescription": "Imóvel DEMO.", "physicalDescription": "Descrição DEMO.",
                "occupation": "Desocupado"},
            "assumptions": "", "limitations": ""
        }))
        .unwrap(),
    );
}

struct Case {
    _dir: tempfile::TempDir,
    service: Service,
    case: Appraisal,
    execution: Execution,
    memory: Uuid,
}

fn case() -> Case {
    case_with(documented)
}

fn case_with(edit: fn(&mut Document)) -> Case {
    let (dir, service, case, _) = library_case_with(edit);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        })
        .unwrap();
    let selection: Selection = serde_json::from_value(
        json!({"contract": mean_interval::contract(), "familyRef": mean_interval::family_ref()}),
    )
    .unwrap();
    let execution = service.run_factor_mean_interval(case.id, case.revision, selection).unwrap();
    let memory = service
        .generate_factor_document(Command {
            execution_id: execution.id,
            subject_id: case.document.subjects[0].id,
            idempotency_key: "m".into(),
        })
        .unwrap()
        .id;
    Case { _dir: dir, service, case, execution, memory }
}

impl Case {
    fn subject(&self) -> Uuid {
        self.case.document.subjects[0].id
    }
    /// The act as the client sends it, with the grades of items 1 and 3 and the final grade.
    fn act(&self, first: Option<&str>, third: Option<&str>, last: Option<&str>) -> Value {
        let plan = self.service.factor_documentary_framing(self.execution.id).unwrap();
        let item = |id: &str, grade: Option<&str>| {
            json!({"itemId": id, "grade": grade, "evidenceIds": [],
                "justification": format!("Item {id} conferido na documentação do caso."),
                "references": [format!("NBR2-9.2.2-T3:item{id}")]})
        };
        json!({
            "executionId": self.execution.id, "subjectId": self.subject(),
            "resultHash": self.execution.result_hash, "snapshotHash": self.execution.snapshot_hash,
            "profileHash": plan["source"]["profile"]["profileHash"], "finalGrade": last,
            "justification": "Enquadramento pelos quatro itens da Tabela 3.",
            "itemJudgments": [item("1", first), item("3", third)],
            "diagnosticReviews": [], "additionalRequirements": [],
            "precisionJustification": null, "transformedEstimand": null,
        })
    }
    fn record(&self, act: Value) -> Result<aimob_core::FramingReview, String> {
        let input: FramingReviewInput = serde_json::from_value(act).unwrap();
        self.service.record_framing_review(self.case.id, input).map_err(|e| e.to_string())
    }
    fn decide(&self, review: Option<Uuid>) -> Decision {
        let wire =
            self.service.frozen_calculation(self.execution.id).unwrap().recognized.into_wire();
        let center = wire["meanInterval"]["center"]["value"].as_f64().unwrap();
        self.service
            .record_decision(
                self.case.id,
                DecisionInput {
                    execution_id: self.execution.id,
                    subject_id: self.subject(),
                    value: engine_decimal(center).unwrap().to_string(),
                    justification: "Adoção central da média homogeneizada.".into(),
                    professional_name: String::new(),
                    professional_registration: String::new(),
                    framing_review_id: review,
                    arbitration_insufficiency: None,
                },
            )
            .unwrap()
    }
    /// State of the memory and the reason its foundation is pending, when it is.
    fn readiness(&self) -> (String, Option<String>) {
        let readiness = self.service.factor_document_readiness(self.memory).unwrap();
        let checks = readiness["checks"].as_array().unwrap();
        let foundation = checks.iter().find(|check| check["key"] == "foundation").unwrap();
        assert_eq!(foundation["satisfied"], json!(foundation["reason"].is_null()));
        (
            readiness["state"].as_str().unwrap().into(),
            foundation["reason"].as_str().map(str::to_owned),
        )
    }
}

#[test]
fn a_factor_case_reaches_a_ready_memory_and_a_report_with_the_final_grade() {
    let case = case();
    let review = case.record(case.act(Some("II"), Some("II"), Some("II"))).unwrap();
    let framing = &review.document["framing"];
    assert_eq!(
        (&framing["final_grade"], &framing["points"], &framing["is_final"]),
        (&json!("II"), &json!(8), &json!(true))
    );
    assert_eq!(review.document["method"], "factors");
    assert_eq!(review.document["professionalName"], "Avaliadora DEMO");
    assert_eq!(review.document["usedCharacteristics"], json!(["area", "location"]));

    // The grade alone does not conclude: the responsible decision is still missing.
    assert_eq!(case.readiness(), ("blocked".into(), None));
    let state = case.service.conclusion_state(case.case.id).unwrap();
    let pair = state.executions.iter().find(|e| e.execution_id == case.execution.id).unwrap();
    assert_eq!(pair.subjects[0].reviews[0].framing_review_id, review.id);
    assert_eq!(pair.subjects[0].reviews[0].refusal, None);

    let decision = case.decide(Some(review.id));
    assert_eq!(case.readiness(), ("ready".into(), None));

    let report = case
        .service
        .generate_report_docx(case.case.id, decision.id, ReportModality::Simplified)
        .unwrap();
    let (_, bytes) = case.service.read_report_docx(report.id).unwrap();
    let xml = String::from_utf8_lossy(&bytes).into_owned();
    assert!(xml.contains("Fundamentação: Grau II, com 8 pontos na Tabela 3."));
    assert!(xml.contains("avaliado pelo profissional"));
    assert!(xml.contains("Item 1 conferido na documentação do caso."));
    assert!(!xml.contains("a comprovar pelo profissional"));
    assert!(
        !xml.contains("Comparação clássica / HC3"),
        "evidência de regressão no laudo de fatores"
    );
}

#[test]
fn without_the_judgment_of_items_one_and_three_the_memory_stays_blocked_with_the_reason() {
    let case = case();
    let (state, reason) = case.readiness();
    assert_eq!(state, "blocked");
    let reason = reason.unwrap();
    assert!(
        reason.contains("Itens 1 (Caracterização do avaliando) e 3 (Identificação dos dados")
            && reason.contains("sem avaliação profissional"),
        "{reason}"
    );

    // Judging one item only is refused, naming the other.
    for (keep, missing) in [(0, "item 3"), (1, "item 1")] {
        let mut act = case.act(Some("II"), Some("II"), Some("II"));
        act["itemJudgments"] = json!([act["itemJudgments"][keep]]);
        let refusal = case.record(act).unwrap_err();
        assert!(refusal.contains(missing), "{refusal}");
    }

    // An item judged as not met is recorded, without grade, and is named.
    case.record(case.act(None, Some("II"), None)).unwrap();
    let (state, reason) = case.readiness();
    assert_eq!(state, "blocked");
    assert!(reason.unwrap().contains("não atendido o item 1"));

    // A decision without the judgment does not conclude, even with the judgment in the case.
    case.record(case.act(Some("II"), Some("II"), Some("II"))).unwrap();
    case.decide(None);
    let (state, reason) = case.readiness();
    assert_eq!(state, "blocked");
    assert!(reason.unwrap().contains("julgamento vinculado"));
}

#[test]
fn the_judgment_is_refused_beyond_what_the_frozen_case_sustains() {
    let case = case();
    let refused = |act: Value| case.record(act).unwrap_err();
    // Tables 3/4: six elements and adjustment at II never reach III.
    let message = refused(case.act(Some("II"), Some("II"), Some("III")));
    assert!(message.contains("Tabelas 3/4"), "{message}");
    // Item 1 at III asks for the recorded origin of each value; item 3, for photos and observation.
    assert!(refused(case.act(Some("III"), Some("II"), Some("II"))).contains("origem registrada"));
    assert!(refused(case.act(Some("II"), Some("III"), Some("II"))).contains("fotografias"));
    // Automatic items keep the engine's grade.
    let mut act = case.act(Some("II"), Some("II"), Some("II"));
    act["itemJudgments"][0]["itemId"] = json!("2");
    act["itemJudgments"][0]["references"] = json!(["NBR2-9.2.2-T3:item2"]);
    assert!(refused(act).contains("automático"));
    // References of the regression table and inference diagnostics belong to another method.
    let mut act = case.act(Some("II"), Some("II"), Some("II"));
    act["itemJudgments"][0]["references"] = json!(["NBR2-9.2.1-T1:item1"]);
    assert!(refused(act).contains("Referência"));
    let mut act = case.act(Some("II"), Some("II"), Some("II"));
    act["transformedEstimand"] = json!({"estimand": "Média.", "limitations": "Nenhuma."});
    assert!(refused(act).contains("regressão"));
    assert!(case.service.list_framing_reviews(case.case.id).unwrap().is_empty());
}

/// Twelve comparables with close prices and every adjustment within [0.80; 1.25]: items 2 and 4
/// reach III.
fn grade_three(document: &mut Document) {
    documented(document);
    assignments(document)[2].factors[0].value = 1.2;
    grow(document, 12, "FA-G3");
    for (index, element) in document.sample.iter_mut().enumerate() {
        element.values.insert("price".into(), 100.0 + index as f64);
        element.address = Some(format!("Rua DEMO, {index}"));
    }
}

#[test]
fn the_final_grade_three_asks_for_its_additional_requirements() {
    let act = |case: &Case| {
        let mut act = case.act(Some("II"), Some("II"), Some("III"));
        act["additionalRequirements"] = json!(
            [
                "full_report_modality",
                "complete_address_and_source_identification",
                "adopted_value_equals_central_tendency_point_estimate"
            ]
            .map(|key| json!({"key": key, "justification": "Requisito conferido.",
                "references": ["NBR2-9.2.2.1"], "evidenceIds": []}))
        );
        act
    };
    let case = case_with(grade_three);
    let mut incomplete = act(&case);
    incomplete["additionalRequirements"].as_array_mut().unwrap().pop();
    let refusal = case.record(incomplete).unwrap_err();
    assert!(refusal.contains("9.2.2.1 integralmente"), "{refusal}");
    let review = case.record(act(&case)).unwrap();
    assert_eq!(review.document["framing"]["final_grade"], "III");
    case.decide(Some(review.id));
    assert_eq!(case.readiness(), ("ready".into(), None));

    let case = case_with(|document| {
        grade_three(document);
        document.sample[11].address = None;
    });
    let refusal = case.record(act(&case)).unwrap_err();
    assert!(refusal.contains("endereço") && refusal.contains("FA-G3-11"), "{refusal}");
}

#[test]
fn item_one_asks_for_the_dossier_and_only_the_sealed_ic80_is_judged() {
    let case = case_with(|document| {
        documented(document);
        document.subjects[0].dossier = None;
    });
    let refusal = case.record(case.act(Some("I"), Some("I"), Some("I"))).unwrap_err();
    assert!(refusal.contains("dossiê"), "{refusal}");

    let homogenization =
        case.service.run_factor_homogenization(case.case.id, case.case.revision).unwrap();
    let mut act = case.act(Some("II"), Some("II"), Some("II"));
    act["executionId"] = json!(homogenization.id);
    act["resultHash"] = json!(homogenization.result_hash);
    act["snapshotHash"] = json!(homogenization.snapshot_hash);
    assert!(case.record(act).unwrap_err().contains("IC80 de fatores"));
}

/// The web fixture is a real act of this case. Ids, hashes and times vary between runs, so the
/// fields are compared by name. `AIMOB_WRITE_FIXTURES=1` rewrites it after a deliberate change.
#[test]
fn the_web_fixture_has_the_fields_of_the_sealed_act() {
    let case = case();
    let review = case.record(case.act(Some("II"), Some("II"), Some("II"))).unwrap();
    let wire = serde_json::to_value(&review).unwrap();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/runtime/fixtures/factor-framing-review-fa.json"
    );
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&wire).unwrap() + "\n").unwrap();
    }
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let fields = |value: &Value| value.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(fields(&stored["document"]), fields(&wire["document"]));
    assert_eq!(stored["document"]["framing"], wire["document"]["framing"]);
}
