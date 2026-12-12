use aimob_engine::linear::{RegressionRequest, regression::fit_linear_regression};
use serde_json::json;

fn request() -> RegressionRequest {
    serde_json::from_value(json!({
        "rows":[{"x":1,"y":2},{"x":2,"y":4},{"x":3,"y":5},{"x":4,"y":4},{"x":5,"y":5}],
        "dependent_variable":"y","independent_variables":["x"],"confidence_level":0.8,
        "variable_definitions":[{"key":"x","representation":"quantitative"}],
        "projections":[{"subject_property_id":"first","designation":"Primeiro","values":{"x":3}}],
        "profile_document":serde_json::from_str::<serde_json::Value>(include_str!("../../../normative/profiles/NBR14653-2-2011.v4.json")).unwrap()
    })).unwrap()
}

#[test]
fn examines_each_subject_and_preserves_frontier_evidence() {
    let mut input = request();
    input.projections.push(
        serde_json::from_value(
            json!({"subject_property_id":"outside","designation":"Fora","values":{"x":6}}),
        )
        .unwrap(),
    );
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.projections[0]["extrapolation_grade"], "III");
    let outside = &result.projections[1];
    assert_eq!(outside["extrapolation_grade"], "II");
    assert_eq!(outside["extrapolations"][0]["frontier_characteristic"], 5.0);
    assert!((outside["extrapolations"][0]["frontier_value"].as_f64().unwrap() - 5.2).abs() < 1e-8);
    assert!(
        (outside["extrapolations"][0]["value_variation_percent"].as_f64().unwrap() - 11.53846154)
            .abs()
            < 1e-6
    );
    input.variable_definitions[0]["representation"] = json!("allocated_code");
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.projections[1]["extrapolation_grade"], serde_json::Value::Null);
    assert_eq!(result.projections[1]["extrapolations"][0]["representation_restriction_met"], false);
}

#[test]
fn uses_the_sealed_profile_and_classifies_only_its_confidence_level() {
    // Independent worked case: yhat=4, IC80=[3.34490226,4.65509774], width=32.754887%.
    let mut input = request();
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(
        result.compliance.as_ref().unwrap()["profile"]["profileHash"],
        "7c2bfa97f5a6fd011fb2f4d7801556aa7d0a633f917a350d6324393f9e70cb39"
    );
    assert_eq!(result.projections[0]["precision_grade"], "II");
    assert_eq!(result.projections[0]["precision_reference_id"], "NBR2-9.2.3-T5");
    input.confidence_level = 0.9;
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.projections[0]["precision_grade"], serde_json::Value::Null);
    assert_eq!(result.projections[0]["precision_state"], "unavailable");
    assert!(
        result.projections[0]["precision_unclassified_reason"].as_str().unwrap().contains("80")
    );
}

#[test]
fn frames_table_items_from_the_profile_and_exposes_inconclusive_reviews() {
    let mut input = request();
    input.rows = (1..=12)
        .map(|x| {
            [
                ("x".to_string(), f64::from(x)),
                (
                    "y".to_string(),
                    100.0 + 10.0 * f64::from(x) + if x % 2 == 0 { 1.0 } else { -1.0 },
                ),
            ]
            .into()
        })
        .collect();
    let result = fit_linear_regression(&input).unwrap();
    let compliance = result.compliance.as_ref().unwrap();
    let items = compliance["subjects"][0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 6);
    assert_eq!(items[1]["candidate_grade"], "III");
    assert_eq!(items[1]["required_by_grade"]["III"], 12.0);
    assert_eq!(items[0]["status"], "professional");
    // Every item explains, per grade, what the sealed profile demands.
    for item in items {
        for grade in ["I", "II", "III"] {
            assert!(
                item["requirement_by_grade"][grade].as_str().is_some_and(|t| !t.is_empty()),
                "item {} sem exigência {grade}",
                item["id"]
            );
        }
    }
    assert_eq!(
        items[1]["requirement_by_grade"]["III"],
        "Ao menos 12 dados efetivamente utilizados (6 × (k + 1))."
    );
    assert_eq!(items[3]["requirement_by_grade"]["III"], "Extrapolação não admitida.");
    assert_eq!(items[3]["observed"], 0);
    assert_eq!(
        items[4]["requirement_by_grade"]["II"],
        "Maior valor-p dos regressores (bicaudal) até 20%."
    );
    assert_eq!(
        items[5]["requirement_by_grade"]["I"],
        "Valor-p do teste F de significância global até 5%."
    );
    assert!(items[2]["requirement_by_grade"]["III"].as_str().unwrap().contains("fotografia"));
    assert_eq!(compliance["subjects"][0]["candidate_grade"], serde_json::Value::Null);
    assert_eq!(result.diagnostics["autocorrelation"]["execution_status"], "skipped");
    assert!(result.diagnostics["autocorrelation"]["unavailable_reason"].is_string());
    for row in &mut input.rows {
        row.insert("y".into(), 100.0 + 10.0 * row["x"]);
    }
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.compliance.as_ref().unwrap()["robust_comparison"]["status"], "inconclusive");
    assert_eq!(
        result.compliance.as_ref().unwrap()["robust_comparison"]["requires_professional_review"],
        true
    );
}

