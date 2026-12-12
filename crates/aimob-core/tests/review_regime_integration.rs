//! I4 offline-first, end to end: a log-Y regression with the declared lognormal mean goes from
//! the SQLite document to the frozen review requirements, the professional act by relevance and
//! the adoption decision. Review never qualifies a family: the candidate lognormal region stays
//! complementary, CI and PI stay distinct, and no asymmetric arbitration is offered.
use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{
    AppraisalService, AttachEvidenceInput, CoreError, DecisionInput, FramingReview,
    LocalFsBlobStore, LocalProfileInput, SqliteStore,
    domain::Document,
    framing::{DiagnosticReview, ItemJudgment, ReviewInput, Statement, TransformedEstimand},
};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nmock-photo-evidence";

type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

struct Case {
    _dir: tempfile::TempDir,
    service: Service,
    appraisal: aimob_core::Appraisal,
    subject_id: Uuid,
    evidence_id: Uuid,
    execution: aimob_core::Execution,
    result: Value,
}

fn lognormal() -> Value {
    json!({"method": "lognormal_mean", "assumptions": {
        "normalErrorJustification": "Resíduos em log examinados no gráfico de probabilidade normal.",
        "constantVarianceJustification": "Resíduos em log sem tendência contra os valores ajustados."}})
}

/// `factor` é o fator multiplicativo do erro de cada elemento, pela posição na amostra.
fn document(subject_id: Uuid, retransformation: Value, factor: fn(usize) -> f64) -> Document {
    let sample: Vec<_> = (0..12)
        .map(|i| {
            let area = 60.0 + (i as f64) * 5.0;
            let factor = factor(i);
            json!({
                "id": format!("E-{}", i + 1), "values": {"area": area,
                    "unit_price": 3000.0 * (0.012 * area).exp() * factor},
                "excluded": false, "justification": "", "source": format!("Imobiliária {}", i + 1),
                "collectedAt": "2026-11-15", "dataNature": "offer"
            })
        })
        .collect();
    serde_json::from_value(json!({
        "title": "Média lognormal ponta a ponta", "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano", "baseDate": "2026-12-10",
        "dependent": {"key":"unit_price","label":"Valor unitário","unit":"R$/m²","representation":"quantitative"},
        "variables": [{"key":"area","label":"Área privativa","unit":"m²","representation":"quantitative"}],
        "subjects": [{"id": subject_id, "designation": "Apartamento 302", "values": {"area": 87.5}}],
        "sample": sample, "independentVariables": ["area"], "transformations": {"area": "identity"},
        "dependentTransformation": "log", "confidenceLevel": 0.8, "factors": null,
        "retransformation": retransformation,
        "marketDiagnosis": {"text": "Mercado residencial com liquidez regular.", "subjectIds": [subject_id]}
    }))
    .expect("document fixture")
}

fn case() -> Case {
    case_with(lognormal(), |i| if i % 2 == 0 { 1.02 } else { 0.98 })
}

/// Serial scope the engine admits over the twelve elements of the case.
fn serial_scope() -> Value {
    let positions: serde_json::Map<String, Value> =
        (1..=12).map(|i| (format!("E-{i}"), json!(i))).collect();
    json!({"selection": {"kind": "pre_specified",
            "justification": "Modelo definido antes de examinar a amostra.",
            "sourceReference": "Plano de avaliação registrado antes da coleta."},
        "serial": {"sequence": "Ofertas mensais", "orderingKey": "mês", "positions": positions,
            "containsLaggedDependent": false, "assumptions": {
                "normalErrorJustification": "Resíduos examinados no gráfico de probabilidade normal.",
                "constantVarianceJustification": "Resíduos sem tendência contra os ajustados.",
                "independentErrorJustification": "Coletas mensais de fontes distintas."}}})
}

/// The same case with that scope declared: the result carries the qualified BG LM(1).
fn serial_case() -> Case {
    let subject_id = Uuid::new_v4();
    let mut document = document(subject_id, lognormal(), |i| if i % 2 == 0 { 1.02 } else { 0.98 });
    document.inference_scope = Some(serde_json::from_value(serial_scope()).expect("scope"));
    case_from(subject_id, document)
}

fn case_with(retransformation: Value, factor: fn(usize) -> f64) -> Case {
    let subject_id = Uuid::new_v4();
    case_from(subject_id, document(subject_id, retransformation, factor))
}

