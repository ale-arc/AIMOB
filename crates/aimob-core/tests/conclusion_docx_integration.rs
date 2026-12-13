use aimob_core::models::{ExecutionMethod, ExecutionStatus};
use aimob_core::{
    AppraisalService, AttachEvidenceInput, CoreError, DecisionInput, LocalFsBlobStore,
    LocalProfileInput, Report, SealedListItem, SqliteStore,
    domain::Document,
    framing::{
        AdditionalRequirement, DiagnosticReview, ItemJudgment, ReviewInput as FramingReviewInput,
        Statement,
    },
    report_requirements::{
        ReportModality::{Full, Simplified},
        RequirementState,
    },
    report_text::{fixed, grouped},
    reports::{
        DOCX_MEDIA_TYPE, ReportSeal, build_assembly_payload, format_decimal,
        render_and_validate_docx,
    },
    service::ENGINE_VERSION,
    sha256_hex,
    version::APP_VERSION,
};
use aimob_engine::{
    linear::framing::FoundationGrade, methods::memory::PointValue, report::validate_docx_invariants,
};
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nmock-photo-evidence";
const PROFILE_HASH: &str = "9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151";

pub fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("in memory sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

pub fn grade_iii_document(subject_id: Uuid) -> Document {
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
    .expect("valid Grade III document fixture")
}

pub fn attach_photo_and_update(
    service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
    appraisal_id: Uuid,
    subject_id: Uuid,
    mut doc: Document,
) -> (aimob_core::Appraisal, Uuid) {
    let evidence = service
        .attach_evidence(
            appraisal_id,
            AttachEvidenceInput {
                expected_revision: 1,
                subject_ids: vec![subject_id],
                origin: "Fotografia de fachada e vistoria local".into(),
                original_name: "fachada.png".into(),
                media_type: "image/png".into(),
                bytes: PNG_BYTES.to_vec(),
            },
        )
        .expect("attach photo evidence");
    let evidence_id = evidence.id;
    doc.evidence.push(evidence);
    for element in &mut doc.sample {
        element.address = Some(format!("Quadra SQN 210, elemento {}", element.id));
        element.observed_locally = true;
        element.photo_evidence_ids = vec![evidence_id];
    }
    if let Some(dossier) = doc.subjects[0].dossier.as_mut() {
        dossier.inspection = Some(aimob_core::dossier::Inspection {
            status: aimob_core::dossier::InspectionStatus::Performed,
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
    let updated = service
        .update_appraisal(
            appraisal_id,
            1,
            doc,
            "Inclusão de evidência fotográfica e registro de vistoria.",
        )
        .expect("update appraisal with evidence");
    (updated, evidence_id)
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

pub fn valid_grade_iii_framing_input(
    execution: &aimob_core::Execution,
    subject_id: Uuid,
    evidence_id: Uuid,
) -> FramingReviewInput {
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
            "Enquadramento em Grau III sustentado pelos seis itens da Tabela 1 e requisitos 9.2.1.1."
                .into(),
        item_judgments: vec![
            ItemJudgment {
                item_id: "1".into(),
                grade: Some(FoundationGrade::Three),
                statement: Statement {
                    justification: "Caracterização completa do avaliando com todas as variáveis."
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
                        "Identificação local e fotográfica completa de todos os dados de mercado."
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
    }
}

/// Accepted act without grade and without attachments: a current regression decision needs one
/// (I4 review regime), and the report then reads the framing as registered without grade.
fn accepted_review_without_grade(
    service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
    appraisal_id: Uuid,
    execution: &aimob_core::Execution,
    subject_id: Uuid,
) -> aimob_core::FramingReview {
    let mut input = valid_grade_iii_framing_input(execution, subject_id, Uuid::nil());
    input.final_grade = None;
    input.professional_name = "Carla Souza".into();
    input.professional_registration = "CREA-DF 54321/D".into();
    input.additional_requirements.clear();
    for judgment in &mut input.item_judgments {
        judgment.grade = None;
        judgment.statement.evidence_ids.clear();
    }
    // Without a grade every item stays registered with its justification.
    for id in ["2", "4", "5", "6"] {
        input.item_judgments.push(ItemJudgment {
            item_id: id.into(),
            grade: None,
            statement: Statement {
                justification: format!("Item {id} conferido e registrado sem grau nesta análise."),
                references: vec![format!("NBR2-9.2.1-T1:item{id}")],
                evidence_ids: vec![],
            },
        });
    }
    for review in &mut input.diagnostic_reviews {
        review.statement.evidence_ids.clear();
    }
    input.precision_justification = Some(Statement {
        justification: "Precisão conferida sobre o diagnóstico de mercado do avaliando.".into(),
        references: vec!["NBR2-9.2.3-T5".into()],
        evidence_ids: vec![],
    });
    let review = service.record_framing_review(appraisal_id, input).expect("accepted act");
    assert_eq!(review.document["reviewOutcome"]["status"], "accepted");
    review
}

fn update_with_golden_factors(
    service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
    base: &aimob_core::Appraisal,
    subject_id: Uuid,
) -> (aimob_core::Appraisal, aimob_core::Execution) {
    let golden: serde_json::Value = serde_json::from_str(include_str!(
        "../../../assurance/golden/direct_comparative_factors/1.1.0.json"
    ))
    .expect("golden factors json");
    let mut factors_req = golden["cases"][0]["request"].clone();
    factors_req["subject"]["identifier"] = json!(subject_id.to_string());
    let mut factors_doc = base.document.clone();
    factors_doc.factors = Some(factors_req);
    let updated = service
        .update_appraisal(
            base.id,
            base.revision,
            factors_doc,
            "Configuração do tratamento por fatores para validação.",
        )
        .expect("update with factors");
    let execution = service
        .run_method(updated.id, ExecutionMethod::Factors, updated.revision)
        .expect("run factors");
    (updated, execution)
}

#[test]
fn framing_review_records_with_local_profile_fallback_and_rejects_mismatches() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(grade_iii_document(subject_id)).expect("create");
    let (updated, evidence_id) =
        attach_photo_and_update(&service, created.id, subject_id, created.document);
    let execution = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("run regression");

    let mut input = valid_grade_iii_framing_input(&execution, subject_id, evidence_id);

    // 1. Blank professional identity and unconfigured local_profile must be rejected.
    let missing_prof = service.record_framing_review(updated.id, input.clone());
    assert!(matches!(missing_prof, Err(CoreError::Invalid(_))));

    // 2. Saving local_profile fills omitted professional fields automatically.
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("save profile");

    // 3. Reject divergent result_hash, snapshot_hash, and profile_hash.
    let mut bad_result = input.clone();
    bad_result.result_hash = "deadbeef".into();
    assert!(matches!(
        service.record_framing_review(updated.id, bad_result),
        Err(CoreError::Conflict(_))
    ));

    let mut bad_snapshot = input.clone();
    bad_snapshot.snapshot_hash = "deadbeef".into();
    assert!(matches!(
        service.record_framing_review(updated.id, bad_snapshot),
        Err(CoreError::Conflict(_))
    ));

    let mut bad_profile = input.clone();
    bad_profile.profile_hash = "deadbeef".into();
    assert!(matches!(
        service.record_framing_review(updated.id, bad_profile),
        Err(CoreError::Conflict(_))
    ));

    // 4. Reject invalid normative references.
    let mut bad_ref = input.clone();
    bad_ref.item_judgments[0].statement.references = vec!["NBR2-INEXISTENTE".into()];
    assert!(matches!(
        service.record_framing_review(updated.id, bad_ref),
        Err(CoreError::Invalid(_))
    ));

    let mut bad_item_suffix = input.clone();
    bad_item_suffix.item_judgments[0].statement.references = vec!["NBR2-9.2.1-T1:item99".into()];
    assert!(matches!(
        service.record_framing_review(updated.id, bad_item_suffix),
        Err(CoreError::Invalid(_))
    ));

    // 5. Reject missing diagnostics and statistical procedure for skipped autocorrelation.
    // Under the current review regime an omitted normative review is sealed as a pending act,
    // without a positive grade, and cannot open adoption.
    let mut missing_diag = input.clone();
    missing_diag.diagnostic_reviews.remove(0);
    let pending = service.record_framing_review(updated.id, missing_diag).expect("pending act");
    assert_eq!(pending.document["reviewOutcome"]["status"], "pending");
    assert!(pending.document["framing"]["final_grade"].is_null());
    assert_eq!(pending.document["framing"]["is_final"], false);
    let estimate = service
        .frozen_calculation(execution.id)
        .unwrap()
        .recognized
        .adoption_basis(&subject_id.to_string())
        .unwrap()
        .point_estimate;
    let refused = service.record_decision(
        updated.id,
        DecisionInput {
            execution_id: execution.id,
            subject_id,
            value: format!("{estimate:.2}"),
            justification: "Adoção sobre julgamento com revisão obrigatória pendente.".into(),
            professional_name: String::new(),
            professional_registration: String::new(),
            framing_review_id: Some(pending.id),
            arbitration_insufficiency: None,
        },
    );
    assert!(
        matches!(&refused, Err(CoreError::Invalid(message)) if message.contains("pendente")),
        "{refused:?}"
    );

    let mut bad_diag = input.clone();
    bad_diag.diagnostic_reviews[3].procedure = "statistical".into();
    assert!(matches!(
        service.record_framing_review(updated.id, bad_diag),
        Err(CoreError::Invalid(_))
    ));

    // 5b. Reject final_grade exceeding Table 1/2 derived grade, and Grade III item 3 without local photos.
    let mut inflated_grade = input.clone();
    inflated_grade.item_judgments[0].grade = Some(FoundationGrade::One);
    assert!(matches!(
        service.record_framing_review(updated.id, inflated_grade),
        Err(CoreError::Invalid(_))
    ));

    // 5c. Professional items are mandatory; automatic items take a justification, never a grade.
    let mut missing_professional = input.clone();
    missing_professional.item_judgments.remove(1);
    assert!(matches!(
        service.record_framing_review(updated.id, missing_professional),
        Err(CoreError::Invalid(message)) if message.contains("item 3")
    ));
    let mut graded_automatic = input.clone();
    graded_automatic.item_judgments.push(ItemJudgment {
        item_id: "2".into(),
        grade: Some(FoundationGrade::Three),
        statement: input.item_judgments[0].statement.clone(),
    });
    assert!(matches!(
        service.record_framing_review(updated.id, graded_automatic),
        Err(CoreError::Invalid(message)) if message.contains("item 2")
    ));

    // 5d. No diagnostic conclusion is implied: an empty conclusion is refused by name.
    let mut no_conclusion = input.clone();
    no_conclusion.diagnostic_reviews[0].conclusion = String::new();
    assert!(matches!(
        service.record_framing_review(updated.id, no_conclusion),
        Err(CoreError::Invalid(message)) if message.contains("Normalidade")
    ));

    // 5e. A copy origin must be an existing sealed review of this appraisal.
    let mut unknown_source = input.clone();
    unknown_source.source_review_id = Some(Uuid::new_v4());
    assert!(matches!(
        service.record_framing_review(updated.id, unknown_source),
        Err(CoreError::Invalid(_))
    ));

    // 6. Reject non-regression executions (e.g. model-search).
    let search_exec = service
        .run_method(updated.id, ExecutionMethod::ModelSearch, updated.revision)
        .expect("run search");
    let mut bad_method = input.clone();
    bad_method.execution_id = search_exec.id;
    bad_method.result_hash = search_exec.result_hash.clone().expect("search hash");
    bad_method.snapshot_hash = search_exec.snapshot_hash.clone();
    assert!(matches!(
        service.record_framing_review(updated.id, bad_method),
        Err(CoreError::Invalid(_))
    ));

    // 7. Successful recording populates resolved local_profile fields and seals the review.
    let review =
        service.record_framing_review(updated.id, input.clone()).expect("record grade III");
    assert_eq!(review.document["professionalName"], "Ana Mendes");
    assert_eq!(review.document["professionalRegistration"], "CREA-DF 12345/D");
    assert_eq!(review.document["framing"]["final_grade"], "III");

    // Explicit input overrides local_profile.
    input.professional_name = "Carlos Lima".into();
    input.professional_registration = "CAU A98765-4".into();
    let explicit = service.record_framing_review(updated.id, input).expect("record override");
    assert_eq!(explicit.document["professionalName"], "Carlos Lima");
    assert_eq!(explicit.document["professionalRegistration"], "CAU A98765-4");

    // The pending act of step 5 is sealed as well.
    let listed = service.list_framing_reviews(updated.id).expect("list reviews");
    assert_eq!(listed.len(), 3);

    // 8. Item 3 Grade III reads the elements; the seal records them and the explicit copy origin.
    assert_eq!(review.document["activeElementIds"].as_array().map(Vec::len), Some(12));
    assert_eq!(review.document["marketDataEvidence"][0]["address"], "Quadra SQN 210, elemento E-1");
    let mut copied = valid_grade_iii_framing_input(&execution, subject_id, evidence_id);
    copied.source_review_id = Some(review.id);
    copied.item_judgments.push(ItemJudgment {
        item_id: "2".into(),
        grade: None,
        statement: Statement {
            justification: "Quantidade de dados conferida contra o mínimo do perfil.".into(),
            references: vec!["NBR2-9.2.1-T1:item2".into()],
            evidence_ids: vec![],
        },
    });
    // A divergent review of the same case does not stop the copy of a sound one (#132).
    let tampered_sibling = Uuid::new_v4();
    let tamper = |sql: &str, parameters: &[String]| {
        let conn = service.store().connection().expect("conn");
        conn.execute(sql, rusqlite::params_from_iter(parameters)).expect("tamper")
    };
    tamper(
        "INSERT INTO framing_reviews (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
         SELECT ?1, appraisal_id, execution_id, subject_id, json_set(document, '$.adulterado', 1), document_hash, created_at
         FROM framing_reviews WHERE id = ?2",
        &[tampered_sibling.to_string(), review.id.to_string()],
    );
    let copied = service.record_framing_review(updated.id, copied).expect("record copy");
    tamper("DELETE FROM framing_reviews WHERE id = ?1", &[tampered_sibling.to_string()]);
    assert_eq!(copied.document["sourceReviewId"], json!(review.id));
    let item2 = &copied.document["framing"]["items"][1];
    assert_eq!(item2["candidate_grade"], "III");
    assert!(item2["professional_evidence"]["justification"].is_string());
    assert!(item2["requirement_by_grade"]["I"].is_string());

    // 9. An element without local identification blocks Grade III, naming the element.
    let mut doc = updated.document.clone();
    doc.sample[4].address = None;
    let unidentified = service
        .update_appraisal(updated.id, updated.revision, doc, "Endereço do elemento E-5 em revisão.")
        .expect("update");
    let rerun = service
        .run_method(updated.id, ExecutionMethod::Regression, unidentified.revision)
        .expect("rerun");
    let mut missing_identification = valid_grade_iii_framing_input(&rerun, subject_id, evidence_id);
    missing_identification.source_review_id = Some(review.id);
    assert!(matches!(
        service.record_framing_review(updated.id, missing_identification.clone()),
        Err(CoreError::Invalid(message)) if message.contains("E-5")
    ));
    // 9.2.1.1 asks for the address of every market datum at the final Grade III, even with item 3
    // at Grade II, which Table 2 accepts (#155).
    let item3 = missing_identification.item_judgments.iter_mut().find(|j| j.item_id == "3");
    item3.expect("item 3").grade = Some(FoundationGrade::Two);
    assert!(matches!(
        service.record_framing_review(updated.id, missing_identification.clone()),
        Err(CoreError::Invalid(message)) if message.contains("endereço") && message.contains("E-5")
    ));
    // An act sealed before that refusal stays listed and conferred on reading: the seal does not
    // run the validation again.
    let mut sealed_before = review.document.clone();
    sealed_before["executionId"] = json!(rerun.id);
    sealed_before["resultHash"] = json!(rerun.result_hash);
    sealed_before["snapshotHash"] = json!(rerun.snapshot_hash);
    sealed_before["itemJudgments"] =
        serde_json::to_value(&missing_identification.item_judgments).expect("item judgments");
    let sealed_before_id = Uuid::new_v4();
    tamper(
        "INSERT INTO framing_reviews (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
         SELECT ?1, appraisal_id, ?2, subject_id, ?3, ?4, created_at FROM framing_reviews WHERE id = ?5",
        &[
            sealed_before_id.to_string(),
            rerun.id.to_string(),
            sealed_before.to_string(),
            aimob_core::sealed_read::seal(&sealed_before).expect("seal"),
            review.id.to_string(),
        ],
    );
    let listed = service.list_framing_reviews(updated.id).expect("list");
    let reread = listed
        .iter()
        .filter_map(SealedListItem::verified)
        .find(|act| act.id == sealed_before_id)
        .expect("listed and conferred");
    assert_eq!(reread.document["finalGrade"], "III");

    // 8. SQLite trigger forbids UPDATE on framing_reviews; DB tampering triggers Integrity error on read.
    {
        let conn = service.store().connection().expect("conn");
        let trigger_err = conn
            .execute(
                "UPDATE framing_reviews SET document_hash = 'tampered' WHERE id = ?1",
                [review.id.to_string()],
            )
            .unwrap_err();
        assert!(trigger_err.to_string().contains("immutable"));

        let bad_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        conn.execute(
            "INSERT INTO framing_reviews (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
             SELECT ?1, appraisal_id, execution_id, subject_id, document, ?2, created_at
             FROM framing_reviews WHERE id = ?3",
            [Uuid::new_v4().to_string(), bad_hash.to_string(), review.id.to_string()],
        )
        .expect("insert tampered row");
    }
    let listed = service.list_framing_reviews(updated.id).expect("a lista sobrevive");
    assert_eq!(listed.iter().filter(|item| item.verified().is_none()).count(), 1);
}

#[test]
fn decision_validates_decimal_precision_grade_iii_central_tendency_and_immutability() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(grade_iii_document(subject_id)).expect("create");
    let (updated, evidence_id) =
        attach_photo_and_update(&service, created.id, subject_id, created.document);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("save profile");

    let execution = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("run regression");
    let frozen = service.frozen_calculation(execution.id).expect("frozen");
    let basis = frozen.recognized.adoption_basis(&subject_id.to_string()).expect("basis");
    let central_estimate = format!("{:.8}", basis.point_estimate);

    let framing_input = valid_grade_iii_framing_input(&execution, subject_id, evidence_id);
    let review = service.record_framing_review(updated.id, framing_input).expect("record framing");

    // 1. Reject invalid decimal strings, <= 0, and > 8 decimal places.
    for bad_value in ["6.500,00", "0", "-10.50", "100.123456789", "abc"] {
        let res = service.record_decision(
            updated.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: bad_value.into(),
                justification: "Tentativa com valor inválido para conferência decimal.".into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: None,
                arbitration_insufficiency: None,
            },
        );
        assert!(matches!(res, Err(CoreError::Invalid(_))), "expected Invalid for {bad_value}");
    }

    // 2. Reject model-search and failed executions.
    let search_exec = service
        .run_method(updated.id, ExecutionMethod::ModelSearch, updated.revision)
        .expect("run search");
    assert!(matches!(
        service.record_decision(
            updated.id,
            DecisionInput {
                execution_id: search_exec.id,
                subject_id,
                value: central_estimate.clone(),
                justification: "Busca não produz valor adotável por avaliando.".into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: None,
                arbitration_insufficiency: None,
            },
        ),
        Err(CoreError::Invalid(_))
    ));

    // 3. Reject decision under Grade III review if value != central tendency estimate (9.2.1.1).
    let off_estimate = format!("{:.2}", basis.point_estimate + 50.0);
    let rule_9211 = service.record_decision(
        updated.id,
        DecisionInput {
            execution_id: execution.id,
            subject_id,
            value: off_estimate,
            justification: "Tentativa de desvio da tendência central em Grau III.".into(),
            professional_name: String::new(),
            professional_registration: String::new(),
            framing_review_id: Some(review.id),
            arbitration_insufficiency: None,
        },
    );
    assert!(matches!(rule_9211, Err(CoreError::Invalid(_))));

    // 4. Reject framing review bound to another execution, or tampered framing review in SQLite.
    let second_exec = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("second regression");
    let mismatched_review = service.record_decision(
        updated.id,
        DecisionInput {
            execution_id: second_exec.id,
            subject_id,
            value: central_estimate.clone(),
            justification: "Tentativa de vincular julgamento de outra execução.".into(),
            professional_name: String::new(),
            professional_registration: String::new(),
            framing_review_id: Some(review.id),
            arbitration_insufficiency: None,
        },
    );
    assert!(matches!(mismatched_review, Err(CoreError::Invalid(_))));

    let tampered_review_id = Uuid::new_v4();
    {
        let conn = service.store().connection().expect("conn");
        let bad_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        conn.execute(
            "INSERT INTO framing_reviews (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
             SELECT ?1, appraisal_id, execution_id, subject_id, document, ?2, created_at
             FROM framing_reviews WHERE id = ?3",
            [tampered_review_id.to_string(), bad_hash.to_string(), review.id.to_string()],
        )
        .expect("insert tampered review");
    }
    let tampered_review_res = service.record_decision(
        updated.id,
        DecisionInput {
            execution_id: execution.id,
            subject_id,
            value: central_estimate.clone(),
            justification: "Tentativa de vincular julgamento com selo adulterado.".into(),
            professional_name: String::new(),
            professional_registration: String::new(),
            framing_review_id: Some(tampered_review_id),
            arbitration_insufficiency: None,
        },
    );
    assert!(matches!(tampered_review_res, Err(CoreError::Integrity(_))));

    // 5. Accept exact Grade III central tendency estimate with local_profile fallback.
    let decision = service
        .record_decision(
            updated.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: central_estimate,
                justification:
                    "Adotada a estimativa de tendência central em atendimento integral ao item 9.2.1.1."
                        .into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
        .expect("record grade III decision");
    assert_eq!(decision.document["professionalName"], "Ana Mendes");
    assert_eq!(decision.document["professionalRegistration"], "CREA-DF 12345/D");
    assert_eq!(decision.document["framingReview"]["id"], review.id.to_string());

    // 6. Accept adoption from a factors execution without framing review.
    let (rev3, factors_exec) = update_with_golden_factors(&service, &updated, subject_id);
    // Framing review is only valid for regression executions, not factors.
    let mut factors_framing = valid_grade_iii_framing_input(&execution, subject_id, evidence_id);
    factors_framing.execution_id = factors_exec.id;
    factors_framing.result_hash = factors_exec.result_hash.clone().expect("factors hash");
    factors_framing.snapshot_hash = factors_exec.snapshot_hash.clone();
    assert!(matches!(
        service.record_framing_review(rev3.id, factors_framing),
        Err(CoreError::Invalid(_))
    ));

    // Failed execution cannot back a decision.
    let mut degenerate_doc = rev3.document.clone();
    for comparable in &mut degenerate_doc.sample {
        comparable.values.insert("unit_price".into(), 5000.0);
    }
    let rev4 = service
        .update_appraisal(
            rev3.id,
            rev3.revision,
            degenerate_doc,
            "Amostra degenerada para verificar recusa de decisão em execução com falha.",
        )
        .expect("update degenerate");
    let failed_exec = service
        .run_method(rev4.id, ExecutionMethod::Regression, rev4.revision)
        .expect("run failed regression");
    assert_eq!(failed_exec.status, ExecutionStatus::Failed);
    assert!(matches!(
        service.record_decision(
            rev4.id,
            DecisionInput {
                execution_id: failed_exec.id,
                subject_id,
                value: "5000.00".into(),
                justification: "Execução com falha não pode fundamentar adoção.".into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: None,
                arbitration_insufficiency: None,
            },
        ),
        Err(CoreError::Invalid(_))
    ));

    // Verify verify_review_binding explicitly rejects mismatched profile_hash.
    assert!(matches!(
        aimob_core::framing::verify_review_binding(
            &review,
            updated.id,
            execution.id,
            subject_id,
            execution.result_hash.as_deref().expect("result hash"),
            &execution.snapshot_hash,
            Some("different-profile-hash"),
        ),
        Err(CoreError::Invalid(_))
    ));

    let factors_basis =
        service.adoption_basis(rev3.id, factors_exec.id, subject_id).expect("factors basis");
    assert!(factors_basis.confidence_interval.is_some());
    assert!(factors_basis.prediction_interval.is_none());
    assert!(factors_basis.unavailable_reasons["prediction_interval"].contains("fatores"));
    assert!(service.adoption_basis(rev4.id, failed_exec.id, subject_id).is_err());

    let factors_decision = service
        .record_decision(
            rev3.id,
            DecisionInput {
                execution_id: factors_exec.id,
                subject_id,
                value: "4618.8000".into(),
                justification: "Adoção do valor unitário resultante do tratamento por fatores."
                    .into(),
                professional_name: "Marcos Oliveira".into(),
                professional_registration: "CREA-SP 506070/D".into(),
                framing_review_id: None,
                arbitration_insufficiency: None,
            },
        )
        .expect("record factors decision");
    assert_eq!(factors_decision.document["value"], "4618.8");

    let listed = service.list_decisions(rev3.id).expect("list decisions");
    assert_eq!(listed.len(), 2);

    // 7. SQLite trigger forbids UPDATE on decisions; a tampered row is listed as an incident.
    {
        let conn = service.store().connection().expect("conn");
        let trigger_err = conn
            .execute(
                "UPDATE decisions SET document_hash = 'tampered' WHERE id = ?1",
                [decision.id.to_string()],
            )
            .unwrap_err();
        assert!(trigger_err.to_string().contains("immutable"));

        let bad_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        conn.execute(
            "INSERT INTO decisions (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
             SELECT ?1, appraisal_id, execution_id, subject_id, document, ?2, created_at
             FROM decisions WHERE id = ?3",
            [Uuid::new_v4().to_string(), bad_hash.to_string(), decision.id.to_string()],
        )
        .expect("insert tampered decision row");
    }
    let listed = service.list_decisions(rev3.id).expect("a lista sobrevive");
    assert_eq!(listed.len(), 3);
    assert_eq!(listed.iter().filter(|item| item.verified().is_none()).count(), 1);
}

#[test]
fn adoption_basis_prefills_the_exact_text_the_grade_iii_guard_accepts() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(grade_iii_document(subject_id)).expect("create");
    let (updated, evidence_id) =
        attach_photo_and_update(&service, created.id, subject_id, created.document);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("save profile");
    let execution = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("run regression");

    let view = service.adoption_basis(updated.id, execution.id, subject_id).expect("basis");
    let (whole, fraction) = view.point_estimate.split_once('.').expect("canonical decimal");
    assert_eq!(fraction.len(), 8, "estimate in the guard's precision: {}", view.point_estimate);
    assert!(!whole.is_empty());
    assert!(view.confidence_interval.is_some());
    assert!(view.prediction_interval.is_some());
    assert_eq!(view.method, ExecutionMethod::Regression);
    let wire = serde_json::to_value(&view).expect("serialize");
    assert!(wire["admissibleValueInterval"].get("marketValue").is_some());
    assert!(wire["pointEstimate"].is_string());

    // Reading the basis never records an adoption.
    assert!(service.list_decisions(updated.id).expect("list").is_empty());
    assert!(service.adoption_basis(updated.id, execution.id, Uuid::new_v4()).is_err());
    assert!(service.adoption_basis(Uuid::new_v4(), execution.id, subject_id).is_err());

    let review = service
        .record_framing_review(
            updated.id,
            valid_grade_iii_framing_input(&execution, subject_id, evidence_id),
        )
        .expect("record framing");
    let adopt = |value: String| {
        service.record_decision(
            updated.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value,
                justification:
                    "Adotada a estimativa de tendência central pré-preenchida (9.2.1.1).".into(),
                professional_name: "Ana Mendes".into(),
                professional_registration: "CREA-DF 12345/D".into(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
    };
    let last = view.point_estimate.chars().last().and_then(|c| c.to_digit(10)).expect("digit");
    let altered =
        format!("{}{}", &view.point_estimate[..view.point_estimate.len() - 1], (last + 1) % 10);
    assert!(matches!(adopt(altered), Err(CoreError::Invalid(_))));
    adopt(view.point_estimate.clone()).expect("prefilled estimate adopted under Grade III");
}

#[test]
fn end_to_end_appraisal_to_verified_docx_report_and_tamper_detection() {
    let (dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(grade_iii_document(subject_id)).expect("create");
    let (updated, evidence_id) =
        attach_photo_and_update(&service, created.id, subject_id, created.document);
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("save profile");

    let execution = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("run regression");
    let frozen = service.frozen_calculation(execution.id).expect("frozen");
    let basis = frozen.recognized.adoption_basis(&subject_id.to_string()).expect("basis");
    let central_estimate = format!("{:.8}", basis.point_estimate);

    let framing_input = valid_grade_iii_framing_input(&execution, subject_id, evidence_id);
    let review = service.record_framing_review(updated.id, framing_input).expect("record framing");
    let decision = service
        .record_decision(
            updated.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: central_estimate,
                justification:
                    "Adotada a estimativa de tendência central em atendimento integral ao item 9.2.1.1."
                        .into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
        .expect("record decision");

    // 1. Pure assembly and DOCX rendering are byte-deterministic for fixed inputs.
    let verified =
        aimob_core::decisions::verify_decision_against_frozen(decision.clone(), updated.id, frozen)
            .expect("verified decision");
    let fixed_report_id = Uuid::new_v4();
    let (assembly_a, hash_a) =
        build_assembly_payload(&verified, fixed_report_id, "2026-11-21T14:00:00Z", Full)
            .expect("assembly a");
    let (assembly_b, hash_b) =
        build_assembly_payload(&verified, fixed_report_id, "2026-11-21T14:00:00Z", Full)
            .expect("assembly b");
    assert_eq!(hash_a, hash_b);
    let docx_a = render_and_validate_docx(&assembly_a).expect("docx a");
    let docx_b = render_and_validate_docx(&assembly_b).expect("docx b");
    assert_eq!(docx_a, docx_b);
    assert!(validate_docx_invariants(&docx_a).is_ok());

    // 1b. A modalidade integra a montagem, o título e o selo.
    assert_eq!(assembly_a["report_kind"], json!("full"));
    assert_eq!(assembly_a["assembly_version"], json!(10));

    // 1c. Rodapé técnico (#778): a versão do AIMOB que gera e a `engine_version` gravada na
    // execução que sustenta a decisão, não a do binário que monta, quando as duas diferem.
    assert_eq!(assembly_a["app_version"], json!(APP_VERSION));
    assert_eq!(assembly_a["engine_version"], json!(verified.frozen.execution.engine_version));
    let mut older_engine = verified.clone();
    older_engine.frozen.execution.engine_version = "aimob-engine:0.0.9".into();
    assert_ne!(older_engine.frozen.execution.engine_version, ENGINE_VERSION);
    let (older_assembly, _) =
        build_assembly_payload(&older_engine, fixed_report_id, "2026-11-21T14:00:00Z", Full)
            .expect("montagem sobre execução antiga");
    assert_eq!(older_assembly["engine_version"], json!("aimob-engine:0.0.9"));
    let older_xml =
        String::from_utf8_lossy(&render_and_validate_docx(&older_assembly).expect("docx"))
            .into_owned();
    assert!(older_xml.contains(&format!("Versão do AIMOB que gerou o laudo: {APP_VERSION}")));
    assert!(
        older_xml
            .contains("Versão do motor da execução que sustenta a decisão: aimob-engine:0.0.9")
    );
    let (simplified_assembly, simplified_hash) =
        build_assembly_payload(&verified, fixed_report_id, "2026-11-21T14:00:00Z", Simplified)
            .expect("montagem simplificada");
    assert_eq!(simplified_assembly["report_kind"], json!("simplified"));
    assert_ne!(simplified_hash, hash_a);

    // 2. Completo com item pendente e simplificado em Grau III: recusados, nada gravado.
    let readiness =
        service.report_readiness(updated.id, decision.id, Full).expect("lista do completo");
    assert!(!readiness.can_generate);
    let pending: Vec<_> = readiness
        .requirements
        .iter()
        .filter(|r| r.state == RequirementState::Pending)
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(pending, ["method_procedure", "calculation_memory", "result_reference_date"]);
    let method = readiness.requirements.iter().find(|r| r.id == "method_procedure").unwrap();
    assert_eq!(
        method.target.as_ref().and_then(|t| t.field.as_deref()),
        Some("methodJustification")
    );
    assert_eq!(
        method.references.iter().map(|r| r.clause.as_str()).collect::<Vec<_>>(),
        ["NBR 14653-1:2019, 9", "NBR 14653-2:2011, 10.1 g"]
    );
    let signature =
        readiness.requirements.iter().find(|r| r.id == "professional_signature").unwrap();
    assert_eq!(signature.state, RequirementState::Professional);
    assert!(
        readiness.profiles.iter().all(|p| p.validation_status == "pending_professional_review")
    );
    let refused = service.generate_report_docx(updated.id, decision.id, Full).unwrap_err();
    let CoreError::Invalid(message) = refused else { panic!("recusa: {refused:?}") };
    assert!(message.contains("Método, procedimento e justificativa da escolha: justificativa"));
    assert!(message.contains("Tratamento dos dados e memória de cálculo"));

    let simplified =
        service.report_readiness(updated.id, decision.id, Simplified).expect("lista simplificada");
    assert!(!simplified.can_generate);
    assert_eq!(simplified.refusals[0].clause, "NBR 14653-2:2011, 9.2.1.1 a");
    assert!(simplified.requirements.iter().all(|r| !matches!(
        r.id.as_str(),
        "market_data_table" | "variables" | "result_reference_date" | "professional_signature"
    )));
    let refused = service.generate_report_docx(updated.id, decision.id, Simplified).unwrap_err();
    assert!(refused.to_string().contains("Grau III"), "{refused}");
    assert!(service.list_reports(updated.id).expect("sem laudos").is_empty());
    let kept = service.list_decisions(updated.id).expect("decisões");
    let kept = kept[0].verified().expect("decisão conferida");
    assert_eq!(kept.document["framingReview"]["document"]["framing"]["final_grade"], "III");

    let xml_text = String::from_utf8_lossy(&docx_a);
    assert!(xml_text.contains("LAUDO DE AVALIAÇÃO COMPLETO"));
    let expected_adopted =
        format_decimal(decision.document["value"].as_str().expect("adopted value str"));
    assert!(xml_text.contains("Apartamento SQN 210 Asa Norte"));
    assert!(xml_text.contains("Vara Cível de Exemplo"));
    assert!(xml_text.contains("SQN 210 Bloco A Ap 302, Brasília/DF"));
    assert!(
        xml_text
            .contains("Mercado residencial com liquidez regular e demanda estável na Asa Norte.")
    );
    assert!(xml_text.contains(&expected_adopted));
    assert!(xml_text.contains("Grau final de fundamentação: III"));
    assert!(xml_text.contains(&decision.hash));
    assert!(xml_text.contains(execution.result_hash.as_deref().expect("result hash")));
    // Memória de suporte (#676): o mesmo conjunto congelado da execução, sem recálculo.
    let frozen_support = &execution.result.as_ref().unwrap()["projections"][0]["support"];
    assert_eq!(&assembly_a["support_memory"], frozen_support);
    let at = |needle: &str| xml_text.find(needle).unwrap_or_else(|| panic!("ausente: {needle}"));
    // Escrita ao fim da memória de cálculo (10.1 k), antes do resultado (10.1 l).
    let support_at = at("Suporte multivariado do avaliando (evidência complementar)");
    assert!(at("10.1 k)") < support_at && support_at < at("10.1 l)"));
    assert!(xml_text.contains(frozen_support["support_hash"].as_str().expect("support hash")));
    assert!(xml_text.contains("referência prática"));
    assert!(!xml_text.to_lowercase().contains("risco alto"));
    assert!(!xml_text.contains("Verificação pública"));

    // 2b. Laudo completo: seções de 10.1 g a m na ordem da cláusula, transcritas da execução.
    assert_sections_in_clause_order(&xml_text);
    let model = verified.frozen.recognized.model_memory(&subject_id.to_string()).expect("memória");
    let equation = model.equation.as_ref().expect("equação na escala do valor");
    assert!(xml_text.contains(&xml_escaped(&equation.dependent_scale)));
    for row in &model.coefficients {
        assert!(xml_text.contains(&fixed(row.estimate, 6)), "coeficiente {}", row.name);
    }
    assert!(xml_text.contains(&fixed(model.r_squared, 4)));
    let elasticity = match model.elasticities.as_ref().expect("elasticidades")["area"] {
        PointValue::Value(value) => value,
        PointValue::Unavailable(_) => panic!("elasticidade de área disponível"),
    };
    assert!(xml_text.contains(&fixed(elasticity, 4)));
    assert!(xml_text.contains("Manifestação registrada no enquadramento: Requisito adicional model_market_coherence_and_elasticities"));
    assert!(xml_text.contains(
        "Manifestação de coerência por variável: não registrada para esta execução (pendência)."
    ));
    let view = aimob_core::adoption::view(&verified.frozen, subject_id).expect("adoção");
    let estimate = shown(&view.point_estimate);
    assert!(xml_text.contains(&format!("<w:t xml:space=\"preserve\">{estimate}</w:t>")));
    let ci = view.confidence_interval.as_ref().expect("IC");
    assert!(xml_text.contains(&format!("{} a {}", shown(&ci.low), shown(&ci.high))));
    assert!(
        xml_text
            .contains("Justificativa do valor adotado: Adotada a estimativa de tendência central")
    );
    let adopted_scale = decision.document["value"]
        .as_str()
        .and_then(|v| v.parse::<Decimal>().ok())
        .expect("valor adotado")
        .scale();
    assert!(xml_text.contains(&format!(
        "Regra de arredondamento: o valor adotado é o registrado pelo profissional, com {adopted_scale} casa(s)"
    )));
    assert!(xml_text.contains("Categoria de Y (unitário ou total) não declarada (pendência)"));
    assert!(xml_text.contains(
        "Justificativa da escolha do método e do procedimento: não registrada (pendência)."
    ));
    assert!(xml_text.contains("Local de elaboração: Brasília."));
    assert!(xml_text.contains("Data de elaboração: 2026-11-21."));
    assert!(xml_text.contains("Memória do estimando (contrato de retransformação"));
    assert!(xml_text.contains("Requisitos de revisão da inferência (urban-inference-review 1.1.0"));
    assert!(xml_text.contains("Desfecho do ato profissional: aceito."));
    assert!(xml_text.contains("E-12"));
    assert!(xml_text.contains("word/media/grafico1.png"));
    assert!(xml_text.contains("Gráfico de aderência: preços observados na abscissa"));
    assert_eq!(assembly_a["named_projections"][0]["estimate"], json!(estimate));

    // 3. Simplificado gerado para decisão sem Grau III (fatores, sem enquadramento): pendências
    // não bloqueiam; o documento traz só as seções de 10.2 e declara a modalidade.
    let (rev3, factors_exec) = update_with_golden_factors(&service, &updated, subject_id);

    let factors_decision = service
        .record_decision(
            rev3.id,
            DecisionInput {
                execution_id: factors_exec.id,
                subject_id,
                value: "4618.80".into(),
                justification: "Adoção direta do valor unitário obtido por fatores.".into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: None,
                arbitration_insufficiency: None,
            },
        )
        .expect("factors decision");
    let factors_readiness = service
        .report_readiness(rev3.id, factors_decision.id, Simplified)
        .expect("lista dos fatores");
    let specification =
        factors_readiness.requirements.iter().find(|r| r.id == "specification").unwrap();
    assert_eq!(specification.state, RequirementState::Pending);
    assert!(factors_readiness.can_generate);
    let report = service
        .generate_report_docx(rev3.id, factors_decision.id, Simplified)
        .expect("factors docx");
    assert_eq!(report.status, "ready");
    assert_eq!(report.assembly_hash.len(), 64);
    assert_eq!(report.decision_id, factors_decision.id);
    assert_eq!(report.execution_id, factors_exec.id);
    let artifact = report.artifact.as_ref().expect("report artifact");
    assert_eq!(artifact.media_type, DOCX_MEDIA_TYPE);
    assert!(artifact.path.starts_with("sha256/"));
    assert!(artifact.path.ends_with(".docx"));
    let simplified_seal = Some(ReportSeal { assembly_version: 10, modality: Some(Simplified) });
    assert_eq!(report.seal, simplified_seal);

    let listed = service.list_reports(rev3.id).expect("list reports");
    assert_eq!(listed.len(), 1);
    let listed = listed[0].verified().expect("laudo conferido");
    assert_eq!(listed.id, report.id);
    assert_eq!(listed.seal, simplified_seal);
    let fetched = service.get_report(report.id).expect("get report");
    assert_eq!(fetched.assembly_hash, report.assembly_hash);

    let (read_report, factors_bytes) =
        service.read_report_docx(report.id).expect("read verified docx");
    assert_eq!(read_report.id, report.id);
    assert_eq!(factors_bytes.len(), artifact.size_bytes);
    assert_eq!(sha256_hex(&factors_bytes), artifact.sha256);
    let factors_xml = String::from_utf8_lossy(&factors_bytes);
    assert!(factors_xml.contains("LAUDO DE AVALIAÇÃO SIMPLIFICADO"));
    assert!(factors_xml.contains("Modalidade do laudo (NBR 14653-2:2011, 10.2)"));
    assert!(factors_xml.contains(
        "apresenta de forma resumida as alíneas a, b, c, d, e, f, g, h, k de NBR 14653-2:2011, 10.1"
    ));
    assert!(factors_xml.contains("enquadramento profissional não registrado"));
    assert!(factors_xml.contains("4.618,80"));
    for (title, present) in
        CLAUSE_SECTIONS.iter().zip([true, true, false, false, true, false, true])
    {
        assert_eq!(factors_xml.contains(title), present, "{title}");
    }
    assert!(factors_xml.contains(
        "Memória do modelo de regressão: não disponível: a execução é tratamento por fatores"
    ));
    assert!(!factors_xml.contains("word/media/"));
    assert!(factors_xml.contains(&format!("Versão do AIMOB que gerou o laudo: {APP_VERSION}")));
    assert!(factors_xml.contains(&format!(
        "Versão do motor da execução que sustenta a decisão: {}",
        factors_exec.engine_version
    )));

    // 3a. O selo das montagens 10 a 7 confere com a versão do AIMOB gravada na geração, não com a do
    // binário que verifica: um laudo gerado pela 0.0.1 continua verificando, e o mesmo selo sem a
    // versão gravada não confere. Fora de fatores e sem pendência da retransformação, as quatro
    // diferem só pelo número.
    let copy = SealedCopy {
        from: report.id,
        appraisal: updated.id,
        decision: decision.id,
        execution: execution.id,
    };
    for version in [10, 9, 8, 7] {
        for recorded in [Some("0.0.1"), None] {
            let older_id = Uuid::new_v4();
            let (mut assembly, _) =
                build_assembly_payload(&verified, older_id, &report.created_at, Full).expect("v8");
            assembly["app_version"] = json!("0.0.1");
            assembly["assembly_version"] = json!(version);
            let older_hash = aimob_engine::canonical::canonical_hash(&assembly).expect("hash");
            copy.insert(&service, older_id, &older_hash, recorded);
            let found = service.get_report(older_id);
            if recorded.is_some() {
                let seal = found.expect("laudo da 0.0.1 verificado").seal;
                assert_eq!(
                    seal,
                    Some(ReportSeal { assembly_version: version, modality: Some(Full) })
                );
            } else {
                assert!(matches!(found, Err(CoreError::Integrity(_))), "{found:?}");
            }
        }
    }

    // 3b. Laudos selados pelas montagens 1 a 6 continuam verificados pelo hash original. A 6 não
    // trazia as versões; a 5 não trazia as anotações do suporte; a 4, completa, não trazia o
    // estimando nem os requisitos de revisão; a 3, sem modalidade, já trazia o suporte
    // multivariado na memória de cálculo (10.1 k); a 2 não.
    for version in [1, 2, 3, 4, 5, 6] {
        let legacy_id = Uuid::new_v4();
        let (current, _) =
            build_assembly_payload(&verified, legacy_id, &report.created_at, Full).expect("v7");
        let support_blocks = current["full_report"]["sections"]
            .as_array()
            .expect("seções")
            .iter()
            .filter(|s| {
                s["blocks"].as_array().expect("blocos").iter().any(|b| b["kind"] == "support")
            })
            .map(|s| s["title"].as_str().expect("título").to_owned())
            .collect::<Vec<_>>();
        assert_eq!(support_blocks, vec![aimob_core::report_content::MEMORY_SECTION_TITLE]);
        let v6 = v6_assembly_from(current);
        let v5 = v5_assembly_from(v6.clone());
        let v4 = v4_assembly_from(v5.clone());
        let v3 = v3_assembly_from(v4.clone());
        let assembly = match version {
            6 => v6,
            5 => v5,
            4 => v4,
            3 => v3,
            2 => v2_assembly_from(v3),
            _ => legacy_assembly_from(v2_assembly_from(v3), &decision.document["value"]),
        };
        let legacy_hash = aimob_engine::canonical::canonical_hash(&assembly).expect("hash");
        copy.insert(&service, legacy_id, &legacy_hash, None);
        let legacy = service.get_report(legacy_id).expect("laudo anterior verificado");
        let modality = (version >= 4).then_some(Full);
        assert_eq!(legacy.seal, Some(ReportSeal { assembly_version: version, modality }));
    }

    // 4. Tampering the DOCX file on disk causes read_report_docx to fail with Integrity.
    let docx_path = dir.path().join("blobs").join(&artifact.path);
    std::fs::write(&docx_path, b"corrupted-docx-bytes").expect("tamper docx file");
    assert!(matches!(service.read_report_docx(report.id), Err(CoreError::Integrity(_))));

    // 5. SQLite trigger forbids UPDATE on ready reports; tampered assembly_hash and tampered decision fail with Integrity.
    let tampered_report_id = Uuid::new_v4();
    let tampered_decision_id = Uuid::new_v4();
    {
        let conn = service.store().connection().expect("conn");
        let trigger_err = conn
            .execute(
                "UPDATE reports SET assembly_hash = 'tampered' WHERE id = ?1",
                [report.id.to_string()],
            )
            .unwrap_err();
        assert!(trigger_err.to_string().contains("immutable"));

        let bad_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        // Tampered report pointing to intact factors DOCX artifact must fail seal verification on read.
        conn.execute(
            "INSERT INTO reports (id, appraisal_id, decision_id, execution_id, assembly_hash, status, artifact, error, created_at)
             SELECT ?1, appraisal_id, decision_id, execution_id, ?2, status, artifact, error, created_at
             FROM reports WHERE id = ?3",
            [tampered_report_id.to_string(), bad_hash.to_string(), report.id.to_string()],
        )
        .expect("insert tampered report");

        conn.execute(
            "INSERT INTO decisions (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
             SELECT ?1, appraisal_id, execution_id, subject_id, document, ?2, created_at
             FROM decisions WHERE id = ?3",
            [tampered_decision_id.to_string(), bad_hash.to_string(), decision.id.to_string()],
        )
        .expect("insert tampered decision");
    }
    assert!(matches!(service.get_report(tampered_report_id), Err(CoreError::Integrity(_))));
    assert!(matches!(service.read_report_docx(tampered_report_id), Err(CoreError::Integrity(_))));
    assert!(matches!(
        service.generate_report_docx(updated.id, tampered_decision_id, Full),
        Err(CoreError::Integrity(_))
    ));

    // 6. The list survives (#132): a report divergent by its seal, by its decision or by an
    // unreadable artifact is an incident with the identity and the reason, and the others stay.
    let verified_ids = |reports: &[SealedListItem<Report>]| -> Vec<Uuid> {
        reports.iter().filter_map(|item| item.verified()).map(|report| report.id).collect()
    };
    let sound = verified_ids(&service.list_reports(updated.id).expect("a lista sobrevive"));
    assert!(sound.len() > 1, "os laudos íntegros continuam disponíveis: {sound:?}");
    let by_seal = Uuid::new_v4();
    copy.insert(&service, by_seal, &"0".repeat(64), None);
    let by_decision = Uuid::new_v4();
    let on_tampered = SealedCopy { decision: tampered_decision_id, ..copy };
    on_tampered.insert(&service, by_decision, &report.assembly_hash, None);
    // The decision is intact, but its row now points to the execution of another calculation.
    let unbound_decision = Uuid::new_v4();
    let by_unbound_decision = Uuid::new_v4();
    let unreadable = Uuid::new_v4();
    {
        let conn = service.store().connection().expect("conn");
        conn.execute(
            "INSERT INTO decisions (id, appraisal_id, execution_id, subject_id, document, document_hash, created_at)
             SELECT ?1, appraisal_id, ?2, subject_id, document, document_hash, created_at
             FROM decisions WHERE id = ?3",
            [unbound_decision.to_string(), factors_exec.id.to_string(), decision.id.to_string()],
        )
        .expect("insert unbound decision");
        // The seal confers; only the artifact is not JSON.
        conn.execute(
            "INSERT INTO reports (id, appraisal_id, decision_id, execution_id, assembly_hash, status, artifact, error, created_at, app_version)
             VALUES (?1, ?2, ?3, ?4, ?5, 'ready', '{', NULL, ?6, '0.0.1')",
            [
                unreadable.to_string(),
                updated.id.to_string(),
                decision.id.to_string(),
                execution.id.to_string(),
                {
                    let (mut assembly, _) =
                        build_assembly_payload(&verified, unreadable, &report.created_at, Full)
                            .expect("montagem");
                    assembly["app_version"] = json!("0.0.1");
                    aimob_engine::canonical::canonical_hash(&assembly).expect("hash")
                },
                report.created_at.clone(),
            ],
        )
        .expect("insert report with unreadable artifact");
    }
    let on_unbound = SealedCopy { decision: unbound_decision, ..on_tampered };
    on_unbound.insert(&service, by_unbound_decision, &report.assembly_hash, None);
    // A row written outside the application may ignore the foreign keys.
    let by_missing_decision = Uuid::new_v4();
    let foreign_keys = |state: &str| {
        let conn = service.store().connection().expect("conn");
        conn.execute_batch(&format!("PRAGMA foreign_keys = {state}")).expect("pragma");
    };
    foreign_keys("OFF");
    let on_missing = SealedCopy { decision: Uuid::new_v4(), ..on_unbound };
    on_missing.insert(&service, by_missing_decision, &report.assembly_hash, None);
    foreign_keys("ON");

    let listed = service.list_reports(updated.id).expect("a lista sobrevive");
    assert_eq!(verified_ids(&listed), sound);
    for (id, reason) in [
        (by_seal, "Integridade da montagem do laudo divergente do selo registrado."),
        (by_decision, "Integridade de decisão profissional divergente do selo registrado."),
        (
            by_unbound_decision,
            "A decisão do laudo não confere com o registro. \
             Decisão não corresponde à execução e ao avaliando registrados.",
        ),
        (
            by_missing_decision,
            "A decisão do laudo não confere com o registro. Decisão profissional não encontrada.",
        ),
        (unreadable, "Laudo pronto sem artefato DOCX legível no registro."),
    ] {
        let incident = json!({"kind": "integrityIncident", "id": id, "reason": reason});
        let wire = serde_json::to_value(&listed).expect("wire");
        assert!(wire.as_array().expect("lista").contains(&incident), "{reason}");
        assert!(matches!(service.get_report(id), Err(CoreError::Integrity(_))));
    }
}

const CLAUSE_SECTIONS: [&str; 7] = [
    "Método e procedimento (NBR 14653-2:2011, 10.1 g)",
    "Especificação da avaliação (NBR 14653-2:2011, 10.1 h)",
    "Planilha dos dados utilizados (NBR 14653-2:2011, 10.1 i)",
    "Variáveis, critérios e escalas (NBR 14653-2:2011, 10.1 j)",
    "Tratamento dos dados e memória de cálculo (NBR 14653-2:2011, 10.1 k)",
    "Resultado e data de referência (NBR 14653-2:2011, 10.1 l)",
    "Local, data e responsável técnico (NBR 14653-2:2011, 10.1 m)",
];

fn assert_sections_in_clause_order(xml: &str) {
    let positions: Vec<usize> = CLAUSE_SECTIONS
        .iter()
        .map(|title| xml.find(title).unwrap_or_else(|| panic!("seção ausente: {title}")))
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "ordem de 10.1: {positions:?}");
}

fn xml_escaped(text: &str) -> String {
    aimob_engine::report::docx::escape_xml(text)
}

/// Estimativa do motor como o laudo a exibe: duas casas, meio para longe do zero.
fn shown(canonical: &str) -> String {
    let value: Decimal = canonical.parse().expect("decimal");
    let rounded = value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    grouped(&format!("{rounded:.2}"))
}

/// Laudo gravado direto na tabela, copiando status e artefato de um laudo gerado, para simular o
/// que uma montagem anterior (ou outra versão do AIMOB) selou.
struct SealedCopy {
    from: Uuid,
    appraisal: Uuid,
    decision: Uuid,
    execution: Uuid,
}

impl SealedCopy {
    fn insert(
        &self,
        service: &AppraisalService<SqliteStore, LocalFsBlobStore>,
        id: Uuid,
        assembly_hash: &str,
        app_version: Option<&str>,
    ) {
        service
            .store()
            .connection()
            .expect("conn")
            .execute(
                "INSERT INTO reports (id, appraisal_id, decision_id, execution_id, assembly_hash,
                     status, artifact, error, created_at, app_version)
                 SELECT ?1, ?2, ?3, ?4, ?5, status, artifact, error, created_at, ?6
                 FROM reports WHERE id = ?7",
                rusqlite::params![
                    id.to_string(),
                    self.appraisal.to_string(),
                    self.decision.to_string(),
                    self.execution.to_string(),
                    assembly_hash,
                    app_version,
                    self.from.to_string(),
                ],
            )
            .expect("insert sealed report");
    }
}

/// Montagem 6 a partir da atual (10, igual à 7 fora de fatores e sem pendência): sem o rodapé técnico de versões.
fn v6_assembly_from(current: serde_json::Value) -> serde_json::Value {
    let mut v6 = current;
    let fields = v6.as_object_mut().expect("objeto");
    fields.remove("app_version");
    fields.remove("engine_version");
    v6["assembly_version"] = json!(6);
    v6
}

/// Montagem 5 a partir da 6: sem as anotações profissionais do suporte.
fn v5_assembly_from(current: serde_json::Value) -> serde_json::Value {
    let mut v5 = current;
    v5.as_object_mut().expect("objeto").remove("support_notes");
    v5["assembly_version"] = json!(5);
    v5
}

/// Montagem 4 a partir da 5: a memória de cálculo sem o estimando e os requisitos de revisão.
fn v4_assembly_from(current: serde_json::Value) -> serde_json::Value {
    let mut v4 = current;
    v4["assembly_version"] = json!(4);
    let memory = v4["full_report"]["sections"]
        .as_array_mut()
        .and_then(|sections| {
            sections
                .iter_mut()
                .find(|s| s["title"] == aimob_core::report_content::MEMORY_SECTION_TITLE)
        })
        .and_then(|section| section["blocks"].as_array_mut())
        .expect("memória de cálculo");
    let first = memory
        .iter()
        .position(|b| b["text"].as_str().is_some_and(|t| t.starts_with("Memória do estimando")))
        .expect("blocos da montagem 5");
    memory.truncate(first);
    v4
}

/// Reconstrói, a partir da montagem 4 completa, a montagem 3 (sem modalidade nem alínea).
fn v3_assembly_from(current: serde_json::Value) -> serde_json::Value {
    let mut v3 = current;
    v3.as_object_mut().expect("objeto").remove("report_kind");
    v3["assembly_version"] = json!(3);
    for section in v3["full_report"]["sections"].as_array_mut().expect("seções") {
        section.as_object_mut().expect("seção").remove("item");
    }
    v3
}

/// Montagem 2 (laudo completo, sem a memória do suporte) a partir da 3.
fn v2_assembly_from(v3: serde_json::Value) -> serde_json::Value {
    let mut v2 = v3;
    v2.as_object_mut().expect("objeto").remove("support_memory");
    v2["assembly_version"] = json!(2);
    for section in v2["full_report"]["sections"].as_array_mut().expect("seções") {
        section["blocks"].as_array_mut().expect("blocos").retain(|b| b["kind"] != "support");
    }
    v2
}

/// Reconstrói, a partir da montagem 2, a montagem 1 com que os laudos anteriores foram selados.
fn legacy_assembly_from(
    current: serde_json::Value,
    value: &serde_json::Value,
) -> serde_json::Value {
    let mut legacy = current;
    let fields = legacy.as_object_mut().expect("objeto");
    for key in ["assembly_version", "full_report", "named_projections", "support_memory"] {
        fields.remove(key);
    }
    fields.insert("unit_value".into(), value.clone());
    fields.insert("total_value".into(), value.clone());
    fields.insert("method".into(), json!("Método Comparativo Direto de Dados de Mercado"));
    legacy
}

#[test]
fn laudo_completo_e_aceito_quando_nenhum_requisito_esta_pendente() {
    let (_dir, service) = new_service();
    service
        .save_local_profile(LocalProfileInput {
            evaluator_name: "Ana Mendes".into(),
            professional_registration: "CREA-DF 12345/D".into(),
            office_name: "Mendes Engenharia".into(),
            city: "Brasília".into(),
        })
        .expect("perfil local");
    let subject_id = Uuid::new_v4();
    let mut document = grade_iii_document(subject_id);
    document.method_justification =
        "Mercado com dados homogêneos suficientes para inferência estatística.".into();
    document.dependent_category = Some("unit".into());
    document.base_variable = Some("area".into());
    let created = service.create_appraisal(document).expect("create");
    let (updated, evidence_id) =
        attach_photo_and_update(&service, created.id, subject_id, created.document);
    let first = service
        .run_method(updated.id, ExecutionMethod::Regression, updated.revision)
        .expect("regressão");
    let mut document = updated.document.clone();
    document.model_coherence = vec![aimob_core::model_behavior::CoherenceVerdict {
        variable: "area".into(),
        verdict: aimob_core::model_behavior::CoherenceVerdictKind::Coherent,
        justification: "Sinal e elasticidade da área coerentes com o mercado da Asa Norte.".into(),
        execution_id: first.id,
        result_hash: first.result_hash.clone().expect("selo"),
    }];
    // #752: a anotação do suporte gera a revisão seguinte e só entra no laudo da execução sobre ela.
    let support_hash = aimob_core::support::subject_support(&first, subject_id)
        .and_then(|support| support["support_hash"].as_str())
        .expect("suporte publicado")
        .to_owned();
    let annotation = "Avaliando no interior do envoltório; vizinhos da mesma quadra.";
    document.support_notes = vec![aimob_core::support::SupportNote {
        subject_id,
        block: aimob_core::support::SupportBlock::Hull,
        note: annotation.into(),
        execution_id: first.id,
        result_hash: first.result_hash.clone().expect("selo"),
        support_hash,
    }];
    let coherent = service
        .update_appraisal(updated.id, updated.revision, document, "Coerência do modelo registrada.")
        .expect("coerência");
    let execution = service
        .run_method(coherent.id, ExecutionMethod::Regression, coherent.revision)
        .expect("regressão final");
    assert_eq!(execution.result_hash, first.result_hash, "a anotação não muda o resultado");
    let frozen = service.frozen_calculation(execution.id).expect("frozen");
    let basis = frozen.recognized.adoption_basis(&subject_id.to_string()).expect("base");
    let review = service
        .record_framing_review(
            coherent.id,
            valid_grade_iii_framing_input(&execution, subject_id, evidence_id),
        )
        .expect("enquadramento");
    let decision = service
        .record_decision(
            coherent.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: format!("{:.8}", basis.point_estimate),
                justification: "Adotada a estimativa de tendência central, conforme 9.2.1.1."
                    .into(),
                professional_name: String::new(),
                professional_registration: String::new(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
        .expect("decisão");

    let readiness = service.report_readiness(coherent.id, decision.id, Full).expect("lista");
    let pending: Vec<_> = readiness
        .requirements
        .iter()
        .filter(|r| r.state == RequirementState::Pending)
        .map(|r| (r.id.as_str(), r.reason.as_str()))
        .collect();
    assert!(pending.is_empty(), "{pending:?}");
    assert!(readiness.can_generate && readiness.refusals.is_empty());

    let report = service.generate_report_docx(coherent.id, decision.id, Full).expect("completo");
    assert_eq!(report.seal, Some(ReportSeal { assembly_version: 10, modality: Some(Full) }));
    let (_, bytes) = service.read_report_docx(report.id).expect("ler laudo");
    let xml = String::from_utf8_lossy(&bytes);
    assert!(xml.contains("LAUDO DE AVALIAÇÃO COMPLETO"));
    assert!(!xml.contains("Modalidade do laudo"));
    assert_sections_in_clause_order(&xml);
    assert!(!xml.contains("(pendência)"));
    let memory = xml.find("Suporte multivariado do avaliando").expect("memória do suporte");
    let note = xml
        .find(&format!(
            "Envoltório conjunto (anotação registrada sobre a execução {}): {annotation}",
            first.id
        ))
        .expect("anotação do suporte no laudo");
    assert!(memory < note);
}

fn unit_document_with_scale(subject_id: Uuid) -> Document {
    let mut doc = serde_json::to_value(grade_iii_document(subject_id)).expect("json");
    doc["dependentCategory"] = json!("unit");
    doc["baseVariable"] = json!("area");
    doc["methodJustification"] =
        json!("Mercado com dados suficientes e homogêneos para inferência estatística.");
    doc["variables"].as_array_mut().expect("variáveis").push(json!({
        "key": "padrao", "label": "Padrão construtivo", "unit": "",
        "representation": "allocated_code",
        "scale": {
            "description": "Padrão do acabamento",
            "criteria": "Enquadramento pela tabela de acabamentos do cadastro",
            "source": "Vistoria",
            "codes": [
                {"value": 1.0, "meaning": "Baixo"},
                {"value": 2.0, "meaning": "Normal"},
                {"value": 3.0, "meaning": "Alto"}
            ]
        }
    }));
    for (index, element) in doc["sample"].as_array_mut().expect("amostra").iter_mut().enumerate() {
        element["values"]["padrao"] = json!((index % 3 + 1) as f64);
    }
    doc["sample"][0]["excluded"] = json!(true);
    doc["sample"][0]["justification"] =
        json!("Elemento atípico: oferta com área divergente da matrícula.");
    doc["subjects"][0]["values"]["padrao"] = json!(2.0);
    doc["independentVariables"] = json!(["area", "padrao"]);
    doc["transformations"] = json!({"area": "identity", "padrao": "identity"});
    serde_json::from_value(doc).expect("documento com Y unitário")
}

#[test]
fn laudo_completo_deriva_total_pela_variavel_base_e_declara_ausencias() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let created = service.create_appraisal(unit_document_with_scale(subject_id)).expect("create");
    let execution = service
        .run_method(created.id, ExecutionMethod::Regression, created.revision)
        .expect("regressão");
    let frozen = service.frozen_calculation(execution.id).expect("frozen");
    let view = aimob_core::adoption::view(&frozen, subject_id).expect("adoção");
    let review = accepted_review_without_grade(&service, created.id, &execution, subject_id);
    let decision = service
        .record_decision(
            created.id,
            DecisionInput {
                execution_id: execution.id,
                subject_id,
                value: view.point_estimate.clone(),
                justification: "Adotada a estimativa central, coerente com o mercado da quadra."
                    .into(),
                professional_name: "Carla Souza".into(),
                professional_registration: "CREA-DF 54321/D".into(),
                framing_review_id: Some(review.id),
                arbitration_insufficiency: None,
            },
        )
        .expect("decisão");
    // Sem enquadramento o completo é recusado; o conteúdo é conferido na montagem pura.
    assert!(service.generate_report_docx(created.id, decision.id, Full).is_err());
    let verified =
        aimob_core::decisions::verify_decision_against_frozen(decision.clone(), created.id, frozen)
            .expect("decisão verificada");
    let (assembly, _) =
        build_assembly_payload(&verified, Uuid::new_v4(), "2026-11-21T14:00:00Z", Full)
            .expect("montagem");
    let bytes = render_and_validate_docx(&assembly).expect("laudo");
    let xml = String::from_utf8_lossy(&bytes);

    assert_sections_in_clause_order(&xml);
    assert!(xml.contains(
        "Justificativa da escolha do método e do procedimento: Mercado com dados suficientes"
    ));
    assert!(xml.contains("11 ativos e 1 excluídos"));
    assert!(xml.contains("Elemento atípico: oferta com área divergente da matrícula."));
    assert!(xml.contains("excluído"));
    assert!(xml.contains("Escala: Padrão do acabamento. Critério de enquadramento: Enquadramento pela tabela de acabamentos do cadastro. Fonte: Vistoria."));
    assert!(xml.contains(">Alto<") && xml.contains(">Normal<"));
    assert!(xml.contains("transformação: sem transformação (x)"));

    let adopted: Decimal =
        decision.document["value"].as_str().expect("valor").parse().expect("adotado");
    let precision = (adopted.scale() as usize).max(2);
    let total = (adopted * Decimal::new(875, 1))
        .round_dp_with_strategy(adopted.scale(), RoundingStrategy::MidpointAwayFromZero);
    assert!(xml.contains(&format!(
        "Valor unitário: {} R$/m²",
        grouped(&format!("{adopted:.precision$}"))
    )));
    assert!(xml.contains(&format!(
        "Valor total: {} R$ = valor unitário × Área privativa (87,5 m²)",
        grouped(&format!("{total:.precision$}"))
    )));
    assert!(
        xml.contains("Local de elaboração: cidade não registrada no perfil local (pendência).")
    );
    assert!(
        xml.contains("Responsável técnico: Carla Souza, registro profissional CREA-DF 54321/D.")
    );
}
