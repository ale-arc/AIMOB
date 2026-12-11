//! Profile rules in the professional records: micronumerosity (A.2 a) withdraws the grade, and
//! adoption outside the arbitration field (8.2.1.5) needs the insufficiency consigned (8.2.1.5.3).
use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{
    AppraisalService, AttachEvidenceInput, CoreError, DecisionInput, LocalFsBlobStore,
    LocalProfileInput, SqliteStore,
    decisions::{ArbitrationInsufficiency, build_decision_document},
    domain::Document,
    framing::{DiagnosticReview, ItemJudgment, ReviewInput, Statement},
};
use aimob_engine::{
    linear::framing::FoundationGrade,
    methods::{Method, RecognizedResult},
};
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nmock-photo-evidence";
const PROFILE_HASH: &str = "9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151";

type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

struct Case {
    _dir: tempfile::TempDir,
    service: Service,
    appraisal: aimob_core::Appraisal,
    subject_id: Uuid,
    evidence_id: Uuid,
    execution: aimob_core::Execution,
}

/// Twelve data; with `ones = Some(k)` a dichotomous `d` has `k` elements in category 1.
fn document(subject_id: Uuid, ones: Option<usize>) -> Document {
    let sample: Vec<_> = (0..12)
        .map(|i| {
            let area = 60.0 + (i as f64) * 5.0;
            let d = if ones.is_some_and(|k| i < k) { 1.0 } else { 0.0 };
            let noise = if i % 2 == 0 { 8.0 } else { -8.0 };
            json!({
                "id": format!("E-{}", i + 1),
                "values": {"area": area, "d": d, "unit_price": 5000.0 + 30.0 * area + 400.0 * d + noise},
                "excluded": false, "justification": "",
                "source": format!("Imobiliária Modelo {}", i + 1),
                "collectedAt": "2026-11-15", "dataNature": "offer"
            })
        })
        .collect();
    // `d` is always declared; it enters the model only when the case asks for it.
    let variables = [
        json!({"key":"area","label":"Área privativa","unit":"m²","representation":"quantitative"}),
        json!({"key":"d","label":"Cobertura","unit":"","representation":"dichotomous"}),
    ];
    let independent = if ones.is_some() { vec!["area", "d"] } else { vec!["area"] };
    serde_json::from_value(json!({
        "title": "Apartamento SQN 210 Asa Norte",
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {"key":"unit_price","label":"Valor unitário","unit":"R$/m²","representation":"quantitative"},
        "variables": variables,
        "subjects": [{
            "id": subject_id, "designation": "Apartamento 302",
            "values": {"area": 87.5, "d": 0.0},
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
        }],
        "sample": sample,
        "independentVariables": independent,
        "transformations": {"area": "identity", "d": "identity"},
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null,
        "marketDiagnosis": {"text": "Mercado residencial com liquidez regular.", "subjectIds": [subject_id]}
    }))
    .expect("document fixture")
}

fn case(ones: Option<usize>) -> Case {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    let service = AppraisalService::new(store, blobs);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("local profile");
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(document(subject_id, ones)).expect("create");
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
        .expect("evidence");
    let mut doc = created.document;
    doc.evidence.push(evidence.clone());
    let appraisal = service
        .update_appraisal(created.id, 1, doc, "Inclusão de evidência fotográfica do avaliando.")
        .expect("update");
    let execution = service
        .run_method(appraisal.id, ExecutionMethod::Regression, appraisal.revision)
        .expect("regression");
    assert_eq!(execution.status, ExecutionStatus::Completed);
    Case { _dir: dir, service, appraisal, subject_id, evidence_id: evidence.id, execution }
}

fn statement(evidence_id: Uuid, text: &str, reference: &str) -> Statement {
    Statement {
        justification: text.into(),
        references: vec![reference.into()],
        evidence_ids: vec![evidence_id],
    }
}