fn case_from(subject_id: Uuid, document: Document) -> Case {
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
    let created = service.create_appraisal(document).expect("create");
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
    assert_eq!(execution.status, ExecutionStatus::Completed, "{:?}", execution.error);
    let result = execution.result.clone().expect("result");
    Case { _dir: dir, service, appraisal, subject_id, evidence_id: evidence.id, execution, result }
}

fn statement(evidence_id: Uuid, text: &str, reference: &str) -> Statement {
    Statement {
        justification: text.into(),
        references: vec![reference.into()],
        evidence_ids: vec![evidence_id],
    }
}

fn review(case: &Case, conclusion: &str, procedure: &str) -> ReviewInput {
    let e = case.evidence_id;
    let diagnostics = [
        "normality",
        "homoscedasticity",
        "influence",
        "autocorrelation",
        "multicollinearity",
        "outliers",
        "robust_comparison",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, key)| DiagnosticReview {
        key: key.into(),
        procedure: if index == 0 { procedure } else { "graphical" }.into(),
        conclusion: if index == 0 { conclusion } else { "accepted_with_limitations" }.into(),
        evidence_ref: None,
        statement: statement(
            e,
            &format!("Conferência gráfica do diagnóstico {key} congelado."),
            if key == "autocorrelation" { "NBR2-A.2.1.4" } else { "NBR2-A.2" },
        ),
    })
    .collect();
    let requirements = &case.result["review_requirements"];
    ReviewInput {
        requirements_ref: Some(
            serde_json::from_value(json!({"contract": requirements["contract"],
                "requirementsHash": requirements["requirementsHash"]}))
            .unwrap(),
        ),
        execution_id: case.execution.id,
        subject_id: case.subject_id,
        result_hash: case.execution.result_hash.clone().expect("hash"),
        snapshot_hash: case.execution.snapshot_hash.clone(),
        profile_hash: case.result["compliance"]["profile"]["profileHash"].as_str().unwrap().into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        final_grade: None,
        justification: "Conferência profissional do enquadramento sob média lognormal.".into(),
        item_judgments: [
            ("1", "Caracterização das variáveis do modelo."),
            ("3", "Identificação dos dados de mercado."),
        ]
        .into_iter()
        .map(|(id, text)| ItemJudgment {
            item_id: id.into(),
            grade: None,
            statement: statement(e, text, &format!("NBR2-9.2.1-T1:item{id}")),
        })
        .collect(),
        diagnostic_reviews: diagnostics,
        additional_requirements: vec![],
        precision_justification: Some(statement(
            e,
            "Precisão indisponível: a média lognormal não tem IC qualificado.",
            "NBR2-9.2.3-T5",
        )),
        transformed_estimand: Some(TransformedEstimand {
            estimand: "Média aritmética condicional na escala original (plug-in lognormal).".into(),
            limitations: "Região conservadora candidata, sem IC qualificado nem adoção.".into(),
        }),
        source_review_id: None,
    }
}

fn decision(case: &Case, review: Option<&FramingReview>) -> DecisionInput {
    let point = case.result["projections"][0]["point_estimate"].as_f64().unwrap();
    DecisionInput {
        execution_id: case.execution.id,
        subject_id: case.subject_id,
        value: format!("{point:.8}"),
        justification: "Adoção da estimativa central da média lognormal declarada.".into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        framing_review_id: review.map(|review| review.id),
        arbitration_insufficiency: None,
    }
}

fn invalid(result: aimob_core::Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(CoreError::Invalid(message)) => message,
        other => panic!("esperava Invalid, obtido {other:?}"),
    }
}