#[test]
fn documentary_composition_preserves_the_recorded_verdict_and_pending_precision() {
    let payload = json!({"report_id":"report-605","framing_review":{"id":"review-exact","hash":"review-seal","document":{
        "professionalName":"Profissional de referência","professionalRegistration":"REG-605","actorId":"actor-exact","recordedAt":"2026-10-03",
        "resultHash":"result-exact","snapshotHash":"snapshot-exact","profileHash":"profile-exact",
        "profile":{"label":"ABNT NBR 14653-2:2011","profileVersion":"2011.v5"},
        "justification":"Conclusão sustentada pela conferência dos seis itens.",
        "framing":{"final_grade":"II","points":15,"items":[{"id":"1","key":"characterization","candidate_grade":"II","points":2,"reference_id":"NBR2-9.2.1-T1"}],
            "precision":{"grade":null,"state":"unavailable","reason":"IC90 não recebe grau de IC80."}},
        "diagnosticReviews":[{"key":"autocorrelation","procedure":"graphical","conclusion":"accepted_with_limitations","justification":"Resíduos pré-ordenados foram conferidos; limitação registrada.","references":["NBR2-A.2.1.4"]}],
        "diagnosticEvidence":{"autocorrelation":{"execution_status":"skipped","statistic":null,"p_value":null,"unavailable_reason":"Teste inferencial indisponível nesta execução."}},
        "marketDataEvidence":[{"elementId":"E-1","address":"Endereço conferido do elemento E-1","observedLocally":true,"photoEvidenceIds":["photo-exact"]}]
    }}});
    let assembly = aimob_engine::parse_report_assembly(&payload).unwrap();
    let bytes = aimob_engine::render_docx(&assembly);
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Grau final de fundamentação: II"));
    assert!(text.contains("IC90 não recebe grau de IC80."));
    assert!(text.contains("NBR2-A.2.1.4"));
    assert!(text.contains("review-seal"));
    assert!(text.contains("Resíduos pré-ordenados foram conferidos"));
    assert!(text.contains("Teste inferencial indisponível nesta execução."));
    assert!(text.contains("Endereço conferido do elemento E-1"));
    assert!(text.contains("photo-exact"));
}

#[test]
fn documentary_composition_transcribes_only_the_qualified_breusch_godfrey() {
    let compose = |bg: serde_json::Value, answer: (&str, &str)| {
        let payload = json!({"report_id":"report-36","framing_review":{"id":"review-36","hash":"review-seal","document":{
            "professionalName":"Profissional de referência","professionalRegistration":"REG-36","actorId":"actor","recordedAt":"2026-12-11",
            "resultHash":"result","snapshotHash":"snapshot","profileHash":"profile",
            "profile":{"label":"ABNT NBR 14653-2:2011","profileVersion":"2011.v5"},
            "justification":"Conclusão sustentada.",
            "framing":{"final_grade":"II","points":15,"items":[],"precision":{"grade":null,"state":"unavailable","reason":"Sem grau."}},
            "diagnosticReviews":[{"key":"autocorrelation","procedure":answer.0,"evidenceRef":{"id":answer.1},"conclusion":"accepted","justification":"Série conferida.","references":["NBR2-A.2.1.4"]}],
            "diagnosticEvidence":{"autocorrelation":{"execution_status":"skipped","statistic":1.4,"p_value":null,"details":{"tests":{"breusch_godfrey":bg}}}},
            "marketDataEvidence":[]
        }}});
        let assembly = aimob_engine::parse_report_assembly(&payload).unwrap();
        String::from_utf8_lossy(&aimob_engine::render_docx(&assembly)).into_owned()
    };
    let render = |bg| compose(bg, ("manual", "autocorrelation:frozen_output"));
    let completed = json!({"qualification":"established_by_reference_campaign","execution_status":"completed",
        "statistic":6.439766,"p_value":0.011159,"significance_level":0.05,"conditional_hypothesis_result":"rejected"});
    let qualified = render(completed.clone());
    assert!(qualified.contains("Execução do diagnóstico: Não executado"));
    // A statistical answer stands on the test, so the report does not call it not executed.
    let answered = compose(completed, ("statistical", "autocorrelation:breusch_godfrey_lm_1"));
    assert!(answered.contains("procedimento Teste estatístico executado"));
    assert!(answered.contains("Durbin-Watson 1,4000, sem valor-p"));
    assert!(answered.contains("Breusch-Godfrey LM(1), teste inferencial qualificado"));
    assert!(!answered.contains("Não executado"));
    assert!(qualified.contains("Breusch-Godfrey LM(1), teste inferencial qualificado"));
    assert!(qualified.contains("o teste rejeita a ausência de autocorrelação de primeira ordem"));
    let outside = render(
        json!({"qualification":"established_by_reference_campaign","execution_status":"skipped",
        "statistic":null,"p_value":null,"unavailable_reason":"A sequência serial possui empate na ordenação."}),
    );
    assert!(outside.contains(
        "Breusch-Godfrey LM(1) sem valor-p: A sequência serial possui empate na ordenação."
    ));
    let candidate = render(
        json!({"qualification":"not_established_by_declaration","execution_status":"completed",
        "statistic":6.439766,"candidate_p_value":0.011159,"p_value":null}),
    );
    assert!(!candidate.contains("Breusch-Godfrey"));
}