fn review(case: &Case, grade: Option<FoundationGrade>) -> ReviewInput {
    let e = case.evidence_id;
    let diagnostics = [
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
        statement: statement(e, &format!("Conferência técnica do diagnóstico {key}."), reference),
    })
    .collect();
    let item_grade = grade.map(|_| FoundationGrade::Two);
    ReviewInput {
        requirements_ref: None,
        execution_id: case.execution.id,
        subject_id: case.subject_id,
        result_hash: case.execution.result_hash.clone().expect("hash"),
        snapshot_hash: case.execution.snapshot_hash.clone(),
        profile_hash: PROFILE_HASH.into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        final_grade: grade,
        justification: "Conferência profissional do enquadramento do avaliando.".into(),
        item_judgments: vec![
            ItemJudgment {
                item_id: "1".into(),
                grade: item_grade,
                statement: statement(
                    e,
                    "Caracterização das variáveis do modelo.",
                    "NBR2-9.2.1-T1:item1",
                ),
            },
            ItemJudgment {
                item_id: "3".into(),
                grade: item_grade,
                statement: statement(
                    e,
                    "Identificação dos dados de mercado.",
                    "NBR2-9.2.1-T1:item3",
                ),
            },
        ],
        diagnostic_reviews: diagnostics,
        additional_requirements: vec![],
        precision_justification: Some(statement(
            e,
            "Precisão conferida sobre o diagnóstico de mercado.",
            "NBR2-9.2.3-T5",
        )),
        transformed_estimand: None,
        source_review_id: None,
    }
}

/// Accepted act without grade: a current regression decision needs one (I4 review regime).
fn accepted_review(case: &Case) -> aimob_core::FramingReview {
    let review = case
        .service
        .record_framing_review(case.appraisal.id, review(case, None))
        .expect("review without grade");
    assert_eq!(review.document["reviewOutcome"]["status"], "accepted");
    review
}

fn decision(case: &Case, value: String, consigned: Option<&str>) -> DecisionInput {
    DecisionInput {
        execution_id: case.execution.id,
        subject_id: case.subject_id,
        value,
        justification: "Valor arbitrado pelo responsável técnico com fundamento no mercado.".into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        framing_review_id: Some(accepted_review(case).id),
        arbitration_insufficiency: consigned
            .map(|text| ArbitrationInsufficiency { justification: text.into() }),
    }
}

fn estimate(case: &Case) -> f64 {
    let frozen = case.service.frozen_calculation(case.execution.id).expect("frozen");
    frozen.recognized.adoption_basis(&case.subject_id.to_string()).expect("basis").point_estimate
}

fn invalid_message(result: aimob_core::Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(CoreError::Invalid(message)) => message,
        other => panic!("esperava Invalid, obtido {other:?}"),
    }
}

#[test]
fn violated_micronumerosity_refuses_every_final_grade_and_accepts_the_record_without_grade() {
    let case = case(Some(2));
    for grade in [FoundationGrade::One, FoundationGrade::Two, FoundationGrade::Three] {
        let message = invalid_message(
            case.service.record_framing_review(case.appraisal.id, review(&case, Some(grade))),
        );
        assert!(message.contains("Micronumerosidade"), "{grade:?}: {message}");
    }
    let recorded = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, None))
        .expect("record without grade");
    let framing = &recorded.document["framing"];
    assert_eq!(framing["final_grade"], serde_json::Value::Null);
    assert_eq!(framing["candidate_grade"], serde_json::Value::Null);
    assert_eq!(framing["micronumerosity"]["status"], "not_met");
    assert_eq!(framing["micronumerosity"]["variables"][0]["categories"][1]["count"], 2);
}