#[test]
fn the_frozen_requirements_keep_eligibility_and_distinct_intervals() {
    let case = case();
    let result = &case.result;
    assert_eq!(result["engine_version"], "2.11.0");
    let families = result["review_requirements"]["families"].as_array().unwrap();
    assert_eq!(families.len(), 7);
    for family in families.iter().filter(|family| family["key"] != "robust_comparison") {
        assert_eq!(family["relevance"], "normative_requirement");
        assert_eq!(family["required"], true);
        assert_eq!(family["allowedProcedures"], json!(["graphical", "manual"]));
    }
    let projection = &result["projections"][0];
    // Lognormal mean: no qualified CI, the PI stays its own interval, and the candidate region
    // is complementary evidence that enables neither precision nor adoption.
    assert!(projection["confidence_interval"].is_null());
    assert!(projection["prediction_interval"].is_object());
    assert_eq!(projection["lognormal_mean_interval"]["eligibility"]["adoption"], false);
    assert_eq!(projection["lognormal_mean_interval"]["eligibility"]["precision"], false);
    assert_ne!(projection["precision_state"], "classified");
    // Market value never borrows the price PI; price keeps its own interval.
    let admissible = &projection["admissible_value_interval"];
    assert!(admissible["market_value"].is_null());
    assert!(projection["arbitration"]["unavailable_reasons"]["market_value"].is_string());
    // The 8.2.1.5 field is symmetric around the published estimate: no asymmetric
    // arbitration is built from the transformed scale.
    let point = projection["point_estimate"].as_f64().unwrap();
    let field = &projection["arbitration_interval"];
    let (low, high) = (field["low"].as_f64().unwrap(), field["high"].as_f64().unwrap());
    assert!(((point - low) - (high - point)).abs() < 1e-6 * point, "{low} {point} {high}");
}

#[test]
fn a_negative_act_is_sealed_without_grade_and_cannot_open_adoption() {
    let case = case();
    let rejected = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, "rejected", "graphical"))
        .expect("negative act is persistable");
    assert_eq!(rejected.document["reviewOutcome"]["status"], "rejected");
    assert!(rejected.document["framing"]["final_grade"].is_null());
    assert_eq!(rejected.document["framing"]["is_final"], false);
    assert_eq!(rejected.document["reviewRequirements"], case.result["review_requirements"]);
    assert_eq!(
        rejected.document["diagnosticReviews"][0]["evidenceRef"]["id"],
        "normality:frozen_output"
    );
    for act in [None, Some(&rejected)] {
        let message =
            invalid(case.service.record_decision(case.appraisal.id, decision(&case, act)));
        assert!(message.contains("julgamento") || message.contains("Julgamento"), "{message}");
    }
}

#[test]
fn review_cannot_replace_qualification_or_the_frozen_identities() {
    let case = case();
    // A statistical procedure needs qualified evidence; the frozen tests are not qualified.
    let message = invalid(
        case.service
            .record_framing_review(case.appraisal.id, review(&case, "accepted", "statistical")),
    );
    assert!(message.starts_with("Normalidade:"), "{message}");
    assert!(message.contains("não tem teste qualificado"), "{message}");
    // A grade declared over a rejected act is refused, not silently dropped.
    let mut graded = review(&case, "rejected", "graphical");
    graded.final_grade = Some(aimob_engine::linear::framing::FoundationGrade::One);
    assert!(case.service.record_framing_review(case.appraisal.id, graded).is_err());
    // Requirements or evidence of another identity are refused.
    let mut forged = review(&case, "accepted", "graphical");
    forged.requirements_ref.as_mut().unwrap().requirements_hash = "b".repeat(64);
    assert!(case.service.record_framing_review(case.appraisal.id, forged).is_err());
    let mut alien = review(&case, "accepted", "graphical");
    alien.diagnostic_reviews[0].evidence_ref = Some(
        serde_json::from_value(json!({"id":"homoscedasticity:frozen_output",
            "sha256": "c".repeat(64)}))
        .unwrap(),
    );
    assert!(case.service.record_framing_review(case.appraisal.id, alien).is_err());
}

/// Act that answers the autocorrelation family with the executed test.
fn statistical_autocorrelation(case: &Case) -> ReviewInput {
    let mut input = review(case, "accepted", "graphical");
    let answer = input.diagnostic_reviews.iter_mut().find(|r| r.key == "autocorrelation").unwrap();
    answer.procedure = "statistical".into();
    answer.conclusion = "accepted".into();
    input
}

#[test]
fn the_qualified_bg_sustains_a_statistical_answer_in_autocorrelation() {
    let case = serial_case();
    let family = &case.result["review_requirements"]["families"][3];
    let accepted = case
        .service
        .record_framing_review(case.appraisal.id, statistical_autocorrelation(&case))
        .expect("ato apoiado no BG qualificado");
    assert_eq!(accepted.document["reviewOutcome"]["status"], "accepted");
    let sealed = &accepted.document["diagnosticReviews"][3];
    assert_eq!(sealed["procedure"], "statistical");
    assert_eq!(sealed["evidenceRef"]["id"], "autocorrelation:breusch_godfrey_lm_1");
    assert_eq!(sealed["evidenceRef"]["sha256"], family["evidenceRefs"][1]["sha256"]);
    // Each procedure answers its own evidence: the frozen output is not a qualified test.
    let mut crossed = statistical_autocorrelation(&case);
    crossed.diagnostic_reviews[3].evidence_ref = Some(
        serde_json::from_value(json!({"id": family["evidenceRefs"][0]["id"],
            "sha256": family["evidenceRefs"][0]["sha256"]}))
        .unwrap(),
    );
    let message = invalid(case.service.record_framing_review(case.appraisal.id, crossed));
    assert!(message.starts_with("Autocorrelação: procedimento não autorizado"), "{message}");
    assert!(message.contains("autocorrelation:frozen_output"), "{message}");
}