#[test]
fn custom_thresholds_drive_the_decision_and_profile_tampering_is_refused() {
    let mut input = request();
    let mut profile = input.profile_document.take().unwrap();
    profile["classification"] = json!("custom");
    profile["label"] = json!("Perfil de estudo — não normativo");
    profile["rules"]["precision"]["maximumRelativeIntervalWidthPercent"]["III"] = json!(35);
    profile.as_object_mut().unwrap().remove("profileHash");
    profile["profileHash"] = json!(aimob_engine::canonical::canonical_hash(&profile).unwrap());
    input.profile_document = Some(profile);
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.projections[0]["precision_grade"], "III");
    input.profile_document.as_mut().unwrap()["rules"]["precision"]["confidenceLevel"] = json!(0.95);
    assert!(fit_linear_regression(&input).unwrap_err().contains("Hash"));
}

#[test]
fn extrapolation_limits_and_prohibited_interpolation_are_fail_closed() {
    let mut input = request();
    input.profile_document = Some(
        serde_json::from_str(include_str!("../../../normative/profiles/NBR14653-2-2011.v5.json"))
            .unwrap(),
    );
    input.projections[0].values.insert("x".into(), 5.0);
    assert_eq!(fit_linear_regression(&input).unwrap().projections[0]["extrapolation_grade"], "III");
    input.projections[0].values.insert("x".into(), 6.3); // y=5.98; exactly 15% above frontier=5.2.
    assert_eq!(fit_linear_regression(&input).unwrap().projections[0]["extrapolation_grade"], "II");
    input.projections[0].values.insert("x".into(), 6.3001);
    assert_eq!(fit_linear_regression(&input).unwrap().projections[0]["extrapolation_grade"], "I");
    input.projections[0].values.insert("x".into(), 6.734); // above the 20% bound (x=6.733333...).
    assert_eq!(
        fit_linear_regression(&input).unwrap().projections[0]["extrapolation_grade"],
        serde_json::Value::Null
    );
    input.variable_definitions[0]["representation"] = json!("adjusted_code");
    input.projections[0].values.insert("x".into(), 2.5);
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.projections[0]["extrapolation_grade"], serde_json::Value::Null);
    assert_eq!(result.projections[0]["extrapolations"][0]["representation_restriction_met"], false);
}

#[test]
fn zero_in_frontier_evidence_keeps_the_result_seal_after_jsonb_storage() {
    let mut input = request();
    input.projections[0].values.insert("x".into(), -0.0);
    let result = fit_linear_regression(&input).unwrap();
    let wire = serde_json::to_value(result).unwrap();
    let hash = aimob_engine::canonical::canonical_hash(&wire).unwrap();
    // PostgreSQL JSONB keeps zero's value, not the IEEE negative sign.
    fn stored(value: serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Number(ref n) if n.is_f64() && n.as_f64() == Some(0.0) => json!(0.0),
            serde_json::Value::Array(values) => {
                serde_json::Value::Array(values.into_iter().map(stored).collect())
            }
            serde_json::Value::Object(values) => serde_json::Value::Object(
                values.into_iter().map(|(key, value)| (key, stored(value))).collect(),
            ),
            other => other,
        }
    }
    assert_eq!(aimob_engine::canonical::canonical_hash(&stored(wire)).unwrap(), hash);
}

#[test]
fn a_quantitative_sample_with_zero_minimum_can_extrapolate_above_its_upper_frontier() {
    let mut input = request();
    input.rows = (0..6)
        .map(|x| {
            [
                ("x".into(), f64::from(x)),
                ("y".into(), 100.0 + 10.0 * f64::from(x) + if x % 2 == 0 { -1.0 } else { 1.0 }),
            ]
            .into()
        })
        .collect();
    input.projections[0].values.insert("x".into(), 6.0);
    let result = fit_linear_regression(&input).unwrap();
    assert_eq!(result.projections[0]["extrapolations"][0]["characteristic_lower_limit"], 0.0);
    assert_eq!(result.projections[0]["extrapolations"][0]["characteristic_limit_met"], true);
    assert_eq!(result.projections[0]["extrapolation_grade"], "II");
}