#[test]
fn adoption_outside_the_field_needs_the_consigned_insufficiency() {
    let case = case(None);
    let estimate = estimate(&case);
    let outside = format!("{:.2}", estimate * 1.3);

    let message = invalid_message(
        case.service.record_decision(case.appraisal.id, decision(&case, outside.clone(), None)),
    );
    assert!(message.contains("8.2.1.5.3"), "{message}");
    assert!(
        case.service
            .record_decision(case.appraisal.id, decision(&case, outside.clone(), Some("   ")))
            .is_err()
    );
    let inside = format!("{estimate:.2}");
    let message = invalid_message(case.service.record_decision(
        case.appraisal.id,
        decision(&case, inside.clone(), Some("Campo de arbítrio insuficiente para o caso.")),
    ));
    assert!(message.contains("dentro do campo"), "{message}");

    // A graded framing cannot back a value adopted with the insufficiency consigned.
    let graded = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, Some(FoundationGrade::Two)))
        .expect("grade II review");
    let mut with_grade = decision(
        &case,
        outside.clone(),
        Some("Campo de arbítrio insuficiente diante da singularidade do avaliando."),
    );
    with_grade.framing_review_id = Some(graded.id);
    let message = invalid_message(case.service.record_decision(case.appraisal.id, with_grade));
    assert!(message.contains("grau mínimo não é atingido"), "{message}");

    let sealed = case
        .service
        .record_decision(
            case.appraisal.id,
            decision(
                &case,
                outside,
                Some("Campo de arbítrio insuficiente diante da singularidade do avaliando."),
            ),
        )
        .expect("consigned decision");
    let arbitration = &sealed.document["arbitration"];
    assert!((arbitration["interval"]["low"].as_f64().unwrap() - 0.85 * estimate).abs() < 1e-6);
    assert!((arbitration["interval"]["high"].as_f64().unwrap() - 1.15 * estimate).abs() < 1e-6);
    let deviation: f64 = arbitration["deviationPercent"].as_str().unwrap().parse().unwrap();
    assert!((deviation - 30.0).abs() < 0.01, "{deviation}");
    assert_eq!(
        arbitration["insufficiency"]["justification"],
        "Campo de arbítrio insuficiente diante da singularidade do avaliando."
    );

    let within = case
        .service
        .record_decision(case.appraisal.id, decision(&case, inside, None))
        .expect("decision inside the field");
    assert_eq!(within.document["arbitration"]["insufficiency"], serde_json::Value::Null);
}

#[test]
fn a_result_sealed_before_the_rule_is_read_as_prior_to_it() {
    let case = case(None);
    let mut frozen = case.service.frozen_calculation(case.execution.id).expect("frozen");
    let mut wire = frozen.recognized.clone().into_wire();
    for projection in wire["projections"].as_array_mut().unwrap() {
        let object = projection.as_object_mut().unwrap();
        for key in ["arbitration_interval", "admissible_value_interval", "arbitration"] {
            object.remove(key);
        }
    }
    frozen.recognized = RecognizedResult::decode(Method::Regression, wire).expect("old result");
    let basis = frozen.recognized.adoption_basis(&case.subject_id.to_string()).expect("basis");
    assert!(basis.arbitration_interval.is_none());
    let local = case.service.get_local_profile().expect("local profile");
    let outside = format!("{:.2}", basis.point_estimate * 1.3);
    let (body, _) = build_decision_document(
        &decision(&case, outside.clone(), None),
        &frozen,
        Some(&accepted_review(&case)),
        &local,
    )
    .expect("old result keeps its adoption rules");
    assert_eq!(body["arbitration"], serde_json::Value::Null);
    assert!(
        build_decision_document(
            &decision(&case, outside, Some("Campo de arbítrio insuficiente para o caso.")),
            &frozen,
            Some(&accepted_review(&case)),
            &local
        )
        .is_err()
    );
}

#[test]
fn a_field_the_engine_declared_unavailable_keeps_its_reason_and_is_not_read_as_legacy() {
    let case = case(None);
    let mut frozen = case.service.frozen_calculation(case.execution.id).expect("frozen");
    let mut wire = frozen.recognized.clone().into_wire();
    let reason = "A estimativa central não é positiva; o campo de arbítrio não é computável.";
    for projection in wire["projections"].as_array_mut().unwrap() {
        projection["arbitration_interval"] = serde_json::Value::Null;
        projection["arbitration"]["unavailable_reasons"]["arbitration_interval"] = json!(reason);
    }
    frozen.recognized = RecognizedResult::decode(Method::Regression, wire).expect("result");
    let local = case.service.get_local_profile().expect("local profile");
    let value = format!("{:.2}", estimate(&case));
    let (body, _) = build_decision_document(
        &decision(&case, value.clone(), None),
        &frozen,
        Some(&accepted_review(&case)),
        &local,
    )
    .expect("decision without a computable field");
    assert_eq!(body["arbitration"]["unavailableReason"], reason);
    let refused = build_decision_document(
        &decision(&case, value, Some("Campo de arbítrio insuficiente para o caso.")),
        &frozen,
        Some(&accepted_review(&case)),
        &local,
    );
    assert!(
        matches!(refused, Err(CoreError::Invalid(message)) if message.contains("indisponível"))
    );
}