#[test]
fn without_the_qualified_bg_the_statistical_answer_is_refused_with_the_reason() {
    let case = case();
    let message = invalid(
        case.service.record_framing_review(case.appraisal.id, statistical_autocorrelation(&case)),
    );
    for expected in [
        "Autocorrelação: procedimento não autorizado",
        "protocolo de revisão 1.1.0",
        "Sequência serial não declarada",
    ] {
        assert!(message.contains(expected), "{message}");
    }
}

/// A result sealed by 1.0.0 carries the qualified BG as a signal and still refuses the answer.
#[test]
fn a_1_0_0_result_refuses_the_statistical_answer_in_autocorrelation() {
    let case = serial_case();
    let mut wire = case.service.frozen_calculation(case.execution.id).unwrap().input;
    wire["review_contract"] =
        json!(aimob_engine::linear::review_requirements::historical_contract());
    let result =
        aimob_engine::methods::Command::decode(aimob_engine::methods::Method::Regression, wire)
            .unwrap()
            .execute()
            .unwrap()
            .into_wire();
    let profile = result["review_requirements"]["profile"].clone();
    let assess = |procedure: &str| {
        aimob_core::review_regime::assess(
            &result,
            &profile,
            None,
            &[aimob_core::review_regime::Answer {
                key: "autocorrelation",
                procedure,
                conclusion: "accepted",
                evidence_ref: None,
            }],
            false,
        )
    };
    assert!(assess("graphical").is_ok());
    let message = match assess("statistical") {
        Err(CoreError::Invalid(message)) => message,
        _ => panic!("esperava recusa"),
    };
    assert!(message.contains("protocolo de revisão 1.0.0: esse protocolo não admite"), "{message}");
}

#[test]
fn an_accepted_act_opens_adoption_and_the_region_stays_complementary() {
    let case = case();
    let accepted = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, "accepted", "graphical"))
        .expect("accepted act");
    assert_eq!(accepted.document["reviewOutcome"]["status"], "accepted");
    assert_eq!(accepted.document["framing"]["is_final"], true);
    let sealed = case
        .service
        .record_decision(case.appraisal.id, decision(&case, Some(&accepted)))
        .expect("decision over an accepted act");
    let review = &sealed.document["framingReview"]["document"];
    assert_eq!(review["reviewOutcome"]["status"], "accepted");
    // The review did not touch the family: the frozen region still blocks adoption.
    let frozen = case.service.frozen_calculation(case.execution.id).unwrap();
    let wire = frozen.recognized.into_wire();
    assert_eq!(
        wire["projections"][0]["lognormal_mean_interval"]["eligibility"]["status"],
        "complementary_not_qualified"
    );
    // The full report (assembly 5) carries the estimand memory and the act's answer to the
    // frozen requirements in the calculation memory (10.1 k). Generation may still be refused
    // by other report requirements of this minimal case; the content is checked on the assembly.
    let assembly = assembly(&case, &sealed);
    assert_eq!(assembly["assembly_version"], 10);
    let xml = assembly.to_string();
    for expected in [
        "Memória do estimando (contrato de retransformação 1.1.0",
        "Média lognormal plug-in",
        "IC da média condicional lognormal",
        "Requisitos de revisão da inferência (urban-inference-review 1.1.0",
        "Obrigação normativa",
        "Análise gráfica",
        "Desfecho do ato profissional: aceito.",
    ] {
        assert!(xml.contains(expected), "laudo sem: {expected}");
    }
}

fn assembly(case: &Case, decision: &aimob_core::Decision) -> Value {
    let verified = aimob_core::decisions::verify_decision_against_frozen(
        decision.clone(),
        case.appraisal.id,
        case.service.frozen_calculation(case.execution.id).unwrap(),
    )
    .expect("decisão verificada");
    aimob_core::reports::prepare(
        &verified,
        Uuid::new_v4(),
        "2026-12-10T00:00:00Z",
        aimob_core::report_requirements::ReportModality::Full,
    )
    .expect("montagem")
    .assembly
}

/// ADR 0024: a pendência do smearing sob heterocedasticidade chega ao laudo, e a adoção só abre
/// com o ato profissional que examina a variância constante.
#[test]
fn a_smearing_under_heteroscedasticity_takes_its_pending_to_the_report() {
    let smearing = json!({"method": "smearing", "assumptions": {
        "constantVarianceJustification": "Resíduos em log sem tendência contra os valores ajustados."}});
    // A amplitude do erro cresce com a área: Breusch-Pagan e White rejeitam a variância constante.
    let case = case_with(smearing, |i| {
        let amplitude = 0.002 * (1 + i / 2) as f64;
        if i % 2 == 0 { amplitude.exp() } else { (-amplitude).exp() }
    });
    let pending = &case.result["retransformation_details"]["pending"];
    assert_eq!(pending["key"], "run.retransformation", "{}", case.result["diagnostics"]);
    let mut unexamined = review(&case, "accepted", "graphical");
    unexamined.diagnostic_reviews.retain(|review| review.key != "homoscedasticity");
    let unexamined = case
        .service
        .record_framing_review(case.appraisal.id, unexamined)
        .expect("ato sem a homocedasticidade é gravado como pendente");
    let message = invalid(
        case.service.record_decision(case.appraisal.id, decision(&case, Some(&unexamined))),
    );
    assert!(message.contains("pendente"), "{message}");
    let accepted = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, "accepted", "graphical"))
        .expect("ato aceito");
    let sealed = case
        .service
        .record_decision(case.appraisal.id, decision(&case, Some(&accepted)))
        .expect("decisão");
    let assembly = assembly(&case, &sealed);
    let reason = pending["reason"].as_str().unwrap();
    assert!(assembly["limitations"].as_str().unwrap().contains(reason));
    let content = assembly["full_report"].to_string();
    for expected in ["Smearing de Duan", "Pressuposto de variância constante", reason] {
        assert!(content.contains(expected), "laudo sem: {expected}");
    }
    assert!(!content.contains("Pressuposto de normalidade"));
}

/// Quatro regressoras quantitativas: a pertença sai por programação linear e chega ao laudo
/// gerado, da execução congelada, com o motivo da margem (#38).
#[test]
fn a_support_beyond_three_dimensions_reaches_the_report_with_the_margin_reason() {
    let subject_id = Uuid::new_v4();
    let mut wire =
        serde_json::to_value(document(subject_id, lognormal(), |_| 1.0)).expect("documento");
    let keys = ["area", "frente", "distancia", "idade"];
    wire["variables"] = keys
        .map(|key| json!({"key":key,"label":key,"unit":"u","representation":"quantitative"}))
        .into();
    wire["independentVariables"] = json!(keys);
    wire["transformations"] = keys.iter().map(|key| (key.to_string(), json!("identity"))).collect();
    let row = wire["sample"][0].clone();
    let mut totals = [0.0; 4];
    wire["sample"] = (0..30)
        .map(|i| {
            let x = f64::from(i);
            let values =
                [60.0 + x, 8.0 + (x * 1.7).sin(), 3.0 + (x * 0.9).cos(), 10.0 + (x * 2.3).sin()];
            totals.iter_mut().zip(values).for_each(|(total, value)| *total += value);
            let mut row = row.clone();
            row["id"] = json!(format!("E-{}", i + 1));
            row["values"] =
                keys.iter().map(|k| k.to_string()).zip(values.map(Value::from)).collect();
            let logarithm =
                8.0 + 0.01 * values[0] + 0.05 * values[1] - 0.02 * values[2] - 0.01 * values[3]
                    + 0.01 * (x * 3.1).sin();
            row["values"]["unit_price"] = json!(logarithm.exp());
            row
        })
        .collect();
    // A média da amostra é combinação convexa dela.
    wire["subjects"][0]["values"] =
        keys.iter().map(|k| k.to_string()).zip(totals.map(|t| Value::from(t / 30.0))).collect();
    let case = case_from(subject_id, serde_json::from_value(wire).expect("documento"));
    let hull = &case.result["projections"][0]["support"]["hull"];
    assert_eq!(hull["membership"], "inside");
    let accepted = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, "accepted", "graphical"))
        .expect("ato aceito");
    let sealed = case
        .service
        .record_decision(case.appraisal.id, decision(&case, Some(&accepted)))
        .expect("decisão");
    let assembly = assembly(&case, &sealed);
    assert_eq!(assembly["support_memory"], case.result["projections"][0]["support"]);
    let simplified = aimob_core::report_requirements::ReportModality::Simplified;
    let report = case
        .service
        .generate_report_docx(case.appraisal.id, sealed.id, simplified)
        .expect("laudo simplificado");
    let (report, docx) = case.service.read_report_docx(report.id).expect("laudo verificado");
    assert_eq!(report.seal.expect("selo").assembly_version, 10);
    let xml = String::from_utf8_lossy(&docx);
    for expected in ["por programação linear: dentro", hull["margin_reason"].as_str().unwrap()] {
        assert!(xml.contains(expected), "laudo sem: {expected}");
    }
}

/// Estado de conclusão: a projeção oferece um julgamento se e somente se `record_decision`
/// o aceita, e recusa com a mesma razão; um julgamento de outra execução não é oferecido.
#[test]
fn the_conclusion_state_offers_exactly_what_the_decision_accepts() {
    let case = case();
    let rejected = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, "rejected", "graphical"))
        .expect("negative act");
    let accepted = case
        .service
        .record_framing_review(case.appraisal.id, review(&case, "accepted", "graphical"))
        .expect("accepted act");
    let rerun = case
        .service
        .run_method(case.appraisal.id, ExecutionMethod::Regression, case.appraisal.revision)
        .expect("second regression");
    let search = case
        .service
        .run_method(case.appraisal.id, ExecutionMethod::ModelSearch, case.appraisal.revision)
        .expect("model search");

    let state = case.service.conclusion_state(case.appraisal.id).expect("conclusion state");
    let pair = |execution_id: Uuid| {
        let execution = state
            .executions
            .iter()
            .find(|item| item.execution_id == execution_id)
            .expect("completed execution projected");
        assert_eq!(execution.subjects.len(), 1);
        execution.subjects[0].clone()
    };

    // Same guard, same reason: no judgment, under a negative act, and under an accepted act.
    let current = pair(case.execution.id);
    assert_eq!(current.refusal, None);
    assert_eq!(
        current.without_review_refusal,
        Some(invalid(case.service.record_decision(case.appraisal.id, decision(&case, None)))),
    );
    assert_eq!(current.reviews.len(), 2);
    for bound in &current.reviews {
        let act = [&rejected, &accepted]
            .into_iter()
            .find(|act| act.id == bound.framing_review_id)
            .expect("bound act");
        assert_eq!(bound.requires_point_estimate, act.document["framing"]["final_grade"] == "III");
        let outcome = case.service.record_decision(case.appraisal.id, decision(&case, Some(act)));
        match &bound.refusal {
            None => assert!(outcome.is_ok(), "{outcome:?}"),
            Some(reason) => assert_eq!(reason, &invalid(outcome)),
        }
    }
    assert!(
        current
            .reviews
            .iter()
            .any(|bound| bound.framing_review_id == accepted.id && bound.refusal.is_none())
    );

    // Acts were recorded over the first execution: the second offers none, and the decision
    // refuses the same act on it by binding.
    let other = pair(rerun.id);
    assert_eq!(other.refusal, None);
    assert!(other.reviews.is_empty());
    let mut foreign = decision(&case, Some(&accepted));
    foreign.execution_id = rerun.id;
    assert!(
        invalid(case.service.record_decision(case.appraisal.id, foreign))
            .contains("não corresponde")
    );

    // A model search yields no adoptable estimate, with the reason the decision gives.
    let searched = pair(search.id);
    let mut over_search = decision(&case, None);
    over_search.execution_id = search.id;
    assert_eq!(
        searched.refusal,
        Some(invalid(case.service.record_decision(case.appraisal.id, over_search))),
    );
    assert!(searched.reviews.is_empty());

    // The decision recorded above appears on its pair at the next read.
    let after = case.service.conclusion_state(case.appraisal.id).expect("reread");
    let decided = after
        .executions
        .iter()
        .find(|item| item.execution_id == case.execution.id)
        .expect("current execution");
    assert_eq!(decided.subjects[0].decision_ids.len(), 1);
}
